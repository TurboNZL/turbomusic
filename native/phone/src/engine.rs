use serde_json::{Value, json};
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering::Relaxed;
use std::sync::{Arc, Mutex, MutexGuard, RwLock};
use turbomusic_client::follow::{self, News, Reins};
use turbomusic_client::lineup::{Group, Lineup};
use turbomusic_client::lyrics::{self, Book, Words};
use turbomusic_client::marks::{self, Marks, Undone, ms, new_id};
use turbomusic_client::home;
use turbomusic_client::menus;
use turbomusic_client::parity::PHONE;
use turbomusic_client::places;
use turbomusic_client::player;
use turbomusic_client::plays;
use turbomusic_client::question::Question;
/// The Rank page: the question and nothing else.
const RANK: &[turbomusic_client::layout::Slot] = &[("page", &[turbomusic_client::menus::Feature::HomeQuestion])];
use turbomusic_client::net::{Client, Server};
use turbomusic_client::offline::Offline;
use turbomusic_client::pages::{self, Out, Shown};
use turbomusic_client::past::{self, Past};
use turbomusic_client::store::Store;
use turbomusic_client::times;
use turbomusic_core::library::{Library, Tables, voice};
use turbomusic_core::queue::{Rule, Source};

/// The library as it is right now. A new one takes its place whole; whoever still reads the old one keeps it until they are done.
struct Loaded { lib: Arc<Library>, rules: Vec<Rule>, out: Out, /** goes up with every library */ turn: u64, /** false until the first one has come */ here: bool }
/// The listening history comes after the library, and can only be of the one it was read for.
type History = Arc<Past>;
struct Link { server: Server, client: Client, reins: Arc<Reins>, file: PathBuf, /** a connection of our own to what is saved: `follow` holds the other */ store: Option<Store> }
#[derive(Default)]
struct Status { text: String, reading: bool, waiting: usize }

type Say = dyn Fn(Value) + Send + Sync;
struct Inside {
    dir: PathBuf, /** pictures: the system may clear this folder */ covers: PathBuf, version: String, device: String, say: Box<Say>,
    now: RwLock<Arc<Loaded>>, past: RwLock<History>, hide_vault: RwLock<bool>,
    lineup: Mutex<Lineup>, /** likes and memories given here that the library does not have yet */ marks: Mutex<Marks>, /** the two songs Home asks about */ question: Mutex<Question>, link: Mutex<Option<Link>>, status: Mutex<Status>,
    offline: Offline, connect: Mutex<turbomusic_client::connect::Connect>, /** whether a sound file is on this device */ kept: Box<dyn Fn(&str) -> bool + Send + Sync>, book: Mutex<Book>, sound: Mutex<Sound>, /** the equaliser over what plays here, one for each of the two players */ shaper: Mutex<[Option<(u32, Equaliser)>; 2]>, /** how long one song blends into the next on this phone, in seconds */ crossfade: Mutex<f64>,
}
use turbomusic_client::equaliser::Equaliser;
use turbomusic_client::sound::{self, Sound};
mod remote;

#[derive(Clone)]
pub struct Engine(Arc<Inside>);

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
fn random<const N: usize>() -> [u8; N] { let mut b = [0; N]; let _ = getrandom::fill(&mut b); b }
fn chance() -> f64 { (u64::from_le_bytes(random()) >> 11) as f64 / (1u64 << 53) as f64 }
/// Written beside it first, so that it is never half there.
fn write(file: &Path, v: &Value) { let part = file.with_extension("part"); if std::fs::write(&part, v.to_string()).is_ok() { let _ = std::fs::rename(part, file); } }
fn read(file: &Path) -> Value { std::fs::read(file).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or(Value::Null) }
fn seconds(t: &turbomusic_core::library::Track) -> f64 { t.data.get("audioCheck").and_then(|c| c["seconds"].as_f64()).or_else(|| t.data.get("sourceSeconds").and_then(Value::as_f64)).unwrap_or(0.0) }

fn tab(t: &places::Tab) -> Value { json!({ "id": t.id, "label": t.label, "icon": t.icon, "list": t.list }) }

impl Engine {
    /// Called by the player for every piece of 16-bit sound before it is heard.
    pub fn shape(&self, pcm: &mut [u8], channels: usize, rate: u32, stream: usize) {
        let sound = *lock(&self.0.sound);
        let mut held = lock(&self.0.shaper);
        let held = &mut held[stream % 2];
        if held.as_ref().is_none_or(|h| h.0 != rate) { *held = Some((rate, Equaliser::new(rate as f32))); }
        let Some((_, eq)) = held.as_mut() else { return };
        eq.set(sound);
        eq.run_pcm16(pcm, channels);
    }

    /// `dir`: the app's own folder; `cache`: one the system may empty. `say`: news for the app, `{ "t": library | status | offline | lyrics | queue | marks | question }`; it can come from any thread.
    pub fn open(dir: &Path, cache: &Path, version: &str, say: impl Fn(Value) + Send + Sync + 'static) -> Engine {
        times::start();
        let _ = std::fs::create_dir_all(dir);
        let device = marks::device(dir);
        let nothing = Loaded { lib: Arc::new(Library::build(Tables::default())), rules: Vec::new(), out: Out::default(), turn: 0, here: false };
        let inside = Arc::new_cyclic(|me: &std::sync::Weak<Inside>| {
            let (a, b) = (me.clone(), me.clone());
            let offline = Offline::open(&dir.join("songs"), move || if let Some(me) = a.upgrade() { (me.say)(json!({ "t": "offline" })) });
            let shelf = offline.clone();
            Inside {
                dir: dir.into(), covers: cache.join("covers"), version: version.into(), device, say: Box::new(say), now: RwLock::new(Arc::new(nothing)), past: RwLock::default(), hide_vault: RwLock::new(true),
                lineup: Mutex::new(Lineup::read(&read(&dir.join("queue.json"))).unwrap_or_default()), marks: Mutex::default(), question: Mutex::default(), link: Mutex::new(None), status: Mutex::default(),
                offline, sound: Mutex::new(Sound::read(&read(&dir.join("equaliser.json")))), shaper: Mutex::default(), crossfade: Mutex::new(sound::fade_length(read(&dir.join("crossfade.json"))["seconds"].as_f64().unwrap_or(0.0))), connect: Mutex::default(), kept: Box::new(move |h| shelf.has(h)),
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
        self.devices_off();
        lock(&self.0.book).clear();
        *lock(&self.0.marks) = Marks::default();
        *lock(&self.0.question) = Question::default();
        *self.0.past.write().unwrap_or_else(|e| e.into_inner()) = Arc::default();
        self.wear(Library::build(Tables::default()), Vec::new(), false);
    }
    fn heard(&self, n: News) {
        match n {
            News::Library(lib, rules, made) => { self.wear(*lib, rules, true); lock(&self.0.marks).arrived(made); (self.0.say)(json!({ "t": "library" })); }
            News::Past(p) => { *self.0.past.write().unwrap_or_else(|e| e.into_inner()) = Arc::new(p); (self.0.say)(json!({ "t": "library" })); }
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
        if self.remote() { self.queue_there(l, f) } else { self.queue_here(l, q, f) }
    }
    /// This device's own, also while it controls another.
    fn queue_here(&self, l: &Loaded, q: &Value, f: impl FnOnce(&mut Lineup) -> bool) -> Value {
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
        Some(json!({ "id": t.id, "title": t.title, "artist": t.artist_name, "album": t.album_title, "cover": t.cover, "file": file, "seconds": seconds(t) }))
    }
    /// A play goes to the history like the other apps write it: a record that is only ever added, so it can never undo a change made elsewhere.
    fn played(&self, id: &str, heard: f64, length: f64, skip: bool, source: &Source) {
        let Some(r) = plays::record(new_id(), id, ms(), heard, length, source, skip, &self.0.device) else { return };
        match self.store(|s| s.write(&r)) { Some(Err(e)) => eprintln!("history: {e}"), None => eprintln!("history: no library"), _ => {} }
        self.link(|l| l.reins.now.store(true, Relaxed));
    }

    /// Likes and memories: saved at once, sent with the next look at the server.
    fn marked<T>(&self, f: impl FnOnce(&mut Marks, &mut Store, &std::sync::atomic::AtomicU64) -> Result<T, String>) -> Result<T, String> {
        let Some(reins) = self.link(|l| l.reins.clone()) else { return Err("There is no library yet".into()) };
        let r = self.store(|s| f(&mut lock(&self.0.marks), s, &reins.made)).unwrap_or_else(|| Err("The library on this device cannot be opened".into()))?;
        reins.now.store(true, Relaxed);
        (self.0.say)(json!({ "t": "marks" }));
        Ok(r)
    }
    /// How a song stands right now, with what was pressed a moment ago.
    fn mark(&self, l: &Loaded, id: &str) -> Option<Value> {
        let (t, m) = (l.lib.track(id)?, lock(&self.0.marks).of(id));
        Some(json!({ "memories": (t.memories() as i64 + m.memories as i64).max(0), "last": m.last, "pressed": m.thumbs, "badge": pages::badge(t) }))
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
    /// Where the songs of a question come from: the list they were picked in (`from`, `fromId`, `name`), else the thing itself.
    fn source(l: &Loaded, q: &Value) -> Source {
        let s = |k: &str| q[k].as_str();
        match s("from") { Some(k) => pages::source_of(&l.lib, k, s("fromId").unwrap_or(""), s("name")), None => pages::source_of(&l.lib, s("kind").unwrap_or(""), s("id").unwrap_or(""), s("name")) }
    }
    /// The same in words, for songs that are queued.
    fn label(l: &Loaded, q: &Value) -> Option<String> { turbomusic_core::library::lineups::source_label(&l.lib, &Self::source(l, q)) }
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

            // ---- how it sounds on this phone. Every change answers with what the card shows
            "equaliser" => {
                let mut s = lock(&self.0.sound);
                let v = q["value"].as_f64().unwrap_or(0.0) as f32;
                match q["do"].as_str().unwrap_or("") {
                    "on" => s.on = q["value"] == true,
                    "preset" => s.take(id),
                    "bass" => s.bass_to(v),
                    "soft" => s.soft_to(v),
                    "level" => s.level_to(v),
                    "band" => s.band_to(q["band"].as_u64()? as usize, v),
                    "flat" => s.reset(),
                    _ => {}
                }
                if q["do"].is_string() { let mut v = json!({}); s.write(&mut v); write(&self.0.dir.join("equaliser.json"), &v); }
                let named = |hz: f32| if hz >= 1000.0 { format!("{} kHz", hz / 1000.0) } else { format!("{hz} Hz") };
                json!({ "on": s.on, "preset": s.preset().map(|p| p.id), "presets": sound::PRESETS.iter().map(|p| json!({ "id": p.id, "label": p.label })).collect::<Vec<_>>(),
                    "bands": sound::FREQS.iter().zip(s.bands).map(|(hz, db)| json!({ "name": named(*hz), "db": db })).collect::<Vec<_>>(),
                    "range": sound::RANGE, "bass": s.bass, "bassMost": sound::BASS_MOST, "soft": s.soft, "softMost": sound::SOFT_MOST, "level": s.preamp, "changed": s.changed() })
            }

            // how long one song blends into the next
            "crossfade" => {
                let mut c = lock(&self.0.crossfade);
                if let Some(v) = q["value"].as_f64() { *c = sound::fade_length(v); write(&self.0.dir.join("crossfade.json"), &json!({ "seconds": *c })); }
                json!({ "seconds": *c, "most": sound::FADE_MOST })
            }
            // how this change of songs sounds: what the pair's own rule says, else the phone's setting
            "fade" => {
                let source = lock(&self.0.lineup).source.kind.clone();
                json!(turbomusic_core::queue::crossfade(&l.rules, q["from"].as_str()?, q["to"].as_str()?, *lock(&self.0.crossfade), Some(&source)))
            }

            // ---- what is where, and what can be done with it. Quick, nothing is read from the disk: these may be asked while a picture is made
            "places" => json!(places::PLACES.iter().map(tab).collect::<Vec<_>>()),
            "dock" => { let set = turbomusic_core::js::list(&q["set"]); json!(match q["do"].as_str() { Some("flip") => places::flip(&set, &PHONE, id), Some("shift") => places::shift(&set, &PHONE, id, q["to"].as_u64()? as usize), _ => places::dock(&set, &PHONE) }) }
            "dock.choices" => json!(places::choices(&turbomusic_core::js::list(&q["set"]), &PHONE).iter().map(|c| { let mut v = tab(c.tab); (v["on"], v["fixed"], v["full"]) = (json!(c.on), json!(c.fixed), json!(c.full)); v }).collect::<Vec<_>>()),
            "menu" => {
                let (s, yes) = (|k: &str| q[k].as_str().unwrap_or(""), |k: &str| q[k] == true);
                json!(menus::menu(&l.lib, menus::Asked { kind: s("kind"), id, release: q["release"].as_str(), plays: yes("plays"), kept: yes("kept"), memories: q["memories"].as_i64().unwrap_or(0), page: (s("pageKind"), s("pageId")), marks: menus::Marks::read(s("marks")), queued: yes("queued"), buttons: yes("buttons"), player: yes("player"), shuffled: yes("shuffled") }, &PHONE))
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
            // Rank asks what Home asks: the same two songs, until they are answered
            "home" | "rank" => {
                let plays = self.store(|k| k.plays(300)).unwrap_or_default();
                let mut settled = l.here && !lock(&self.0.status).reading;
                let x = lock(&self.0.lineup);
                let (past, now) = (self.0.past.read().unwrap_or_else(|e| e.into_inner()).clone(), ms() as f64);
                // what was heard is known a moment after the library
                // with nothing to ask yet, Rank would call the library empty
                if op == "rank" { settled &= past.known; }
                let pair = if past.known { lock(&self.0.question).pair(&s, |i| past.last(i, &plays).is_some(), &mut chance) } else { None };
                let mut sections = json!(home::home(&s, &home::Around { plays: &plays, here: x.current(), settled, past: &past, now, today: past::here(now), pair: pair.as_ref() }, if op == "rank" { RANK } else { PHONE.layout.home }));
                if op == "rank" {
                    // what was answered just now, above the question
                    let said = self.store(|k| lock(&self.0.marks).answers(k)).unwrap_or_default();
                    let rows: Vec<Value> = said.iter().take(3).filter_map(|(a, b, winner)| {
                        let (won, lost) = if winner.as_deref() == Some(b.as_str()) { (b, a) } else { (a, b) };
                        let mut row = s.song(l.lib.track(won)?);
                        row["sub"] = json!(format!("over {}", l.lib.track(lost)?.title));
                        Some(row)
                    }).collect();
                    if let (false, Some(list)) = (rows.is_empty(), sections.as_array_mut()) { list.push(json!({ "id": "HomeQuestion", "part": "Rows", "title": "Your last answers", "rows": rows })); }
                }
                json!({ "sections": sections })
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
                self.queue(l, q, |x| x.play(&l.lib, &l.rules, &ids, q["first"].as_str(), Self::source(l, q), replace, shuffled))
            }
            // a song that was left in the middle, here or on another device: its album goes on from there
            "resume" => {
                let t = l.lib.track(id)?;
                let (kind, of) = t.album_id.as_deref().map_or(("song", id), |a| ("album", a));
                let ids = pages::songs_of(&s, kind, of, None);
                self.queue(l, q, |x| { let ok = x.play(&l.lib, &l.rules, &ids, Some(id), pages::source_of(&l.lib, kind, of, None), false, None); if ok { x.at = q["at"].as_f64().unwrap_or(0.0); } ok })
            }
            "next" => { let ids = self.ids(l, q); if self.enqueue_there(&ids, true, Self::label(l, q)) { return Some(json!({ "start": false })); } self.queue(l, q, |x| x.next(&l.lib, &l.rules, &ids, Self::label(l, q).as_deref())) }
            "last" => { let ids = self.ids(l, q); if self.enqueue_there(&ids, false, Self::label(l, q)) { return Some(json!({ "start": false })); } self.queue(l, q, |x| x.last(&l.lib, &l.rules, &ids, Self::label(l, q).as_deref())) }
            // everything is said with the names of `queue`: what has gone meanwhile changes nothing
            "queue.move" => self.queue(l, q, |x| { x.put(&l.lib, q["line"].as_str().unwrap_or(""), q["to"].as_str().unwrap_or(""), q["before"].as_str()); false }),
            "queue.remove" => self.queue(l, q, |x| { if let Some((p, i)) = x.place(q["line"].as_str().unwrap_or("")) { x.remove(p, i); } false }),
            "queue.jump" => self.queue(l, q, |x| x.place(q["line"].as_str().unwrap_or("")).is_some_and(|(p, i)| x.jump(&l.rules, p, i))),
            // one lineup
            "queue.clear" | "queue.mix" => self.queue(l, q, |x| {
                if let Some(g) = x.groups(&l.lib).into_iter().find(|g| q["lineup"] == g.id.as_str()) {
                    let (p, from, many) = (g.lineup.part, g.lineup.from, g.lines.len());
                    if op == "queue.mix" { x.mix(&l.rules, p, from, many, &mut chance); } else { x.clear(p, from, many); }
                }
                false
            }),
            "queue" => {
                let x = self.shown_lineup();
                let most = q["most"].as_u64().unwrap_or(200) as usize;
                json!({ "now": x.current().and_then(|c| l.lib.track(c)).map(|t| s.song(t)), "source": { "kind": x.source.kind, "id": x.source.id },
                    // `more`: the first line that is not in it
                    "lineups": x.groups(&l.lib).iter().map(|Group { id, lineup: g, lines }| { let n = lines.len().min(most); json!({ "id": id, "count": lines.len(), "heading": g.heading(false), "name": g.name, "lines": lines[..n], "more": lines.get(n), "songs": s.rows("songs", &g.ids[..n]) }) }).collect::<Vec<_>>() })
            }
            "window" => self.window(l),
            // the player went on to another song; `left` was heard for `heard` seconds
            "moved" => {
                let by_itself = q["byItself"] == true;
                let source = lock(&self.0.lineup).source.clone();
                self.left(q, !by_itself, &source);
                self.queue_here(l, q, |x| { x.moved(&l.rules, id, by_itself); false })
            }
            // the last song is over: it stays on, at its end
            "ended" => { let source = lock(&self.0.lineup).source.clone(); self.left(q, false, &source); json!({ "ok": true }) }
            "at" => { let mut x = lock(&self.0.lineup); if x.current() == Some(id) { (x.at, x.length, x.when) = (q["at"].as_f64().unwrap_or(0.0), q["length"].as_f64().unwrap_or(0.0), ms() as f64); self.save(&x); } json!({ "ok": true }) }
            "song" => s.song(l.lib.track(id)?),
            "sound" => self.sound(l, id)?,

            // ---- thumbs and memories
            "mark" => self.mark(l, id)?,
            // the bar's keys are the same with every song
            "transport" => json!(player::transport()),
            "player" => json!(player::player(&l.lib, l.lib.track(id)?, &lock(&self.0.marks).of(id), &PHONE)),
            "thumb" | "memory" => {
                l.lib.track(id)?;
                let more = q["more"] != false;
                match self.marked(|m, s, made| if op == "thumb" { m.thumb(s, made, &self.0.device, id, more) } else { m.remember(s, made, &self.0.device, id, more) }) { Ok(()) => self.mark(l, id)?, Err(e) => json!({ "error": e }) }
            }
            // the last of them, taken back; a question is asked again
            // every answer this installation ever gave: how many there are, or with "all" taken back
            "answers" if q["all"] != true => json!({ "count": self.store(|s| Marks::given(s, &self.0.device).len()).unwrap_or(0) }),
            "answers" => match self.marked(|m, s, made| m.take_back_all(s, made, &self.0.device)) { Ok(n) => json!({ "taken": n, "votes": lock(&self.0.marks).votes() }), Err(e) => json!({ "error": e }) },
            "unmark" => match self.marked(|m, s, made| if q["vote"] == true { m.undo_vote(s, made, &self.0.device) } else { m.undo(s, made, &self.0.device) }) {
                Ok(u) => {
                    if let Some(Undone::Vote(a, b)) = &u { lock(&self.0.question).again(a, b); (self.0.say)(json!({ "t": "question" })); }
                    json!({ "id": u.map(|u| match u { Undone::Mark(id) | Undone::Vote(id, _) => id }), "votes": lock(&self.0.marks).votes() })
                }
                Err(e) => json!({ "error": e }),
            },
            // which one is better: of `a` and `b` it is `winner`, or neither
            "vote" => {
                let (a, b) = (q["a"].as_str()?, q["b"].as_str()?);
                (l.lib.track(a)?, l.lib.track(b)?);
                match self.marked(|m, s, made| m.vote(s, made, &self.0.device, a, b, q["winner"].as_str())) { Ok(()) => { lock(&self.0.question).next(); (self.0.say)(json!({ "t": "question" })); json!({ "ok": true, "votes": lock(&self.0.marks).votes() }) } Err(e) => json!({ "error": e }) }
            }
            "another" => { lock(&self.0.question).next(); (self.0.say)(json!({ "t": "question" })); json!({ "ok": true }) }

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
                // what the car asks for plays in the car
                if self.remote() { lock(&self.0.connect).disconnect(); }
                let (song, place) = id.strip_prefix("t/").map_or((id, ""), |r| r.split_once('/').unwrap_or((r, "")));
                let mut ids = voice::songs_of(&l.lib, place);
                if !ids.iter().any(|i| i == song) { ids = vec![song.into()]; }
                let source = match place.split_once('/') { Some((k @ ("album" | "playlist"), i)) => Source { kind: k.into(), id: Some(i.into()) }, _ => Source { kind: "search".into(), id: Some(if place == "singles" { "Singles".into() } else { "Songs".into() }) } };
                self.queue(l, q, |x| x.play(&l.lib, &l.rules, &ids, Some(song), source, q["replace"] == true, None))
            }
            "car.find" => { let h = voice::find(&l.lib, q["said"].as_str().unwrap_or(""))?; json!({ "id": format!("t/{}/{}", h.track, h.from), "say": h.say }) }
            "car.summary" => json!({ "text": voice::summary(&l.lib, q["limit"].as_u64().unwrap_or(20_000) as usize, chance) }),
            _ => return self.devices_ask(l, op, q),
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
        let g = q["lineups"].as_array().unwrap();
        assert_eq!((q["now"]["title"].as_str(), g.iter().map(|g| format!("{} {}", g["heading"].as_str().unwrap(), g["name"].as_str().unwrap())).collect::<Vec<_>>(), titles(&g[0]["songs"])), (Some("Song 0"), vec!["LINEUP · FROM ALBUM: First".to_string(), "LINEUP · FROM PLAYLIST: Gym".into()], vec!["Song 2", "Song 3", "Song 4"]));
        until("the play on the server", || lock(&kept).last().is_some_and(|r| r["table"] == "playbackLogs"));
        let play = lock(&kept).last().unwrap()["data"].clone();
        assert_eq!((play["trackId"].as_str(), play["duration"].as_f64(), play["length"].as_u64(), play["sourceType"].as_str(), play["sourceId"].as_str(), play["isSkip"].as_bool()), (Some("t1"), Some(40.5), Some(200), Some("album"), Some("x"), Some(true)));
        assert_eq!((e.ask("info", &json!({ "id": "t1" }))["lines"].as_array().unwrap().iter().any(|l| l[0] == "Plays" && l[1] == "1"), titles(&shelf(&e, "HomeRecent")["rows"])), (true, vec!["First"]));
        // closed in the middle of a song, and opened again
        e.ask("at", &json!({ "id": "t0", "at": 30, "length": 100 }));
        let again = Engine::open(&dir, &dir.join("cache"), "1", |_| {});
        until("the saved copy", || again.ask("status", &Value::Null)["here"] == true);
        // the player bar has the song that was on; Home offers the one that was left before it
        assert_eq!((shelf(&again, "HomeResume")["share"].as_f64(), again.ask("window", &Value::Null)["from"].as_f64()), (Some(0.2025), Some(30.0)));
        // what another device left: its album, from there
        let r = again.ask("resume", &json!({ "id": "t2", "at": 40 }));
        assert_eq!((r["start"].as_bool(), r["window"]["from"].as_f64(), r["window"]["items"][r["window"]["at"].as_u64().unwrap() as usize]["title"].as_str()), (Some(true), Some(40.0), Some("Song 2")));
    }
    fn shelf(e: &Engine, id: &str) -> Value { e.ask("home", &Value::Null)["sections"].as_array().unwrap().iter().find(|s| s["id"] == id).cloned().unwrap_or_default() }
    #[test] fn the_equaliser_is_kept_and_shapes_what_plays() {
        let dir = folder();
        let open = || Engine::open(&dir, &dir.join("cache"), "1", |_| {});
        let e = open();
        let card = e.ask("equaliser", &Value::Null);
        assert_eq!((card["on"].as_bool(), card["preset"].as_str(), card["bands"].as_array().unwrap().len(), card["changed"].as_bool()), (Some(true), Some("flat"), 10, Some(false)));
        let card = e.ask("equaliser", &json!({ "do": "level", "value": -6.4 }));
        assert_eq!((card["level"].as_f64(), card["changed"].as_bool()), (Some(-6.0), Some(true)));
        let mut pcm: Vec<u8> = (0..9600).flat_map(|_| 8000i16.to_ne_bytes()).collect();
        open().shape(&mut pcm, 2, 48000, 1);
        let last = i16::from_ne_bytes([pcm[pcm.len() - 2], pcm[pcm.len() - 1]]);
        assert!((3800..4200).contains(&last), "half as loud after a restart: {last}");
        assert_eq!(e.ask("equaliser", &json!({ "do": "flat" }))["changed"], false);
    }

    #[test] fn crossfade_is_kept_and_answers_for_a_change_of_songs() {
        let dir = folder();
        let e = Engine::open(&dir, &dir.join("cache"), "1.0", |_| {});
        assert_eq!(e.ask("crossfade", &Value::Null)["seconds"], 0.0);
        assert_eq!(e.ask("crossfade", &json!({ "value": 4.3 }))["seconds"], 4.5);
        assert_eq!(e.ask("crossfade", &json!({ "value": 99.0 }))["seconds"], 12.0);
        let again = Engine::open(&dir, &dir.join("cache"), "1.0", |_| {});
        let fade = again.ask("fade", &json!({ "from": "a", "to": "b" }));
        assert_eq!((fade["seconds"].as_f64(), fade["fadeIn"].as_bool(), fade["fadeOut"].as_bool()), (Some(12.0), Some(true), Some(true)), "{fade}");
    }

    #[test] fn rank_asks_what_home_asks() {
        let (url, _) = home();
        let e = paired(&folder(), &url);
        let rank = || e.ask("rank", &Value::Null)["sections"].clone();
        until("a question", || rank()[0]["id"] == "HomeQuestion");
        let now = rank();
        assert_eq!((now.as_array().unwrap().len(), &now[0]), (1, &shelf(&e, "HomeQuestion")));
        e.ask("another", &Value::Null);
        assert_ne!(rank()[0]["rows"], now[0]["rows"]);
        // an answer stands above the next question until it is taken back
        let of = rank()[0]["picks"][0]["act"]["of"].clone();
        assert_eq!(e.ask("vote", &of)["votes"], 1);
        assert_eq!(rank()[1]["rows"][0]["id"], of["a"]);
        e.ask("vote", &json!({ "a": of["a"], "b": of["b"], "winner": of["a"] }));
        assert_eq!(e.ask("answers", &Value::Null)["count"], 2);
        assert_eq!(e.ask("answers", &json!({ "all": true }))["taken"], 2);
        assert_eq!((e.ask("answers", &Value::Null)["count"].as_u64(), rank().as_array().map(Vec::len)), (Some(0), Some(1)));
        e.ask("vote", &json!({ "a": of["a"], "b": of["b"], "winner": of["a"] }));
        // the app knows its parts by these exact names and stops on any other
        assert_eq!(rank()[1]["part"], "Rows");
        assert_eq!(e.ask("unmark", &json!({ "vote": true }))["votes"], 0);
        assert_eq!(rank().as_array().unwrap().len(), 1);
    }
    #[test] fn likes_and_memories_are_saved_and_taken_back() {
        let (url, kept) = home();
        let e = paired(&folder(), &url);
        assert_eq!(e.ask("mark", &json!({ "id": "t1" })), json!({ "memories": 0, "last": 0, "pressed": 0, "badge": e.ask("song", &json!({ "id": "t1" }))["badge"] }));
        e.ask("thumb", &json!({ "id": "t1", "more": true }));
        let m = e.ask("memory", &json!({ "id": "t1", "more": true }));
        assert_eq!((m["memories"].as_i64(), m["last"].as_i64()), (Some(1), Some(1)));
        until("both in the library and at the server", || e.ask("mark", &json!({ "id": "t1" }))["pressed"] == 0 && lock(&kept).iter().filter(|r| r["deviceId"] != "web").count() == 3);
        assert!(e.ask("mark", &json!({ "id": "t1" }))["badge"]["text"] != "?");
        for _ in 0..2 { assert_eq!(e.ask("unmark", &Value::Null)["id"], "t1"); }
        assert!(e.ask("unmark", &Value::Null)["id"].is_null());
        until("it is as before", || { let m = e.ask("mark", &json!({ "id": "t1" })); m["pressed"] == 0 && m["memories"] == 0 && m["badge"]["text"] == "?" });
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
    #[test] fn the_dock_and_the_menus() {
        let (url, _) = home();
        let e = paired(&folder(), &url);
        assert_eq!(e.ask("places", &Value::Null)[5], json!({ "id": "songs", "label": "Tracks", "icon": "Music", "list": true }));
        assert_eq!((e.ask("dock", &json!({ "set": ["home"] })), e.ask("dock", &json!({ "set": ["home", "library", "settings"], "do": "flip", "id": "eras" }))), (json!(["home", "library", "settings"]), json!(["home", "library", "eras", "settings"])));
        assert_eq!(e.ask("dock.choices", &json!({ "set": ["home", "library"] })).as_array().unwrap().iter().filter(|c| c["on"] == true).count(), 3);
        let m = e.ask("menu", &json!({ "kind": "song", "id": "t1", "plays": true, "memories": 1 }));
        assert_eq!(m.as_array().unwrap().iter().map(|i| i["label"].as_str().unwrap()).collect::<Vec<_>>()[..6], ["Play", "Play last", "Play next", "Keep offline", "Add a memory", "Remove a memory"]);
        assert_eq!((m[0]["act"]["act"].as_str(), m[0]["icon"].as_str(), m[0]["act"]["of"]["id"].as_str()), (Some("Play"), Some("Play"), Some("t1")));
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
        // "Play on a device" with no other one about: a sheet that says so, and the player keeps its own keys
        let d = e.ask("devices", &json!({ "name": "Test phone", "playing": false }));
        assert_eq!((d["sheet"]["title"].as_str(), d["sheet"]["rows"].as_array().map(Vec::len), d["remote"].is_null()), (Some("Play on a device"), Some(0), true));
        assert_eq!(e.ask("devices.tell", &json!({ "do": "next" }))["ok"], false);
        assert_eq!(e.ask("devices.press", &json!({ "deed": "Control", "device": "nobody" }))["do"][0]["do"], "pause");
        assert!(e.ask("devices.off", &Value::Null)["ok"] == true);
    }
}
