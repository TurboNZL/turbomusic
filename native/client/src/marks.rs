//! Likes, dislikes, answers about two songs, and memories: the only things about a song that an app on this crate changes. They are written the way the web app writes them
//! (`RateBlock.tsx`, `lib/memories.ts`), so it makes no difference to any other device where one was given:
//! - a thumb is a new vote on this song alone (`votes`, with `boost`), never a change to an older one; every press is one;
//! - an answer to "which one is better" is a vote on both songs (`EloQuestions.tsx`);
//! - a memory counts one up on the song and notes the moment (`memoryLogs`); taking one off counts one down and deletes the newest moment noted.
//!
//! The library is worked out anew a moment later, on the thread that follows it. Until then `Marks` knows what was pressed, so that a press shows at once.

use crate::store::Store;
use serde_json::{Map, Value, json};
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering::SeqCst};
use std::time::{SystemTime, UNIX_EPOCH};
use turbomusic_core::sync::{self, Record};

pub fn ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }
pub fn new_id() -> String { let mut b = [0; 10]; let _ = getrandom::fill(&mut b); sync::new_id(ms(), b) }
/// The name this device signs its records with, made once and kept in the app's folder.
pub fn device(dir: &Path) -> String {
    let file = dir.join("device");
    std::fs::read_to_string(&file).ok().filter(|s| !s.is_empty()).unwrap_or_else(|| { let id = new_id(); let _ = std::fs::create_dir_all(dir); let _ = std::fs::write(&file, &id); id })
}
fn record(table: &str, id: String, data: Value, device: &str) -> Record {
    Record { table: table.into(), id, updated_at: ms(), device_id: device.into(), deleted: false, data: match data { Value::Object(m) => m, _ => Map::new() }, extra: Map::new() }
}
/// A record as it is now, changed here. It is newer than what it replaces even if that was written this very millisecond, or by a clock that is ahead.
fn again(r: Record, device: &str) -> Record { Record { updated_at: ms().max(r.updated_at + 1), device_id: device.into(), extra: Map::new(), ..r } }

/// What was pressed for a song and is not in the library yet. `last`: 1 up, -1 down, for the song a thumb was given to last.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Mark { pub thumbs: i32, pub last: i8, pub memories: i32 }

struct Press { n: u64, track: String, thumbs: i32, memories: i32 }
enum Done { /** its vote */ Thumb(String), /** the vote, and the other song */ Vote(String, String), /** the moment noted */ More(String), /** the moment that was deleted, if there was one */ Less(Option<String>) }

/// What was taken back: a thumb or a memory of a song, or the answer about two.
#[derive(Clone, Debug, PartialEq)]
pub enum Undone { Mark(String), Vote(String, String) }

#[derive(Default)]
pub struct Marks { waiting: Vec<Press>, last: Option<(String, i8)>, done: Vec<(String, Done)> }

impl Marks {
    pub fn of(&self, track: &str) -> Mark {
        let mut m = Mark { last: self.last.as_ref().filter(|l| l.0 == track).map_or(0, |l| l.1), ..Mark::default() };
        for p in self.waiting.iter().filter(|p| p.track == track) { m.thumbs += p.thumbs; m.memories += p.memories; }
        m
    }
    /// A library has come in which the first `made` changes are.
    pub fn arrived(&mut self, made: u64) { self.waiting.retain(|p| p.n > made); }
    fn press(&mut self, made: &AtomicU64, track: &str, thumbs: i32, memories: i32) { let n = made.fetch_add(1, SeqCst) + 1; self.waiting.push(Press { n, track: track.into(), thumbs, memories }); }
    fn did(&mut self, track: &str, d: Done) { self.done.push((track.into(), d)); if self.done.len() > 100 { self.done.remove(0); } }

    /// `made`: `Reins::made` of the thread that follows the library.
    pub fn thumb(&mut self, store: &mut Store, made: &AtomicU64, device: &str, track: &str, up: bool) -> Result<(), String> {
        let boost = if up { 1 } else { -1 };
        let vote = record("votes", new_id(), json!({ "trackAId": track, "trackBId": "", "winnerId": null, "isEqual": false, "boost": boost, "timestamp": ms() }), device);
        store.write(&vote).map_err(why)?;
        self.press(made, track, 1, 0);
        self.last = Some((track.into(), boost));
        self.did(track, Done::Thumb(vote.id));
        Ok(())
    }
    /// Which of two songs is better; without a `winner` they are as good as each other.
    pub fn vote(&mut self, store: &mut Store, made: &AtomicU64, device: &str, a: &str, b: &str, winner: Option<&str>) -> Result<(), String> {
        let vote = record("votes", new_id(), json!({ "trackAId": a, "trackBId": b, "winnerId": winner, "isEqual": winner.is_none(), "timestamp": ms() }), device);
        store.write(&vote).map_err(why)?;
        self.press(made, a, 0, 0);
        self.did(a, Done::Vote(vote.id, b.into()));
        Ok(())
    }
    /// One memory more, or one less (nothing happens when there is none).
    pub fn remember(&mut self, store: &mut Store, made: &AtomicU64, device: &str, track: &str, more: bool) -> Result<(), String> {
        // the whole song is written again with the new number, so it has to be the song as it is now
        if !store.whole() { return Err(READING.into()); }
        let d = store.change(|s| count(s, track, device, more, |s| Ok(if more {
            let log = record("memoryLogs", new_id(), json!({ "trackId": track, "timestamp": ms() }), device);
            (Done::More(log.id.clone()), Some(log))
        } else {
            let log = s.newest_memory(track)?;
            (Done::Less(log.clone()), log.map(|id| gone(s, "memoryLogs", &id, true, device)).transpose()?.flatten())
        }))).map_err(why)?;
        if let Some(d) = d { self.press(made, track, 0, if more { 1 } else { -1 }); self.did(track, d); }
        Ok(())
    }
    /// Takes back the last of them given here, one at a time. A vote is deleted, as the web app's Rank page does it.
    pub fn undo(&mut self, store: &mut Store, made: &AtomicU64, device: &str) -> Result<Option<Undone>, String> {
        let n = self.done.len();
        self.take(store, made, device, n.checked_sub(1))
    }
    /// The last answer about two, whatever was given to a song since.
    pub fn undo_vote(&mut self, store: &mut Store, made: &AtomicU64, device: &str) -> Result<Option<Undone>, String> {
        let at = self.done.iter().rposition(|d| matches!(d.1, Done::Vote(..)));
        self.take(store, made, device, at)
    }
    /// how many answers can still be taken back
    pub fn votes(&self) -> usize { self.done.iter().filter(|d| matches!(d.1, Done::Vote(..))).count() }
    /// Every answer about two songs that this installation ever gave, by the name it signs with. Thumbs are not among them.
    pub fn given(store: &Store, device: &str) -> Vec<Record> {
        store.rows("votes").iter().filter(|r| r.data.get("trackBId").and_then(Value::as_str).is_some_and(|b| !b.is_empty()))
            .filter_map(|r| store.get("votes", &r.id).ok().flatten()).filter(|r| !r.deleted && r.device_id == device).collect()
    }
    /// Deletes all of those, here and, when it is sent, everywhere. Answers how many there were.
    pub fn take_back_all(&mut self, store: &mut Store, made: &AtomicU64, device: &str) -> Result<usize, String> {
        if !store.whole() { return Err(READING.into()); }
        let all = Self::given(store, device);
        let n = all.len();
        let Some(first) = all.first().and_then(|r| r.data.get("trackAId")).and_then(Value::as_str).map(str::to_owned) else { return Ok(0) };
        store.change(|_| Ok((all.into_iter().map(|r| Record { deleted: true, ..again(r, device) }).collect(), ()))).map_err(why)?;
        self.done.retain(|d| !matches!(&d.1, Done::Vote(id, _) if store.get("votes", id).ok().flatten().is_none_or(|r| r.deleted)));
        self.press(made, &first, 0, 0);
        Ok(n)
    }
    /// The answers that can still be taken back, the last first: the two songs, and which of them won.
    pub fn answers(&self, store: &Store) -> Vec<(String, String, Option<String>)> {
        self.done.iter().rev().filter_map(|(a, d)| match d { Done::Vote(id, b) => Some((a.clone(), b.clone(), store.get("votes", id).ok().flatten().and_then(|r| r.data.get("winnerId").and_then(Value::as_str).map(str::to_owned)))), _ => None }).collect()
    }
    fn take(&mut self, store: &mut Store, made: &AtomicU64, device: &str, at: Option<usize>) -> Result<Option<Undone>, String> {
        let Some((track, d)) = at.map(|i| self.done.remove(i)) else { return Ok(None) };
        let r = match &d {
            Done::Thumb(vote) | Done::Vote(vote, _) => store.change(|s| Ok((gone(s, "votes", vote, true, device)?.into_iter().collect(), true))),
            Done::More(_) | Done::Less(_) if !store.whole() => { self.done.push((track, d)); return Err(READING.into()); }
            Done::More(log) => store.change(|s| count(s, &track, device, false, |s| Ok(((), gone(s, "memoryLogs", log, true, device)?)))).map(|x| x.is_some()),
            Done::Less(log) => store.change(|s| count(s, &track, device, true, |s| Ok(((), log.as_ref().map(|id| gone(s, "memoryLogs", id, false, device)).transpose()?.flatten())))).map(|x| x.is_some()),
        };
        match r {
            Err(e) => { self.done.push((track, d)); Err(why(e)) }
            Ok(false) => Ok(None), // the song is gone, or its memories were taken off elsewhere
            Ok(true) => {
                let (thumbs, memories) = match &d { Done::Thumb(_) => (-1, 0), Done::Vote(..) => (0, 0), Done::More(_) => (0, -1), Done::Less(_) => (0, 1) };
                self.press(made, &track, thumbs, memories);
                if thumbs != 0 { self.last = None; }
                Ok(Some(match d { Done::Vote(_, b) => Undone::Vote(track, b), _ => Undone::Mark(track) }))
            }
        }
    }
}

const READING: &str = "Your library is still being read. Try again in a moment.";
fn why(e: impl std::fmt::Display) -> String { eprintln!("saving: {e}"); "It could not be saved on this device. Is the disk full?".into() }
type Res<T> = Result<T, rusqlite::Error>;

/// Deletes a record, or brings a deleted one back.
fn gone(s: &Store, table: &str, id: &str, gone: bool, device: &str) -> Res<Option<Record>> { Ok(s.get(table, id)?.filter(|r| r.deleted != gone).map(|r| Record { deleted: gone, ..again(r, device) })) }
/// The song with one memory more or less, and what else goes with it. None: there is no such song, or nothing to take off.
fn count<T>(s: &Store, track: &str, device: &str, more: bool, and: impl FnOnce(&Store) -> Res<(T, Option<Record>)>) -> Res<(Vec<Record>, Option<T>)> {
    let Some(mut t) = s.get("tracks", track)?.filter(|r| !r.deleted).map(|r| again(r, device)) else { return Ok((Vec::new(), None)) };
    let now = t.data.get("memories").and_then(Value::as_f64).unwrap_or(0.0);
    if !more && now < 1.0 { return Ok((Vec::new(), None)); }
    t.data.insert("memories".into(), json!(if more { now + 1.0 } else { now - 1.0 } as i64));
    let (answer, log) = and(s)?;
    Ok((std::iter::once(t).chain(log).collect(), Some(answer)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn songs() -> Store {
        let mut s = Store::memory();
        let r = |table: &str, id: &str, data: Value| sync::read(&json!({ "table": table, "id": id, "updatedAt": 5, "deviceId": "pi", "data": data })).unwrap();
        s.save(&[
            r("tracks", "a", json!({ "title": "A", "memories": 2, "credits": [{ "artistId": "x", "role": ["Lead artist"] }], "newer": { "kept": true } })), r("tracks", "b", json!({ "title": "B" })),
            r("memoryLogs", "m1", json!({ "trackId": "a", "timestamp": 100 })), r("memoryLogs", "m2", json!({ "trackId": "a", "timestamp": 300 })), r("memoryLogs", "m3", json!({ "trackId": "b", "timestamp": 900 })),
        ], 5).unwrap();
        s.done().unwrap();
        s
    }
    fn memories(s: &Store, id: &str) -> Value { s.get("tracks", id).unwrap().unwrap().data.get("memories").cloned().unwrap_or(Value::Null) }
    fn out(s: &Store) -> Vec<Value> { s.to_send(99).into_iter().map(|x| x.1).collect() }

    #[test] fn a_thumb_is_the_vote_the_web_app_writes() {
        let (mut s, mut m, n) = (songs(), Marks::default(), AtomicU64::new(0));
        m.thumb(&mut s, &n, "me", "a", true).unwrap();
        m.thumb(&mut s, &n, "me", "a", false).unwrap();
        let sent = out(&s);
        assert_eq!(sent.len(), 2);
        let mut d = sent[0]["data"].clone();
        assert!(d["timestamp"].take().as_u64().unwrap() > 1_700_000_000_000);
        assert_eq!(d, json!({ "trackAId": "a", "trackBId": "", "winnerId": null, "isEqual": false, "boost": 1, "timestamp": null }));
        assert_eq!((&sent[0]["table"], &sent[0]["deviceId"], &sent[0]["deleted"], &sent[1]["data"]["boost"]), (&json!("votes"), &json!("me"), &json!(false), &json!(-1)));
        assert_eq!((m.of("a"), m.of("b")), (Mark { thumbs: 2, last: -1, memories: 0 }, Mark::default()));
        m.arrived(1);
        assert_eq!(m.of("a").thumbs, 1);
        m.arrived(2);
        assert_eq!(m.of("a"), Mark { thumbs: 0, last: -1, memories: 0 });
        // taken back: the votes stay as deleted records, so that every device hears of it
        assert_eq!(m.undo(&mut s, &n, "me").unwrap(), Some(Undone::Mark("a".into())));
        assert_eq!((s.rows("votes").len(), m.of("a").thumbs, m.of("a").last), (1, -1, 0));
        assert_eq!(m.undo(&mut s, &n, "me").unwrap(), Some(Undone::Mark("a".into())));
        assert_eq!((s.rows("votes").len(), m.undo(&mut s, &n, "me").unwrap()), (0, None));
        assert_eq!((out(&s)[2]["deleted"].clone(), out(&s)[2]["id"].clone()), (json!(true), sent[1]["id"].clone()));
    }
    #[test] fn an_answer_is_a_vote_on_both() {
        let (mut s, mut m, n) = (songs(), Marks::default(), AtomicU64::new(0));
        m.vote(&mut s, &n, "me", "a", "b", Some("b")).unwrap();
        m.vote(&mut s, &n, "me", "a", "b", None).unwrap();
        let data = |i: usize| { let mut d = out(&s)[i]["data"].clone(); assert!(d["timestamp"].take().as_u64().unwrap() > 1_700_000_000_000); d };
        assert_eq!(data(0), json!({ "trackAId": "a", "trackBId": "b", "winnerId": "b", "isEqual": false, "timestamp": null }));
        assert_eq!(data(1), json!({ "trackAId": "a", "trackBId": "b", "winnerId": null, "isEqual": true, "timestamp": null }));
        // no thumb lights up, and the library is worked out again
        assert_eq!((m.of("a"), n.load(SeqCst)), (Mark::default(), 2));
        // the answer is found under a thumb given since
        m.vote(&mut s, &n, "me", "b", "a", Some("a")).unwrap();
        m.thumb(&mut s, &n, "me", "a", true).unwrap();
        assert_eq!((m.votes(), m.answers(&s)[0].2.as_deref()), (3, Some("a")));
        assert_eq!(m.undo_vote(&mut s, &n, "me").unwrap(), Some(Undone::Vote("b".into(), "a".into())));
        m.undo(&mut s, &n, "me").unwrap();
        assert_eq!(m.undo(&mut s, &n, "me").unwrap(), Some(Undone::Vote("a".into(), "b".into())));
        assert_eq!((s.rows("votes").len(), m.of("a")), (1, Mark::default()));
    }
    #[test] fn all_answers_of_this_installation_and_no_others_are_taken_back() {
        let (mut s, mut m, n) = (songs(), Marks::default(), AtomicU64::new(0));
        m.vote(&mut s, &n, "me", "a", "b", Some("a")).unwrap();
        m.vote(&mut s, &n, "me", "a", "b", None).unwrap();
        m.vote(&mut s, &n, "other", "a", "b", Some("b")).unwrap();
        m.thumb(&mut s, &n, "me", "a", true).unwrap();
        assert_eq!(Marks::given(&s, "me").len(), 2);
        assert_eq!(m.take_back_all(&mut s, &n, "me").unwrap(), 2);
        // the other device's answer and the thumb stay
        assert_eq!((s.rows("votes").len(), m.votes(), Marks::given(&s, "other").len()), (2, 1, 1));
        assert_eq!(m.take_back_all(&mut s, &n, "me").unwrap(), 0);
        assert_eq!(out(&s).iter().filter(|r| r["deleted"] == true).count(), 2);
    }
    #[test] fn a_memory_changes_the_number_and_nothing_else() {
        let (mut s, mut m, n) = (songs(), Marks::default(), AtomicU64::new(0));
        let before = s.get("tracks", "a").unwrap().unwrap().data;
        for _ in 0..3 { m.remember(&mut s, &n, "me", "a", true).unwrap(); }
        assert_eq!((memories(&s, "a"), s.rows("memoryLogs").len(), m.of("a").memories), (json!(5), 6, 3));
        let mut after = s.get("tracks", "a").unwrap().unwrap().data;
        after.insert("memories".into(), json!(2));
        assert_eq!(after, before);
        // a song that never had one
        m.remember(&mut s, &n, "me", "b", true).unwrap();
        assert_eq!(memories(&s, "b"), json!(1));
        // everything taken back is as it was
        while m.undo(&mut s, &n, "me").unwrap().is_some() {}
        assert_eq!((s.get("tracks", "a").unwrap().unwrap().data, s.rows("memoryLogs").len(), m.of("a").memories, memories(&s, "b")), (before, 3, 0, json!(0)));
    }
    #[test] fn taking_one_off_deletes_the_newest_moment_and_undo_brings_that_one_back() {
        let (mut s, mut m, n) = (songs(), Marks::default(), AtomicU64::new(0));
        let ids = |s: &Store| s.rows("memoryLogs").into_iter().map(|r| r.id).collect::<Vec<_>>();
        m.remember(&mut s, &n, "me", "a", false).unwrap();
        assert_eq!((memories(&s, "a"), ids(&s)), (json!(1), vec!["m1".to_string(), "m3".into()]));
        m.undo(&mut s, &n, "me").unwrap();
        assert_eq!((memories(&s, "a"), ids(&s)), (json!(2), vec!["m1".to_string(), "m2".into(), "m3".into()]));
        // the number never goes below nothing, and a song without one is not written at all
        for _ in 0..4 { m.remember(&mut s, &n, "me", "a", false).unwrap(); }
        assert_eq!((memories(&s, "a"), ids(&s)), (json!(0), vec!["m3".to_string()]));
        let sent = s.waiting();
        m.remember(&mut s, &n, "me", "b", false).unwrap();
        m.remember(&mut s, &n, "me", "nobody", true).unwrap();
        assert_eq!(s.waiting(), sent);
    }
    #[test] fn half_a_library_takes_thumbs_but_no_memories() {
        let (mut s, mut m, n) = (songs(), Marks::default(), AtomicU64::new(0));
        s.again().unwrap();
        assert!(m.remember(&mut s, &n, "me", "a", true).is_err());
        m.thumb(&mut s, &n, "me", "a", true).unwrap();
        assert_eq!((s.waiting(), memories(&s, "a")), (1, json!(2)));
    }
}
