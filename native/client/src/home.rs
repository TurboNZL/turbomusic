//! Home: what is on it, in which order and with which words. Both apps draw exactly this. Words, order and what counts as "left off" are the web app's (`Home.tsx`).
//! Today it has where you were, what was heard lately and what came last; its other shelves join here as they are built.

use crate::layout::Slot;
use crate::menus::{Act, Deed, Feature, Icon, Part};
use crate::pages::{Shown, clock, made};
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use turbomusic_core::js;
use turbomusic_core::library::{Album, Row};

/// One part of the page. `quiet`: only in sight while nothing plays.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Section { pub id: Feature, pub part: Part, pub title: String, pub icon: Option<Icon>, /** things as `Shown` tells them */ pub rows: Vec<Value>, /** pressing it does this */ pub act: Option<Act>, /** what that press is called */ pub label: String, /** how far the song has come, 0 to 1 */ pub share: f64, pub quiet: bool }
impl Section { fn new(id: Feature, part: Part, title: &str) -> Section { Section { id, part, title: title.into(), icon: None, rows: Vec::new(), act: None, label: String::new(), share: 0.0, quiet: false } } }

/// The song the player of this device still has, and how far it is.
#[derive(Clone, Copy, Debug)]
pub struct Held<'a> { pub id: &'a str, pub at: f64, pub length: f64 }

const MOST: usize = 12;

/// `plays`: the newest first. `settled`: the library is here as a whole, so that an empty one may be called empty. The order is the layout's; without a place in it, nothing is worked out.
pub fn home(s: &Shown, plays: &[Row], held: Option<Held>, settled: bool, layout: &[Slot]) -> Vec<Section> {
    let some = |id, title: &str, rows: Vec<Value>| (!rows.is_empty()).then(|| Section { rows, ..Section::new(id, Part::Shelf, title) });
    let mut v: Vec<Section> = layout.iter().flat_map(|l| l.1).filter_map(|f| match f {
        Feature::HomeResume => {
            let (id, at, length, held) = left_off(s, plays, held)?;
            let row = s.song(s.lib.track(&id)?);
            Some(Section { rows: vec![row], act: Some(Act { act: Deed::Resume, of: json!({ "id": id, "at": at, "held": held }) }), label: format!("Resume at {}", clock(at)), share: if length > 0.0 { (at / length).clamp(0.0, 1.0) } else { 0.0 }, quiet: true, ..Section::new(*f, Part::Resume, "Pick up where you left off") })
        }
        Feature::HomeRecent => some(*f, "Recently played", recent(s, plays)),
        Feature::HomeAdded => some(*f, "Latest additions", added(s)),
        _ => None,
    }).collect();
    if v.is_empty() && settled { v.push(Section { icon: Some(Icon::Disc3), ..Section::new(Feature::HomeEmpty, Part::Blank, "There is no music in your library yet. What you add in TurboMusic on your computer shows up here.") }); }
    v
}
/// Albums heard lately, and songs that are on none.
fn recent(s: &Shown, plays: &[Row]) -> Vec<Value> {
    let mut seen = HashSet::new();
    plays.iter().filter(|p| !js::flag(&p.data, "hidden")).filter_map(|p| {
        let t = s.lib.track(js::text(&p.data, "trackId")?)?;
        match t.album_id.as_deref().and_then(|a| s.lib.album(a)) { Some(a) => seen.insert(a.id.clone()).then(|| s.album(a)), None => seen.insert(t.id.clone()).then(|| s.song(t)) }
    }).take(MOST).collect()
}
/// The albums that came last: by the journal, else by the time inside their id.
fn added(s: &Shown) -> Vec<Value> {
    let mut journal: HashMap<&str, f64> = HashMap::new();
    for e in s.lib.other.get("timeline").into_iter().flatten().filter(|e| js::text(&e.data, "type") == Some("add")) { if let (Some(id), Some(at)) = (js::text(&e.data, "entityId"), js::num(&e.data, "timestamp")) { let o = journal.entry(id).or_insert(at); *o = o.min(at); } }
    let mut new: Vec<(f64, &Album)> = s.lib.albums.iter().filter(|a| !s.out.albums.contains(&a.id)).map(|a| (journal.get(a.id.as_str()).copied().unwrap_or_else(|| made(&a.id)), a)).collect();
    new.sort_by(|a, b| b.0.total_cmp(&a.0));
    new.iter().take(MOST).map(|a| s.album(a.1)).collect()
}

/// The song that was left in the middle, where, how long it is, and whether the player has it. Without one in the player it is the last play of all
/// devices that can be played here; a song that was heard to its end was not left, and nothing older was either.
fn left_off(s: &Shown, plays: &[Row], held: Option<Held>) -> Option<(String, f64, f64, bool)> {
    let done = |at: f64, long: f64| long > 0.0 && at >= 0.9 * long;
    if let Some(h) = held { return (h.at > 1.0 && !done(h.at, h.length) && s.lib.track(h.id).is_some()).then(|| (h.id.into(), h.at, h.length, true)); }
    let (p, id) = plays.iter().filter(|p| js::text(&p.data, "imported").is_none() && !js::flag(&p.data, "hidden")).find_map(|p| { let id = js::text(&p.data, "trackId")?; s.lib.track(id)?.file.as_deref().filter(|f| !f.is_empty())?; Some((p, id)) })?;
    let (at, long) = (js::num(&p.data, "duration").unwrap_or(0.0), js::num(&p.data, "length").unwrap_or(0.0));
    let ended = if long > 0.0 { done(at, long) } else { !js::flag(&p.data, "isSkip") };
    (!ended && at >= 1.0).then(|| (id.into(), at, long, false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::Out;
    use turbomusic_core::library::{Library, Tables};
    const L: &[Slot] = crate::layout::PHONE.home;
    fn lib() -> Library {
        let mut t = Tables::default();
        for (table, id, d) in [("albums", "x", json!({ "title": "First" })), ("albums", "y", json!({ "title": "Second" })), ("albums", "z", json!({ "title": "Gone", "hidden": true })),
            ("tracks", "one", json!({ "title": "One", "file": "f", "albums": [{ "albumId": "x" }] })), ("tracks", "lone", json!({ "title": "Lone", "file": "g" })), ("tracks", "mute", json!({ "title": "Mute" })),
            ("timeline", "e1", json!({ "type": "add", "entityId": "x", "timestamp": 5 })), ("timeline", "e2", json!({ "type": "add", "entityId": "y", "timestamp": 9 }))] { t.add(table, id, d.as_object().unwrap()); }
        Library::build(t)
    }
    fn play(id: &str, d: Value) -> Row { let mut o = d.as_object().unwrap().clone(); o.insert("trackId".into(), json!(id)); Row { id: id.into(), data: o } }
    fn short(v: &[Section]) -> String { v.iter().map(|s| format!("{}: {}{}", s.id.name(), s.rows.iter().map(|r| r["title"].as_str().unwrap()).collect::<Vec<_>>().join(" "), s.act.as_ref().map_or(String::new(), |a| format!(" {}", a.of["at"])))).collect::<Vec<_>>().join(", ") }

    #[test] fn what_is_on_it() {
        let l = lib();
        let out = Out::of(&l, true);
        let s = Shown { lib: &l, out: &out, kept: &|_| false };
        let left = json!({ "duration": 40, "length": 200, "isSkip": true });
        for (plays, held, want) in [
            (vec![], None, "HomeAdded: Second First"),
            (vec![play("one", left.clone()), play("lone", left.clone()), play("one", left.clone())], None, "HomeResume: One 40.0, HomeRecent: First Lone, HomeAdded: Second First"),
            // to its end, or hardly begun: nothing was left off
            (vec![play("one", json!({ "duration": 190, "length": 200 })), play("lone", left.clone())], None, "HomeRecent: First Lone, HomeAdded: Second First"),
            (vec![play("one", json!({ "duration": 0.5, "length": 200 }))], None, "HomeRecent: First, HomeAdded: Second First"),
            // what cannot be played here, and what came from Spotify, is passed over
            (vec![play("mute", left.clone()), play("lone", json!({ "duration": 9, "imported": "spotify", "isSkip": true })), play("one", left.clone())], None, "HomeResume: One 40.0, HomeRecent: Mute Lone First, HomeAdded: Second First"),
            // the player's own song comes first, and says so also when it is over
            (vec![play("one", left.clone())], Some(Held { id: "lone", at: 61.0, length: 100.0 }), "HomeResume: Lone 61.0, HomeRecent: First, HomeAdded: Second First"),
            (vec![play("one", left.clone())], Some(Held { id: "lone", at: 95.0, length: 100.0 }), "HomeRecent: First, HomeAdded: Second First"),
        ] { assert_eq!(short(&home(&s, &plays, held, true, L)), want); }
        let r = &home(&s, &[play("one", left)], None, true, L)[0];
        assert_eq!((r.label.as_str(), r.share, r.quiet), ("Resume at 0:40", 0.2, true));
        let none = Library::build(Tables::default());
        let s = Shown { lib: &none, out: &out, kept: &|_| false };
        assert_eq!((short(&home(&s, &[], None, true, L)), home(&s, &[], None, false, L).len()), ("HomeEmpty: ".into(), 0));
    }
}
