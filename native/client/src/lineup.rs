//! The queue while it plays. The rules are the core's (`queue`); this keeps the state between them, knows which songs can be played, and says what the
//! player should have ready. The player only moves from one song to the next and reports it, so the car, a headset and a locked screen need nobody else.

use serde_json::{Value, json};
use std::collections::HashSet;
use turbomusic_core::library::Library;
use turbomusic_core::queue::{self, Rule, Source, State};

/// How many songs after this one the player has ready. The window moves along, it is no limit.
const AHEAD: usize = 8;
const HISTORY: usize = 100;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part { /** what somebody queued */ User, /** the rest of the list */ List }
impl Part { pub fn read(s: &str) -> Part { if s == "user" { Part::User } else { Part::List } } }

#[derive(Clone)]
pub struct Lineup { pub state: State, pub source: Source, pub history: Vec<String>, /** seconds into the song, as last heard */ pub at: f64, /** when that was, in ms */ pub when: f64, pub length: f64 }
impl Default for Lineup { fn default() -> Self { Lineup { state: State::default(), source: Source { kind: "track".into(), id: None }, history: Vec::new(), at: 0.0, when: 0.0, length: 0.0 } } }

fn playable(lib: &Library, id: &str) -> bool { lib.track(id).is_some_and(|t| t.file.as_deref().is_some_and(|f| !f.is_empty())) }

impl Lineup {
    pub fn json(&self) -> Value { json!({ "state": self.state, "source": self.source, "history": self.history, "at": self.at, "when": self.when, "length": self.length }) }
    pub fn read(v: &Value) -> Option<Lineup> {
        let n = |k: &str| v[k].as_f64().unwrap_or(0.0);
        Some(Lineup { state: serde_json::from_value(v["state"].clone()).ok()?, source: serde_json::from_value(v["source"].clone()).ok()?, history: serde_json::from_value(v["history"].clone()).ok()?, at: n("at"), when: n("when"), length: n("length") })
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

    fn part(&mut self, p: Part) -> &mut Vec<String> { match p { Part::User => &mut self.state.user, Part::List => &mut self.state.active } }
    /// Play next. True: nothing was on, so it plays now.
    pub fn next(&mut self, lib: &Library, rules: &[Rule], ids: &[String]) -> bool { let ids: Vec<String> = ids.iter().filter(|i| playable(lib, i)).cloned().collect(); self.state.user.splice(0..0, ids); self.wake(rules) }
    pub fn last(&mut self, lib: &Library, rules: &[Rule], ids: &[String], label: Option<&str>) -> bool { for id in ids.iter().filter(|i| playable(lib, i)) { self.state = queue::play_last(&self.state, id, label); } self.wake(rules) }
    fn wake(&mut self, rules: &[Rule]) -> bool {
        if self.current().is_some() { return false; }
        let (s, carried) = queue::advance(&self.state, rules, None);
        self.state = s;
        if let Some(c) = carried { self.source = c; }
        self.current().is_some()
    }
    pub fn shift(&mut self, from: (Part, usize), to: (Part, usize)) {
        if from.1 >= self.part(from.0).len() { return; }
        let id = self.part(from.0).remove(from.1);
        let list = self.part(to.0);
        list.insert(to.1.min(list.len()), id);
    }
    pub fn remove(&mut self, p: Part, i: usize) { if i < self.part(p).len() { self.part(p).remove(i); } }
    pub fn clear(&mut self, p: Part) { self.part(p).clear(); }
    /// Plays a song that waits. One you queued is taken out alone; one further down its list leaves the ones before it behind.
    pub fn jump(&mut self, p: Part, i: usize) -> bool {
        if i >= self.part(p).len() { return false; }
        let id = self.part(p)[i].clone();
        self.leave();
        match p { Part::User => { self.state.user.remove(i); } Part::List => { self.state.active.drain(..=i); } }
        (self.state.current_id, self.at) = (Some(id), 0.0);
        true
    }
    pub fn mix(&mut self, rules: &[Rule], p: Part, chance: &mut dyn FnMut() -> f64) { let mixed = queue::shuffle(self.part(p), rules, chance); *self.part(p) = mixed; }
    /// A list that was set aside plays now, and what plays now is set aside in its place.
    pub fn take(&mut self, rules: &[Rule], n: usize) -> bool {
        let mut parked = self.state.parked.clone().unwrap_or_default();
        if n >= parked.len() || parked[n].ids.is_empty() { return false; }
        let g = parked.remove(n);
        self.leave();
        self.state.parked = Some(parked);
        self.state = queue::play_list(&self.state, &self.source, &g.ids[0], &g.ids, &g.source, rules, false);
        (self.source, self.at) = (g.source, 0.0);
        true
    }
    pub fn forget(&mut self, n: usize) { if let Some(p) = &mut self.state.parked { if n < p.len() { p.remove(n); } } }

    /// Songs of the library that are gone leave the queue too.
    pub fn tidy(&mut self, lib: &Library) {
        let gone: HashSet<String> = self.state.user.iter().chain(&self.state.active).chain(self.state.parked.iter().flatten().flat_map(|p| &p.ids)).filter(|i| lib.track(i).is_none()).cloned().collect();
        if gone.is_empty() { return; }
        let left = |v: &mut Vec<String>| v.retain(|i| !gone.contains(i));
        left(&mut self.state.user); left(&mut self.state.active);
        for p in self.state.parked.iter_mut().flatten() { left(&mut p.ids); }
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
        assert!(q.take(&[], 0));
        assert_eq!((q.current(), q.source.id.as_deref(), q.state.parked.as_ref().unwrap()[0].ids.len()), (Some("t4"), Some("a"), 3));
        q.play(&l, &[], &ids(25..27), None, album("c"), true, None);
        assert!(q.state.parked.is_none());
        assert!(!q.play(&l, &[], &ids(3..4), None, album("d"), false, None));
    }
    #[test] fn songs_somebody_queued() {
        let (l, mut q) = started();
        assert!(!q.next(&l, &[], &["t20".into(), "t21".into(), "t3".into()]));
        assert_eq!(q.window(&l, &[]).0[..4], ["t1", "t20", "t21", "t2"].map(String::from));
        q.shift((Part::User, 0), (Part::User, 1));
        q.shift((Part::List, 2), (Part::User, 0));
        assert_eq!(q.state.user, ["t5", "t21", "t20"]);
        assert!(q.jump(Part::User, 1) && q.jump(Part::List, 2));
        assert_eq!((q.current(), q.state.user.clone(), q.state.active[0].as_str()), (Some("t6"), vec!["t5".to_string(), "t20".into()], "t7"));
        q.last(&l, &[], &["t9".into()], None);
        assert_eq!(Lineup::read(&q.json()).unwrap().json(), q.json());
        let mut empty = Lineup::default();
        assert!(empty.last(&l, &[], &["t9".into()], None) && empty.current() == Some("t9"));
        q.tidy(&Library::build(Tables::default()));
        assert!(q.state.user.is_empty() && q.state.active.is_empty());
    }
    #[test] fn a_pair_stays_together() {
        let l = lib();
        let rules: Vec<Rule> = serde_json::from_value(json!([{ "trackAId": "t5", "trackBId": "t9" }])).unwrap();
        let mut q = Lineup::default();
        q.play(&l, &rules, &ids(4..8), None, album("a"), false, None);
        assert_eq!(q.window(&l, &rules).0, ["t4", "t5", "t9", "t6", "t7"]);
    }
}
