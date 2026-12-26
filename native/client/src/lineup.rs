//! The queue while it plays. The rules are the core's (`queue`); this keeps the state between them, knows which songs can be played, and says what the
//! player should have ready. The player only moves from one song to the next and reports it, so the car, a headset and a locked screen need nobody else.

use serde_json::{Value, json};
use std::collections::{BTreeMap, HashSet};
use turbomusic_core::library::Library;
pub use turbomusic_core::library::lineups::Part;
use turbomusic_core::library::lineups::{self, own_label, source_label};
use turbomusic_core::queue::{self, Rule, Source, State};

/// How many songs after this one the player has ready. The window moves along, it is no limit.
const AHEAD: usize = 8;
const HISTORY: usize = 100;

#[derive(Clone)]
pub struct Lineup { pub state: State, pub source: Source, /** what each song at the front came from */ pub labels: BTreeMap<String, String>, pub history: Vec<String>, /** seconds into the song, as last heard */ pub at: f64, /** when that was, in ms */ pub when: f64, pub length: f64 }
impl Default for Lineup { fn default() -> Self { Lineup { state: State::default(), source: Source { kind: "track".into(), id: None }, labels: BTreeMap::new(), history: Vec::new(), at: 0.0, when: 0.0, length: 0.0 } } }

fn playable(lib: &Library, id: &str) -> bool { lib.track(id).is_some_and(|t| t.file.as_deref().is_some_and(|f| !f.is_empty())) }

impl Lineup {
    pub fn json(&self) -> Value { json!({ "state": self.state, "source": self.source, "labels": self.labels, "history": self.history, "at": self.at, "when": self.when, "length": self.length }) }
    pub fn read(v: &Value) -> Option<Lineup> {
        let n = |k: &str| v[k].as_f64().unwrap_or(0.0);
        Some(Lineup { state: serde_json::from_value(v["state"].clone()).ok()?, source: serde_json::from_value(v["source"].clone()).ok()?, labels: serde_json::from_value(v["labels"].clone()).unwrap_or_default(), history: serde_json::from_value(v["history"].clone()).ok()?, at: n("at"), when: n("when"), length: n("length") })
    }
    pub fn current(&self) -> Option<&str> { self.state.current_id.as_deref() }

    /// Starts a list. `replace`: what is waiting goes, instead of being set aside. False: nothing in it can be played.
    pub fn play(&mut self, lib: &Library, rules: &[Rule], list: &[String], first: Option<&str>, source: Source, replace: bool, shuffled: Option<&mut dyn FnMut() -> f64>) -> bool {
        let mut ids: Vec<String> = list.iter().filter(|i| playable(lib, i)).cloned().collect();
        if ids.is_empty() { return false; }
        if let Some(chance) = shuffled { ids = queue::shuffle(&ids, rules, chance); }
        let first = first.filter(|f| ids.iter().any(|i| i == f)).map_or_else(|| ids[0].clone(), str::to_owned);
        self.leave();
        self.state = queue::play_list(&self.state, &self.source, &first, &ids, &source, rules, replace);
        (self.source, self.at) = (source, 0.0);
        true
    }
    fn leave(&mut self) { self.history = queue::push_history(&self.history, self.state.current_id.as_deref(), HISTORY); }

    /// The songs the player should hold, and which of them is on: the one before, this one, and the next few that can be played.
    pub fn window(&self, lib: &Library, rules: &[Rule]) -> (Vec<String>, usize) {
        let Some(now) = self.current() else { return (Vec::new(), 0) };
        let mut out: Vec<String> = self.history.last().filter(|h| playable(lib, h) && *h != now).cloned().into_iter().collect();
        let at = out.len();
        out.push(now.to_owned());
        let (mut s, mut source) = (self.state.clone(), self.source.kind.clone());
        for _ in 0..AHEAD + 200 {
            if out.len() > at + AHEAD { break; }
            let (n, carried) = queue::advance(&s, rules, Some(&source));
            s = n;
            if let Some(c) = carried { source = c.kind; }
            match &s.current_id { None => break, Some(id) if playable(lib, id) => out.push(id.clone()), _ => {} }
        }
        (out, at)
    }

    /// The player is on another song now, because the last one ended (`by_itself`) or somebody pressed Next or Previous anywhere.
    pub fn moved(&mut self, rules: &[Rule], id: &str, by_itself: bool) {
        if self.current() == Some(id) { return; }
        self.at = 0.0;
        if !by_itself && self.history.last().is_some_and(|h| h == id) {
            if let Some((s, h)) = queue::back(&self.state, &self.history, rules, Some(&self.source.kind)) { (self.state, self.history) = (s, h); return; }
        }
        let mut to = self.clone();
        for _ in 0..2000 {
            to.leave();
            let (s, carried) = queue::advance(&to.state, rules, Some(&to.source.kind));
            to.state = s;
            if let Some(c) = carried { to.source = c; }
            match to.current() { Some(c) if c == id => { *self = to; return; } None => break, _ => {} }
        }
        // it is in no list of ours: whatever waits stays
        self.leave();
        self.state.current_id = Some(id.into());
    }

    /// The queue as everybody sees it: lineups, in the order they play.
    pub fn lineups(&self, lib: &Library) -> Vec<lineups::Lineup> { lineups::lineups(lib, &self.state, &self.source, &self.labels) }
    fn part(&mut self, p: Part) -> Option<&mut Vec<String>> { match p { Part::User => Some(&mut self.state.user), Part::List => Some(&mut self.state.active), Part::Parked(n) => self.state.parked.as_mut()?.get_mut(n).map(|g| &mut g.ids) } }
    fn len(&mut self, p: Part) -> usize { self.part(p).map_or(0, |v| v.len()) }
    /// What a song comes from while it waits in this part.
    fn label(&self, lib: &Library, p: Part, id: &str) -> String {
        match p { Part::User => self.labels.get(id).cloned(), Part::List => source_label(lib, &self.source), Part::Parked(n) => self.state.parked.as_ref().and_then(|g| source_label(lib, &g.get(n)?.source)) }.unwrap_or_else(|| own_label(lib, id))
    }
    /// Play next, as one lineup from `label` (None: each song from its own album). True: nothing was on, so it plays now.
    pub fn next(&mut self, lib: &Library, rules: &[Rule], ids: &[String], label: Option<&str>) -> bool {
        let ids: Vec<String> = ids.iter().filter(|i| playable(lib, i)).cloned().collect();
        for id in &ids { self.labels.insert(id.clone(), label.map_or_else(|| own_label(lib, id), str::to_owned)); }
        self.state.user.splice(0..0, ids);
        self.wake(rules)
    }
    /// Play last: under everything.
    pub fn last(&mut self, lib: &Library, rules: &[Rule], ids: &[String], label: Option<&str>) -> bool {
        for id in ids.iter().filter(|i| playable(lib, i)) { self.state = queue::play_last(&self.state, id, Some(&label.map_or_else(|| own_label(lib, id), str::to_owned))); }
        self.wake(rules)
    }
    fn wake(&mut self, rules: &[Rule]) -> bool {
        if self.current().is_some() { return false; }
        let (s, carried) = queue::advance(&self.state, rules, None);
        self.state = s;
        if let Some(c) = carried { self.source = c; }
        self.current().is_some()
    }
    /// Moves one song to another place, in another lineup too. `to` counts without the song itself.
    pub fn shift(&mut self, lib: &Library, from: (Part, usize), to: (Part, usize)) {
        if from.1 >= self.len(from.0) || self.part(to.0).is_none() { return; }
        let Some(id) = self.part(from.0).map(|v| v.remove(from.1)) else { return };
        // at the front it keeps the name of where it was
        if to.0 == Part::User && from.0 != Part::User { let l = self.label(lib, from.0, &id); self.labels.insert(id.clone(), l); }
        if let Some(list) = self.part(to.0) { list.insert(to.1.min(list.len()), id); }
        self.sweep();
    }
    fn sweep(&mut self) {
        if let Some(p) = &mut self.state.parked { p.retain(|g| !g.ids.is_empty()); if p.is_empty() { self.state.parked = None; } }
        let Lineup { state, labels, .. } = self;
        labels.retain(|id, _| state.user.contains(id));
    }
    pub fn remove(&mut self, p: Part, i: usize) { self.clear(p, i, 1); }
    /// One lineup goes: `count` songs from `from` on.
    pub fn clear(&mut self, p: Part, from: usize, count: usize) { if let Some(v) = self.part(p) { let from = from.min(v.len()); let to = from.saturating_add(count).min(v.len()); v.drain(from..to); } self.sweep(); }
    /// Plays a song that waits. One from the front is taken out alone; further down a list it leaves the ones before it behind, and in a lineup that
    /// waits underneath, what plays now waits in its place.
    pub fn jump(&mut self, rules: &[Rule], p: Part, i: usize) -> bool {
        if i >= self.len(p) { return false; }
        self.leave();
        let id = match p {
            Part::User => self.state.user.remove(i),
            Part::List => { let id = self.state.active[i].clone(); self.state.active.drain(..=i); id }
            Part::Parked(n) => {
                let Some(g) = self.state.parked.as_mut().map(|v| v.remove(n)) else { return false };
                self.state = queue::play_list(&self.state, &self.source, &g.ids[i], &g.ids, &g.source, rules, false);
                self.source = g.source;
                g.ids[i].clone()
            }
        };
        (self.state.current_id, self.at) = (Some(id), 0.0);
        self.sweep();
        true
    }
    /// Shuffles one lineup.
    pub fn mix(&mut self, rules: &[Rule], p: Part, from: usize, count: usize, chance: &mut dyn FnMut() -> f64) {
        if let Some(v) = self.part(p) { let from = from.min(v.len()); let to = from.saturating_add(count).min(v.len()); let mixed = queue::shuffle(&v[from..to], rules, chance); v.splice(from..to, mixed); }
    }

    /// Songs of the library that are gone leave the queue too.
    pub fn tidy(&mut self, lib: &Library) {
        let gone: HashSet<String> = self.state.user.iter().chain(&self.state.active).chain(self.state.parked.iter().flatten().flat_map(|p| &p.ids)).filter(|i| lib.track(i).is_none()).cloned().collect();
        if gone.is_empty() { return; }
        let left = |v: &mut Vec<String>| v.retain(|i| !gone.contains(i));
        left(&mut self.state.user); left(&mut self.state.active);
        for p in self.state.parked.iter_mut().flatten() { left(&mut p.ids); }
        self.sweep();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use turbomusic_core::library::Tables;
    fn lib() -> Library {
        let mut t = Tables::default();
        for i in 0..30 { let mut d = json!({ "title": format!("T{i}") }); if i != 3 { d["file"] = json!(format!("f{i}")); } t.add("tracks", &format!("t{i}"), d.as_object().unwrap()); }
        Library::build(t)
    }
    fn ids(r: std::ops::Range<usize>) -> Vec<String> { r.map(|i| format!("t{i}")).collect() }
    fn album(n: &str) -> Source { Source { kind: "album".into(), id: Some(n.into()) } }
    fn started() -> (Library, Lineup) { let (l, mut q) = (lib(), Lineup::default()); assert!(q.play(&l, &[], &ids(0..20), Some("t1"), album("a"), false, None)); (l, q) }

    #[test] fn the_player_has_the_next_songs_ready() {
        let (l, mut q) = started();
        assert_eq!(q.window(&l, &[]), (["t1", "t2", "t4", "t5", "t6", "t7", "t8", "t9", "t10"].map(String::from).to_vec(), 0), "a song without a file is passed over");
        q.moved(&[], "t2", true);
        q.moved(&[], "t5", false);
        assert_eq!((q.window(&l, &[]).0[..3].to_vec(), q.history.clone()), (ids(4..7), ["t1", "t2", "t4"].map(String::from).to_vec()));
        q.moved(&[], "t4", false);
        assert_eq!((q.window(&l, &[]), q.state.active[0].as_str()), ((["t2", "t4", "t5", "t6", "t7", "t8", "t9", "t10", "t11", "t12"].map(String::from).to_vec(), 1), "t5"));
        // chosen somewhere else
        q.moved(&[], "t29", false);
        assert_eq!((q.current(), q.state.active.len()), (Some("t29"), 15));
    }
    #[test] fn a_new_list_sets_the_old_one_aside_and_both_play() {
        let (l, mut q) = started();
        q.play(&l, &[], &ids(25..27), None, album("b"), false, None);
        q.moved(&[], "t26", true);
        q.moved(&[], "t2", true);
        assert_eq!((q.current(), q.source.id.as_deref()), (Some("t2"), Some("a")));
        q.play(&l, &[], &ids(25..29), None, album("b"), false, None);
        assert!(q.jump(&[], Part::Parked(0), 0));
        assert_eq!((q.current(), q.source.id.as_deref(), q.state.parked.as_ref().unwrap()[0].ids.len()), (Some("t4"), Some("a"), 3));
        q.play(&l, &[], &ids(25..27), None, album("c"), true, None);
        assert!(q.state.parked.is_none());
        assert!(!q.play(&l, &[], &ids(3..4), None, album("d"), false, None));
    }
    #[test] fn songs_somebody_queued() {
        let (l, mut q) = started();
        assert!(!q.next(&l, &[], &["t20".into(), "t21".into(), "t3".into()], Some("Artist: X")));
        assert_eq!(q.window(&l, &[]).0[..4], ["t1", "t20", "t21", "t2"].map(String::from));
        q.shift(&l, (Part::User, 0), (Part::User, 1));
        q.shift(&l, (Part::List, 2), (Part::User, 0));
        assert_eq!(q.state.user, ["t5", "t21", "t20"]);
        assert!(q.jump(&[], Part::User, 1) && q.jump(&[], Part::List, 2));
        assert_eq!((q.current(), q.state.user.clone(), q.state.active[0].as_str()), (Some("t6"), vec!["t5".to_string(), "t20".into()], "t7"));
        q.last(&l, &[], &["t9".into()], None);
        assert_eq!(Lineup::read(&q.json()).unwrap().json(), q.json());
        let mut empty = Lineup::default();
        assert!(empty.last(&l, &[], &["t9".into()], None) && empty.current() == Some("t9"));
        q.tidy(&Library::build(Tables::default()));
        assert!(q.state.user.is_empty() && q.state.active.is_empty());
    }
    #[test] fn every_lineup_says_where_it_is_from() {
        let (l, mut q) = started();
        let heads = |q: &Lineup| q.lineups(&l).iter().map(|g| format!("{} {} {:?} {}", g.part.text(), g.from, g.kind.as_deref().unwrap_or(""), g.ids.len())).collect::<Vec<_>>();
        q.next(&l, &[], &["t22".into()], None);
        q.next(&l, &[], &["t20".into(), "t21".into()], Some("Artist: X"));
        q.last(&l, &[], &["t9".into(), "t8".into()], Some("Playlist: Gym"));
        q.last(&l, &[], &["t7".into()], None);
        assert_eq!(heads(&q), ["user 0 \"Artist\" 2", "user 2 \"\" 1", "list 0 \"\" 17", "parked:0 0 \"Playlist\" 2", "parked:1 0 \"\" 1"]);
        assert_eq!(q.lineups(&l).iter().map(|g| g.heading(false)).collect::<Vec<_>>()[..2], ["LINEUP · FROM ARTIST:", "LINEUP · FROM"]);
        // one goes, the others stay; a song that moves to the front keeps its source
        q.clear(Part::User, 0, 2);
        q.shift(&l, (Part::Parked(0), 1), (Part::User, 0));
        assert_eq!(heads(&q), ["user 0 \"Playlist\" 1", "user 1 \"\" 1", "list 0 \"\" 17", "parked:0 0 \"Playlist\" 1", "parked:1 0 \"\" 1"]);
        q.shift(&l, (Part::Parked(0), 0), (Part::User, 0));
        assert_eq!((q.lineups(&l)[0].ids.len(), q.state.parked.as_ref().unwrap().len()), (2, 1));
        assert!(q.jump(&[], Part::Parked(0), 0) && q.current() == Some("t7"));
        assert_eq!(heads(&q)[2], "parked:0 0 \"\" 17");
        assert_eq!(Lineup::read(&q.json()).unwrap().labels, q.labels);
    }
    #[test] fn a_pair_stays_together() {
        let l = lib();
        let rules: Vec<Rule> = serde_json::from_value(json!([{ "trackAId": "t5", "trackBId": "t9" }])).unwrap();
        let mut q = Lineup::default();
        q.play(&l, &rules, &ids(4..8), None, album("a"), false, None);
        assert_eq!(q.window(&l, &rules).0, ["t4", "t5", "t9", "t6", "t7"]);
    }
}
