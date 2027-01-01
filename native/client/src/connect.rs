//! Play on a device: every app that is open and has a server shows up for the others, and one can be moved to, sent to, or used from another. The server only
//! relays; the audio plays on one device. The rules are the web app's (`lib/connect.ts`) and the wire format is the server's (`core/connect.ts`).
//! An app owns the player: it asks for what arrived, does what it is told, and says what it is doing. Everything else is decided here, for every platform.

use crate::lineup::Lineup;
use crate::menus::{Deed, Icon};
use crate::net::Client;
use crate::player::{Key, key};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::io::BufRead;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;
use turbomusic_core::library::Library;
use turbomusic_core::queue::{Source, State};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta { pub title: String, pub artist: String, pub album: String, pub cover: Option<String> }

/// What a device is doing, and all another one needs to go on with it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Snapshot {
    pub track_id: Option<String>,
    pub queue: State,
    pub source: Source,
    #[serde(default)] pub history: Vec<String>,
    #[serde(default)] pub position: f64,
    #[serde(default)] pub duration: f64,
    #[serde(default)] pub playing: bool,
    #[serde(default)] pub volume: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")] pub meta: Option<Meta>,
    #[serde(default)] pub labels: BTreeMap<String, String>,
}

impl Snapshot {
    /// This device's queue as it stands. `at` and `length` of the song that is on, in seconds.
    pub fn of(line: &Lineup, lib: &Library, playing: bool, volume: f64, at: f64, length: f64) -> Snapshot {
        let track = line.current().and_then(|i| lib.track(i));
        let from = line.history.len().saturating_sub(50);
        Snapshot {
            track_id: line.current().map(str::to_owned), queue: line.state.clone(), source: line.source.clone(), history: line.history[from..].to_vec(),
            position: at.max(0.0), duration: length.max(0.0), playing, volume, labels: line.labels.clone(),
            meta: track.map(|t| Meta { title: t.title.clone(), artist: t.artist_name.clone(), album: t.album_title.clone().unwrap_or_default(), cover: t.cover.clone() }),
        }
    }
    /// The queue of another device, to show it or to go on with it here.
    pub fn lineup(&self) -> Lineup {
        let mut state = self.queue.clone();
        state.current_id = self.track_id.clone().or(state.current_id);
        Lineup { state, source: self.source.clone(), labels: self.labels.clone(), history: self.history.clone(), at: self.position, when: 0.0, length: self.duration }
    }
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Device { pub id: String, pub name: String, #[serde(default)] pub state: Option<Snapshot>, #[serde(default)] pub updated_at: f64 }

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum Command {
    Play, Pause, Toggle, Next, Prev, Report,
    Seek { time: f64 },
    Volume { value: f64 },
    Enqueue { #[serde(rename = "trackId")] track: String, /** "next" or "last" */ #[serde(rename = "where")] at: String, #[serde(default, skip_serializing_if = "Option::is_none")] label: Option<String> },
    Transfer { snapshot: Box<Snapshot> },
}

/// What arrives. A device or a command that this app cannot read is passed over.
#[derive(Debug)]
pub enum Event { Devices(Vec<Device>), Command(Command), /** the stream is open, or gone */ Live(bool) }

pub fn read(data: &str) -> Option<Event> {
    let v: Value = serde_json::from_str(data).ok()?;
    match v["type"].as_str()? {
        "devices" => Some(Event::Devices(v["devices"].as_array()?.iter().filter_map(|d| serde_json::from_value(d.clone()).ok()).collect())),
        "command" => serde_json::from_value(v["command"].clone()).ok().map(Event::Command),
        _ => None,
    }
}

enum Out { State(Value), Command(String, Command) }
enum In { Event(Event), Gone(String) }

/// The two threads that talk to the server. They end once the app lets go of this.
struct Link { out: Sender<Out>, in_: Receiver<In>, stop: Arc<AtomicBool> }
impl Drop for Link { fn drop(&mut self) { self.stop.store(true, Relaxed); } }

impl Link {
    fn new(client: Client, id: &str, name: &str, kind: &str, wake: Arc<dyn Fn() + Send + Sync>) -> Link {
        let (out, rx) = channel::<Out>();
        let (tx, in_) = channel::<In>();
        let stop = Arc::new(AtomicBool::new(false));
        let (c, t, s, w, device, called, kind) = (client.clone(), tx.clone(), stop.clone(), wake.clone(), id.to_owned(), name.to_owned(), kind.to_owned());
        let _ = std::thread::Builder::new().name("devices".into()).spawn(move || {
            while !s.load(Relaxed) {
                if let Ok(stream) = c.connect_stream(&device, &called, &kind) {
                    let _ = t.send(In::Event(Event::Live(true)));
                    w();
                    // the server says something every 20 s, so a dead connection is noticed
                    for line in std::io::BufReader::new(stream).lines() {
                        let Ok(line) = line else { break };
                        if s.load(Relaxed) { return; }
                        if let Some(e) = line.strip_prefix("data:").and_then(|d| read(d.trim_start())) { if t.send(In::Event(e)).is_err() { return; } w(); }
                    }
                    let _ = t.send(In::Event(Event::Live(false)));
                    w();
                }
                for _ in 0..50 { if s.load(Relaxed) { return; } std::thread::sleep(Duration::from_millis(100)); }
            }
        });
        let (device, called, s) = (id.to_owned(), name.to_owned(), stop.clone());
        let _ = std::thread::Builder::new().name("devices out".into()).spawn(move || {
            while let Ok(first) = rx.recv() {
                let mut due = vec![first];
                due.extend(rx.try_iter());
                let mut due = due.into_iter().peekable();
                while let Some(o) = due.next() {
                if s.load(Relaxed) { return; }
                // a slider that is dragged says where it is many times over: only the last of these counts
                if due.peek().is_some_and(|next| outdone(&o, next)) { continue; }
                match o {
                    Out::State(state) => { let _ = client.connect_state(&device, &called, &state); }
                    Out::Command(to, command) => if client.connect_command(&device, &to, &command).is_err() { let _ = tx.send(In::Gone(to)); wake(); },
                }
                }
            }
        });
        Link { out, in_, stop }
    }
}

/// A later one says all that this one did.
fn outdone(o: &Out, next: &Out) -> bool {
    match (o, next) {
        (Out::State(_), Out::State(_)) => true,
        (Out::Command(a, Command::Volume { .. }), Out::Command(b, Command::Volume { .. })) | (Out::Command(a, Command::Seek { .. }), Out::Command(b, Command::Seek { .. })) => a == b,
        _ => false,
    }
}

#[derive(Debug, PartialEq)]
pub enum Then { Nothing, /** this device stops: the music went there */ Pause, /** go on with this here, playing if it was */ Restore(Box<Snapshot>) }

/// How often a playing device says where it is.
const BEAT: f64 = 4.0;

#[derive(Default)]
struct Said { track: Option<String>, playing: bool, volume: f64, user: usize, active: usize, parked: usize, length: f64, position: f64, at: f64 }

#[derive(Default)]
pub struct Connect {
    link: Option<Link>,
    pub me: String,
    /// the stream is open
    pub live: bool,
    /// every device there is, this one among them
    pub devices: Vec<Device>,
    /// per device: when its latest report arrived here, in seconds. Its position moves on from then
    received: HashMap<String, f64>,
    /// the device this one is the remote of. None: it plays here
    pub remote: Option<String>,
    said: Option<Said>,
    /// a device that was told to pause: when to look again, and how often it was told
    quiet: Option<(String, f64, u8)>,
    /// goes up whenever something here changes
    pub turn: u64,
}

impl Connect {
    pub fn start(client: Client, me: &str, name: &str, kind: &str, wake: Arc<dyn Fn() + Send + Sync>) -> Connect {
        Connect { link: Some(Link::new(client, me, name, kind, wake)), me: me.into(), ..Default::default() }
    }

    /// What arrived since the last time: the commands this app has to obey. `now` in seconds.
    pub fn poll(&mut self, now: f64) -> Vec<Command> {
        let arrived: Vec<In> = self.link.as_ref().map(|l| l.in_.try_iter().collect()).unwrap_or_default();
        let mut orders = Vec::new();
        for a in arrived {
            match a {
                In::Event(Event::Live(on)) => { self.live = on; self.said = None; self.turn += 1; }
                In::Event(Event::Devices(d)) => self.take(d, now),
                // a hand-over to this device ends the remote
                In::Event(Event::Command(c)) => { if matches!(c, Command::Transfer { .. }) { self.remote = None; self.turn += 1; } orders.push(c); }
                // it has gone: this is no remote of it any more, instead of pretending
                In::Gone(id) => if self.remote.as_deref() == Some(id.as_str()) { self.remote = None; self.turn += 1; },
            }
        }
        // a command can be lost on a bad connection, so ask again while its reports still say it plays
        if let Some((id, when, told)) = self.quiet.clone() && now >= when {
            if told >= 3 || !self.playing_there(&id) { self.quiet = None; } else { self.send(&id, Command::Pause); self.quiet = Some((id, now + 1.5, told + 1)); }
        }
        orders
    }

    fn take(&mut self, devices: Vec<Device>, now: f64) {
        // a device's report is new when its time moved; another device's report must not reset its clock
        self.received = devices.iter().map(|d| {
            let same = self.devices.iter().any(|b| b.id == d.id && b.updated_at == d.updated_at);
            (d.id.clone(), self.received.get(&d.id).copied().filter(|_| same).unwrap_or(now))
        }).collect();
        if self.remote.as_ref().is_some_and(|r| !devices.iter().any(|d| d.id == *r)) { self.remote = None; }
        self.devices = devices;
        self.turn += 1;
    }

    pub fn others(&self) -> impl Iterator<Item = &Device> { self.devices.iter().filter(|d| d.id != self.me) }
    pub fn device(&self, id: &str) -> Option<&Device> { self.devices.iter().find(|d| d.id == id) }
    fn playing_there(&self, id: &str) -> bool { self.device(id).and_then(|d| d.state.as_ref()).is_some_and(|s| s.playing) }
    /// What a device is doing by now.
    pub fn state_of(&self, id: &str, now: f64) -> Option<Snapshot> {
        let mut s = self.device(id)?.state.clone()?;
        if s.playing { s.position += (now - self.received.get(id).copied().unwrap_or(now)).max(0.0); if s.duration > 0.0 { s.position = s.position.min(s.duration); } }
        Some(s)
    }
    /// The same of the device this one is the remote of.
    pub fn there(&self, now: f64) -> Option<Snapshot> { self.state_of(self.remote.as_deref()?, now) }
    pub fn there_name(&self) -> Option<&str> { Some(&self.device(self.remote.as_deref()?)?.name) }

    pub fn send(&mut self, to: &str, command: Command) {
        if let Some(l) = &self.link { let _ = l.out.send(Out::Command(to.into(), command)); }
    }

    /// Sends to the device this is the remote of, and shows the effect at once, before its own report comes back: without this the seek bar and the play
    /// button snap back to the old state. False: there is none, and the app does it itself.
    pub fn tell(&mut self, command: Command, now: f64) -> bool {
        let Some(to) = self.remote.clone() else { return false };
        let state = self.state_of(&to, now);
        if let (Some(mut s), Some(d)) = (state, self.devices.iter_mut().find(|d| d.id == to)) {
            match &command {
                Command::Play => s.playing = true,
                Command::Pause => s.playing = false,
                Command::Toggle => s.playing = !s.playing,
                Command::Seek { time } => s.position = *time,
                Command::Volume { value } => s.volume = *value,
                Command::Transfer { snapshot } => s = Snapshot { volume: s.volume, ..(**snapshot).clone() },
                _ => {}
            }
            d.state = Some(s);
            self.received.insert(to.clone(), now);
            self.turn += 1;
        }
        self.send(&to, command);
        true
    }

    /// Use this device as the remote of that one, without moving anything.
    pub fn control(&mut self, id: &str) { self.remote = (id != self.me && self.device(id).is_some()).then(|| id.to_owned()); self.turn += 1; }
    /// The device that was being controlled keeps playing; this one is its own player again.
    pub fn disconnect(&mut self) { self.remote = None; self.said = None; self.turn += 1; }

    /// "Play here": what that device is playing, to go on with here. It is told to stop. None: it plays nothing.
    pub fn pull(&mut self, id: &str, now: f64) -> Option<Snapshot> {
        let s = self.state_of(id, now).filter(|s| s.track_id.is_some())?;
        self.send(id, Command::Pause);
        self.quiet = Some((id.into(), now + 1.5, 1));
        self.disconnect();
        Some(s)
    }

    /// "Send there", or with `keep` "Play on both". `here` is what this device plays, unless it is a remote already. True: this device has to pause.
    pub fn push(&mut self, id: &str, keep: bool, here: Option<Snapshot>, now: f64) -> bool {
        if id == self.me { return false; }
        let from = self.remote.clone();
        let snapshot = match &from { Some(_) => self.there(now), None => here };
        // nothing to send: just take the remote
        let Some(mut s) = snapshot.filter(|s| s.track_id.is_some()) else { self.control(id); return false };
        if !keep {
            s.playing = true;
            if let Some(f) = from.as_ref().filter(|f| *f != id) { self.send(f, Command::Pause); }
            self.remote = Some(id.into());
        }
        self.send(id, Command::Transfer { snapshot: Box::new(s) });
        self.turn += 1;
        !keep && from.is_none()
    }

    /// Pauses the device this one is the remote of, and is its own player again.
    pub fn pause_there(&mut self, id: &str, now: f64) {
        self.send(id, Command::Pause);
        self.quiet = Some((id.into(), now + 1.5, 1));
        self.disconnect();
    }

    /// A key of "Play on a device" was pressed. `here`: what this device plays. What comes back is left for the app to do with its own player.
    pub fn press(&mut self, deed: Deed, id: &str, here: Option<Snapshot>, now: f64) -> Then {
        match deed {
            Deed::PlayHere => self.pull(id, now).map_or(Then::Nothing, |s| Then::Restore(Box::new(s))),
            Deed::SendThere => if self.push(id, false, here, now) { Then::Pause } else { Then::Nothing },
            Deed::PlayBoth => { self.push(id, true, here, now); Then::Nothing }
            // what plays here would play on with no control left for it
            Deed::Control => { self.control(id); Then::Pause }
            Deed::Disconnect => { self.disconnect(); Then::Nothing }
            Deed::PauseThere => { self.pause_there(id, now); Then::Nothing }
            _ => Then::Nothing,
        }
    }

    /// Says what this device is doing, when that is news: another song, play or pause, the volume, the queue, a jump, and every few seconds while it plays.
    /// None: it plays nothing (also while it is only a remote). The first call after the stream opens always says it.
    pub fn report(&mut self, now: f64, state: Option<&Snapshot>) {
        if !self.live { return; }
        let n = state.map_or(Said { at: now, ..Default::default() }, |s| Said { track: s.track_id.clone(), playing: s.playing, volume: s.volume, user: s.queue.user.len(), active: s.queue.active.len(), parked: s.queue.parked.as_ref().map_or(0, Vec::len), length: s.duration, position: s.position, at: now });
        let news = self.said.as_ref().is_none_or(|o| {
            let expected = o.position + if n.playing { now - o.at } else { 0.0 };
            o.track != n.track || o.playing != n.playing || (o.length - n.length).abs() > 0.5 || (o.volume - n.volume).abs() > 0.001 || (o.user, o.active, o.parked) != (n.user, n.active, n.parked) || (n.position - expected).abs() > 2.0 || (n.playing && now - o.at >= BEAT)
        });
        if !news { return; }
        if let Some(l) = &self.link { let _ = l.out.send(Out::State(state.map_or(Value::Null, |s| json!(s)))); }
        self.said = Some(n);
    }
    /// A report was asked for, or a command was just obeyed: the next one is news.
    pub fn again(&mut self) { self.said = None; }
}

/// One of the other devices, and what can be done with it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Row { pub id: String, pub name: String, /** what it plays */ pub line: String, pub playing: bool, /** this device is its remote */ pub remote: bool, pub keys: Vec<Key> }
/// "Play on a device", as every app shows it.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Devices { pub title: &'static str, /** where the sound comes from */ pub from: String, /** "This device", with what brings the music back while another one is controlled */ pub here: Vec<Key>, /** pauses the other one and plays here again */ pub pause: Option<Key>, pub rows: Vec<Row>, pub empty: Option<&'static str> }

pub const EMPTY: &str = "None yet. Open TurboMusic on another device that uses this server and it appears here, so you can play on it from here or move what is playing between them.";

/// What an app says under the song while it plays somewhere else.
pub fn playing_on(c: &Connect) -> Option<String> { c.there_name().map(|n| format!("Playing on {n}")) }

pub fn devices(lib: &Library, c: &Connect) -> Devices {
    let k = |icon, label: &str, deed, id: &str| key(icon, label, deed, json!({ "device": id }));
    let there = c.remote.as_deref();
    let rows = c.others().map(|d| {
        let s = d.state.as_ref().filter(|s| s.track_id.is_some());
        let line = s.map_or_else(|| "Nothing playing".to_string(), |s| {
            let known = s.track_id.as_deref().and_then(|i| lib.track(i)).map(|t| (t.title.clone(), t.artist_name.clone()));
            let (title, artist) = known.or_else(|| s.meta.as_ref().map(|m| (m.title.clone(), m.artist.clone()))).unwrap_or_else(|| ("A song".into(), String::new()));
            if artist.is_empty() { title } else { format!("{title} · {artist}") }
        });
        let remote = there == Some(d.id.as_str());
        let mut keys = Vec::new();
        if s.is_some() { keys.push(k(Icon::ArrowDownToLine, "Play here", Deed::PlayHere, &d.id)); }
        if !remote { keys.push(k(Icon::Cast, "Send there", Deed::SendThere, &d.id)); keys.push(k(Icon::Copy, "Play on both", Deed::PlayBoth, &d.id)); }
        keys.push(if remote { k(Icon::X, "Disconnect", Deed::Disconnect, &d.id) } else { k(Icon::Smartphone, "Control", Deed::Control, &d.id) });
        Row { id: d.id.clone(), name: d.name.clone(), line, playing: s.is_some_and(|s| s.playing), remote, keys }
    }).collect::<Vec<_>>();
    let here = there.map_or_else(Vec::new, |id| {
        let mut v = Vec::new();
        if c.device(id).and_then(|d| d.state.as_ref()).is_some_and(|s| s.track_id.is_some()) { v.push(k(Icon::ArrowDownToLine, "Play here", Deed::PlayHere, id)); }
        v.push(k(Icon::X, "Disconnect", Deed::Disconnect, id));
        v
    });
    let pause = there.map(|id| k(Icon::Pause, &format!("Pause {}", c.there_name().unwrap_or("it")), Deed::PauseThere, id));
    Devices { pause, title: "Play on a device", from: format!("Sound is coming from {}", c.there_name().unwrap_or("this device")), here, empty: rows.is_empty().then_some(EMPTY), rows }
}

#[cfg(test)]
mod tests {
    use super::*;
    use turbomusic_core::library::Tables;

    fn lib() -> Library {
        let mut t = Tables::default();
        for id in ["a", "b"] { t.add("tracks", id, json!({ "title": id.to_uppercase(), "fileHash": "x" }).as_object().unwrap()); }
        Library::build(t)
    }
    fn wire(playing: bool, at: f64) -> String {
        json!({ "type": "devices", "devices": [
            { "id": "me", "name": "This", "kind": "electron", "state": null, "updatedAt": 1 },
            { "id": "p", "name": "Phone", "kind": "android", "updatedAt": at, "state": { "trackId": "a", "queue": { "user": ["b"], "active": [], "currentId": "a" }, "source": { "type": "track", "id": null }, "history": [], "position": 10, "duration": 100, "playing": playing, "volume": 0.5 } },
        ] }).to_string()
    }
    fn with(playing: bool) -> Connect {
        let mut c = Connect { me: "me".into(), ..Default::default() };
        let Some(Event::Devices(d)) = read(&wire(playing, 1.0)) else { panic!() };
        c.take(d, 100.0);
        c
    }

    #[test] fn a_report_moves_on_until_the_next() {
        let mut c = with(true);
        assert_eq!(c.state_of("p", 103.0).unwrap().position, 13.0);
        assert_eq!(c.state_of("p", 999.0).unwrap().position, 100.0);
        // another device's report does not reset this one's clock
        let Some(Event::Devices(d)) = read(&wire(true, 1.0)) else { panic!() };
        c.take(d, 105.0);
        assert_eq!(c.state_of("p", 105.0).unwrap().position, 15.0);
    }

    #[test] fn commands_are_the_server_s() {
        let e = read(r#"{"type":"command","from":"p","command":{"type":"enqueue","trackId":"a","where":"next","label":"Album: X"}}"#);
        assert!(matches!(e, Some(Event::Command(Command::Enqueue { ref at, .. })) if at == "next"));
        assert_eq!(json!(Command::Seek { time: 2.0 }), json!({ "type": "seek", "time": 2.0 }));
        assert_eq!(json!(Command::Enqueue { track: "a".into(), at: "last".into(), label: None }), json!({ "type": "enqueue", "trackId": "a", "where": "last" }));
        let s = with(false).state_of("p", 100.0).unwrap();
        let sent = json!(Command::Transfer { snapshot: Box::new(s.clone()) });
        assert_eq!((sent["type"].as_str(), sent["snapshot"]["trackId"].as_str(), sent["snapshot"]["queue"]["currentId"].as_str()), (Some("transfer"), Some("a"), Some("a")));
        assert_eq!((s.lineup().current(), s.lineup().state.user.clone(), s.lineup().at), (Some("a"), vec!["b".to_string()], 10.0));
    }

    #[test] fn the_sheet_offers_what_can_be_done() {
        let (lib, mut c) = (lib(), with(true));
        let keys = |c: &Connect| devices(&lib, c).rows[0].keys.iter().map(|k| k.label.clone()).collect::<Vec<_>>();
        let s = devices(&lib, &c);
        assert_eq!((s.rows.len(), s.rows[0].line.as_str(), s.here.len(), s.empty), (1, "A · Unknown artist", 0, None));
        assert_eq!(keys(&c), ["Play here", "Send there", "Play on both", "Control"]);
        c.control("p");
        assert_eq!(keys(&c), ["Play here", "Disconnect"]);
        let s = devices(&lib, &c);
        assert_eq!((playing_on(&c).as_deref(), s.here.len(), s.pause.map(|k| k.label)), (Some("Playing on Phone"), 2, Some("Pause Phone".into())));
        assert_eq!(devices(&lib, &Connect { me: "me".into(), ..Default::default() }).empty, Some(EMPTY));
    }

    #[test] fn a_remote_shows_the_effect_at_once_and_handing_over_pauses_here() {
        let mut c = with(true);
        assert!(!c.tell(Command::Pause, 100.0));
        c.control("p");
        assert!(c.tell(Command::Pause, 104.0));
        assert_eq!((c.there(200.0).unwrap().playing, c.there(200.0).unwrap().position), (false, 14.0));
        // pulling leaves the remote; pushing from here makes this the remote, and this device has to pause
        let s = c.pull("p", 104.0).unwrap();
        assert_eq!((s.position, c.remote.clone()), (14.0, None));
        assert!(c.push("p", false, Some(s.clone()), 105.0));
        assert_eq!(c.remote.as_deref(), Some("p"));
        c.disconnect();
        assert!(!c.push("p", true, Some(s), 106.0));
        assert_eq!(c.remote, None);
    }
}
