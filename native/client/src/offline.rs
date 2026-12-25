//! Songs kept on this device. One file each, named after what is in it: `<hash>-<kbps>`, kbps 0 being the song itself. They come in one after another;
//! what is still wanted is written down, so it goes on after the app was closed.

use crate::net::Client;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, SystemTime};

struct Kept { kbps: u32, size: u64, used: SystemTime }
#[derive(Default)]
struct Shelf { have: HashMap<String, Kept>, want: VecDeque<String>, kbps: u32, /** bytes */ limit: Option<u64>, make_room: bool, client: Option<Client>, /** what stands in the way */ trouble: Option<String>, /** goes up with every song that comes or goes */ version: u64, turn: u64 }

#[derive(Clone)]
pub struct Offline { dir: PathBuf, shelf: Arc<(Mutex<Shelf>, Condvar)> }

enum End { Kept(u64), /** not worth trying again */ Never(String), Later(String), Full }

impl Offline {
    pub fn open(dir: &Path, changed: impl Fn() + Send + 'static) -> Offline {
        let _ = std::fs::create_dir_all(dir);
        let mut s = Shelf::default();
        for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            let name = f.file_name().to_string_lossy().into_owned();
            let Ok(m) = f.metadata() else { continue };
            match name.rsplit_once('-').and_then(|(h, k)| Some((h.to_owned(), k.parse().ok()?))) {
                Some((hash, kbps)) => { s.have.insert(hash, Kept { kbps, size: m.len(), used: m.modified().unwrap_or(SystemTime::UNIX_EPOCH) }); }
                None if name.ends_with(".part") => { let _ = std::fs::remove_file(f.path()); }
                None => {}
            }
        }
        s.want = std::fs::read(dir.join("wanted.json")).ok().and_then(|b| serde_json::from_slice::<VecDeque<String>>(&b).ok()).unwrap_or_default();
        s.want.retain(|h| !s.have.contains_key(h));
        let me = Offline { dir: dir.into(), shelf: Arc::new((Mutex::new(s), Condvar::new())) };
        let it = me.clone();
        let _ = std::thread::Builder::new().name("offline".into()).spawn(move || it.work(&changed));
        me
    }
    fn lock(&self) -> MutexGuard<'_, Shelf> { self.shelf.0.lock().unwrap_or_else(|e| e.into_inner()) }
    fn file(&self, hash: &str, kbps: u32) -> PathBuf { self.dir.join(format!("{hash}-{kbps}")) }
    fn write_down(&self, s: &Shelf) { let _ = std::fs::write(self.dir.join("wanted.json"), json!(s.want).to_string()); }
    /// the thread looks again
    fn poke(&self, mut s: MutexGuard<'_, Shelf>) { s.turn += 1; drop(s); self.shelf.1.notify_all(); }

    pub fn client(&self, c: Option<Client>) { let mut s = self.lock(); (s.client, s.trouble) = (c, None); self.poke(s); }
    pub fn rules(&self, kbps: u32, limit: Option<u64>, make_room: bool) { let mut s = self.lock(); (s.kbps, s.limit, s.make_room, s.trouble) = (kbps, limit, make_room, None); self.poke(s); }
    pub fn keep(&self, hashes: &[String]) { let mut s = self.lock(); for h in hashes { if !s.have.contains_key(h) && !s.want.contains(h) { s.want.push_back(h.clone()); } } s.trouble = None; self.write_down(&s); self.poke(s); }
    pub fn drop(&self, hashes: &[String]) {
        let mut s = self.lock();
        s.want.retain(|h| !hashes.contains(h));
        for h in hashes { if let Some(k) = s.have.remove(h) { let _ = std::fs::remove_file(self.file(h, k.kbps)); s.version += 1; } }
        self.write_down(&s);
        self.poke(s);
    }
    pub fn clear(&self) { let all: Vec<String> = { let mut s = self.lock(); s.want.clear(); s.have.keys().cloned().collect() }; self.drop(&all); }
    pub fn has(&self, hash: &str) -> bool { self.lock().have.contains_key(hash) }
    /// The file of a song that is about to play: it counts as used now.
    pub fn path(&self, hash: &str) -> Option<PathBuf> {
        let mut s = self.lock();
        let k = s.have.get_mut(hash)?;
        let f = self.file(hash, k.kbps);
        if !f.exists() { s.have.remove(hash); s.version += 1; return None; }
        k.used = SystemTime::now();
        let _ = std::fs::File::options().append(true).open(&f).and_then(|x| x.set_modified(k.used));
        Some(f)
    }
    pub fn version(&self) -> u64 { self.lock().version }
    pub fn json(&self) -> Value { let s = self.lock(); json!({ "songs": s.have.len(), "bytes": s.have.values().map(|k| k.size).sum::<u64>(), "waiting": s.want.len(), "trouble": s.trouble }) }

    fn work(&self, changed: &dyn Fn()) {
        let mut tries = 0u32;
        loop {
            let (hash, client, kbps) = {
                let mut s = self.lock();
                loop {
                    if s.trouble.is_none() && let (Some(h), Some(c)) = (s.want.front(), &s.client) { break (h.clone(), c.clone(), s.kbps); }
                    s = self.shelf.1.wait(s).unwrap_or_else(|e| e.into_inner());
                }
            };
            let end = self.fetch(&hash, &client, kbps);
            let mut s = self.lock();
            // somebody may have changed their mind meanwhile
            let still = s.want.front() == Some(&hash);
            match end {
                End::Kept(size) if still => { s.want.pop_front(); s.have.insert(hash, Kept { kbps, size, used: SystemTime::now() }); s.version += 1; tries = 0; }
                End::Kept(_) => { let _ = std::fs::remove_file(self.file(&hash, kbps)); }
                End::Never(e) => { if still { s.want.pop_front(); } eprintln!("offline: {e}"); }
                End::Full => s.trouble = Some("There is no room left for more songs. Raise the limit or let old ones go.".into()),
                End::Later(e) => {
                    tries += 1;
                    eprintln!("offline: {e}");
                    let turn = s.turn;
                    drop(self.shelf.1.wait_timeout_while(s, Duration::from_secs((3 << tries.min(6)).min(120)), |s| s.turn == turn));
                    continue;
                }
            }
            self.write_down(&s);
            drop(s);
            changed();
        }
    }
    fn fetch(&self, hash: &str, client: &Client, kbps: u32) -> End {
        let (mut from, len) = match client.read(hash, kbps) { Ok(x) => x, Err(e) if e.contains("does not have") => return End::Never(e), Err(e) => return End::Later(e) };
        if !self.room(len.unwrap_or(0), hash) { return End::Full; }
        let part = self.dir.join(format!("{hash}.part"));
        let mut get = || -> std::io::Result<(u64, bool)> {
            let mut to = std::fs::File::create(&part)?;
            let (mut sum, mut n, mut buf) = (Sha256::new(), 0u64, vec![0; 64 << 10]);
            loop { let k = from.read(&mut buf)?; if k == 0 { break; } to.write_all(&buf[..k])?; sum.update(&buf[..k]); n += k as u64; }
            to.sync_all()?;
            // a song itself must be what its name says; a smaller copy can only be measured
            let right = len.is_none_or(|l| l == n) && n > 0 && (kbps > 0 || sum.finalize().iter().map(|b| format!("{b:02x}")).collect::<String>() == hash);
            Ok((n, right))
        };
        let got = get();
        let end = match got { Ok((n, true)) => match std::fs::rename(&part, self.file(hash, kbps)) { Ok(()) => return End::Kept(n), Err(e) => End::Later(e.to_string()) }, Ok(_) => End::Later("a song came in broken".into()), Err(e) if e.kind() == std::io::ErrorKind::StorageFull => End::Full, Err(e) => End::Later(e.to_string()) };
        let _ = std::fs::remove_file(&part);
        end
    }
    /// Whether this much more fits; lets the songs that were not played for the longest go if that is allowed.
    fn room(&self, more: u64, wanted: &str) -> bool {
        let mut s = self.lock();
        let Some(limit) = s.limit else { return true };
        let mut size: u64 = s.have.values().map(|k| k.size).sum();
        if size + more <= limit { return true; }
        if !s.make_room || more > limit { return false; }
        let mut old: Vec<(SystemTime, String)> = s.have.iter().filter(|(h, _)| *h != wanted).map(|(h, k)| (k.used, h.clone())).collect();
        old.sort();
        for (_, h) in old { if size + more <= limit { break; } if let Some(k) = s.have.remove(&h) { size -= k.size; s.version += 1; let _ = std::fs::remove_file(self.file(&h, k.kbps)); } }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::net::Server;
    use std::io::{BufRead, BufReader};
    fn hash(b: &[u8]) -> String { Sha256::digest(b).iter().map(|b| format!("{b:02x}")).collect() }
    /// Serves these files; every third answer is cut off half way.
    fn server(files: Vec<Vec<u8>>) -> Client {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || for (i, c) in l.incoming().enumerate() {
            let mut c = c.unwrap();
            let mut r = BufReader::new(c.try_clone().unwrap());
            let mut line = String::new();
            r.read_line(&mut line).unwrap();
            loop { let mut h = String::new(); r.read_line(&mut h).unwrap(); if h.trim().is_empty() { break; } }
            let Some(b) = files.iter().find(|b| line.contains(&hash(b))) else { let _ = write!(c, "HTTP/1.1 404 No\r\ncontent-length: 0\r\nconnection: close\r\n\r\n"); continue };
            let b = if line.contains("kbps=") { &b[..b.len() / 2] } else { b };
            let _ = write!(c, "HTTP/1.1 200 OK\r\ncontent-length: {}\r\nconnection: close\r\n\r\n", b.len());
            let _ = c.write_all(&b[..if i % 3 == 2 { b.len() / 2 } else { b.len() }]);
        });
        Client::new(Server { url, token: "x".into(), access: None })
    }
    fn until(o: &Offline, ok: impl Fn(&Value) -> bool) { let t = std::time::Instant::now(); while !ok(&o.json()) { assert!(t.elapsed().as_secs() < 20, "{}", o.json()); std::thread::sleep(Duration::from_millis(10)); } }
    fn dir(n: &str) -> PathBuf { let d = std::env::temp_dir().join(format!("tm-offline-{}-{n}", std::process::id())); let _ = std::fs::remove_dir_all(&d); d }

    #[test] fn songs_come_in_whole_and_stay() {
        let files: Vec<Vec<u8>> = (0..4u8).map(|i| vec![i; 100_000]).collect();
        let names: Vec<String> = files.iter().map(|f| hash(f)).chain(["0".repeat(64)]).collect();
        let d = dir("whole");
        { let o = Offline::open(&d, || {}); o.keep(&names); assert_eq!(o.json()["waiting"], 5, "without a server they wait"); }
        let o = Offline::open(&d, || {});
        o.client(Some(server(files.clone())));
        until(&o, |v| v["songs"] == 4 && v["waiting"] == 0);
        assert_eq!(std::fs::read(o.path(&names[2]).unwrap()).unwrap(), files[2]);
        o.drop(&names[..1]);
        assert!(!o.has(&names[0]) && Offline::open(&d, || {}).json()["bytes"] == 300_000);
    }
    #[test] fn the_limit_holds() {
        let files: Vec<Vec<u8>> = (10..14u8).map(|i| vec![i; 100_000]).collect();
        let names: Vec<String> = files.iter().map(|f| hash(f)).collect();
        let o = Offline::open(&dir("limit"), || {});
        o.rules(0, Some(250_000), false);
        o.client(Some(server(files)));
        o.keep(&names);
        until(&o, |v| v["trouble"].is_string());
        assert_eq!((o.json()["songs"].as_u64(), o.json()["waiting"].as_u64()), (Some(2), Some(2)));
        o.path(&names[0]);
        o.rules(128, Some(250_000), true);
        until(&o, |v| v["waiting"] == 0);
        assert!(o.has(&names[0]) && o.has(&names[2]) && o.has(&names[3]) && o.json()["bytes"].as_u64().unwrap() <= 250_000, "the ones played last stay");
    }
}
