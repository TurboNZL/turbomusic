//! Plays in the listening history, written the way the web app writes them (`logPlay` in `lib/player.ts`, `lib/playLog.ts`, `lib/session.ts`):
//! - one record for each time a song was played, however it was left, and only when it was heard for a second or more;
//! - it is written when the song is left: `timestamp` is that moment, `duration` where the song was then, `isSkip` whether somebody went on to another one;
//! - the app was closed in the middle of a song: the play is noted beside the library while it lasts, and written at the next start.
//!
//! A record is only ever added, so it can never undo a change made elsewhere. It waits in the outbox like every other change while the server is away.

use crate::marks::{ms, new_id};
use crate::store::Store;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use turbomusic_core::queue::Source;
use turbomusic_core::sync::Record;

/// The record for a play of `heard` seconds. None: too short to count.
pub fn record(id: String, track: &str, at: u64, heard: f64, length: f64, source: &Source, skip: bool, device: &str) -> Option<Record> {
    if track.is_empty() || !(heard >= 1.0) { return None; }
    let data = json!({ "trackId": track, "timestamp": at, "duration": heard, "length": (length > 0.0).then(|| length.round() as u64), "sourceType": source.kind, "sourceId": source.id, "isSkip": skip });
    let Value::Object(data) = data else { return None };
    Some(Record { table: "playbackLogs".into(), id, updated_at: ms(), device_id: device.into(), deleted: false, data, extra: Default::default() })
}

/// One time a song is played. The id of its record is chosen when it begins, so it can be written more than once and still counts once.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Play { id: String, pub track: String, source: Source, started: u64, heard: f64, length: f64, #[serde(skip)] sound: bool, #[serde(skip)] written: bool }

impl Play {
    pub fn new(track: &str, source: &Source) -> Play { Play { id: new_id(), track: track.into(), source: source.clone(), started: ms(), heard: 0.0, length: 0.0, sound: false, written: false } }
    /// Its sound is at `pos` now.
    pub fn at(&mut self, pos: f64, length: f64) {
        if !self.sound { (self.sound, self.started) = (true, ms().saturating_sub((pos * 1000.0) as u64)); }
        self.heard = pos;
        if length > 0.0 { self.length = length; }
    }
    pub fn written(&self) -> bool { self.written }
    /// The song is left. The record to write, once.
    pub fn left(&mut self, skip: bool, device: &str) -> Option<Record> {
        if self.written || !self.sound { return None; }
        let r = record(self.id.clone(), &self.track, ms(), self.heard, self.length, &self.source, skip, device)?;
        self.written = true;
        Some(r)
    }
    /// Notes it, for when the app is closed or breaks off before the song is left. There is nothing to note about one that is written or was not heard.
    pub fn note(&self, library: &Path) {
        if self.written || !self.sound || self.heard < 1.0 { return; }
        let (file, new) = (noted(library), library.with_extension("play-new"));
        if let Err(e) = std::fs::write(&new, serde_json::to_vec(self).unwrap_or_default()).and_then(|_| std::fs::rename(&new, &file)) { eprintln!("history: {e}"); }
    }
}
fn noted(library: &Path) -> PathBuf { library.with_extension("play") }
/// The play that was noted is in the history: nothing is left to write.
pub fn forget(library: &Path) { let _ = std::fs::remove_file(noted(library)); }

/// Writes the play that was cut short when the app was last closed, if there is one. It may be in the history already, when the app broke off in between.
pub fn recover(library: &Path, device: &str) {
    let Ok(b) = std::fs::read(noted(library)) else { return };
    let r = serde_json::from_slice::<Play>(&b).ok().and_then(|p| record(p.id, &p.track, p.started, p.heard.round(), p.length, &p.source, false, device));
    if let Some(r) = r {
        let done = Store::open(library).and_then(|mut s| s.change(|s| Ok((if s.get(&r.table, &r.id)?.is_none() { vec![r.clone()] } else { Vec::new() }, ()))).map_err(|e| e.to_string()));
        // it stays for the next start
        if let Err(e) = done { return eprintln!("history: {e}"); }
    }
    forget(library);
}

#[cfg(test)]
mod tests {
    use super::*;
    fn album() -> Source { Source { kind: "album".into(), id: Some("x".into()) } }
    fn sent(file: &Path) -> Vec<Value> { Store::open(file).unwrap().to_send(99).into_iter().map(|x| x.1).collect() }
    #[test] fn a_play_counts_once_and_only_when_it_was_heard() {
        let mut p = Play::new("a", &album());
        assert!(p.left(true, "me").is_none()); // no sound yet
        p.at(0.9, 0.0);
        assert!(p.left(true, "me").is_none()); // too short
        p.at(41.5, 200.4);
        let r = p.left(true, "me").unwrap();
        let mut d = Value::Object(r.data.clone());
        assert!(d["timestamp"].take().as_u64().unwrap() > 1_700_000_000_000);
        // the fields of `PlaybackLogData`, as `logPlay` fills them
        assert_eq!(d, json!({ "trackId": "a", "timestamp": null, "duration": 41.5, "length": 200, "sourceType": "album", "sourceId": "x", "isSkip": true }));
        assert_eq!((r.table.as_str(), r.device_id.as_str()), ("playbackLogs", "me"));
        assert!(p.left(false, "me").is_none());
    }
    #[test] fn a_play_cut_short_is_written_at_the_next_start_and_never_twice() {
        let dir = std::env::temp_dir().join(format!("tm-plays-{}", new_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("library-1.db");
        recover(&file, "me");
        assert!(!file.exists()); // nothing noted, nothing touched
        let mut p = Play::new("a", &album());
        p.at(30.4, 200.0);
        p.note(&file);
        recover(&file, "me"); recover(&file, "me");
        let s = sent(&file);
        assert_eq!((s.len(), &s[0]["data"]["duration"], &s[0]["data"]["isSkip"]), (1, &json!(30.0), &json!(false)));
        // written, but the app broke off before the note was thrown away
        let mut p = Play::new("b", &album());
        p.at(5.0, 100.0);
        p.note(&file);
        Store::open(&file).unwrap().write(&p.left(true, "me").unwrap()).unwrap();
        recover(&file, "me");
        assert_eq!((sent(&file).len(), sent(&file)[1]["data"]["isSkip"].clone()), (2, json!(true)));
        let _ = std::fs::remove_dir_all(dir);
    }
}
