//! "Play on a device" on the phone. What the other devices say arrives and what they ask is obeyed in here; the app is left with its own player.
use super::*;
use turbomusic_client::connect::{self, Command, Connect, Snapshot, Then};
use turbomusic_client::menus::Deed;

impl Engine {
    fn devices_on(&self, name: &str) {
        let mut c = lock(&self.0.connect);
        if !c.me.is_empty() { return; }
        let Some(client) = self.link(|l| l.client.clone()) else { return };
        let me = Arc::downgrade(&self.0);
        *c = Connect::start(client, &self.0.device, name, "android", Arc::new(move || if let Some(me) = me.upgrade() { (me.say)(json!({ "t": "devices" })) }));
    }
    pub(super) fn devices_off(&self) { *lock(&self.0.connect) = Connect::default(); }
    pub(super) fn remote(&self) -> bool { lock(&self.0.connect).remote.is_some() }
    fn snapshot(&self, l: &Loaded, q: &Value) -> Option<Snapshot> {
        let x = lock(&self.0.lineup);
        x.current()?;
        // a player that holds nothing yet: where the song was left
        let (at, length) = if q["loaded"] == true { (q["at"].as_f64().unwrap_or(0.0), q["length"].as_f64().unwrap_or(0.0)) } else { (x.at, x.length) };
        Some(Snapshot::of(&x, &l.lib, q["playing"] == true, q["volume"].as_f64().unwrap_or(1.0), at, length))
    }
    /// What another device had goes on here: the answer is what the player is to be stocked with.
    fn restore(&self, l: &Loaded, s: &Snapshot) -> Value {
        { let mut x = lock(&self.0.lineup); *x = s.lineup(); self.save(&x); }
        (self.0.say)(json!({ "t": "queue" }));
        json!({ "start": true, "playing": s.playing, "window": self.window(l) })
    }
    /// The queue of the device this one controls, changed here and handed back to it.
    pub(super) fn queue_there(&self, l: &Loaded, f: impl FnOnce(&mut Lineup) -> bool) -> Value {
        {
            let mut c = lock(&self.0.connect);
            let now = ms() as f64 / 1000.0;
            let there = c.there(now);
            let mut line = there.as_ref().map_or_else(Lineup::default, |s| s.lineup());
            let start = f(&mut line);
            let (playing, volume, at) = there.map_or((false, 1.0, 0.0), |s| (s.playing, s.volume, s.position));
            let snapshot = Box::new(Snapshot::of(&line, &l.lib, start || playing, volume, if start { line.at } else { at }, 0.0));
            c.tell(Command::Transfer { snapshot }, now);
        }
        (self.0.say)(json!({ "t": "queue" }));
        (self.0.say)(json!({ "t": "devices" }));
        json!({ "start": false, "any": lock(&self.0.lineup).current().is_some(), "window": self.window(l) })
    }
    /// The queue that is on show: the controlled device's while there is one.
    pub(super) fn shown_lineup(&self) -> Lineup {
        let there = { let c = lock(&self.0.connect); c.there(ms() as f64 / 1000.0).map(|s| s.lineup()) };
        there.unwrap_or_else(|| lock(&self.0.lineup).clone())
    }
    /// "Play next" and "Play last" while another device is controlled: each song is asked of it. False when there is none.
    pub(super) fn enqueue_there(&self, ids: &[String], first: bool, label: Option<String>) -> bool {
        let mut c = lock(&self.0.connect);
        if c.remote.is_none() { return false; }
        let now = ms() as f64 / 1000.0;
        // each goes to the front of the queue there, so the last goes first
        let mut order: Vec<&String> = ids.iter().collect();
        if first { order.reverse(); }
        for id in order { c.tell(Command::Enqueue { track: id.clone(), at: if first { "next" } else { "last" }.into(), label: label.clone() }, now); }
        true
    }

    pub(super) fn devices_ask(&self, l: &Loaded, op: &str, q: &Value) -> Option<Value> {
        let now = ms() as f64 / 1000.0;
        Some(match op {
            // asked about once a second while the app is in sight or playing: `playing`, `loaded`, `at`, `length`, `volume` of this device's player
            "devices" => {
                self.devices_on(q["name"].as_str().unwrap_or("Phone"));
                let orders = lock(&self.0.connect).poll(now);
                let (mut todo, mut restored) = (Vec::new(), Value::Null);
                let obeyed = !orders.is_empty();
                for order in orders {
                    match order {
                        Command::Play => todo.push(json!({ "do": "play" })),
                        Command::Pause => todo.push(json!({ "do": "pause" })),
                        Command::Toggle => todo.push(json!({ "do": "toggle" })),
                        Command::Next => todo.push(json!({ "do": "next" })),
                        Command::Prev => todo.push(json!({ "do": "prev" })),
                        Command::Seek { time } => todo.push(json!({ "do": "seek", "value": time })),
                        Command::Volume { value } => todo.push(json!({ "do": "volume", "value": value.clamp(0.0, 1.0) })),
                        Command::Enqueue { track, at, label } => {
                            { let mut x = lock(&self.0.lineup); if at == "next" { x.next(&l.lib, &l.rules, &[track], label.as_deref()); } else { x.last(&l.lib, &l.rules, &[track], label.as_deref()); } self.save(&x); }
                            (self.0.say)(json!({ "t": "queue" }));
                            todo.push(json!({ "do": "stock", "window": self.window(l) }));
                        }
                        Command::Transfer { snapshot } => restored = self.restore(l, &snapshot),
                        Command::Report => {}
                    }
                }
                // just after an order the player has not caught up: the next look says how it is
                if obeyed { lock(&self.0.connect).again(); } else {
                    let here = if self.remote() && q["playing"] != true { None } else { self.snapshot(l, q) };
                    lock(&self.0.connect).report(now, here.as_ref());
                }
                let c = lock(&self.0.connect);
                let there = c.there(now);
                let remote = c.remote.as_ref().map(|_| json!({ "line": connect::playing_on(&c), "song": there.as_ref().and_then(|s| self.sound(l, s.track_id.as_deref()?)), "playing": there.as_ref().is_some_and(|s| s.playing), "position": there.as_ref().map_or(0.0, |s| s.position), "duration": there.as_ref().map_or(0.0, |s| s.duration), "volume": there.as_ref().map_or(1.0, |s| s.volume) }));
                json!({ "do": todo, "restore": restored, "live": c.live, "sheet": connect::devices(&l.lib, &c), "remote": remote })
            }
            "devices.off" => { self.devices_off(); json!({ "ok": true }) }
            // a key of the sheet: its `deed`, and the `device` it is about
            "devices.press" => {
                let deed = Deed::ALL.iter().copied().find(|d| q["deed"] == d.name())?;
                let here = self.snapshot(l, q);
                let then = lock(&self.0.connect).press(deed, q["device"].as_str().unwrap_or(""), here, now);
                (self.0.say)(json!({ "t": "devices" }));
                match then {
                    Then::Nothing => json!({ "do": [] }),
                    Then::Pause => json!({ "do": [{ "do": "pause" }] }),
                    Then::Restore(s) => json!({ "do": [], "restore": self.restore(l, &s) }),
                }
            }
            // the player's keys while another device is controlled
            "devices.tell" => {
                let value = q["value"].as_f64().unwrap_or(0.0);
                let command = match q["do"].as_str()? { "toggle" => Command::Toggle, "next" => Command::Next, "prev" => Command::Prev, "seek" => Command::Seek { time: value }, "volume" => Command::Volume { value }, _ => return None };
                json!({ "ok": lock(&self.0.connect).tell(command, now) })
            }
            _ => return None,
        })
    }
}
