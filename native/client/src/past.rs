//! What the whole listening history says that a page needs: when each song was last heard, and what was on in earlier years around today.
//! The history is larger than everything else together, so it is read on the thread that follows the library and comes after it; until then nothing is claimed about it.

use crate::store::Store;
use std::collections::HashMap;
use turbomusic_core::js;
use turbomusic_core::library::listens::Matcher;
use turbomusic_core::library::Row;

/// Year, month from 1, day.
pub type Day = (i32, i32, i32);
/// The day it is here at a moment (milliseconds since 1970).
pub fn here(ms: f64) -> Day {
    let at = (ms / 1000.0).floor() as libc::time_t;
    // SAFETY: both point at things that live through the call; a `tm` of zeros is a valid one
    let t = unsafe { let mut t: libc::tm = std::mem::zeroed(); libc::localtime_r(&at, &mut t); t };
    (t.tm_year + 1900, t.tm_mon + 1, t.tm_mday)
}

#[derive(Clone, Debug, Default)]
pub struct Past {
    /// the history has been read
    pub known: bool,
    /// when each song was last heard; what is not here never was
    pub last: HashMap<String, f64>,
    /// earlier years on this day of the year and the few after it: the day, the song that was played most, and when it was last on that day
    pub days: Vec<(Day, String, f64)>,
}
/// how many days ahead `days` goes: the app may stay open
const AHEAD: i32 = 3;

impl Past {
    pub fn read(store: &Store, m: &Matcher, now: f64) -> Past { Past::of(m, &store.rows("playbackLogs"), now, &here) }
    pub fn of(m: &Matcher, plays: &[Row], now: f64, day: &dyn Fn(f64) -> Day) -> Past {
        let around: Vec<Day> = (0..=AHEAD).map(|n| day(now + n as f64 * 86_400_000.0)).collect();
        let mut p = Past { known: true, ..Past::default() };
        // the day, the song, when, and how good the source is: Spotify's own list says again what is known better from elsewhere
        let mut then: Vec<(Day, &str, f64, bool, bool, bool)> = Vec::new();
        for r in plays.iter().filter(|r| !js::flag(&r.data, "hidden")) {
            let (Some(id), Some(at)) = (m.song(&r.data), js::num(&r.data, "timestamp")) else { continue };
            match p.last.get_mut(id) { Some(l) => *l = l.max(at), None => { p.last.insert(id.into(), at); } }
            let d = day(at);
            if around.iter().any(|a| d.0 < a.0 && (d.1, d.2) == (a.1, a.2)) { then.push((d, id, at, js::text(&r.data, "imported") == Some("spotify"), js::text(&r.data, "via") == Some("api"), js::flag(&r.data, "mirrored"))); }
        }
        let twin = |x: &(Day, &str, f64, bool, bool, bool)| then.iter().any(|o| o.1 == x.1 && ((x.3 && o.5 && !o.3 && (o.2 - x.2).abs() <= 360_000.0) || (x.4 && !o.4 && (o.2 - x.2).abs() <= 300_000.0)));
        let mut count: HashMap<(Day, &str), (usize, f64)> = HashMap::new();
        for x in then.iter().filter(|x| !twin(x)) { let c = count.entry((x.0, x.1)).or_insert((0, 0.0)); *c = (c.0 + 1, c.1.max(x.2)); }
        let mut best: HashMap<Day, (&str, usize, f64)> = HashMap::new();
        for ((d, id), (n, at)) in count { let b = best.entry(d).or_insert((id, n, at)); if (n, at) > (b.1, b.2) { *b = (id, n, at); } }
        p.days = best.into_iter().map(|(d, (id, _, at))| (d, id.to_owned(), at)).collect();
        p.days.sort_by_key(|d| std::cmp::Reverse(d.0));
        p
    }
    /// When a song was last heard, with the newest plays that came after the history was read.
    pub fn last(&self, id: &str, newer: &[Row]) -> Option<f64> {
        newer.iter().filter(|r| js::text(&r.data, "trackId") == Some(id)).filter_map(|r| js::num(&r.data, "timestamp")).chain(self.last.get(id).copied()).reduce(f64::max)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::{Value, json};
    use turbomusic_core::library::{Library, Tables};
    const D: f64 = 86_400_000.0;
    /// a calendar of 365 days a year, from the year 0
    fn day(ms: f64) -> Day { let d = (ms / D).floor() as i32; (d / 365, 1, d % 365) }
    fn at(y: i32, d: i32) -> f64 { (y * 365 + d) as f64 * D + 1000.0 }

    #[test] fn what_the_history_says() {
        let mut t = Tables::default();
        for id in ["a", "b", "c"] { t.add("tracks", id, json!({ "title": id }).as_object().unwrap()); }
        let l = Library::build(t);
        let row = |d: Value| Row { id: "x".into(), data: d.as_object().unwrap().clone() };
        let play = |id: &str, at: f64| row(json!({ "trackId": id, "timestamp": at }));
        let p = Past::of(&Matcher::of(&l), &[
            play("a", at(7, 10)), play("a", at(7, 10) + 5e6), play("b", at(7, 10)),
            // the same play once more, from Spotify's own list
            row(json!({ "trackId": "b", "imported": "spotify", "via": "api", "timestamp": at(7, 10) + 1000.0 })), row(json!({ "trackId": "b", "imported": "spotify", "via": "api", "timestamp": at(7, 10) + 2000.0 })),
            play("b", at(5, 12)), play("c", at(5, 20)), play("a", at(9, 10)), play("gone", at(6, 10)), row(json!({ "trackId": "c", "timestamp": at(9, 1), "hidden": true })),
        ], at(9, 10), &day);
        assert_eq!(p.days.iter().map(|d| (d.0, d.1.as_str())).collect::<Vec<_>>(), vec![((7, 1, 10), "a"), ((5, 1, 12), "b")]);
        assert_eq!((p.last("a", &[]), p.last("c", &[]), p.last("gone", &[])), (Some(at(9, 10)), Some(at(5, 20)), None));
        assert_eq!(p.last("c", &[play("c", at(9, 11))]), Some(at(9, 11)));
        assert!(here(1_766_000_000_000.0).0 == 2025);
    }
}
