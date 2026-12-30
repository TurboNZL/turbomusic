//! Home: what is on it, in which order and with which words. Both apps draw exactly this. Words, order and what counts as "left off" are the web app's (`Home.tsx`).
//! What it looks like was approved by the owner on 2026-12-28; where each thing stands is the app's layout (layout.rs).

use crate::layout::Slot;
use crate::menus::{Act, Deed, Feature, Icon, Part};
use crate::pages::{Shown, clock, day, made};
use crate::past::{Day, Past};
use crate::question::Pair;
use serde::Serialize;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use turbomusic_core::js;
use turbomusic_core::library::{Album, Row, Track, entities};

/// One part of the page. `quiet`: only in sight while nothing plays.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Section {
    pub id: Feature, pub part: Part, /** the part of the app's layout it stands in */ pub slot: &'static str, pub title: String, pub icon: Option<Icon>, /** things as `Shown` tells them */ pub rows: Vec<Value>,
    /** pressing it does this; for `Rows` that is pressing one of them, whose id is added as `first` */ pub act: Option<Act>, /** what that press is called */ pub label: String, /** a line of small words under the title, or the text of a note */ pub text: String,
    /** what else can be pressed in it: one with an icon stands beside the title, the others under the rows */ pub picks: Vec<Pick>,
    /** how far along the first row is, 0 to 1 */ pub share: f64, pub quiet: bool,
}
/// A button of a part.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Pick { pub label: String, pub icon: Option<Icon>, pub act: Act, /** what it is called when it is only heard */ pub said: String }
impl Section { fn new(id: Feature, part: Part, title: &str) -> Section { Section { id, part, slot: "", title: title.into(), icon: None, rows: Vec::new(), act: None, label: String::new(), text: String::new(), picks: Vec::new(), share: 0.0, quiet: false } } }

/// What goes on around the page.
pub struct Around<'a> {
    /** the newest plays, newest first */ pub plays: &'a [Row], /** the song the player of this device has */ pub here: Option<&'a str>, /** the library is here as a whole, so that an empty one may be called empty */ pub settled: bool,
    pub past: &'a Past, /** milliseconds since 1970 */ pub now: f64, /** the day that is here */ pub today: Day, /** the two songs that are asked about */ pub pair: Option<&'a Pair>,
}

const MOST: usize = 12;
/// how many songs "Rediscover" shows, and how long they have not been heard
const LOVED: (usize, f64) = (4, 30.0 * 86_400_000.0);
/// how many songs "Try something new" plays, how many of one album, and how many covers it shows
const NEW: (usize, usize, usize) = (25, 2, 3);

/// The order is the layout's; without a place in it, nothing is worked out.
pub fn home(s: &Shown, a: &Around, layout: &[Slot]) -> Vec<Section> {
    let some = |id, part, title: &str, rows: Vec<Value>| (!rows.is_empty()).then(|| Section { rows, ..Section::new(id, part, title) });
    let list = |name: &str, ids: Vec<&str>| Some(Act { act: Deed::Play, of: json!({ "kind": "list", "id": "", "name": name, "ids": ids }) });
    let mut v: Vec<Section> = layout.iter().flat_map(|l| l.1.iter().map(move |f| (l.0, f))).filter_map(|(slot, f)| match f {
        Feature::HomeResume => {
            // the player bar says it already
            let (id, at, length) = left_off(s, a.plays).filter(|l| a.here != Some(&l.0))?;
            let row = s.song(s.lib.track(&id)?);
            Some(Section { rows: vec![row], act: Some(Act { act: Deed::Resume, of: json!({ "id": id, "at": at }) }), label: format!("Resume at {}", clock(at)), share: if length > 0.0 { (at / length).clamp(0.0, 1.0) } else { 0.0 }, quiet: true, ..Section::new(*f, Part::Resume, "Pick up where you left off") })
        }
        Feature::HomeRecent => some(*f, Part::Shelf, "Recently played", recent(s, a.plays)),
        Feature::HomeAdded => some(*f, Part::Shelf, "Latest additions", added(s)),
        Feature::HomeRediscover => {
            let l = rediscover(s, a);
            Some(Section { act: list("Rediscover", l.iter().map(|t| t.id.as_str()).collect()), ..some(*f, Part::Rows, "Rediscover", l.into_iter().map(|t| s.song(t)).collect())? })
        }
        Feature::HomeSomethingNew => {
            let l = something_new(s, a);
            let mut covers = HashSet::new();
            let rows = l.iter().filter(|t| t.cover.as_ref().is_some_and(|c| covers.insert(c.clone()))).take(NEW.2).map(|t| s.song(t)).collect::<Vec<_>>();
            let rows = if rows.is_empty() { l.iter().take(1).map(|t| s.song(t)).collect() } else { rows };
            Some(Section { act: list("Try something new", l.iter().map(|t| t.id.as_str()).collect()), text: "Never played".into(), label: "Play songs you have never played".into(), ..some(*f, Part::Mix, "Try something new", rows)? })
        }
        Feature::HomeOnThisDay => {
            let (d, id, _) = a.past.days.iter().find(|d| (d.0.1, d.0.2) == (a.today.1, a.today.2) && d.0.0 < a.today.0 && s.lib.track(&d.1).is_some_and(|t| can(s, t)))?;
            let t = s.lib.track(id)?;
            let mut row = s.song(t);
            row["sub"] = json!(format!("{} · {}", t.artist_name, day(&format!("{:04}-{:02}-{:02}", d.0, d.1, d.2))));
            Some(Section { rows: vec![row], act: list("On this day", vec![id.as_str()]), ..Section::new(*f, Part::Rows, &ago(a.today.0 - d.0)) })
        }
        Feature::HomeNotes => note(s).map(|(row, text)| Section { rows: vec![row], text, ..Section::new(*f, Part::Note, "From your notes") }),
        Feature::HomeQuestion => {
            let (a, b) = a.pair?;
            let (x, y) = (s.lib.track(a)?, s.lib.track(b)?);
            let vote = |label: &str, said: String, winner: Option<&str>| Pick { label: label.into(), icon: None, act: Act { act: Deed::Vote, of: json!({ "a": a, "b": b, "winner": winner }) }, said };
            Some(Section { rows: vec![s.song(x), s.song(y)], act: Some(Act { act: Deed::Listen, of: json!({}) }), label: "Listen to".into(), picks: vec![
                vote("This one", format!("{} is better", x.title), Some(a)), vote("About the same", "Both are as good".into(), None), vote("This one", format!("{} is better", y.title), Some(b)),
                Pick { label: "Another question".into(), icon: Some(Icon::RefreshCw), act: Act { act: Deed::Another, of: json!({}) }, said: "Another question".into() },
            ], ..Section::new(*f, Part::Duel, "Which one is better?") })
        }
        _ => None,
    }.map(|x| Section { slot, ..x })).collect();
    if v.is_empty() && a.settled { v.push(Section { icon: Some(Icon::Disc3), ..Section::new(Feature::HomeEmpty, Part::Blank, "There is no music in your library yet. What you add in TurboMusic on your computer shows up here.") }); }
    v
}
fn ago(years: i32) -> String {
    const N: [&str; 10] = ["One", "Two", "Three", "Four", "Five", "Six", "Seven", "Eight", "Nine", "Ten"];
    format!("{} {} ago today", N.get(years as usize - 1).map_or(years.to_string(), |n| n.to_string()), if years == 1 { "year" } else { "years" })
}
/// it has a sound, and lists show it
pub fn can(s: &Shown, t: &Track) -> bool { t.file.as_deref().is_some_and(|f| !f.is_empty()) && !s.out.tracks.contains(&t.id) }
/// Loved songs that have not been heard for a month, the best first.
fn rediscover<'a>(s: &Shown<'a>, a: &Around) -> Vec<&'a Track> {
    if !a.past.known { return Vec::new(); }
    let mut l: Vec<&Track> = s.lib.tracks().filter(|t| t.effective_rating >= 8.0 && t.version_of.is_none() && can(s, t) && a.past.last(&t.id, a.plays).is_none_or(|l| l < a.now - LOVED.1)).collect();
    l.sort_by(|x, y| y.effective_rating.total_cmp(&x.effective_rating));
    l.truncate(LOVED.0);
    l
}

/// Intros, skits and the like are never a good "something new" when the title says no more than that.
fn filler(title: &str) -> bool {
    const F: [&str; 11] = ["intro", "outro", "interlude", "skit", "reprise", "commentary", "voicemail", "prelude", "interview", "asmr", "white noise"];
    let low = title.to_lowercase();
    let word = |c: Option<char>| c.is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
    F.iter().find_map(|f| low.match_indices(f).find(|(i, _)| !word(low[..*i].chars().next_back()) && !word(low[i + f.len()..].chars().next())).map(|(i, _)| low[..i].chars().chain(low[i + f.len()..].chars()).filter(|c| c.is_alphanumeric()).count() < 8)).unwrap_or(false)
}
/// How much a song that was never played is likely to be liked, from what was rated: the averages of its artist, its album and its genres, each pulled towards the average of everything while it rests on few songs (`tasteScorer`).
fn taste<'a>(s: &Shown<'a>) -> impl Fn(&Track) -> f64 + use<'a> {
    let rated: Vec<&Track> = s.lib.tracks().filter(|t| t.comparisons >= 3 || js::num(&t.data, "initialRating").unwrap_or(0.0) > 0.0).collect();
    let all = if rated.is_empty() { 5.5 } else { rated.iter().map(|t| t.effective_rating).sum::<f64>() / rated.len() as f64 };
    type Sums<'a> = HashMap<&'a str, (f64, f64)>;
    fn add<'a>(m: &mut Sums<'a>, k: &'a str, r: f64) { let e = m.entry(k).or_default(); *e = (e.0 + r, e.1 + 1.0); }
    let (mut artists, mut albums, mut genres) = (Sums::new(), Sums::new(), Sums::new());
    for t in rated {
        let r = t.effective_rating;
        if !t.artist_id.is_empty() { add(&mut artists, &t.artist_id, r); }
        if let Some(a) = &t.album_id { add(&mut albums, a, r); }
        for g in &t.genres { add(&mut genres, g, r); }
    }
    move |t| {
        let of = |m: &Sums, k: &str| { let g = m.get(k).copied().unwrap_or_default(); (g.0 + 2.0 * all) / (g.1 + 2.0) };
        let genre = if t.genres.is_empty() { all } else { t.genres.iter().map(|g| of(&genres, g)).sum::<f64>() / t.genres.len() as f64 };
        0.5 * if t.artist_id.is_empty() { all } else { of(&artists, &t.artist_id) } + 0.25 * t.album_id.as_deref().map_or(all, |a| of(&albums, a)) + 0.25 * genre
    }
}
/// Songs that were never played, a few of each album, the likeliest favourites first (`tryNewPlaylist`). Another mix every day, the same one all day on every device.
fn something_new<'a>(s: &Shown<'a>, a: &Around) -> Vec<&'a Track> {
    if !a.past.known { return Vec::new(); }
    let score = taste(s);
    let mut fresh: Vec<(f64, &Track)> = s.lib.tracks().filter(|t| t.version_of.is_none() && can(s, t) && !filler(&t.title) && a.past.last(&t.id, a.plays).is_none()).map(|t| (score(t), t)).collect();
    let mean = fresh.iter().map(|f| f.0).sum::<f64>() / fresh.len().max(1) as f64;
    // what is likely not to be liked stays out while enough is left
    if fresh.iter().filter(|f| f.0 >= mean - 0.75).count() >= NEW.0 * 2 { fresh.retain(|f| f.0 >= mean - 0.75); }
    let today = (a.today.0 * 400 + a.today.1 * 31 + a.today.2) as u64;
    for f in &mut fresh { f.0 *= 0.85 + 0.3 * chance(&f.1.id, today); }
    fresh.sort_by(|x, y| y.0.total_cmp(&x.0).then_with(|| x.1.id.cmp(&y.1.id)));
    let mut used: HashMap<&str, usize> = HashMap::new();
    fresh.into_iter().map(|f| f.1).filter(|t| { let n = used.entry(t.album_id.as_deref().unwrap_or(if t.artist_id.is_empty() { &t.id } else { &t.artist_id })).or_default(); *n += 1; *n <= NEW.1 }).take(NEW.0).collect()
}
/// A number from 0 to 1 that is the same for the same song on the same day.
fn chance(id: &str, day: u64) -> f64 {
    let mut h = id.bytes().fold(0xcbf2_9ce4_8422_2325u64 ^ day.wrapping_mul(0x9e37_79b9_7f4a_7c15), |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    h = (h ^ (h >> 33)).wrapping_mul(0xff51_afd7_ed55_8ccd); h ^= h >> 33;
    (h >> 11) as f64 / (1u64 << 53) as f64
}
/// The newest note that says something, with the picture of what it is about.
fn note(s: &Shown) -> Option<(Value, String)> {
    s.lib.groups.iter().filter_map(|g| {
        let text = entities::note_plain(s.lib, js::words(&g.data, "description")).trim().to_owned();
        (!text.is_empty()).then(|| (js::num(&g.data, "createdAt").unwrap_or_else(|| made(&g.id)), g, text))
    }).filter(|(_, g, _)| !js::items(&g.data, "members").iter().any(|m| m["entityId"].as_str().is_some_and(|i| s.out.tracks.contains(i) || s.out.albums.contains(i) || s.out.artists.contains(i))))
        .max_by(|x, y| x.0.total_cmp(&y.0)).map(|(_, g, text)| {
        let about = js::items(&g.data, "members").iter().find_map(|m| match (m["entityType"].as_str()?, m["entityId"].as_str()?) {
            ("track", i) => s.lib.track(i)?.cover.clone(), ("album", i) => s.lib.album(i)?.cover.clone(),
            ("artist", i) => js::text(&s.lib.artists.iter().find(|a| a.id == i)?.data, "image").map(str::to_owned),
            ("era", i) => s.era(s.lib.era(i)?)["cover"].as_str().map(str::to_owned), _ => None,
        });
        (json!({ "kind": "note", "id": g.id, "title": js::words(&g.data, "name"), "sub": "", "cover": about }), text)
    })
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

/// The song that was left in the middle, where, and how long it is: the last play of all devices that can be played here; a song that was heard to its end was not left, and nothing older was either.
fn left_off(s: &Shown, plays: &[Row]) -> Option<(String, f64, f64)> {
    let done = |at: f64, long: f64| long > 0.0 && at >= 0.9 * long;
    let (p, id) = plays.iter().filter(|p| js::text(&p.data, "imported").is_none() && !js::flag(&p.data, "hidden")).find_map(|p| { let id = js::text(&p.data, "trackId")?; s.lib.track(id)?.file.as_deref().filter(|f| !f.is_empty())?; Some((p, id)) })?;
    let (at, long) = (js::num(&p.data, "duration").unwrap_or(0.0), js::num(&p.data, "length").unwrap_or(0.0));
    let ended = if long > 0.0 { done(at, long) } else { !js::flag(&p.data, "isSkip") };
    (!ended && at >= 1.0).then(|| (id.into(), at, long))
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
    fn short(v: &[Section]) -> String { v.iter().map(|s| format!("{}: {}{}", s.id.name(), s.rows.iter().map(|r| r["title"].as_str().unwrap()).collect::<Vec<_>>().join(" "), s.act.as_ref().map_or(String::new(), |a| format!(" {}", a.of.get("at").map_or(String::new(), |n| n.to_string()))))).collect::<Vec<_>>().join(", ") }

    fn around<'a>(plays: &'a [Row], here: Option<&'a str>, settled: bool, past: &'a Past) -> Around<'a> { Around { plays, here, settled, past, now: 1e12, today: (2026, 12, 28), pair: None } }

    #[test] fn what_the_history_adds() {
        let mut t = Tables::default();
        t.add("albums", "x", json!({ "title": "First", "cover": "pic" }).as_object().unwrap());
        for i in 0..5 { t.add("tracks", &format!("new{i}"), json!({ "title": format!("New {i}"), "file": "f", "albums": [{ "albumId": "x" }] }).as_object().unwrap()); }
        for (id, d) in [("old", json!({ "title": "Old love", "file": "f" })), ("fine", json!({ "title": "Heard lately", "file": "f" })), ("best", json!({ "title": "Best", "file": "f" })), ("mute", json!({ "title": "Mute" })), ("skit", json!({ "title": "Skit (Pt. 2)", "file": "f" }))] { t.add("tracks", id, d.as_object().unwrap()); }
        for i in 0..8 {
            t.add("tracks", &format!("low{i}"), json!({ "title": "Low" }).as_object().unwrap());
            for (n, id) in ["best", "mute", "old", "fine"].iter().enumerate() { t.add("votes", &format!("v{n}{i}"), json!({ "trackAId": id, "trackBId": format!("low{i}"), "winnerId": id, "timestamp": i }).as_object().unwrap()); }
        }
        t.add("votes", "w", json!({ "trackAId": "best", "trackBId": "old", "winnerId": "best", "timestamp": 99 }).as_object().unwrap());
        for (id, d) in [("n1", json!({ "name": "Older", "description": "Words", "createdAt": 1, "members": [] })), ("n2", json!({ "name": "The summer record", "description": "Played by hand: {{track:old}}", "createdAt": 5, "members": [{ "entityType": "album", "entityId": "x" }] })), ("n3", json!({ "name": "Empty", "description": " ", "createdAt": 9 }))] { t.add("groups", id, d.as_object().unwrap()); }
        let l = Library::build(t);
        let out = Out::of(&l, true);
        let s = Shown { lib: &l, out: &out, kept: &|_| false };
        const ALL: &[Slot] = &[("left", &[Feature::HomeRediscover]), ("right", &[Feature::HomeSomethingNew, Feature::HomeOnThisDay, Feature::HomeNotes])];
        // nothing is claimed about a history that is not here yet
        assert_eq!(short(&home(&s, &around(&[], None, true, &Past::default()), ALL)), "HomeNotes: The summer record");
        let long = 1e12 - LOVED.1 - 1.0;
        let past = Past { known: true, last: [("old", long), ("best", 5.0), ("fine", long)].map(|(i, n)| (i.to_owned(), n)).into(), days: vec![((2025, 12, 29), "best".into(), 1.0), ((2023, 12, 28), "old".into(), 1.0)] };
        let mut heard = play("fine", json!({})); heard.data.insert("timestamp".into(), json!(1e12 - 5.0));
        let plays = [heard];
        let h = home(&s, &around(&plays, None, true, &past), ALL);
        assert_eq!(h.iter().map(|x| (x.slot, x.part, x.title.as_str())).collect::<Vec<_>>(), vec![("left", Part::Rows, "Rediscover"), ("right", Part::Mix, "Try something new"), ("right", Part::Rows, "Three years ago today"), ("right", Part::Note, "From your notes")]);
        assert_eq!((h[0].rows[0]["title"].as_str(), h[0].act.as_ref().unwrap().of["ids"].clone()), (Some("Best"), json!(["best", "old"])));
        // two of the one album, no skit, one cover
        assert_eq!((h[1].act.as_ref().unwrap().of["ids"].as_array().unwrap().len(), h[1].rows.len()), (2, 1));
        assert_eq!(home(&s, &around(&plays, None, true, &past), ALL)[1], h[1]);
        assert_eq!((h[2].rows[0]["sub"].as_str().unwrap().ends_with("28 Dec 2023"), h[2].act.as_ref().unwrap().of["ids"].clone()), (true, json!(["old"])));
        assert_eq!((h[3].rows[0]["cover"].as_str(), h[3].text.as_str()), (Some("pic"), "Played by hand: TRACK · Old love · Unknown artist"));
        assert_eq!([1, 2, 11].map(ago), ["One year ago today", "Two years ago today", "11 years ago today"]);
        assert_eq!(["Intro", "Skit (Pt. 2)", "Introduction", "Interlude for the whole city"].map(filler), [true, true, false, false]);
    }
    #[test] fn the_question() {
        let l = lib();
        let out = Out::of(&l, true);
        let s = Shown { lib: &l, out: &out, kept: &|_| false };
        let (past, pair) = (Past::default(), ("one".to_owned(), "lone".to_owned()));
        const ASK: &[Slot] = &[("page", &[Feature::HomeQuestion])];
        assert_eq!(short(&home(&s, &around(&[], None, false, &past), ASK)), "");
        let h = home(&s, &Around { pair: Some(&pair), ..around(&[], None, true, &past) }, ASK);
        assert_eq!((short(&h).as_str(), h[0].act.as_ref().unwrap().act), ("HomeQuestion: One Lone ", Deed::Listen));
        assert_eq!(h[0].picks.iter().map(|p| (p.label.as_str(), p.said.as_str(), p.act.of["winner"].as_str())).collect::<Vec<_>>(), vec![("This one", "One is better", Some("one")), ("About the same", "Both are as good", None), ("This one", "Lone is better", Some("lone")), ("Another question", "Another question", None)]);
    }
    #[test] fn what_is_on_it() {
        let l = lib();
        let out = Out::of(&l, true);
        let s = Shown { lib: &l, out: &out, kept: &|_| false };
        let left = json!({ "duration": 40, "length": 200, "isSkip": true });
        for (plays, here, want) in [
            (vec![], None, "HomeAdded: Second First"),
            (vec![play("one", left.clone()), play("lone", left.clone()), play("one", left.clone())], None, "HomeResume: One 40.0, HomeRecent: First Lone, HomeAdded: Second First"),
            // to its end, or hardly begun: nothing was left off
            (vec![play("one", json!({ "duration": 190, "length": 200 })), play("lone", left.clone())], None, "HomeRecent: First Lone, HomeAdded: Second First"),
            (vec![play("one", json!({ "duration": 0.5, "length": 200 }))], None, "HomeRecent: First, HomeAdded: Second First"),
            // what cannot be played here, and what came from Spotify, is passed over
            (vec![play("mute", left.clone()), play("lone", json!({ "duration": 9, "imported": "spotify", "isSkip": true })), play("one", left.clone())], None, "HomeResume: One 40.0, HomeRecent: Mute Lone First, HomeAdded: Second First"),
            // the player bar has it already
            (vec![play("one", left.clone())], Some("one"), "HomeRecent: First, HomeAdded: Second First"),
            (vec![play("one", left.clone())], Some("lone"), "HomeResume: One 40.0, HomeRecent: First, HomeAdded: Second First"),
        ] { assert_eq!(short(&home(&s, &around(&plays, here, true, &Past::default()), L)), want); }
        let r = &home(&s, &around(&[play("one", left)], None, true, &Past::default()), L)[0];
        assert_eq!((r.label.as_str(), r.share, r.quiet), ("Resume at 0:40", 0.2, true));
        let none = Library::build(Tables::default());
        let s = Shown { lib: &none, out: &out, kept: &|_| false };
        assert_eq!((short(&home(&s, &around(&[], None, true, &Past::default()), L)), home(&s, &around(&[], None, false, &Past::default()), L).len()), ("HomeEmpty: ".into(), 0));
    }
}
