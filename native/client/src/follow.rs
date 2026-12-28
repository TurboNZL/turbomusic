//! Follows the library at its home: every page is saved as it comes, shown while the rest arrives, and never called complete without proof.
//! The reasons are in docs/development/NATIVE_PLAN.md ("What worked here and belongs in the phone and desktop apps").

use crate::net::{Client, Server};
use crate::past::Past;
use crate::store::Store;
use crate::times;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::{Relaxed, SeqCst}};
use std::time::{Duration, Instant};
use turbomusic_core::library::listens::Matcher;
use turbomusic_core::library::{Library, Tables};
use turbomusic_core::queue::Rule;
use turbomusic_core::sync::{self, Record};

/// `Status`: what to say ("" when all is well), and whether the library is still being read for the first time.
/// `Library` also says how many of the changes made here (`Reins::made`) are in it.
pub enum News { Library(Box<Library>, Vec<Rule>, u64), Status(String, bool), /** the listening history, which comes after the library it was read for */ Past(Past), /** how many changes wait to be sent */ Waiting(usize) }

/// How a running `follow` is spoken to.
#[derive(Default)]
pub struct Reins { /** another server was chosen */ pub stop: AtomicBool, /** read everything once more */ pub again: AtomicBool, /** look now, not in a minute */ pub now: AtomicBool, /** how many changes to the library were made on this device; count one up when it is saved */ pub made: AtomicU64 }

/// Kept, but not taken into the library: nothing in it needs them, and there are more of these than of everything else.
const LEFT_OUT: [&str; 2] = ["playbackLogs", "memoryLogs"];

/// the file a server's library is kept in
pub fn file_for(folder: &Path, server: &Server) -> PathBuf {
    let name = server.url.bytes().fold(0xcbf29ce484222325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100000001b3));
    folder.join(format!("library-{name}.db"))
}

fn build(t: Tables) -> (Library, Vec<Rule>) {
    let lib = Library::build(t);
    let rules = lib.profile.as_ref().and_then(|p| p.data.get("playbackRules")).and_then(|v| v.as_array()).map(|a| a.iter().filter_map(|r| serde_json::from_value(r.clone()).ok()).collect()).unwrap_or_default();
    (lib, rules)
}
/// The library out of what is saved. None: there is no album or song in it yet. Also how long reading and building took.
fn from(store: &Store, without: &[&str]) -> Option<((Library, Vec<Rule>), f64, f64)> {
    let t0 = Instant::now();
    let names = store.tables();
    if !names.iter().any(|n| n == "albums" || n == "tracks") { return None; }
    let t = Tables(names.into_iter().filter(|n| !without.contains(&n.as_str())).map(|n| { let rows = store.rows(&n); (n, rows) }).collect());
    let read = t0.elapsed().as_secs_f64();
    let made = build(t);
    Some((made, read, t0.elapsed().as_secs_f64() - read))
}
/// The library out of what is saved, for a store nobody follows (a demo).
pub fn library(store: &Store) -> Option<(Library, Vec<Rule>)> { from(store, &LEFT_OUT).map(|x| x.0) }
/// The copy an earlier build kept as one large file is taken over once, and goes when that is done. It says it is complete, but it may not be:
/// after a failed request those builds went on from where they were with nothing in their hands. So it is shown, and everything is read again.
fn adopt(store: &mut Store, old: &Path) -> Result<(), String> {
    let mut v: Value = serde_json::from_slice(&std::fs::read(old).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let records: Vec<Record> = match v["records"].take() { Value::Array(a) => a.iter().filter_map(sync::read).collect(), _ => Vec::new() };
    store.save(&records, 0).map(|_| ()).map_err(|e| e.to_string())
}

/// What the server sent since the beginning, song by song and album by album, to compare with what is kept.
#[derive(Default)]
struct Tally(std::collections::HashMap<(String, String), bool>);
/// what is counted, and what people call it
const COUNTED: [(&str, &str); 3] = [("albums", "albums"), ("tracks", "songs"), ("artists", "artists")];
impl Tally {
    fn add(&mut self, r: &Value) { if let (Some(t), Some(id)) = (r["table"].as_str().filter(|t| COUNTED.iter().any(|c| c.0 == *t)), r["id"].as_str()) { self.0.insert((t.into(), id.into()), r["deleted"].as_bool() != Some(true)); } }
    fn live(&self, table: &str) -> usize { self.0.iter().filter(|((t, _), live)| t == table && **live).count() }
}

const MOST: usize = 5000;

/// Keeps a copy of the server's library on this device and follows it, on a thread of its own, until it is told to stop.
/// Every page is saved as it comes, with the place it reaches to, so that closing half way loses nothing.
pub fn follow(server: Server, file: PathBuf, reins: &Reins, send: &dyn Fn(News)) {
    // a library that cannot be put together must not look like one that is still loading
    if std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| keep_up(server, file, reins, send, Duration::from_secs(1)))).is_err() {
        times::note("Reading the library broke off with an error in the app");
        send(News::Status("Something in your library could not be read. Loading times in the settings say more.".into(), true));
    }
}
fn keep_up(server: Server, file: PathBuf, reins: &Reins, send: &dyn Fn(News), second: Duration) {
    let on = || !reins.stop.load(Relaxed);
    let rest = |s: u32| { for _ in 0..s { if !on() || reins.again.load(Relaxed) || reins.now.swap(false, Relaxed) { return; } std::thread::sleep(second); } };
    let tell = |s: String, reading: bool| if on() { send(News::Status(s, reading)) };
    let client = Client::new(server);
    let (mut store, kept) = match Store::open(&file) { Ok(s) => (s, true), Err(e) => { eprintln!("library: {e}"); times::note("No copy can be kept on this device"); (Store::memory(), false) } };
    let old = file.with_extension("json");
    if old.exists() {
        let t = Instant::now();
        if store.count() == 0 { match adopt(&mut store, &old) { Ok(()) => times::note(format!("The copy of the earlier build was taken over in {:.2} s", t.elapsed().as_secs_f64())), Err(e) => eprintln!("library: {e}") } }
        if kept { let _ = std::fs::remove_file(&old); }
    }
    let show = |store: &Store, without: &[&str], what: Option<&str>| -> f64 {
        let made_here = reins.made.load(SeqCst); // before reading: what is counted is saved
        let Some((made, read, built)) = from(store, without) else { return 0.0 };
        if let Some(w) = what {
            times::note(format!("{w}: read in {read:.2} s, put together in {built:.2} s"));
            let (n, l) = (|n: usize| times::thousands(n), &made.0);
            let hidden = l.albums.iter().filter(|a| a.hidden()).count();
            times::note(format!("  {} albums ({} hidden by you), {} songs ({} on no album, {} without a sound file), {} pre-releases kept out of the lists", n(l.albums.len()), n(hidden), n(l.tracks().count()), n(l.singles().count()), n(l.tracks().filter(|t| t.file.is_none()).count()), n(l.pre_releases().count())));
        }
        if on() {
            let m = Matcher::of(&made.0);
            send(News::Library(Box::new(made.0), made.1, made_here));
            send(News::Past(Past::read(store, &m, crate::marks::ms() as f64)));
        }
        read + built
    };
    let had = store.count();
    times::note(if had == 0 { "No saved copy yet".into() } else { format!("Found a saved copy with {} records{}", times::thousands(had), if store.whole() { "" } else { ", not known to be complete" }) });
    let mut made = reins.made.load(SeqCst);
    let mut cost = if had > 0 { show(&store, &LEFT_OUT, Some("Library from the saved copy")) } else { 0.0 };
    let (mut any, mut most, mut asked) = (cost > 0.0, MOST, false);
    // counts only what is read from the very beginning
    let (mut tally, mut refused, mut records) = ((store.cursor() == 0).then(Tally::default), 0, if store.cursor() == 0 { 0 } else { had });
    // the first time everything is on its way, the albums that are here already are shown now and then
    let (mut whole, mut stale, mut shown) = (store.whole(), false, Instant::now());
    // with a library on the screen already this is a check, not the first reading
    let doing = |n: usize, any: bool| if had > 0 && any { format!("Checking your library… {} records", times::thousands(n)) } else if n == 0 { "Reading your library…".into() } else { format!("Reading your library… {} records", times::thousands(n)) };
    if !whole { tell(doing(records, any), true); }
    while on() {
        if reins.again.swap(false, Relaxed) {
            if let Err(e) = store.again() { eprintln!("library: {e}"); }
            (whole, tally, refused, records, asked) = (false, Some(Tally::default()), 0, 0, false);
            times::note("Everything is read again");
            tell(doing(0, any), true);
        }
        // Something was changed here: the ratings are worked out anew once it stays quiet, whether or not the server can be reached.
        if reins.made.load(SeqCst) != made {
            for _ in 0..16 { let n = reins.made.load(SeqCst); std::thread::sleep(second * 3 / 5); if reins.made.load(SeqCst) == n || !on() { break; } }
            made = reins.made.load(SeqCst);
            let c = show(&store, &LEFT_OUT, None);
            if c > 0.0 { cost = c; }
        }
        // what was made here goes first, so that the answer to the next question has it in it
        while let Some(batch) = Some(store.to_send(500)).filter(|b| !b.is_empty() && on()) {
            let end = batch.last().map_or(0, |b| b.0);
            if let Err(e) = client.push(&batch.into_iter().map(|b| b.1).collect::<Vec<_>>()) { times::failed(&e); break; }
            if let Err(e) = store.sent(end) { eprintln!("library: {e}"); break; }
        }
        if on() { send(News::Waiting(store.waiting())); }
        let cursor = store.cursor();
        let t = Instant::now();
        let failed = |e: String, whole: bool| {
            times::failed(&e);
            // half a library never looks like a whole one
            tell(if whole { e } else { format!("Your library is not all here yet: {e}. Trying again…") }, !whole);
        };
        // a long answer over a poor connection may never get through: then ask for less at a time
        let mut page = match client.pull(cursor, most) { Ok(p) => p, Err(e) => { most = (most / 4).max(100); failed(e, whole); rest(if whole { 30 } else { 5 }); continue; } };
        let Value::Array(sent) = page["records"].take() else { failed("the server's answer has no records in it".into(), whole); rest(30); continue };
        let got: Vec<Record> = sent.iter().filter_map(sync::read).collect();
        times::pulled(sent.len(), t.elapsed().as_secs_f64());
        if got.len() < sent.len() { refused += sent.len() - got.len(); times::note(format!("{} records of a page could not be read", sent.len() - got.len())); }
        let next = page["cursor"].as_u64().unwrap_or(cursor);
        // Only an empty answer is the end. A page of which nothing can be used is still a page.
        let end = sent.is_empty();
        if !end && next <= cursor { failed("the server sends the same part again and again".into(), whole); rest(30); continue; }
        if !end {
            let t = Instant::now();
            match store.save(&got, next) {
                Ok(changed) => stale |= changed.iter().any(|c| !LEFT_OUT.contains(&c.as_str())),
                Err(e) => { eprintln!("library: {e}"); tell("The library cannot be saved: is the disk full?".into(), !whole); rest(30); continue; }
            }
            times::saved(t.elapsed().as_secs_f64());
            if let Some(t) = &mut tally { for r in &sent { t.add(r); } }
            records += sent.len();
            most = (most * 2).min(MOST);
        } else if !asked {
            // once a start: a server that was set up anew counts from the beginning, and would never send what is below our number
            match client.last() {
                Ok(last) if last < cursor => {
                    times::note("The server has another library than the one kept here: started again");
                    if let Err(e) = store.empty() { eprintln!("library: {e}"); rest(30); continue; }
                    (whole, tally, refused, records, any, asked) = (false, Some(Tally::default()), 0, 0, false, true);
                    send(News::Library(Box::new(Library::build(Tables::default())), Vec::new(), reins.made.load(SeqCst)));
                    tell(doing(0, false), true);
                    continue;
                }
                Ok(last) if last > cursor => { asked = true; continue; } // something was added just now
                Ok(_) => { asked = true; times::note("Nothing is left on the server that is not here"); }
                Err(e) => { asked = true; eprintln!("library: {e}"); }
            }
        }
        let due = whole || !any || shown.elapsed().as_secs_f64() > (cost * 5.0).max(1.5);
        if stale && (end || (!whole && due)) {
            let c = show(&store, &LEFT_OUT, if end && !whole { Some("The whole library") } else if !any { Some("First albums") } else { None });
            if c > 0.0 { (cost, any) = (c, true); }
            (stale, shown) = (false, Instant::now());
        }
        if end {
            if !whole {
                times::note(format!("Everything has arrived: {} records", times::thousands(store.count())));
                if refused > 0 { times::note(format!("{} records could not be read", times::thousands(refused))); }
                if let Some(t) = tally.take() {
                    let each: Vec<_> = COUNTED.iter().map(|(t_, name)| (*name, t.live(t_), store.live(t_))).collect();
                    times::note(format!("On the server: {}. Here: {}", each.iter().map(|(n, a, _)| format!("{} {n}", times::thousands(*a))).collect::<Vec<_>>().join(", "), each.iter().map(|(n, _, b)| format!("{} {n}", times::thousands(*b))).collect::<Vec<_>>().join(", ")));
                }
                if let Err(e) = store.done() { eprintln!("library: {e}"); }
                // a library without a single album is one all the same
                if !any { send(News::Library(Box::new(Library::build(Tables::default())), Vec::new(), reins.made.load(SeqCst))); }
                whole = true;
            }
            tell(String::new(), false);
            rest(60);
        } else if !whole { tell(doing(records, any), true); }
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::sync::Arc;
    #[derive(PartialEq)]
    enum Fault { None, /** cut off half way */ Cut, /** goes silent half way */ Silent, /** no answer at all */ Gone }
    fn fake(records: Vec<Value>, faults: Vec<Fault>) -> (Server, Arc<std::sync::Mutex<Vec<Value>>>) {
        use std::io::{BufRead, BufReader, Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        let all = Arc::new(std::sync::Mutex::new(records));
        let (list, faults) = (all.clone(), Arc::new(std::sync::Mutex::new(faults.into_iter())));
        std::thread::spawn(move || for c in l.incoming() {
            let (Ok(mut c), list, faults) = (c, list.clone(), faults.clone()) else { return };
            std::thread::spawn(move || {
                let mut r = BufReader::new(c.try_clone().unwrap());
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                let mut size = 0;
                loop { let mut h = String::new(); if r.read_line(&mut h).unwrap() == 0 || h.trim().is_empty() { break; } if let Some(n) = h.to_lowercase().strip_prefix("content-length:") { size = n.trim().parse().unwrap(); } }
                if line.starts_with("POST") { let mut b = vec![0; size]; r.read_exact(&mut b).unwrap(); let v: Value = serde_json::from_slice(&b).unwrap(); list.lock().unwrap().extend(v["records"].as_array().unwrap().iter().cloned()); }
                let l = list.lock().unwrap().clone();
                let (mut fault, body) = (Fault::None, if !line.contains("pull") { json!({ "cursor": l.len() }) } else {
                    let n = |k: &str| line.split(k).nth(1).unwrap().split(['&', ' ']).next().unwrap().parse::<usize>().unwrap();
                    let (since, most) = (n("since="), n("limit=").min(4));
                    let page: Vec<Value> = l.iter().skip(since).take(most).cloned().collect();
                    json!({ "cursor": since + page.len(), "more": since + page.len() < l.len(), "records": page })
                });
                if line.contains("pull") { fault = faults.lock().unwrap().next().unwrap_or(Fault::None); }
                let body = body.to_string();
                if fault == Fault::Gone { return; }
                let _ = write!(c, "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", body.len());
                let _ = c.write_all(&body.as_bytes()[..if fault == Fault::None { body.len() } else { body.len() / 2 }]);
                if fault == Fault::Silent { std::thread::sleep(Duration::from_secs(20)); }
            });
        });
        (Server { url, token: "x".into(), access: None }, all)
    }
    fn some(n: usize) -> Vec<Value> { (0..n).map(|i| if i % 5 == 0 { json!({ "table": "albums", "id": format!("a{i}"), "updatedAt": 5, "deviceId": "d", "data": { "title": "A" } }) } else { json!({ "table": "tracks", "id": format!("t{i}"), "updatedAt": 5, "deviceId": "d", "data": { "title": "T", "albums": [{ "albumId": format!("a{}", i / 5 * 5), "order": i }] } }) }).collect() }
    /// Follows until `done` likes what is shown, and answers the songs, the albums and what was said on the way.
    fn reads(server: Server, file: &Path, done: impl Fn(usize, usize, bool) -> bool) -> (usize, usize, Vec<String>) {
        let (tx, rx) = std::sync::mpsc::channel();
        let reins = Arc::new(Reins::default());
        let (r, f) = (reins.clone(), file.to_owned());
        let t = std::thread::spawn(move || keep_up(server, f, &r, &|n| { let _ = tx.send(n); }, Duration::from_millis(5)));
        let (mut now, mut said, began) = ((0, 0, true), Vec::new(), Instant::now());
        while !done(now.0, now.1, now.2) {
            assert!(began.elapsed() < Duration::from_secs(25), "stopped at {now:?}: {said:?}");
            match rx.recv_timeout(Duration::from_millis(50)) { Ok(News::Library(l, ..)) => (now.0, now.1) = (l.tracks().count(), l.albums.iter().map(|a| a.track_ids.len()).sum()), Ok(News::Status(s, r)) => { now.2 = r; said.push(s); } _ => {} }
        }
        reins.stop.store(true, Relaxed);
        t.join().unwrap();
        (now.0, now.1, said)
    }
    fn place(name: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("tm-follow-{}-{name}", std::process::id())); let _ = std::fs::remove_dir_all(&d); std::fs::create_dir_all(&d).unwrap(); d.join("library.db") }

    #[test] fn all_songs_arrive_over_a_bad_connection() {
        let (s, _) = fake(some(50), vec![Fault::None, Fault::Gone, Fault::Cut, Fault::None, Fault::Silent, Fault::None, Fault::Cut]);
        let f = place("bad");
        let (songs, on_albums, said) = reads(s, &f, |_, _, reading| !reading);
        assert_eq!((songs, on_albums), (40, 40), "{said:?}");
        assert!(said.iter().any(|s| s.starts_with("Your library is not all here yet")), "{said:?}");
    }
    #[test] fn a_page_that_cannot_be_read_is_not_the_end() {
        let mut r = some(40);
        for x in &mut r[8..16] { x["updatedAt"] = json!("yesterday"); }
        let (s, _) = fake(r, vec![]);
        let (songs, ..) = reads(s, &place("refused"), |_, _, reading| !reading);
        assert_eq!(songs, 40 - 8 - 6);
    }
    #[test] fn holes_an_earlier_build_left_are_filled() {
        let (s, _) = fake(some(50), vec![]);
        let f = place("holes");
        // what trials 1 and 2 wrote after a failed request: the end of the library, and that this is all
        std::fs::write(f.with_extension("json"), json!({ "cursor": 50, "tables": ["albums", "tracks"], "records": some(50)[30..] }).to_string()).unwrap();
        let (songs, ..) = reads(s, &f, |_, _, reading| !reading);
        assert_eq!(songs, 40);
        assert!(!f.with_extension("json").exists());
    }
    #[test] fn a_server_that_was_set_up_anew_is_read_from_the_start() {
        let f = place("anew");
        let (s, all) = fake(some(50), vec![]);
        reads(s.clone(), &f, |_, _, reading| !reading);
        *all.lock().unwrap() = some(20).into_iter().map(|mut r| { r["id"] = json!(format!("n{}", r["id"].as_str().unwrap())); r }).collect();
        let (songs, ..) = reads(s, &f, |songs, _, reading| !reading && songs == 16);
        assert_eq!(songs, 16);
    }

    /// A thumb is in the ratings a moment later, reaches the server when there is one, and is worked out without one just as well.
    #[test] fn a_thumb_shows_and_arrives() {
        for there in [true, false] {
            let f = place(if there { "thumb" } else { "thumb-alone" });
            let (s, all) = fake(some(10), vec![]);
            reads(s.clone(), &f, |_, _, reading| !reading);
            let server = if there { s } else { Server { url: "http://127.0.0.1:9".into(), ..s } };
            let (tx, rx) = std::sync::mpsc::channel();
            let reins = Arc::new(Reins::default());
            let (r, file) = (reins.clone(), f.clone());
            let t = std::thread::spawn(move || keep_up(server, file, &r, &|n| { let _ = tx.send(n); }, Duration::from_millis(5)));
            let next = || loop { if let News::Library(l, _, n) = rx.recv_timeout(Duration::from_secs(20)).unwrap() { return (l.track("t1").unwrap().comparisons, l.track("t1").unwrap().memories(), n); } };
            assert_eq!(next(), (0, 0.0, 0));
            let (mut mine, mut marks) = (Store::open(&f).unwrap(), crate::marks::Marks::default());
            marks.thumb(&mut mine, &reins.made, "me", "t1", true).unwrap();
            marks.remember(&mut mine, &reins.made, "me", "t1", true).unwrap();
            reins.now.store(true, Relaxed);
            // it may be shown between the two, but what it says is in it is in it
            loop { let (votes, memories, n) = next(); assert_eq!((votes as u64, memories as u64), (n.min(1), n.saturating_sub(1))); marks.arrived(n); if n == 2 { break; } }
            assert_eq!((marks.of("t1").thumbs, marks.of("t1").memories), (0, 0));
            let began = Instant::now();
            while there && all.lock().unwrap().len() < 13 { assert!(began.elapsed() < Duration::from_secs(10)); std::thread::sleep(Duration::from_millis(5)); }
            reins.stop.store(true, Relaxed);
            t.join().unwrap();
            assert_eq!(mine.waiting(), if there { 0 } else { 3 });
            if there { let l = all.lock().unwrap(); assert_eq!(l[10..].iter().map(|r| r["table"].as_str().unwrap()).collect::<Vec<_>>(), ["votes", "tracks", "memoryLogs"]); }
        }
    }
    #[test] fn a_play_is_sent_once_and_comes_back() {
        let f = place("sent");
        let (s, all) = fake(some(10), vec![]);
        reads(s.clone(), &f, |_, _, reading| !reading);
        let play = sync::read(&json!({ "table": "playbackLogs", "id": "0190aaaa-1", "updatedAt": 9, "deviceId": "phone", "data": { "trackId": "t1", "timestamp": 9 } })).unwrap();
        { let mut st = Store::open(&f).unwrap(); st.write(&play).unwrap(); assert_eq!((st.waiting(), st.plays(5).len(), st.played("t1")), (1, 1, (1, Some(9.0)))); }
        let seen = all.clone();
        reads(s, &f, move |_, _, _| seen.lock().unwrap().len() == 11);
        let st = Store::open(&f).unwrap();
        assert_eq!((st.waiting(), all.lock().unwrap()[10]["data"]["trackId"].as_str().map(str::to_owned)), (0, Some("t1".into())));
    }
}
