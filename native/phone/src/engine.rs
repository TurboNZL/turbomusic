use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use std::time::{SystemTime, UNIX_EPOCH};
use turbomusic_client::follow::{self, News, Reins};
use turbomusic_client::lineup::{Lineup, Part};
use turbomusic_client::lyrics::{self, Book, Words};
use turbomusic_client::net::{Client, Server};
use turbomusic_client::offline::Offline;
use turbomusic_client::pages::{self, Out, Shown};
use turbomusic_client::store::Store;
use turbomusic_client::times;
use turbomusic_core::library::{Library, Tables, voice};
use turbomusic_core::queue::{Rule, Source};
use turbomusic_core::sync::{self, Record};

/// The library as it is right now. A new one takes its place whole; whoever still reads the old one keeps it until they are done.
struct Loaded { lib: Arc<Library>, rules: Vec<Rule>, out: Out, /** goes up with every library */ turn: u64, /** false until the first one has come */ here: bool }
struct Link { server: Server, client: Client, reins: Arc<Reins>, file: PathBuf, /** a connection of our own to what is saved: `follow` holds the other */ store: Option<Store> }
#[derive(Default)]
struct Status { text: String, reading: bool, waiting: usize }

type Say = dyn Fn(Value) + Send + Sync;
struct Inside {
    dir: PathBuf, /** pictures: the system may clear this folder */ covers: PathBuf, version: String, device: String, say: Box<Say>,
    now: RwLock<Arc<Loaded>>, hide_vault: RwLock<bool>,
    lineup: Mutex<Lineup>, link: Mutex<Option<Link>>, status: Mutex<Status>,
    offline: Offline, /** whether a sound file is on this device */ kept: Box<dyn Fn(&str) -> bool + Send + Sync>, book: Mutex<Book>,
}
#[derive(Clone)]
pub struct Engine(Arc<Inside>);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
fn ms() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis() as u64) }
fn random<const N: usize>() -> [u8; N] { let mut b = [0; N]; let _ = getrandom::fill(&mut b); b }
fn chance() -> f64 { (u64::from_le_bytes(random()) >> 11) as f64 / (1u64 << 53) as f64 }
fn new_id() -> String { sync::new_id(ms(), random()) }
/// Written beside it first, so that it is never half there.
fn write(file: &Path, v: &Value) { let part = file.with_extension("part"); if std::fs::write(&part, v.to_string()).is_ok() { let _ = std::fs::rename(part, file); } }
fn read(file: &Path) -> Value { std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null) }
fn part(v: &Value, list: &str, at: &str) -> (Part, usize) { (Part::read(v[list].as_str().unwrap_or("")), v[at].as_u64().unwrap_or(u32::MAX as u64) as usize) }
fn seconds(t: &turbomusic_core::library::Track) -> f64 { t.data.get("audioCheck").and_then(|c| c["seconds"].as_f64()).or_else(|| t.data.get("sourceSeconds").and_then(Value::as_f64)).unwrap_or(0.0) }

impl Engine {
    /// `dir`: the app's own folder; `cache`: one the system may empty. `say`: news for the app, `{ "t": library | status | offline | lyrics | queue }`; it can come from any thread.
    pub fn open(dir: &Path, cache: &Path, version: &str, say: impl Fn(Value) + Send + Sync + 'static) -> Engine {
        times::start();
        let _ = std::fs::create_dir_all(dir);
        let name = dir.join("device");
        let device = std::fs::read_to_string(&name).ok().filter(|s| !s.is_empty()).unwrap_or_else(|| { let id = new_id(); let _ = std::fs::write(&name, &id); id });
        let nothing = Loaded { lib: Arc::new(Library::build(Tables::default())), rules: Vec::new(), out: Out::default(), turn: 0, here: false };
        let inside = Arc::new_cyclic(|me: &std::sync::Weak<Inside>| {
            let (a, b) = (me.clone(), me.clone());
            let offline = Offline::open(&dir.join("songs"), move || if let Some(me) = a.upgrade() { (me.say)(json!({ "t": "offline" })) });
            let shelf = offline.clone();
            Inside {
                dir: dir.into(), covers: cache.join("covers"), version: version.into(), device, say: Box::new(say), now: RwLock::new(Arc::new(nothing)), hide_vault: RwLock::new(true),
                lineup: Mutex::new(Lineup::read(&read(&dir.join("queue.json"))).unwrap_or_default()), link: Mutex::new(None), status: Mutex::default(),
                offline, kept: Box::new(move |h| shelf.has(h)),
                book: Mutex::new(Book::new(Arc::new(move || if let Some(me) = b.upgrade() { (me.say)(json!({ "t": "lyrics" })) }))),
            }
        });
        let me = Engine(inside);
        let _ = std::fs::create_dir_all(&me.0.covers);
        let covers = me.0.covers.clone();
        let _ = std::thread::Builder::new().name("covers".into()).spawn(move || tidy(&covers, 300 << 20));
        let s = read(&me.0.dir.join("server.json"));
        if let Some(server) = server(&s) { me.connect(server); }
        me
    }
    fn now(&self) -> Arc<Loaded> { self.0.now.read().unwrap_or_else(|e| e.into_inner()).clone() }

    fn connect(&self, server: Server) {
        self.leave();
        let (client, file, reins) = (Client::new(server.clone()), follow::file_for(&self.0.dir, &server), Arc::new(Reins::default()));
        self.0.offline.client(Some(client.clone()));
        *lock(&self.0.link) = Some(Link { server: server.clone(), client, reins: reins.clone(), file: file.clone(), store: None });
        *lock(&self.0.status) = Status { reading: true, ..Status::default() };
        let me = self.clone();
        let started = std::thread::Builder::new().name("library".into()).stack_size(8 << 20).spawn(move || follow::follow(server, file, &reins, &|n| if !reins.stop.load(Relaxed) { me.heard(n) }));
        if let Err(e) = started { eprintln!("library: {e}"); }
    }
    fn leave(&self) {
        if let Some(l) = lock(&self.0.link).take() { l.reins.stop.store(true, Relaxed); }
        self.0.offline.client(None);
        lock(&self.0.book).clear();
        self.wear(Library::build(Tables::default()), Vec::new(), false);
    }
    fn heard(&self, n: News) {
        match n {
            News::Library(lib, rules) => { self.wear(*lib, rules, true); (self.0.say)(json!({ "t": "library" })); }
            News::Status(text, reading) => { { let mut s = lock(&self.0.status); if s.text == text && s.reading == reading { return; } (s.text, s.reading) = (text, reading); } (self.0.say)(json!({ "t": "status" })); }
            News::Waiting(n) => { { let mut s = lock(&self.0.status); if s.waiting == n { return; } s.waiting = n; } (self.0.say)(json!({ "t": "status" })); }
        }
    }
    fn wear(&self, lib: Library, rules: Vec<Rule>, here: bool) {
        let out = Out::of(&lib, *self.0.hide_vault.read().unwrap_or_else(|e| e.into_inner()));
        // while a library is still coming in, a song that is not here yet is not a song that is gone
        if here && !lock(&self.0.status).reading { lock(&self.0.lineup).tidy(&lib); }
        let mut now = self.0.now.write().unwrap_or_else(|e| e.into_inner());
        *now = Arc::new(Loaded { lib: Arc::new(lib), rules, out, turn: now.turn + 1, here });
    }
    fn link<T>(&self, f: impl FnOnce(&mut Link) -> T) -> Option<T> { lock(&self.0.link).as_mut().map(f) }
    fn store<T>(&self, f: impl FnOnce(&mut Store) -> T) -> Option<T> { self.link(|l| { if l.store.is_none() { l.store = Store::open(&l.file).ok(); } l.store.as_mut().map(f) }).flatten() }

    fn save(&self, q: &Lineup) { write(&self.0.dir.join("queue.json"), &q.json()); }
    /// Changes the queue. The answer says whether another song is on now, so that the player starts it.
    /// `left`, `heard` and `length` in the question: the song that was on, which counts as skipped when another one starts.
    fn queue(&self, l: &Loaded, q: &Value, f: impl FnOnce(&mut Lineup) -> bool) -> Value {
        let mut x = lock(&self.0.lineup);
        let source = x.source.clone();
        let start = f(&mut x);
        self.save(&x);
        let any = x.current().is_some();
        drop(x);
        if start { self.left(q, true, &source); }
        (self.0.say)(json!({ "t": "queue" }));
        json!({ "start": start, "any": any, "window": self.window(l) })
    }
    /// What the player should hold: a few songs around the one that is on.
    fn window(&self, l: &Loaded) -> Value {
        let q = lock(&self.0.lineup);
        let (ids, at) = q.window(&l.lib, &l.rules);
        let settled = l.here && !lock(&self.0.status).reading;
        // a song that is on but gone from the library: the next one takes its place
        let before = ids[..at.min(ids.len())].iter().filter(|i| l.lib.track(i).is_some()).count();
        let items: Vec<Value> = ids.iter().filter_map(|i| self.sound(l, i)).collect();
        // before the library is here nothing can be said about any song
        if (items.len() < ids.len() && !settled) || before >= items.len() { return json!({ "items": [], "at": 0, "from": 0 }); }
        let at = before;
        json!({ "items": items, "at": at, "from": q.at })
    }
    fn sound(&self, l: &Loaded, id: &str) -> Option<Value> {
        let t = l.lib.track(id)?;
        let file = t.file.as_deref()?;
        Some(json!({ "id": t.id, "title": t.title, "artist": t.artist_name, "album": t.album_title, "cover": t.cover, "file": file }))
    }
    /// A play goes to the history like the other apps write it: a record that is only ever added, so it can never undo a change made elsewhere.
    fn played(&self, id: &str, heard: f64, length: f64, skip: bool, source: &Source) {
        if heard < 1.0 || id.is_empty() { return; }
        let now = ms();
        let data = json!({ "trackId": id, "timestamp": now, "duration": heard, "length": (length > 0.0).then(|| length.round() as u64), "sourceType": source.kind, "sourceId": source.id, "isSkip": skip });
        let Value::Object(data) = data else { return };
        let r = Record { table: "playbackLogs".into(), id: new_id(), updated_at: now, device_id: self.0.device.clone(), deleted: false, data, extra: Default::default() };
        match self.store(|s| s.write(&r)) { Some(Err(e)) => eprintln!("history: {e}"), None => eprintln!("history: no library"), _ => {} }
        self.link(|l| l.reins.now.store(true, Relaxed));
    }

    fn left(&self, q: &Value, skip: bool, source: &Source) { self.played(q["left"].as_str().unwrap_or(""), q["heard"].as_f64().unwrap_or(0.0), q["length"].as_f64().unwrap_or(0.0), skip, source); }

    /// A picture, from the folder or fetched into it.
    fn cover(&self, hash: &str) -> Option<PathBuf> {
        if hash.len() < 8 || !hash.bytes().all(|b| b.is_ascii_alphanumeric()) { return None; }
        let file = self.0.covers.join(hash);
        if file.exists() { return Some(file); }
        let got = self.link(|k| k.client.clone())?.file(hash).ok()?;
        let part = self.0.covers.join(format!("{hash}.{:?}", std::thread::current().id()));
        std::fs::write(&part, got).ok()?;
        std::fs::rename(part, &file).ok()?;
        Some(file)
    }

    fn ids(&self, l: &Loaded, q: &Value) -> Vec<String> {
        if q["ids"].is_array() { return turbomusic_core::js::list(&q["ids"]); }
        pages::songs_of(&self.shown(l), q["kind"].as_str().unwrap_or(""), q["id"].as_str().unwrap_or(""), q["release"].as_str())
    }
    fn source(q: &Value) -> Source {
        // a song on its own and a page of songs are "search" to the other apps, which name no list for it
        let kind = q["from"].as_str().or(q["kind"].as_str()).unwrap_or("search");
        let kind = if matches!(kind, "album" | "playlist" | "search") { kind } else { "search" };
        Source { kind: kind.into(), id: if kind == "search" { q["name"].as_str() } else { q["fromId"].as_str().or(q["id"].as_str()) }.map(str::to_owned) }
    }
    fn hashes(&self, l: &Loaded, q: &Value) -> Vec<String> { self.ids(l, q).iter().filter_map(|i| l.lib.track(i)?.file.clone()).filter(|f| !f.is_empty()).collect() }
    fn shown<'a>(&'a self, l: &'a Loaded) -> Shown<'a> { Shown { lib: &l.lib, out: &l.out, kept: &*self.0.kept } }

    pub fn ask(&self, op: &str, q: &Value) -> Value { self.answer(op, q).unwrap_or(Value::Null) }
    fn answer(&self, op: &str, q: &Value) -> Option<Value> {
        let l = self.now();
        let l = &*l;
        let id = q["id"].as_str().unwrap_or("");
        let s = self.shown(l);
        Some(match op {
            // ---- the home of the music
            "server" => self.link(|k| json!({ "url": k.server.url, "token": k.server.token, "access": k.server.access }))?,
            "pair" => {
                let server = match q["code"].as_str().filter(|c| !c.trim().is_empty()) { Some(c) => Server::from_code(c), None => server(q) };
                let Some(server) = server else { return Some(json!({ "error": "This is not a pairing code. It starts with CUR1-." })) };
                // it is only taken when it works, so a slip of the finger never loses a home that did
                if let Err(e) = Client::new(server.clone()).last() { return Some(json!({ "error": upper(&e) })); }
                write(&self.0.dir.join("server.json"), &server.json());
                self.connect(server);
                json!({ "ok": true })
            }
            "leave" => {
                let file = self.link(|k| k.file.clone());
                self.leave();
                let _ = std::fs::remove_file(self.0.dir.join("server.json"));
                // plays that never reached the server are only in there
                if let Some(f) = file && Store::open(&f).is_ok_and(|s| s.waiting() == 0) { for end in ["", "-wal", "-shm"] { let mut n = f.as_os_str().to_owned(); n.push(end); let _ = std::fs::remove_file(n); } }
                *lock(&self.0.lineup) = Lineup::default();
                self.save(&Lineup::default());
                self.0.offline.clear();
                (self.0.say)(json!({ "t": "library" }));
                json!({ "ok": true })
            }
            "status" => { let s = lock(&self.0.status); json!({ "text": upper(&s.text), "reading": s.reading, "waiting": s.waiting, "paired": lock(&self.0.link).is_some(), "here": l.here, "turn": l.turn, "songs": l.lib.tracks().count(), "albums": l.lib.albums.len() }) }
            "sync" => { self.link(|k| if q["again"] == true { k.reins.again.store(true, Relaxed) } else { k.reins.now.store(true, Relaxed) }); json!({ "ok": true }) }
            "times" => json!({ "lines": times::lines(&format!("TurboMusic {}", self.0.version)) }),
            "settings" => {
                self.0.offline.rules(q["kbps"].as_u64().unwrap_or(0) as u32, q["limitMb"].as_u64().filter(|n| *n > 0).map(|n| n << 20), q["makeRoom"] == true);
                let hide = q["hideVault"] != false;
                let changed = { let mut h = self.0.hide_vault.write().unwrap_or_else(|e| e.into_inner()); std::mem::replace(&mut *h, hide) != hide };
                if changed && l.here { let mut n = self.0.now.write().unwrap_or_else(|e| e.into_inner()); *n = Arc::new(Loaded { lib: l.lib.clone(), rules: l.rules.clone(), out: Out::of(&l.lib, hide), turn: n.turn + 1, here: true }); drop(n); (self.0.say)(json!({ "t": "library" })); }
                json!({ "ok": true })
            }

            // ---- pages
            "list" => s.list(q)?,
            "rows" => s.rows(q["list"].as_str().unwrap_or(""), &turbomusic_core::js::list(&q["ids"])),
            "album" => s.album_page(id, q["release"].as_str())?,
            "artist" => s.artist_page(id, q["hidden"] == true)?,
            "era" => s.era_page(id, q["sort"].as_str().unwrap_or(""), q["desc"] == true)?,
            "playlist" => s.playlist_page(id)?,
            "search" => s.search(q),
            "suggest" => s.suggest(q["words"].as_str().unwrap_or(""), q["list"].as_str()),
            "info" => s.info(id, self.store(|k| k.played(id)).unwrap_or((0, None)))?,
            "home" => {
                let mut v = s.home(&self.store(|k| k.plays(300)).unwrap_or_default());
                let q = lock(&self.0.lineup);
                if let Some(t) = q.current().and_then(|c| l.lib.track(c)) && q.at > 1.0 && (q.length <= 0.0 || q.at < q.length * 0.9) { v["resume"] = s.song(t); v["resume"]["share"] = json!(if q.length > 0.0 { q.at / q.length } else { 0.0 }); }
                v
            }
            "lyrics" => {
                let t = l.lib.track(id)?;
                let words = lock(&self.0.book).get(id, ms() as f64 / 1000.0, || Some((self.link(|k| k.client.clone())?, lyrics::Song { id: t.id.clone(), artist: t.leads.first().map_or(&t.artist_name, |a| &a.name).clone(), title: t.title.clone(), album: t.album_title.clone(), seconds: q["seconds"].as_f64().filter(|s| *s > 0.0).unwrap_or_else(|| seconds(t)) })));
                match words.as_deref() {
                    None => json!({ "state": "loading" }),
                    Some(Words::Timed(v)) => json!({ "state": "timed", "early": lyrics::EARLY, "lines": v.iter().map(|x| json!([x.at, x.text])).collect::<Vec<_>>() }),
                    Some(Words::Plain(v)) => json!({ "state": "plain", "lines": v.iter().map(|x| json!([0, x])).collect::<Vec<_>>() }),
                    Some(Words::Instrumental) => json!({ "state": "none", "text": "Instrumental" }),
                    Some(Words::Missing) => json!({ "state": "none", "text": "No lyrics for this song" }),
                    Some(Words::Failed(e)) => json!({ "state": "failed", "text": upper(e) }),
                }
            }

            // ---- the queue
            "play" => {
                let (ids, replace) = (self.ids(l, q), q["replace"] == true);
                let mut dice = chance;
                let shuffled: Option<&mut dyn FnMut() -> f64> = if q["shuffle"] == true { Some(&mut dice) } else { None };
                self.queue(l, q, |x| x.play(&l.lib, &l.rules, &ids, q["first"].as_str(), Self::source(q), replace, shuffled))
            }
            "next" => { let ids = self.ids(l, q); self.queue(l, q, |x| x.next(&l.lib, &l.rules, &ids)) }
            "last" => { let ids = self.ids(l, q); let label = q["title"].as_str(); self.queue(l, q, |x| x.last(&l.lib, &l.rules, &ids, label)) }
            "queue.move" => self.queue(l, q, |x| { x.shift(part(q, "from", "a"), part(q, "to", "b")); false }),
            "queue.remove" => self.queue(l, q, |x| { let (p, i) = part(q, "from", "a"); x.remove(p, i); false }),
            "queue.clear" => self.queue(l, q, |x| { x.clear(part(q, "from", "a").0); false }),
            "queue.mix" => self.queue(l, q, |x| { x.mix(&l.rules, part(q, "from", "a").0, &mut chance); false }),
            "queue.jump" => self.queue(l, q, |x| { let (p, i) = part(q, "from", "a"); x.jump(p, i) }),
            "queue.take" => self.queue(l, q, |x| x.take(&l.rules, q["a"].as_u64().unwrap_or(u32::MAX as u64) as usize)),
            "queue.forget" => self.queue(l, q, |x| { x.forget(q["a"].as_u64().unwrap_or(u32::MAX as u64) as usize); false }),
            "queue" => {
                let x = lock(&self.0.lineup);
                let most = q["most"].as_u64().unwrap_or(200) as usize;
                let rows = |v: &[String]| s.rows("songs", &v[..v.len().min(most)]);
                json!({ "now": x.current().and_then(|c| l.lib.track(c)).map(|t| s.song(t)), "label": pages::source_label(&l.lib, &x.source.kind, x.source.id.as_deref()), "source": { "kind": x.source.kind, "id": x.source.id },
                    "user": rows(&x.state.user), "list": rows(&x.state.active), "count": x.state.active.len(),
                    "aside": x.state.parked.iter().flatten().map(|p| json!({ "title": pages::source_label(&l.lib, &p.source.kind, p.source.id.as_deref()).unwrap_or_else(|| "A list of songs".into()), "count": p.ids.len(), "cover": p.ids.iter().find_map(|i| l.lib.track(i)?.cover.clone()) })).collect::<Vec<_>>() })
            }
            "window" => self.window(l),
            // the player went on to another song; `left` was heard for `heard` seconds
            "moved" => {
                let by_itself = q["byItself"] == true;
                let source = lock(&self.0.lineup).source.clone();
                self.left(q, !by_itself, &source);
                self.queue(l, q, |x| { x.moved(&l.rules, id, by_itself); false })
            }
            // the last song is over: it stays on, at its end
            "ended" => { let source = lock(&self.0.lineup).source.clone(); self.left(q, false, &source); json!({ "ok": true }) }
            "at" => { let mut x = lock(&self.0.lineup); if x.current() == Some(id) { (x.at, x.length, x.when) = (q["at"].as_f64().unwrap_or(0.0), q["length"].as_f64().unwrap_or(0.0), ms() as f64); self.save(&x); } json!({ "ok": true }) }
            "song" => s.song(l.lib.track(id)?),

            "cover" => json!({ "path": self.cover(id)? }),
            // where the sound of a file is right now: on this device, or at the server
            // (`stream`: at the server, although it is on this device too)
            "file" => match self.0.offline.path(id).filter(|_| q["stream"] != true) { Some(p) => json!({ "path": p }), None => self.link(|k| json!({ "url": format!("{}/api/files/{id}", k.server.url), "headers": k.server.headers().into_iter().collect::<std::collections::BTreeMap<_, _>>() }))? },

            // ---- songs on this device
            "keep" => { self.0.offline.keep(&self.hashes(l, q)); json!({ "ok": true }) }
            "drop" => { if q["all"] == true { self.0.offline.clear() } else { self.0.offline.drop(&self.hashes(l, q)) } json!({ "ok": true }) }
            "offline" => { let mut v = self.0.offline.json(); v["trouble"] = v["trouble"].as_str().map(|t| json!(upper(t))).unwrap_or(Value::Null); v }

            // ---- the car, and what somebody said
            "car.children" => voice::children(&l.lib, id)?,
            // `t/<song>/<place>`: that song, and the rest of its place after it
            "car.play" => {
                let (song, place) = id.strip_prefix("t/").map_or((id, ""), |r| r.split_once('/').unwrap_or((r, "")));
                let mut ids = voice::songs_of(&l.lib, place);
                if !ids.iter().any(|i| i == song) { ids = vec![song.into()]; }
                let source = match place.split_once('/') { Some((k @ ("album" | "playlist"), i)) => Source { kind: k.into(), id: Some(i.into()) }, _ => Source { kind: "search".into(), id: Some(if place == "singles" { "Singles".into() } else { "Songs".into() }) } };
                self.queue(l, q, |x| x.play(&l.lib, &l.rules, &ids, Some(song), source, q["replace"] == true, None))
            }
            "car.find" => { let h = voice::find(&l.lib, q["said"].as_str().unwrap_or(""))?; json!({ "id": format!("t/{}/{}", h.track, h.from), "say": h.say }) }
            "car.summary" => json!({ "text": voice::summary(&l.lib, q["limit"].as_u64().unwrap_or(20_000) as usize, chance) }),
            _ => return None,
        })
    }
}

fn server(v: &Value) -> Option<Server> {
    let text = |k: &str| v[k].as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_owned);
    let url = text("url")?.trim_end_matches('/').to_owned();
    if !url.starts_with("http://") && !url.starts_with("https://") { return None; }
    Some(Server { url, token: text("token")?, access: serde_json::from_value(v["access"].clone()).ok() })
}
/// What the core says about itself starts in small letters; on the screen it is a sentence.
fn upper(s: &str) -> String { let mut c = s.chars(); c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str()) }

/// Drops the oldest pictures once there are more than `most` bytes of them.
fn tidy(dir: &Path, most: u64) {
    let mut all: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().filter_map(|f| { let m = f.metadata().ok()?; Some((m.modified().ok()?, m.len(), f.path())) }).collect();
    let mut size: u64 = all.iter().map(|f| f.1).sum();
    all.sort();
    for (_, n, path) in all { if size <= most { break; } if std::fs::remove_file(path).is_ok() { size -= n; } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Read, Write};
    use std::net::TcpListener;
    use std::sync::atomic::AtomicU32;
    use std::time::{Duration, Instant};

    static N: AtomicU32 = AtomicU32::new(0);
    fn folder() -> PathBuf { let d = std::env::temp_dir().join(format!("tm-phone-{}-{}", std::process::id(), N.fetch_add(1, Relaxed))); let _ = std::fs::remove_dir_all(&d); d }
    fn hash(s: &[u8]) -> String { use sha2::Digest; sha2::Sha256::digest(s).iter().map(|b| format!("{b:02x}")).collect() }
    /// A home with a little music in it. It keeps what is pushed.
    fn home() -> (String, Arc<Mutex<Vec<Value>>>) {
        let r = |t: &str, id: &str, d: Value| json!({ "table": t, "id": id, "updatedAt": 5, "deviceId": "web", "deleted": false, "data": d });
        let mut all = vec![r("artists", "a", json!({ "name": "Beyoncé" })), r("albums", "x", json!({ "title": "First", "credits": [{ "artistId": "a", "role": ["Lead artist"] }] })), r("albums", "h", json!({ "title": "Put away", "vault": true, "credits": [{ "artistId": "a", "role": ["Lead artist"] }] }))];
        for i in 0..5 { all.push(r("tracks", &format!("t{i}"), json!({ "title": format!("Song {i}"), "syncWithAlbumCredits": true, "file": hash(format!("sound {i}").as_bytes()), "albums": [{ "albumId": "x" }] }))); }
        all.push(r("tracks", "v", json!({ "title": "Vaulted", "syncWithAlbumCredits": true, "file": "ff", "albums": [{ "albumId": "h" }] })));
        all.push(r("playlists", "p", json!({ "name": "Gym", "trackIds": ["t3", "t1"] })));
        let kept = Arc::new(Mutex::new(all));
        let it = kept.clone();
        let l = TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}", l.local_addr().unwrap());
        std::thread::spawn(move || for c in l.incoming().flatten() {
            let it = it.clone();
            std::thread::spawn(move || {
                let mut c = BufReader::new(c);
                loop {
                    let (mut first, mut long, mut good) = (String::new(), 0, false);
                    if c.read_line(&mut first).unwrap_or(0) == 0 { return; }
                    loop { let mut h = String::new(); c.read_line(&mut h).unwrap(); if h.trim().is_empty() { break; } let h = h.to_lowercase(); if let Some(n) = h.strip_prefix("content-length:") { long = n.trim().parse().unwrap(); } good |= h.trim() == "authorization: bearer key"; }
                    let mut body = vec![0; long];
                    c.read_exact(&mut body).unwrap();
                    let path = first.split(' ').nth(1).unwrap().to_owned();
                    let mut all = lock(&it);
                    let answer = if !good { Err(401) } else if let Some(q) = path.strip_prefix("/api/sync/pull?since=") { let from: usize = q.split('&').next().unwrap().parse().unwrap(); Ok(json!({ "records": all[from.min(all.len())..], "cursor": all.len() }).to_string()) }
                        else if path.starts_with("/api/sync/push") { let v: Value = serde_json::from_slice(&body).unwrap(); all.extend(v["records"].as_array().unwrap().iter().cloned()); Ok(json!({ "applied": 1, "cursor": all.len() }).to_string()) }
                        else if path == "/api/status" { Ok(json!({ "cursor": all.len() }).to_string()) }
                        else if path.starts_with("/api/lyrics") { Ok(json!({ "lyrics": { "synced": "[00:01.00] La\n[00:03.50] Li" } }).to_string()) }
                        else if let Some(h) = path.strip_prefix("/api/files/") { (0..5).map(|i| format!("sound {i}")).find(|s| hash(s.as_bytes()) == h).ok_or(404) } else { Err(404) };
                    let (code, text) = match answer { Ok(t) => (200, t), Err(n) => (n, String::new()) };
                    let _ = write!(c.get_mut(), "HTTP/1.1 {code} X\r\nContent-Length: {}\r\n\r\n{text}", text.len());
                }
            });
        });
        (url, kept)
    }
    fn until(what: &str, mut f: impl FnMut() -> bool) { let t = Instant::now(); while !f() { assert!(t.elapsed() < Duration::from_secs(20), "waited too long for: {what}"); std::thread::sleep(Duration::from_millis(20)); } }
    fn titles(v: &Value) -> Vec<&str> { v.as_array().unwrap().iter().map(|x| x["title"].as_str().unwrap_or("-")).collect() }
    fn paired(dir: &Path, url: &str) -> Engine {
        let e = Engine::open(dir, &dir.join("cache"), "1", |_| {});
        assert!(e.ask("pair", &json!({ "url": url, "token": "key" }))["ok"] == true);
        until("the library", || { let s = e.ask("status", &Value::Null); s["here"] == true && s["reading"] == false });
        e
    }

    #[test] fn pairing_takes_only_what_works() {
        let (url, _) = home();
        let dir = folder();
        let e = Engine::open(&dir, &dir.join("cache"), "1", |_| {});
        assert_eq!(e.ask("status", &Value::Null)["paired"], false);
        for bad in [json!({ "code": "hello" }), json!({ "url": url, "token": "wrong" }), json!({ "url": "http://127.0.0.1:1", "token": "key" })] { assert!(e.ask("pair", &bad)["error"].as_str().is_some_and(|x| x.starts_with(char::is_uppercase)), "{bad}"); }
        assert!(!dir.join("server.json").exists());
        drop(e);
        let e = paired(&dir, &url);
        assert_eq!(e.ask("server", &Value::Null)["url"], url);
        // the next start knows it, and has the library before the server says a word
        let again = Engine::open(&dir, &dir.join("cache"), "1", |_| {});
        until("the saved copy", || again.ask("status", &Value::Null)["here"] == true);
        again.ask("leave", &Value::Null);
        assert_eq!((again.ask("status", &Value::Null)["paired"].clone(), again.ask("list", &json!({ "list": "songs" }))["ids"].clone()), (json!(false), json!([])));
        assert!(!dir.join("server.json").exists());
    }
    #[test] fn a_play_goes_from_the_queue_to_the_history() {
        let (url, kept) = home();
        let dir = folder();
        let e = paired(&dir, &url);
        let r = e.ask("play", &json!({ "kind": "album", "id": "x", "first": "t1" }));
        assert_eq!((r["start"].as_bool(), titles(&r["window"]["items"])), (Some(true), vec!["Song 1", "Song 2", "Song 3", "Song 4"]));
        e.ask("last", &json!({ "kind": "playlist", "id": "p", "title": "Gym", "left": "t1", "heard": 9, "length": 100 }));
        e.ask("next", &json!({ "kind": "song", "id": "t0" }));
        let r = e.ask("moved", &json!({ "id": "t0", "byItself": false, "left": "t1", "heard": 40.5, "length": 200.2 }));
        assert_eq!((titles(&r["window"]["items"])[..3].to_vec(), r["window"]["at"].as_u64()), (vec!["Song 1", "Song 0", "Song 2"], Some(1)));
        let q = e.ask("queue", &Value::Null);
        assert_eq!((q["now"]["title"].as_str(), q["label"].as_str(), titles(&q["list"]), titles(&q["aside"])), (Some("Song 0"), Some("First"), vec!["Song 2", "Song 3", "Song 4"], vec!["Gym"]));
        until("the play on the server", || lock(&kept).last().is_some_and(|r| r["table"] == "playbackLogs"));
        let play = lock(&kept).last().unwrap()["data"].clone();
        assert_eq!((play["trackId"].as_str(), play["duration"].as_f64(), play["length"].as_u64(), play["sourceType"].as_str(), play["sourceId"].as_str(), play["isSkip"].as_bool()), (Some("t1"), Some(40.5), Some(200), Some("album"), Some("x"), Some(true)));
        assert_eq!((e.ask("info", &json!({ "id": "t1" }))["lines"].as_array().unwrap().iter().any(|l| l[0] == "Plays" && l[1] == "1"), titles(&e.ask("home", &Value::Null)["recent"])), (true, vec!["First"]));
        // closed in the middle of a song, and opened again
        e.ask("at", &json!({ "id": "t0", "at": 30, "length": 100 }));
        let again = Engine::open(&dir, &dir.join("cache"), "1", |_| {});
        until("the saved copy", || again.ask("status", &Value::Null)["here"] == true);
        assert_eq!((again.ask("home", &Value::Null)["resume"]["share"].as_f64(), again.ask("window", &Value::Null)["from"].as_f64()), (Some(0.3), Some(30.0)));
    }
    #[test] fn pages_lyrics_and_what_is_kept() {
        let (url, _) = home();
        let e = paired(&folder(), &url);
        assert_eq!(e.ask("list", &json!({ "list": "songs" }))["ids"].as_array().unwrap().len(), 5);
        e.ask("settings", &json!({ "hideVault": false }));
        assert_eq!(e.ask("list", &json!({ "list": "songs" }))["ids"].as_array().unwrap().len(), 6);
        for (op, q) in [("album", json!({ "id": "x" })), ("artist", json!({ "id": "a" })), ("playlist", json!({ "id": "p" })), ("search", json!({ "words": "song" })), ("rows", json!({ "list": "songs", "ids": ["t1"] })), ("times", Value::Null)] { assert!(!e.ask(op, &q).is_null(), "{op}"); }
        assert!(e.ask("album", &json!({ "id": "nothing" })).is_null() && e.ask("no such thing", &Value::Null).is_null());
        until("the lyrics", || e.ask("lyrics", &json!({ "id": "t1" }))["state"] == "timed");
        assert_eq!(e.ask("lyrics", &json!({ "id": "t1" }))["lines"][1], json!([3.5, "Li"]));
        e.ask("keep", &json!({ "kind": "playlist", "id": "p" }));
        until("two songs", || e.ask("offline", &Value::Null)["songs"] == 2);
        let w = e.ask("play", &json!({ "kind": "playlist", "id": "p" }));
        let file = w["window"]["items"][0]["file"].as_str().unwrap().to_owned();
        assert_eq!(std::fs::read(e.ask("file", &json!({ "id": file }))["path"].as_str().unwrap()).unwrap(), b"sound 3");
        let other = e.ask("file", &json!({ "id": hash(b"sound 0") }));
        assert_eq!((other["url"].as_str(), other["headers"]["Authorization"].as_str()), (Some(format!("{url}/api/files/{}", hash(b"sound 0")).as_str()), Some("Bearer key")));
        assert_eq!(std::fs::read(e.ask("cover", &json!({ "id": hash(b"sound 1") }))["path"].as_str().unwrap()).unwrap(), b"sound 1");
        assert!(e.ask("cover", &json!({ "id": "../../device" })).is_null());
        e.ask("drop", &json!({ "all": true }));
        assert_eq!(e.ask("offline", &Value::Null)["songs"], 0);
    }
    #[test] fn the_car_and_a_voice() {
        let (url, _) = home();
        let e = paired(&folder(), &url);
        assert_eq!(titles(&e.ask("car.children", &json!({ "id": "root" }))), ["Albums", "Artists", "Playlists", "Singles"]);
        let songs = e.ask("car.children", &json!({ "id": "playlist/p" }));
        assert_eq!(songs[0]["id"], "t/t3/playlist/p");
        let r = e.ask("car.play", &json!({ "id": "t/t1/playlist/p" }));
        assert_eq!((r["start"].as_bool(), titles(&r["window"]["items"])), (Some(true), vec!["Song 1"]));
        let hit = e.ask("car.find", &json!({ "said": "song 2 by beyonce" }));
        assert_eq!((hit["id"].as_str(), hit["say"].as_str()), (Some("t/t2/album/x"), Some("Song 2 by Beyoncé")));
        assert!(e.ask("car.find", &json!({ "said": "nobody knows this" })).is_null() && e.ask("car.summary", &Value::Null)["text"].as_str().unwrap().contains("Gym"));
    }
}
