//! What the app knows and does, between the window and `turbomusic-client`, which keeps the library, the queue, the likes and memories, and the lyrics.
//! Likes, dislikes, memories and plays are all it saves.

use crate::covers::Covers;
use turbomusic_client::sound::Sound;
use crate::player::{Fade, Heard, Player, Song};
use crate::update::{self, Updates};
use crate::{demo, NAME};
use turbomusic_client::follow::{self, News, Reins};
use turbomusic_client::lyrics::{self, Book, Words};
use turbomusic_client::menus::Deed;
use turbomusic_client::connect::{Command, Connect, Snapshot, Then};
use turbomusic_client::player as described;
use turbomusic_client::marks::{self, Mark, Marks, Undone};
use turbomusic_client::question::Question;
use turbomusic_client::home::{self, Section};
use turbomusic_client::pages::{self, Out, Shown};
use turbomusic_client::past::{self, Past};
use turbomusic_client::parity::DESKTOP;
use turbomusic_client::plays::{self, Play};
use turbomusic_client::net::{self, Client, Server};
use turbomusic_client::store::Store;
use turbomusic_client::times;
use serde_json::{Value, json};
use std::path::PathBuf;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::Arc;
use turbomusic_core::library::listens::Matcher;
use turbomusic_core::library::{Library, Tables, filters, sort};
use turbomusic_client::lineup::Lineup;
pub use turbomusic_client::lineup::Part;
use turbomusic_core::library::lineups;
use turbomusic_core::queue::{self, Rule, Source, State};
use turbomusic_core::sync::{self, Record};

type Wake = Arc<dyn Fn() + Send + Sync>;

pub fn folder(var: &str, home: &str) -> PathBuf {
    let base = std::env::var_os(var).map(PathBuf::from).filter(|p| p.is_absolute()).unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(home));
    base.join(NAME)
}
/// What the Electron app left for this one (`handover.ts` in apps/web): the same words as our own settings, and how many songs it kept for offline use. Only read, never changed.
fn left() -> Option<Value> {
    let base = folder("XDG_CONFIG_HOME", ".config");
    ["TurboMusic", "Music Curator"].iter().find_map(|n| serde_json::from_slice::<Value>(&std::fs::read(base.with_file_name(n).join("native.json")).ok()?).ok()).filter(|v| v["v"] == 1)
}
/// Written beside it first, so that a crash never leaves half a file. Only the user can read it.
pub fn save(file: &std::path::Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::OpenOptionsExt;
    if let Some(d) = file.parent() { std::fs::create_dir_all(d)?; }
    let tmp = file.with_extension("new");
    let _ = std::fs::remove_file(&tmp);
    let mut f = std::fs::OpenOptions::new().write(true).create_new(true).mode(0o600).open(&tmp)?;
    f.write_all(bytes)?;
    f.sync_all()?;
    std::fs::rename(tmp, file)
}

#[derive(Clone, PartialEq)]
pub struct Settings { pub volume: f32, pub crossfade: f64, pub sound: Sound, pub sort: String, pub down: bool, /** the same for the page of songs */ pub song_sort: String, pub song_down: bool, /** "desktop", "full" or "less" */ pub motion: String, pub zoom: f32, pub palette: String, /** the pages in the dock, in their order */ pub dock: Vec<String>, /** the switch in a list's menu: Play, Play last and Play next mix it */ pub shuffle: bool, /** which page of the library was open last */ pub sub: String, /** which places the app had when the dock was last saved: a new one comes into it once */ had: u64, /** the feedback toolbar: its switch, where it sends, and the key to there */ pub feedback: bool, pub feedback_repo: String, pub feedback_token: String, pub server: Option<Server> }
impl Settings {
    fn file() -> PathBuf { folder("XDG_CONFIG_HOME", ".config").join("settings.json") }
    /// The second answer: songs the app before this one had kept, told once, on the first start.
    fn read() -> (Settings, u64) {
        let own = std::fs::read(Settings::file()).ok().and_then(|b| serde_json::from_slice(&b).ok());
        let kept = if own.is_none() { left() } else { None };
        let songs = kept.as_ref().and_then(|v| v["kept"].as_u64()).unwrap_or(0);
        (Settings::of(&own.or(kept).unwrap_or_default()), songs)
    }
    fn of(v: &Value) -> Settings {
        let n = |k: &str, or: f64, lo: f64, hi: f64| v[k].as_f64().unwrap_or(or).clamp(lo, hi);
        Settings { volume: n("volume", 0.8, 0.0, 1.0) as f32, crossfade: n("crossfade", 0.0, 0.0, 12.0), sound: Sound::read(&v), sort: v["sort"].as_str().unwrap_or("released").into(), down: v["down"].as_bool().unwrap_or(true), song_sort: v["songSort"].as_str().unwrap_or("rating").into(), song_down: v["songDown"].as_bool().unwrap_or(true), motion: v["motion"].as_str().unwrap_or("desktop").into(), zoom: n("zoom", 1.0, 0.5, 2.5) as f32, palette: v["palette"].as_str().unwrap_or("purple").into(), dock: { let mut d: Vec<String> = v["dock"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_owned)).collect()).unwrap_or_else(dock); if v["had"].as_u64().unwrap_or(0) < HAD && !d.iter().any(|p| p == "home") { d.insert(0, "home".into()); } d }, had: HAD, feedback: v["feedback"] == true, feedback_repo: v["feedbackRepo"].as_str().unwrap_or("TurboNZL/turbofeedback").into(), feedback_token: v["feedbackToken"].as_str().unwrap_or("").into(), shuffle: v["shuffle"] == true, sub: v["sub"].as_str().unwrap_or("albums").into(), server: Server::read(&v["server"]) }
    }
    fn write(&self) {
        let mut v = json!({ "volume": self.volume, "crossfade": self.crossfade, "sort": self.sort, "down": self.down, "songSort": self.song_sort, "songDown": self.song_down, "motion": self.motion, "zoom": self.zoom, "palette": self.palette, "dock": self.dock, "had": self.had, "shuffle": self.shuffle, "sub": self.sub, "feedback": self.feedback, "feedbackRepo": self.feedback_repo, "feedbackToken": self.feedback_token, "server": self.server.as_ref().map(Server::json) });
        self.sound.write(&mut v);
        if let Err(e) = save(&Settings::file(), v.to_string().as_bytes()) { eprintln!("settings: {e}"); }
    }
}

/// A song at the server, as the decoder wants it.
struct Far(turbomusic_client::net::Stream);
impl std::io::Read for Far { fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> { self.0.read(b) } }
impl std::io::Seek for Far { fn seek(&mut self, to: std::io::SeekFrom) -> std::io::Result<u64> { self.0.seek(to) } }
impl symphonia::core::io::MediaSource for Far { fn is_seekable(&self) -> bool { true } fn byte_len(&self) -> Option<u64> { Some(self.0.len()) } }

struct Next { key: u64, state: State, source: Option<Source> }

pub struct App {
    pub lib: Arc<Library>, /** what the lists leave out, and what is out of the vault */ out: Out, rules: Vec<Rule>, pub ready: bool, pub status: String, /** the library is on its way for the first time */ pub reading: bool, pub notice: Option<(String, f64)>,
    pub set: Settings, saved: Settings, dirty_since: Option<f64>, pub keep: bool,
    /** the queue, by the rules every app has */ pub line: Lineup, seen: Option<Arc<Vec<lineups::Lineup>>>,
    marks: Marks, /** the library this follows, and how the thread that does is spoken to */ link: Arc<Reins>, /** a connection of our own to what is saved: `follow` holds the other */ store: Option<Store>, file: PathBuf, keeps: PathBuf, device: String, /** changes that wait for the server */ pub waiting: usize,
    pub player: Player, playing: u64, next: Option<Next>, /** the player could not get `next`: it is tried again when its turn comes */ later: bool, keys: u64, began: bool, pub over: bool, /** how far the song that plays has come; it goes on there after the server was away */ at: f64,
    /** this time the song is played, for the history */ play: Option<Play>, /** when it was last noted, and whether it was paused then */ noted: (f64, bool), /** plays the disk would not take yet */ unwritten: Vec<Record>,
    pub covers: Covers, pub updates: Updates, told: bool, client: Option<Client>,
    /// the other devices that use this server
    pub connect: Connect, turned: u64,
    of: u64, tx: Sender<(u64, News)>, rx: Receiver<(u64, News)>, wake: Wake,
    book: Book, dice: u64,
    /// goes up whenever the library changes
    pub version: u64, /** and whenever something is said about a song here */ pub marked: u64,
    past: Past, /** goes up whenever the listening history was read */ pub pasts: u64,
    /** the two songs Home asks about */ question: Question, /** a few seconds of one of them, with a player of its own: the queue and the history know nothing of it */ taste: Option<Taste>,
}
/// how much of a song is heard to compare it with another
const TASTE: f64 = 15.0;
struct Taste { player: Player, id: String, key: u64, /** where it began, once it is heard */ from: Option<f64>, to: f64 }

impl App {
    pub fn new(ctx: &egui::Context, keep: bool) -> App {
        let keeps = if keep { folder("XDG_DATA_HOME", ".local/share") } else { std::env::temp_dir().join(format!("{NAME}-{}", std::process::id())) };
        let device = if keep { marks::device(&keeps) } else { "nowhere".into() };
        let (set, kept) = if keep { Settings::read() } else { (Settings { server: None, ..Settings::read_defaults() }, 0) };
        let (tx, rx) = channel();
        let c = ctx.clone();
        let wake: Wake = Arc::new(move || c.request_repaint());
        let (w, u) = (wake.clone(), wake.clone());
        let updates = Updates::new(move || u());
        let player = Player::new(move || w());
        player.volume(loud(set.volume));
        player.sound(set.sound);
        let covers = Covers::new(ctx, folder("XDG_CACHE_HOME", ".cache").join("covers"));
        let dice = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64) | 1;
        let mut me = App { lib: Arc::new(Library::build(Tables::default())), out: Out::default(), rules: Vec::new(), ready: false, status: String::new(), reading: false, notice: None, saved: set.clone(), set, dirty_since: None, keep, line: Lineup::default(), seen: None, marks: Marks::default(), link: Arc::default(), store: None, file: PathBuf::new(), keeps, device, waiting: 0, player, playing: 0, next: None, later: false, keys: 0, began: false, over: true, at: 0.0, covers, updates, told: false, client: None, connect: Connect::default(), turned: 0, of: 0, tx, rx, book: Book::new(wake.clone()), wake, dice, version: 0, marked: 0, past: Past::default(), pasts: 0, question: Question::default(), taste: None, play: None, noted: (0.0, false), unwritten: Vec::new() };
        me.connect(me.set.server.clone());
        // what was taken over is ours from now on
        if keep && !Settings::file().exists() { me.set.write(); }
        if kept > 0 { me.say(format!("This app plays from your server. {} kept by the old one stay where they are", if kept == 1 { "The song".into() } else { format!("The {} songs", times::thousands(kept as usize)) })); }
        me
    }

    /// None: the demo library.
    pub fn connect(&mut self, server: Option<Server>) {
        self.note();
        (self.play, self.unwritten) = (None, Vec::new());
        self.of += 1;
        let me = self.of;
        self.link.stop.store(true, Relaxed);
        (self.link, self.store, self.waiting) = (Arc::default(), None, 0);
        self.player.stop();
        (self.line, self.seen, self.next, self.playing, self.over) = (Lineup::default(), None, None, 0, true);
        self.marks = Marks::default();
        self.question = Question::default();
        self.hush();
        self.client = server.clone().map(Client::new);
        self.connect = match &self.client { Some(c) if self.keep => Connect::start(c.clone(), &self.device, &computer(), "electron", self.wake.clone()), _ => Connect::default() };
        self.turned = 0;
        self.covers.client(self.client.clone());
        self.book.clear();
        (self.status, self.reading) = (String::new(), false);
        if me > 1 { times::again(); }
        self.ready = false;
        self.past = Past::default();
        self.set.server = server.clone();
        let Some(s) = server else {
            // the demo is kept like any other library, only not on the disk
            let mut kept = Store::memory();
            let all: Vec<_> = demo::records().iter().filter_map(sync::read).collect();
            if let Err(e) = kept.save(&all, 1).and_then(|_| kept.done()) { eprintln!("demo: {e}"); }
            self.store = Some(kept);
            return self.read_demo();
        };
        self.lib = Arc::new(Library::build(Tables::default())); self.out = Out::default(); self.version += 1;
        self.file = follow::file_for(&self.keeps, &s);
        plays::recover(&self.file, &self.device);
        let (reins, file, tx, wake) = (self.link.clone(), self.file.clone(), self.tx.clone(), self.wake.clone());
        let _ = std::thread::Builder::new().name("library".into()).stack_size(8 << 20).spawn(move || follow::follow(s, file, &reins, &|n| { let _ = tx.send((me, n)); wake(); }));
    }
    fn read_demo(&mut self) {
        if let Some((lib, rules)) = self.store.as_ref().and_then(follow::library) { let m = Matcher::of(&lib); self.take(lib, rules); if let Some(s) = &self.store { self.past = Past::read(s, &m, marks::ms() as f64); self.pasts += 1; } self.marks.arrived(self.link.made.load(Relaxed)); }
    }
    /// Reads everything from the server once more.
    pub fn read_again(&self) { self.link.again.store(true, Relaxed); }
    /// which library this is: another server is another one
    pub fn which(&self) -> u64 { self.of }
    fn take(&mut self, lib: Library, rules: Vec<Rule>) {
        let old = std::mem::replace(&mut self.lib, Arc::new(lib));
        // letting go of a large one takes a while
        let _ = std::thread::Builder::new().name("old library".into()).spawn(move || drop(old));
        self.rules = rules; self.out = Out::of(&self.lib, true); self.ready = true; self.version += 1;
        let lib = self.lib.clone();
        self.line.tidy(&lib); self.seen = None; }

    fn key(&mut self) -> u64 { self.keys += 1; self.keys }
pub fn say(&mut self, s: impl Into<String>) { self.notice = Some((s.into(), -1.0)); (self.wake)(); }

    pub fn can_play(&self, id: &str) -> bool { self.lib.track(id).is_some_and(|t| t.file.is_some()) }
    fn song(&mut self, id: &str) -> Option<Song> {
        let file = self.lib.track(id)?.file.clone()?;
        let client = self.client.clone();
        Some(Song { key: self.key(), open: Box::new(move || match client { Some(c) => Ok(Box::new(Far(c.stream(&file)?))), None => demo::song(&file) }) })
    }
    fn begin(&mut self, id: &str) { self.begin_at(id, 0.0); }
    fn begin_at(&mut self, id: &str, at: f64) {
        // the server was away in the middle of a song, and it goes on: that is still the same play
        let same = at > 0.0 && self.play.as_ref().is_some_and(|p| p.track == id && !p.written());
        if !same {
            // a play that was given up (back to the song before) does not come back at the next start
            if self.client.is_some() && self.unwritten.is_empty() { plays::forget(&self.file); }
            self.play = Some(Play::new(id, &self.line.source));
        }
        (self.next, self.seen) = (None, None);
        let Some(song) = self.song(id) else { return };
        (self.playing, self.began, self.over) = (song.key, false, false);
        self.at = at;
        self.player.play(song, at);
        self.prepare();
    }
    // ---- plays for the history (`plays.rs` in the client has the rules)
    fn hear(&mut self, h: &Heard, now: f64) {
        let Some(p) = &mut self.play else { return };
        p.at(h.pos, h.length);
        // often enough that little is lost when the app breaks off; `now` starts again with each window
        let paused = self.player.paused();
        if h.pos >= 1.0 && (now < self.noted.0 || now > self.noted.0 + 3.0 || paused != self.noted.1) { self.noted = (now, paused); self.note(); }
    }
    /// The play so far is kept for the next start, in case the song is never left.
    fn note(&self) { if self.client.is_some() && let Some(p) = &self.play { p.note(&self.file); } }
    /// The song that is on is left, or over. `skip`: somebody chose to. Going back to the song before is no play, as in the web app.
    fn left(&mut self, skip: bool) {
        let h = self.player.heard();
        let Some(p) = &mut self.play else { return };
        if h.key == self.playing && h.pos > 0.0 { p.at(h.pos, h.length); } else if let Some(at) = self.player.came(self.playing) { p.at(at, 0.0); }
        let Some(r) = p.left(skip, &self.device) else { return };
        self.unwritten.push(r);
        self.write_plays();
    }
    fn write_plays(&mut self) {
        if self.unwritten.is_empty() { return; }
        if self.store.is_none() { self.store = Store::open(&self.file).map_err(|e| eprintln!("history: {e}")).ok(); }
        let Some(store) = &mut self.store else { return };
        let made = &self.unwritten;
        match store.change(|_| Ok((made.clone(), ()))) {
            Ok(()) => { self.unwritten.clear(); if self.client.is_some() { plays::forget(&self.file); } self.link.now.store(true, Relaxed); }
            Err(e) => eprintln!("history: {e}"), // with the next one
        }
    }
    /// The app is closed.
    pub fn put_away(&mut self) { self.write_settings(); self.write_plays(); let h = self.player.heard(); if h.key != 0 && h.key == self.playing && h.pos > 0.0 && let Some(p) = &mut self.play { p.at(h.pos, h.length); } self.note(); }

    /// Works out what comes after this song and hands it to the player, so that it can follow without a gap.
    fn prepare(&mut self) {
        (self.seen, self.later) = (None, false);
        if self.over { return; }
        let (mut s, mut source) = (self.line.state.clone(), None);
        loop {
            let (n, carried) = queue::advance(&s, &self.rules, Some(source.as_ref().map_or(&self.line.source.kind, |c: &Source| &c.kind)));
            s = n;
            if carried.is_some() { source = carried; }
            match &s.current_id { None => { self.next = None; self.player.next(None); return; } Some(id) if self.can_play(id) => break, _ => {} }
        }
        let (Some(from), Some(to)) = (self.line.state.current_id.clone(), s.current_id.clone()) else { return };
        let f = queue::crossfade(&self.rules, &from, &to, self.set.crossfade, Some(&self.line.source.kind));
        let fade = Fade { seconds: f.seconds, shift: f.shift, fade_out: f.fade_out, fade_in: f.fade_in };
        // the same song as before: only its fade can have changed
        let kept = self.next.as_ref().filter(|n| n.state.current_id == s.current_id).map(|n| n.key);
        let Some(mut song) = self.song(&to) else { return };
        if let Some(k) = kept { song.key = k; }
        self.next = Some(Next { key: song.key, state: s, source });
        self.player.next(Some((song, fade)));
    }
    fn arrive(&mut self, n: Next) {
        self.left(false);
        self.line.history = queue::push_history(&self.line.history, self.line.state.current_id.as_deref(), 200);
        if let Some(s) = n.source { self.line.source = s; }
        self.line.state = n.state;
        (self.playing, self.began, self.at) = (n.key, true, 0.0);
        self.play = self.line.state.current_id.as_deref().map(|id| Play::new(id, &self.line.source));
        self.prepare();
    }

    /// Called often: follows what is heard. Answers what is heard now.
    pub fn tick(&mut self, now: f64) -> Heard {
        while let Ok(n) = self.rx.try_recv() {
            if n.0 != self.of { continue; }
            match n.1 {
                News::Library(lib, rules, made) => { self.take(*lib, rules); self.marks.arrived(made); self.prepare(); }
                News::Status(s, reading) => (self.status, self.reading) = (upper(&s), reading),
                News::Past(p) => { self.past = p; self.pasts += 1; }
                News::Waiting(n) => self.waiting = n,
            }
        }
        for (key, why) in self.player.failures() {
            if self.over { continue; }
            if net::for_all(&why) {
                // every other song would fail too: the queue stays as it is, and play tries this song again
                eprintln!("{why}");
                if key == self.playing { self.player.stop(); self.over = true; self.say(upper(net::plain(&why))); }
                else if self.next.as_ref().is_some_and(|n| n.key == key) { self.later = true; }
            }
            else if key == self.playing { let t = self.title(); self.say(format!("{t}: {why}")); self.skip(); }
            else if let Some(n) = self.next.take_if(|n| n.key == key) {
                let t = n.state.current_id.as_deref().and_then(|i| self.lib.track(i)).map_or(String::new(), |t| t.title.clone());
                self.say(format!("{t}: {why}"));
                // it is passed over: what follows it follows this one
                let cur = self.line.state.current_id.clone();
                if let Some(s) = n.source { self.line.source = s; }
                self.line.state = State { current_id: cur, ..n.state };
                self.prepare();
            }
        }
        self.tasted();
        let h = self.player.heard();
        if h.key != 0 && h.key == self.playing { self.began = true; }
        if h.key != 0 && h.key == self.playing && h.pos > 0.0 { self.at = h.pos; self.hear(&h, now); }
        if let Some(n) = self.next.take_if(|n| n.key == h.key) { self.arrive(n); }
        else if h.key == 0 && !h.loading && self.began && !self.over && self.later { self.left(false); self.skip(); }
        else if h.key == 0 && !h.loading && self.began && !self.over && self.next.is_none() { self.left(false); (self.over, self.at) = (true, 0.0); }
        if let Some(n) = &mut self.notice { if n.1 < 0.0 { n.1 = now; } }
        if self.notice.as_ref().is_some_and(|n| now - n.1 > 6.0) { self.notice = None; }
        if let (false, update::State::Ready(v)) = (self.told, self.updates.state()) { self.told = true; self.say(format!("TurboMusic {v} is ready: see Settings")); }
        self.keep_settings(now);
        self.devices();
        match self.connect.there(wall()) { Some(s) => Heard { key: u64::MAX, pos: s.position, length: s.duration, loading: false }, None => self.player.heard() }
    }
    /// Settings are written a moment after the last change, not at every step of a slider.
    fn keep_settings(&mut self, now: f64) {
        if self.set == self.saved { self.dirty_since = None; return; }
        if *self.dirty_since.get_or_insert(now) + 0.7 < now { self.write_settings(); }
    }
    pub fn write_settings(&mut self) { if self.keep && self.set != self.saved { self.set.write(); } self.saved = self.set.clone(); self.dirty_since = None; }
    pub fn unsaved(&self) -> bool { self.dirty_since.is_some() }

    /// The page of the web app at this address, in the browser: what this app cannot do yet.
    pub fn web(&mut self, at: &str) {
        let Some(s) = &self.set.server else { return };
        let ok = std::process::Command::new("xdg-open").arg(format!("{}{at}", s.url)).stdin(std::process::Stdio::null()).stdout(std::process::Stdio::null()).stderr(std::process::Stdio::null()).spawn();
        match ok { Ok(mut c) => { let _ = std::thread::Builder::new().name("browser".into()).spawn(move || c.wait()); } Err(_) => self.say("There is no browser to open it with") }
    }
    pub fn title(&self) -> String { self.current().map_or(String::new(), |t| t.title.clone()) }
    pub fn current(&self) -> Option<&turbomusic_core::library::Track> { self.lib.track(&self.shown_id()?) }
    /// The words of the song that plays, asked for when they are not here. None: on their way.
    pub fn words(&mut self, now: f64, h: &Heard) -> Option<Arc<Words>> {
        let lib = self.lib.clone();
        let t = lib.track(&self.shown_id()?)?;
        if self.client.is_none() { let w = demo::words(&t.id); if self.book.get(&t.id, now, || None).is_none() { self.book.put(&t.id, w, now); } }
        let client = self.client.clone();
        // the length helps to find the right recording: it is known a moment after the song starts
        let stopped = self.stopped();
        let known = stopped || h.length > 0.0 && (h.key == self.playing || self.connect.remote.is_some());
        self.book.get(&t.id, now, || known.then_some(client).flatten().map(|c| (c, lyrics::Song { id: t.id.clone(), artist: t.leads.first().map_or(t.artist_name.clone(), |l| l.name.clone()), title: t.title.clone(), album: t.album_title.clone(), seconds: if stopped { 0.0 } else { h.length } })))
    }
    pub fn playing(&self) -> bool { if self.connect.remote.is_some() { self.connect.there(wall()).is_some_and(|s| s.playing) } else { self.plays_here() } }
    fn plays_here(&self) -> bool { !self.over && !self.player.paused() }
    /// Nothing is on: there is no place in a song to show.
    pub fn stopped(&self) -> bool { self.connect.remote.is_none() && self.over }
    /// The song the player shows: the one on here, or on the device this one is the remote of.
    pub fn shown_id(&self) -> Option<String> { if self.connect.remote.is_some() { self.connect.there(wall())?.track_id } else { self.line.state.current_id.clone() } }
    pub fn position(&self) -> f64 { if self.connect.remote.is_some() { self.connect.there(wall()).map_or(0.0, |s| s.position) } else { self.player.heard().pos } }
    /// How many songs are left of the list that plays.
    pub fn rest(&self) -> usize { if self.connect.remote.is_some() { self.connect.there(wall()).map_or(0, |s| s.queue.active.len()) } else { self.line.state.active.len() } }
    /// How loud it is where the sound is.
    pub fn loudness(&self) -> f32 { if self.connect.remote.is_some() { self.connect.there(wall()).map_or(self.set.volume, |s| s.volume as f32) } else { self.set.volume } }

    // ---- playing on another device (`connect.rs` in the client has the rules)
    fn here(&self) -> Option<Snapshot> { self.line.state.current_id.as_ref()?; Some(Snapshot::of(&self.line, &self.lib, self.plays_here(), self.set.volume as f64, self.at, self.player.heard().length)) }
    /// While another device is controlled, a change to the queue is made to what that one plays and handed back to it. `change` answers whether it plays
    /// after it and from where, None when nothing changed. False: this is no remote.
    fn over_there(&mut self, change: impl FnOnce(&mut Lineup, bool) -> Option<(bool, f64)>) -> bool {
        if self.connect.remote.is_none() { return false; }
        let now = wall();
        let there = self.connect.there(now);
        let (playing, volume) = there.as_ref().map_or((false, self.set.volume as f64), |s| (s.playing, s.volume));
        let mut line = there.map_or_else(Lineup::default, |s| s.lineup());
        if let Some((playing, at)) = change(&mut line, playing) {
            let snapshot = Box::new(Snapshot::of(&line, &self.lib, playing, volume, at, 0.0));
            self.connect.tell(Command::Transfer { snapshot }, now);
            self.seen = None;
        }
        true
    }
    /// Goes on here with what another device had.
    fn restore(&mut self, s: Snapshot) {
        self.left(true);
        self.line = s.lineup();
        self.volume_here(s.volume as f32);
        (self.seen, self.next) = (None, None);
        let Some(id) = self.line.state.current_id.clone() else { self.player.stop(); (self.over, self.at) = (true, 0.0); return };
        if !self.can_play(&id) { self.player.stop(); self.over = true; return self.say("There is no sound file for this"); }
        self.begin_at(&id, s.position);
        if !s.playing { self.player.pause(true); }
    }
    /// A line of the menu of devices.
    pub fn on_device(&mut self, deed: Deed, id: &str) {
        let here = self.here();
        match self.connect.press(deed, id, here, wall()) {
            Then::Pause => {
                self.player.pause(true);
                // a song that was handed over is counted where it goes on, not here as well
                if deed == Deed::SendThere && self.play.take().is_some() && self.client.is_some() && self.unwritten.is_empty() { plays::forget(&self.file); }
            }
            Then::Restore(s) => self.restore(*s),
            Then::Nothing => {}
        }
        self.seen = None;
    }
    /// Does what another device asks for, and tells the others what happens here.
    fn devices(&mut self) {
        let orders = self.connect.poll(wall());
        if !orders.is_empty() {
            // meant for this device, also while it controls another one
            let remote = self.connect.remote.take();
            for c in orders {
                match c {
                    Command::Play => if !self.plays_here() { self.toggle() },
                    Command::Pause => if self.plays_here() { self.toggle() },
                    Command::Toggle => self.toggle(),
                    Command::Next => self.skip(),
                    Command::Prev => self.back(),
                    Command::Seek { time } => self.seek(time),
                    Command::Volume { value } => self.volume(value.clamp(0.0, 1.0) as f32),
                    Command::Enqueue { track, at, label } => self.enqueue(&[track], label.as_deref(), at == "next", false),
                    Command::Transfer { snapshot } => self.restore(*snapshot),
                    Command::Report => self.connect.again(),
                }
            }
            self.connect.remote = remote;
        }
        if self.turned != self.connect.turn { (self.turned, self.seen) = (self.connect.turn, None); }
        if self.connect.live { let here = self.here(); self.connect.report(wall(), here.as_ref()); }
    }

    // ---- what the buttons do
    pub fn play_list(&mut self, list: &[String], at: Option<&str>, source: Source, shuffled: bool) {
        let (lib, rules) = (self.lib.clone(), self.rules.clone());
        let mut dice = self.dice;
        let mut chance = || roll(&mut dice);
        if self.over_there(|line, _| line.play(&lib, &rules, list, at, source.clone(), false, if shuffled { Some(&mut chance) } else { None }).then_some((true, 0.0))) { self.dice = dice; return; }
        let ok = self.line.play(&lib, &rules, list, at, source, false, if shuffled { Some(&mut chance) } else { None });
        self.dice = dice;
        if !ok { return self.say("None of these songs has a sound file"); }
        self.left(true);
        if let Some(id) = self.line.state.current_id.clone() { self.begin(&id); }
    }
    /// The core's words for things: what stands under an album or a song.
    pub fn tells(&self) -> Shown<'_> { Shown { lib: &self.lib, out: &self.out, kept: &|_| false } }
    /// Whether what was heard has been read. A library with nothing in it has nothing to read.
    pub fn heard_known(&self) -> bool { self.past.known || self.lib.albums.is_empty() }
    /// What Home shows, as the core has it.
    pub fn home(&mut self) -> Vec<Section> {
        let plays = self.store.as_ref().map(|s| s.plays(300)).or_else(|| Store::open(&self.file).ok().map(|s| s.plays(300))).unwrap_or_default();
        let now = marks::ms() as f64;
        // what was heard is known a moment after the library
        let (mut q, mut dice) = (std::mem::take(&mut self.question), self.dice);
        let pair = if self.past.known { q.pair(&self.tells(), |i| self.past.last(i, &plays).is_some(), &mut || roll(&mut dice)) } else { None };
        (self.question, self.dice) = (q, dice);
        home::home(&self.tells(), &home::Around { plays: &plays, here: self.line.state.current_id.as_deref(), settled: self.ready && !self.reading, past: &self.past, now, today: past::here(now), pair: pair.as_ref() }, DESKTOP.layout.home)
    }
    // ---- which one is better
    /// Goes up when Home asks about two other songs.
    pub fn asked(&self) -> u64 { self.question.turn }
    pub fn another(&mut self) { self.hush(); self.question.next(); }
    pub fn vote(&mut self, a: &str, b: &str, winner: Option<&str>) { self.hush(); if self.change(|m, s, made, me| m.vote(s, made, me, a, b, winner)).is_some() { self.question.next(); } }
    /// A few seconds from the middle of a song: once to hear them, once more to stop. The music is paused for it and stays so.
    pub fn listen(&mut self, id: &str) {
        let again = self.taste.as_ref().is_some_and(|t| t.id == id);
        self.hush();
        if again { return; }
        let Some(song) = self.song(id) else { return };
        if self.plays_here() { self.player.pause(true); }
        let w = self.wake.clone();
        let player = Player::new(move || w());
        player.volume(loud(self.set.volume));
        player.sound(self.set.sound);
        let key = song.key;
        player.play(song, -TASTE);
        self.taste = Some(Taste { player, id: id.into(), key, from: None, to: 0.0 });
    }
    pub fn hush(&mut self) { if let Some(t) = self.taste.take() { t.player.stop(); } }
    /// The song that is being tried, and how much of it was heard, 0 to 1. None: it is on its way.
    pub fn trying(&self) -> Option<(&str, Option<f32>)> { self.taste.as_ref().map(|t| (t.id.as_str(), t.from.map(|f| (((t.to - f) / TASTE) as f32).clamp(0.0, 1.0)))) }
    fn tasted(&mut self) {
        // the music goes on: then this stops
        if self.plays_here() { return self.hush(); }
        let Some(t) = &mut self.taste else { return };
        let (h, wrong) = (t.player.heard(), !t.player.failures().is_empty());
        if h.key == t.key { t.from.get_or_insert(h.pos); t.to = h.pos; }
        if wrong { self.say("This song cannot be heard right now"); }
        if wrong || self.taste.as_ref().is_some_and(|t| t.from.is_some_and(|f| h.key != t.key || t.to - f >= TASTE)) { self.hush(); }
    }

    /// Goes on with a song that was left in the middle. Its album goes on from there.
    pub fn resume(&mut self, id: &str, at: f64) {
        let (lib, rules) = (self.lib.clone(), self.rules.clone());
        let Some(t) = lib.track(id) else { return };
        let (kind, of) = t.album_id.as_deref().map_or(("song", id), |a| ("album", a));
        let ids = lib.album(of).filter(|_| kind == "album").map_or_else(|| vec![id.to_owned()], |a| a.track_ids.clone());
        let source = pages::source_of(&lib, kind, of, None);
        if self.over_there(|line, _| line.play(&lib, &rules, &ids, Some(id), source.clone(), false, None).then_some((true, at))) { return; }
        if !self.line.play(&lib, &rules, &ids, Some(id), source, false, None) { return self.say("There is no sound file for this"); }
        self.left(true);
        self.begin_at(id, at);
    }
    pub fn play_album(&mut self, album: &str, at: Option<&str>, shuffled: bool) { if let Some(a) = self.lib.clone().album(album) { self.play_list(&a.track_ids, at, Source { kind: "album".into(), id: Some(album.into()) }, shuffled); } }
    /// `from`: what they come from, "Album: X". None: each from its own album.
    /// `mixed`: in a new order first, with the rules that keep songs together.
    pub fn enqueue(&mut self, ids: &[String], from: Option<&str>, first: bool, mixed: bool) {
        let mut dice = self.dice;
        let other = mixed.then(|| turbomusic_core::queue::shuffle(ids, &self.rules, || roll(&mut dice)));
        self.dice = dice;
        let ids = other.as_deref().unwrap_or(ids);
        if !ids.iter().any(|i| self.can_play(i)) { return self.say("There is no sound file for this"); }
        if self.connect.remote.is_some() {
            let now = wall();
            // each goes to the front of the queue there, so the last goes first
            let mut order: Vec<&String> = ids.iter().filter(|i| self.can_play(i)).collect();
            if first { order.reverse(); }
            for id in order { self.connect.tell(Command::Enqueue { track: id.clone(), at: if first { "next" } else { "last" }.into(), label: from.map(str::to_owned) }, now); }
            return self.say(format!("{} on {}", if first { "Plays next" } else { "Plays last" }, self.connect.there_name().unwrap_or("the other device")));
        }
        let (lib, rules) = (self.lib.clone(), self.rules.clone());
        let woke = if first { self.line.next(&lib, &rules, ids, from) } else { self.line.last(&lib, &rules, ids, from) };
        if woke { if let Some(id) = self.line.state.current_id.clone() { self.begin(&id); } } else { self.say(if first { "Plays next" } else { "Plays last" }); self.prepare(); }
    }
    pub fn toggle(&mut self) {
        if self.connect.tell(Command::Toggle, wall()) { return; }
        // it was handed over and taken up again: a new play from here on
        if !self.over && self.play.is_none() { self.play = self.line.state.current_id.as_deref().map(|id| Play::new(id, &self.line.source)); }
        if self.over { let at = std::mem::take(&mut self.at); if let Some(id) = self.line.state.current_id.clone() { self.begin_at(&id, at); } return; }
        let p = !self.player.paused();
        self.player.pause(p);
    }
    /// Next: at once, without the fade.
    pub fn skip(&mut self) {
        if self.connect.tell(Command::Next, wall()) { return; }
        self.left(true);
        let Some(n) = self.next.take() else { self.player.stop(); (self.over, self.at) = (true, 0.0); return };
        let id = n.state.current_id.clone();
        self.line.history = queue::push_history(&self.line.history, self.line.state.current_id.as_deref(), 200);
        if let Some(s) = n.source { self.line.source = s; }
        self.line.state = n.state;
        if let Some(id) = id { self.begin(&id); }
    }
    pub fn back(&mut self) {
        if self.connect.tell(Command::Prev, wall()) { return; }
        if !self.over && self.player.heard().pos > 3.0 { return self.player.seek(0.0); }
        let kind = self.line.source.kind.clone();
        match queue::back(&self.line.state, &self.line.history, &self.rules, Some(&kind)) { Some((s, h)) => { (self.line.state, self.line.history) = (s, h); if let Some(id) = self.line.state.current_id.clone() { self.begin(&id); } } None => if !self.over && self.player.heard().pos >= 1.0 { self.player.seek(0.0); } else { self.close_queue(); } }
    }
    /// Back at the very start, with nothing before: nothing plays and the playbar goes. Not a play for the history.
    fn close_queue(&mut self) {
        self.player.stop();
        if self.client.is_some() && self.unwritten.is_empty() { plays::forget(&self.file); }
        (self.play, self.line, self.seen, self.next, self.playing, self.over) = (None, Lineup::default(), None, None, 0, true);
    }
    pub fn seek(&mut self, at: f64) { if self.connect.tell(Command::Seek { time: at.max(0.0) }, wall()) { return; } if !self.over { self.player.seek(at.max(0.0)); } }
    pub fn volume(&mut self, v: f32) { if !self.connect.tell(Command::Volume { value: v as f64 }, wall()) { self.volume_here(v); } }
    fn volume_here(&mut self, v: f32) { self.set.volume = v; self.player.volume(loud(v)); if let Some(t) = &self.taste { t.player.volume(loud(v)); } }
    pub fn sound(&mut self, s: Sound) { self.set.sound = s; self.player.sound(s); }
    pub fn crossfade(&mut self, s: f64) { self.set.crossfade = s; self.prepare(); }

    // ---- the queue
    /// Every lineup, in the order they play.
    pub fn lineups(&mut self) -> Arc<Vec<lineups::Lineup>> {
        let (line, lib, connect) = (&self.line, &self.lib, &self.connect);
        self.seen.get_or_insert_with(|| Arc::new(match connect.remote { Some(_) => connect.there(wall()).map(|s| s.lineup().lineups(lib)).unwrap_or_default(), None => line.lineups(lib) })).clone()
    }
    /// `to` counts without the song itself.
    pub fn shift(&mut self, from: (Part, usize), to: (Part, usize)) { let lib = self.lib.clone(); if self.over_there(|l, on| { l.shift(&lib, from, to); Some((on, l.at)) }) { return; } self.line.shift(&lib, from, to); self.prepare(); }
    pub fn clear(&mut self, p: Part, from: usize, count: usize) { if self.over_there(|l, on| { l.clear(p, from, count); Some((on, l.at)) }) { return; } self.line.clear(p, from, count); self.prepare(); }
    pub fn jump(&mut self, p: Part, i: usize) { let rules = self.rules.clone(); if self.over_there(|l, _| l.jump(&rules, p, i).then_some((true, 0.0))) { return; } if self.line.jump(&rules, p, i) && let Some(id) = self.line.state.current_id.clone() { self.left(true); self.begin(&id); } }
    pub fn mix(&mut self, p: Part, from: usize, count: usize) { let (rules, mut dice) = (self.rules.clone(), self.dice); if self.over_there(|l, on| { l.mix(&rules, p, from, count, &mut || roll(&mut dice)); Some((on, l.at)) }) { self.dice = dice; return; } self.line.mix(&rules, p, from, count, &mut || roll(&mut dice)); self.dice = dice; self.prepare(); }

    /// What the core says of the player of this song: its keys, their words and what they do.
    pub fn described(&self, id: &str) -> Option<described::Player> { Some(described::player(&self.lib, self.lib.track(id)?, &self.mark(id), &DESKTOP)) }
    /// Does what a key of the player asks for.
    pub fn press(&mut self, key: &described::Key) {
        let id = key.act.of["id"].as_str().unwrap_or("").to_owned();
        match key.act.act {
            Deed::Previous => self.back(), Deed::Toggle => self.toggle(), Deed::Next => self.skip(),
            Deed::ThumbUp => self.thumb(&id, true), Deed::ThumbDown => self.thumb(&id, false),
            Deed::Remember => self.remember(&id, 1), Deed::Forget => self.remember(&id, -1),
            _ => {}
        }
    }

    // ---- thumbs and memories
    pub fn mark(&self, id: &str) -> Mark { self.marks.of(id) }
    pub fn memories(&self, id: &str) -> i64 { (self.lib.track(id).map_or(0.0, |t| t.memories()) as i64 + self.mark(id).memories as i64).max(0) }
    pub fn thumb(&mut self, id: &str, up: bool) { self.change(|m, s, made, me| m.thumb(s, made, me, id, up)); }
    pub fn remember(&mut self, id: &str, by: i32) { self.change(|m, s, made, me| m.remember(s, made, me, id, by > 0)); }
    /// The last thumb or memory given here is taken back.
    pub fn undo(&mut self) {
        match self.change(|m, s, made, me| m.undo(s, made, me)).flatten() {
            Some(Undone::Mark(id)) => { let t = self.lib.track(&id).map_or(String::new(), |t| t.title.clone()); self.say(format!("Taken back: {t}")); }
            // it is asked again
            Some(Undone::Vote(a, b)) => { self.hush(); self.question.again(&a, &b); self.say("Taken back: your answer"); }
            None => {}
        }
    }
    /// Saved at once on this computer, sent to the server a moment later; the ratings follow when it stays quiet.
    fn change<T>(&mut self, f: impl FnOnce(&mut Marks, &mut Store, &std::sync::atomic::AtomicU64, &str) -> Result<T, String>) -> Option<T> {
        if self.store.is_none() { self.store = Store::open(&self.file).map_err(|e| eprintln!("saving: {e}")).ok(); }
        let Some(store) = &mut self.store else { self.say("It could not be saved on this computer. Is the disk full?"); return None };
        match f(&mut self.marks, store, &self.link.made, &self.device) {
            Ok(x) => { self.marked += 1; if self.client.is_none() { self.read_demo(); } self.link.now.store(true, Relaxed); (self.wake)(); Some(x) }
            Err(e) => { self.say(e); None }
        }
    }

    // ---- lists
    /// The albums to show, best answer of the core for these words, and the songs that match (none without words).
    pub fn songs(&self, words: &str) -> Vec<String> {
        let lib = &self.lib;
        let some: Vec<_> = if words.trim().is_empty() { lib.tracks().collect() } else { filters::search(lib, words, &[]).tracks.unwrap_or_default().iter().filter_map(|i| lib.track(i)).collect() };
        let some: Vec<_> = some.into_iter().filter(|t| !self.out.tracks.contains(&t.id)).collect();
        let ids = |v: Vec<&turbomusic_core::library::Track>| v.iter().map(|t| t.id.clone()).collect();
        sort::tracks(lib, some.clone(), &self.set.song_sort, self.set.song_down, &|_| 0.0).map(ids).unwrap_or_else(|| ids(some))
    }
    pub fn shown(&self, words: &str) -> (Vec<String>, Vec<String>) {
        let lib = &self.lib;
        let (albums, songs) = if words.trim().is_empty() { (lib.albums.iter().filter(|a| !self.out.albums.contains(&a.id)).collect(), Vec::new()) } else {
            let f = filters::search(lib, words, &[]);
            (f.albums.unwrap_or_default().iter().filter_map(|i| lib.album(i)).filter(|a| !self.out.albums.contains(&a.id)).collect::<Vec<_>>(), f.tracks.unwrap_or_default().into_iter().filter(|i| !self.out.tracks.contains(i)).take(40).collect())
        };
        let ids = |v: Vec<&turbomusic_core::library::Album>| v.iter().map(|a| a.id.clone()).collect();
        (sort::albums(lib, albums.clone(), &self.set.sort, self.set.down).map(ids).unwrap_or_else(|| ids(albums)), songs)
    }
}
impl Settings { fn read_defaults() -> Settings { Settings { feedback: false, feedback_repo: String::new(), feedback_token: String::new(), volume: 0.8, crossfade: 0.0, shuffle: false, sound: Default::default(), sort: "released".into(), down: true, song_sort: "rating".into(), song_down: true, motion: "desktop".into(), zoom: 1.0, palette: "purple".into(), dock: dock(), had: HAD, sub: "albums".into(), server: None } } }
fn wall() -> f64 { marks::ms() as f64 / 1000.0 }
/// What the other devices call this one.
fn computer() -> String { std::fs::read_to_string("/proc/sys/kernel/hostname").ok().map(|n| n.trim().to_owned()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Computer".into()) }
/// What the client says starts in small letters; on the screen it is a sentence.
fn upper(s: &str) -> String { let mut c = s.chars(); c.next().map_or_else(String::new, |f| f.to_uppercase().collect::<String>() + c.as_str()) }
/// 1: Home is there
const HAD: u64 = 1;
fn dock() -> Vec<String> { ["home", "library", "settings"].map(String::from).into() }
fn roll(dice: &mut u64) -> f64 { *dice ^= *dice << 13; *dice ^= *dice >> 7; *dice ^= *dice << 17; (*dice >> 11) as f64 / (1u64 << 53) as f64 }
/// a slider's middle sounds half as loud
fn loud(v: f32) -> f32 { v * v }

/// "2026-03-01" as people read it: 1 Mar 2026. A year or a month alone stays that.
pub fn day(s: &str) -> String {
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut p = s.get(..10).unwrap_or(s).split(['-', '/']);
    let (y, m, d) = (p.next().unwrap_or(""), p.next().and_then(|m| m.parse::<usize>().ok()).and_then(|m| M.get(m.wrapping_sub(1))), p.next().and_then(|d| d.parse::<u32>().ok()));
    match (m, d) { (Some(m), Some(d)) => format!("{d} {m} {y}"), (Some(m), None) => format!("{m} {y}"), _ => y.into() }
}
pub fn clock(s: f64) -> String { let s = s.max(0.0) as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;
    fn app() -> App { App::new(&egui::Context::default(), false) }
    fn wait(a: &mut App, s: f64, ok: impl Fn(&App, &Heard) -> bool) -> Heard {
        let t = std::time::Instant::now();
        loop { let h = a.tick(t.elapsed().as_secs_f64()); if ok(a, &h) { return h; } assert!(t.elapsed().as_secs_f64() < s, "waited too long: {h:?}"); std::thread::sleep(Duration::from_millis(10)); }
    }
    #[test] fn what_the_old_app_leaves() {
        let v = json!({ "v": 1, "server": { "url": "https://x", "token": "t", "access": ["a", "b"] }, "palette": "red", "zoom": 0.8, "volume": 0.5, "crossfade": 4, "bands": [3, 2.5], "kept": 12 });
        let s = Settings::of(&v);
        assert_eq!(s.server, Some(Server { url: "https://x".into(), token: "t".into(), access: Some(("a".into(), "b".into())) }));
        assert_eq!((s.palette.as_str(), s.zoom, s.volume, s.crossfade, s.sound.bands[0], s.sound.bands[1], s.sound.bands[9]), ("red", 0.8, 0.5, 4.0, 3.0, 2.5, 0.0));
        assert!(Settings::of(&Value::Null).server.is_none());
    }
    #[test] fn dates_and_times() { assert_eq!(day("2026-03-01"), "1 Mar 2026"); assert_eq!(day("2026"), "2026"); assert_eq!(clock(75.4), "1:15"); assert_eq!(clock(3725.0), "1:02:05"); }
    #[test] fn songs_follow_each_other() {
        let mut a = app();
        a.play_album("album-0", Some("demo-0-4"), false);
        wait(&mut a, 5.0, |a, h| h.key != 0 && a.line.state.current_id.as_deref() == Some("demo-0-4"));
        a.seek(11.0);
        wait(&mut a, 6.0, |a, h| a.line.state.current_id.as_deref() == Some("demo-0-5") && h.pos > 0.1);
        a.back(); // less than 3 s in: the song before
        wait(&mut a, 5.0, |a, h| a.line.state.current_id.as_deref() == Some("demo-0-4") && h.key == a.playing);
        a.skip();
        wait(&mut a, 5.0, |a, h| a.line.state.current_id.as_deref() == Some("demo-0-5") && h.key == a.playing);
        a.seek(11.5);
        wait(&mut a, 6.0, |a, _| a.over);
        a.toggle();
        wait(&mut a, 5.0, |a, h| !a.over && h.key == a.playing);
    }
    fn plays(a: &App) -> Vec<(String, f64, bool)> { a.store.as_ref().map_or(Vec::new(), |s| { let mut p: Vec<_> = s.to_send(99).into_iter().filter(|r| r.1["table"] == "playbackLogs").map(|r| { let d = &r.1["data"]; (d["trackId"].as_str().unwrap().to_string(), d["duration"].as_f64().unwrap().round(), d["isSkip"] == true) }).collect(); p.dedup(); p }) }
    #[test] fn every_song_that_was_heard_is_one_play() {
        let mut a = app();
        let on = |id: &'static str, s: f64| move |a: &App, h: &Heard| a.line.state.current_id.as_deref() == Some(id) && h.key == a.playing && h.pos > s;
        let p = |id: &str, s: f64, skip| (id.to_string(), s, skip);
        a.play_album("album-0", Some("demo-0-3"), false);
        wait(&mut a, 5.0, on("demo-0-3", 0.1));
        a.skip(); // too short to count
        wait(&mut a, 5.0, on("demo-0-4", 0.1));
        let long = a.player.heard().length;
        a.seek(long - 1.0);
        wait(&mut a, 6.0, on("demo-0-5", 0.1)); // it went on by itself
        assert_eq!(plays(&a), [p("demo-0-4", long.round(), false)]);
        a.seek(5.0);
        wait(&mut a, 5.0, on("demo-0-5", 5.1));
        a.toggle(); a.toggle(); // a pause is not another play
        a.play_album("album-2", None, false);
        assert_eq!(plays(&a)[1..], [p("demo-0-5", 5.0, true)]);
        wait(&mut a, 5.0, on("demo-2-0", 1.2));
        a.back(); // back to the song before: no play, as in the web app
        wait(&mut a, 5.0, on("demo-0-5", 0.1));
        assert_eq!(plays(&a).len(), 2);
        // the last song ends, and pressing next after it changes nothing
        a.line.state.active.clear(); a.line.state.user.clear(); a.prepare();
        let long = a.player.heard().length;
        a.seek(long - 1.0);
        wait(&mut a, 6.0, |a, _| a.over);
        a.skip();
        assert_eq!(plays(&a)[2..], [p("demo-0-5", long.round(), false)]);
    }
    #[test] fn previous_at_the_start_of_the_first_song_puts_the_playbar_away() {
        let mut a = app();
        a.play_album("album-2", None, false);
        wait(&mut a, 5.0, |a, h| h.key == a.playing);
        a.back();
        assert!(a.current().is_none() && !a.playing());
    }
    #[test] fn a_song_that_goes_on_after_the_server_was_away_is_one_play() {
        let mut a = app();
        a.play_album("album-2", None, false);
        a.seek(3.0);
        wait(&mut a, 5.0, |a, h| h.key == a.playing && h.pos > 3.1);
        a.player.stop(); a.over = true; // as `tick` does it when the server is gone
        a.toggle();
        wait(&mut a, 5.0, |a, h| h.key == a.playing && h.pos > 3.2);
        a.skip();
        assert_eq!(plays(&a), [("demo-2-0".to_string(), 3.0, true)]);
    }
    #[test] fn the_queue() {
        let mut a = app();
        a.play_album("album-2", None, false);
        a.enqueue(&["demo-3-0".into()], None, true, false);
        a.enqueue(&["demo-4-0".into()], None, false, false);
        assert_eq!(a.line.state.user, ["demo-3-0"]);
        a.shift((Part::List, 0), (Part::List, 2));
        assert_eq!(a.line.state.active, ["demo-2-2", "demo-2-3", "demo-2-1", "demo-2-4"]);
        a.shift((Part::List, 2), (Part::User, 0));
        assert_eq!(a.line.state.user, ["demo-2-1", "demo-3-0"]);
        a.jump(Part::List, 1);
        assert_eq!((a.line.state.current_id.as_deref(), a.line.state.active.len()), (Some("demo-2-3"), 1));
        a.play_album("album-5", None, true);
        assert_eq!(a.line.state.user, ["demo-2-1", "demo-3-0"]);
        assert_eq!(a.line.state.active.len(), 3);
    }
    #[test] fn a_server_that_is_away_leaves_the_queue_alone() {
        let mut a = app();
        a.client = Some(Client::new(Server { url: "http://127.0.0.1:1".into(), token: "t".into(), access: None }));
        a.play_album("album-2", None, false);
        wait(&mut a, 5.0, |a, _| a.over);
        assert_eq!((a.line.state.current_id.as_deref(), a.line.state.active.len()), (Some("demo-2-0"), 4));
        assert_eq!(a.notice.as_ref().map(|n| n.0.as_str()), Some("The server cannot be reached"));
        // back again: the same song, then the rest
        a.client = None;
        a.at = 9.0;
        a.toggle();
        wait(&mut a, 5.0, |a, h| h.key == a.playing && h.pos >= 9.0);
        // away while a song plays: what comes next waits for its turn
        a.client = Some(Client::new(Server { url: "http://127.0.0.1:1".into(), token: "t".into(), access: None }));
        a.next = None; a.player.next(None);
        a.prepare();
        let long = a.player.heard().length;
        a.seek(long - 5.0);
        wait(&mut a, 5.0, |a, _| a.later);
        assert_eq!(a.line.state.active.len(), 4);
        a.client = None;
        wait(&mut a, 9.0, |a, h| a.line.state.current_id.as_deref() == Some("demo-2-1") && h.key == a.playing);
    }
    #[test] fn thumbs_and_memories_in_the_demo() {
        let mut a = app();
        let id = "demo-0-0";
        let (votes, memories) = (a.lib.track(id).unwrap().comparisons, a.memories(id));
        a.thumb(id, true); a.remember(id, 1); a.remember(id, 1);
        assert_eq!((a.lib.track(id).unwrap().comparisons, a.mark(id).thumbs, a.mark(id).last, a.memories(id)), (votes + 1, 0, 1, memories + 2));
        for _ in 0..3 { a.undo(); }
        assert_eq!((a.lib.track(id).unwrap().comparisons, a.mark(id).last, a.memories(id)), (votes, 0, memories));
    }
    #[test] fn search_and_order() {
        let a = app();
        let (all, songs) = a.shown("");
        assert_eq!((all.len(), songs.len(), all[0].as_str()), (14, 0, "album-0"));
        let (some, songs) = a.shown("harb");
        assert_eq!((some, songs.len()), (vec!["album-2".to_string()], 5));
        assert_eq!((a.songs("").len(), a.songs("glasshouse").len()), (51, 3));
    }
}
