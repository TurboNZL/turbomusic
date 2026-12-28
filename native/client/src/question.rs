//! "Which one is better?" on Home: which two songs it is about. The rules are the web app's (`lib/pairing.ts`, `lib/heard.ts`); an answer is an ordinary vote (`Marks::vote`).

use crate::home::can;
use crate::pages::Shown;
use turbomusic_core::library::Track;

pub type Pair = (String, String);
/// The two songs that are asked about. They stay until they are answered, passed over, or one of them is gone.
#[derive(Clone, Debug, Default)]
pub struct Question { now: Option<Pair>, /** the pair before it, which is not asked again at once */ last: Option<Pair>, /** goes up with every other pair */ pub turn: u64 }

impl Question {
    /// `heard`: whether a song was ever played; only those can be compared. With fewer than two of them every song counts, as in the web app.
    pub fn pair(&mut self, s: &Shown, heard: impl Fn(&str) -> bool, dice: &mut dyn FnMut() -> f64) -> Option<Pair> {
        if self.now.as_ref().is_some_and(|p| ![&p.0, &p.1].iter().all(|i| s.lib.track(i).is_some_and(|t| can(s, t)))) { self.now = None; self.turn += 1; }
        if self.now.is_none() {
            let all: Vec<&Track> = s.lib.tracks().filter(|t| t.version_of.is_none() && can(s, t)).collect();
            let known: Vec<&Track> = all.iter().copied().filter(|t| heard(&t.id)).collect();
            self.now = pick(if known.len() < 2 { all } else { known }, self.last.as_ref(), dice);
        }
        self.now.clone()
    }
    /// It is answered, or another one is wanted.
    pub fn next(&mut self) { if let Some(p) = self.now.take() { self.last = Some(p); } self.turn += 1; }
    /// The answer was taken back: it is asked again.
    pub fn again(&mut self, a: &str, b: &str) { (self.now, self.last) = (Some((a.into(), b.into())), self.now.take()); self.turn += 1; }
}

/// One of those compared least, so that every song has its turn, and of a few others the one that stands closest to it, because a close match says the most.
fn pick(mut all: Vec<&Track>, last: Option<&Pair>, dice: &mut dyn FnMut() -> f64) -> Option<Pair> {
    if all.len() < 2 { return None; }
    let mut at = |n: usize| ((dice() * n as f64) as usize).min(n - 1);
    all.sort_by(|x, y| x.comparisons.cmp(&y.comparisons));
    let few = (all.len() * 15).div_ceil(100).max(5).min(all.len());
    let a = all.remove(at(few));
    let mut some: Vec<&Track> = (0..all.len().min(8)).map(|_| { let i = at(all.len()); all.swap_remove(i) }).collect();
    some.sort_by(|x, y| (x.elo - a.elo).abs().total_cmp(&(y.elo - a.elo).abs()));
    let before = |t: &Track| last.is_some_and(|l| (l.0 == a.id && l.1 == t.id) || (l.1 == a.id && l.0 == t.id));
    let b = some.iter().find(|t| !before(t)).or(some.first())?;
    Some(if at(2) == 0 { (a.id.clone(), b.id.clone()) } else { (b.id.clone(), a.id.clone()) })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::Out;
    use serde_json::{Value, json};
    use turbomusic_core::library::{Library, Tables};
    fn lib(songs: &[(&str, Value)], votes: &[(&str, &str)]) -> Library {
        let mut t = Tables::default();
        for (id, d) in songs { t.add("tracks", id, d.as_object().unwrap()); }
        for (i, (a, b)) in votes.iter().enumerate() { t.add("votes", &format!("v{i}"), json!({ "trackAId": a, "trackBId": b, "winnerId": a, "timestamp": i }).as_object().unwrap()); }
        Library::build(t)
    }
    fn dice(seed: u64) -> impl FnMut() -> f64 { let mut x = seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) | 1; move || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 11) as f64 / (1u64 << 53) as f64 } }
    fn has(p: &Pair, id: &str) -> bool { p.0 == id || p.1 == id }

    #[test] fn only_songs_that_were_heard_and_can_be() {
        let s = |t: &str| json!({ "title": t, "file": "f" });
        let l = lib(&[("a", s("A")), ("b", s("B")), ("c", s("C")), ("new", s("New")), ("mute", json!({ "title": "Mute" })), ("live", json!({ "title": "A (live)", "file": "f", "versionOf": "a" }))], &[]);
        let out = Out::of(&l, true);
        let s = Shown { lib: &l, out: &out, kept: &|_| false };
        for n in 0..60 {
            let p = Question::default().pair(&s, |i| i != "new", &mut dice(n)).unwrap();
            assert!(p.0 != p.1 && !["new", "mute", "live"].iter().any(|i| has(&p, i)), "{p:?}");
        }
        // nothing was heard yet: then any song will do
        assert!(Question::default().pair(&s, |_| false, &mut dice(1)).is_some());
        let one = lib(&[("a", json!({ "title": "A", "file": "f" }))], &[]);
        assert_eq!(Question::default().pair(&Shown { lib: &one, out: &out, kept: &|_| false }, |_| true, &mut dice(1)), None);
    }
    #[test] fn it_stays_until_it_is_answered_and_does_not_come_back_at_once() {
        let l = lib(&["a", "b", "c"].map(|i| (i, json!({ "title": i, "file": "f" }))), &[]);
        let out = Out::of(&l, true);
        let s = Shown { lib: &l, out: &out, kept: &|_| false };
        let (mut q, mut d) = (Question::default(), dice(7));
        for _ in 0..40 {
            let p = q.pair(&s, |_| true, &mut d).unwrap();
            assert_eq!(q.pair(&s, |_| true, &mut d), Some(p.clone()));
            q.next();
            let n = q.pair(&s, |_| true, &mut d).unwrap();
            assert!(!(has(&n, &p.0) && has(&n, &p.1)), "{p:?} twice");
        }
        let p = q.pair(&s, |_| true, &mut d).unwrap();
        q.next();
        q.pair(&s, |_| true, &mut d);
        q.again(&p.0, &p.1);
        assert_eq!(q.pair(&s, |_| true, &mut d), Some(p));
        // a song of it is gone
        let l = lib(&["b", "c"].map(|i| (i, json!({ "title": i, "file": "f" }))), &[]);
        q.again("a", "b");
        assert!(!has(&q.pair(&Shown { lib: &l, out: &out, kept: &|_| false }, |_| true, &mut d).unwrap(), "a"));
    }
    #[test] fn those_compared_least_against_those_close_to_them() {
        let ids: Vec<String> = (0..9).map(|i| format!("t{i}")).collect();
        let songs: Vec<(&str, Value)> = ids.iter().map(|i| (i.as_str(), json!({ "title": i, "file": "f" }))).collect();
        // t0 has won everything, t8 has lost it all; nobody met t4
        let mut votes = Vec::new();
        for _ in 0..4 { for w in 0..9 { for x in w + 1..9 { if w != 4 && x != 4 { votes.push((ids[w].as_str(), ids[x].as_str())); } } } }
        let l = lib(&songs, &votes);
        let out = Out::of(&l, true);
        let s = Shown { lib: &l, out: &out, kept: &|_| false };
        // with eight others all of them are looked at, so the closest one is always taken
        for n in 0..60 {
            let p = Question::default().pair(&s, |_| true, &mut dice(n)).unwrap();
            let elo = |i: &str| l.track(i).unwrap().elo;
            let gap = |x: &str| ids.iter().filter(|i| *i != x).map(|i| (elo(i) - elo(x)).abs()).fold(f64::MAX, f64::min);
            let d = (elo(&p.0) - elo(&p.1)).abs();
            assert!(d == gap(&p.0) || d == gap(&p.1), "{p:?}");
        }
    }
}
