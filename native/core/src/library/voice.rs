//! What the car and a voice can reach: the lists Android Auto browses, "play <something>", and the library as short text for an assistant to choose from.
//! Taken over from the first Android app (`LibraryIndex.kt`, `MusicHooks.kt`). Only songs with a sound file count here.
//!
//! A place in the library is a text that travels: `album/<id>`, `playlist/<id>`, `singles`, `artist/<id>`. TurboDroid Auto keeps such texts
//! (docs/turbosuite-hooks.md there), so their form does not change.
use super::{js, json, Album, Library, Track, Value};

fn plays(t: &Track) -> bool { t.file.as_deref().is_some_and(|f| !f.is_empty()) }
fn songs<'a>(lib: &'a Library, ids: &'a [String]) -> impl Iterator<Item = &'a Track> { ids.iter().filter_map(|i| lib.track(i)).filter(|t| plays(t)) }

/// The songs of a playlist: its own, or those of its albums and releases front to back. A song on two of them plays once.
pub fn playlist_songs(lib: &Library, id: &str) -> Vec<String> {
    let Some(p) = lib.playlists.iter().find(|p| p.id == id) else { return Vec::new() };
    if p.data.get("kind").and_then(Value::as_str) != Some("albums") { return js::texts(&p.data, "trackIds").into_iter().filter(|t| lib.track(t).is_some()).collect(); }
    js::unique(js::texts(&p.data, "albumIds").iter().flat_map(|a| lib.album(a).map(|a| a.track_ids.clone()).or_else(|| lib.releases.iter().find(|r| r.id == *a).map(|r| r.track_ids.clone())).unwrap_or_default()).filter(|t| lib.track(t).is_some()))
}
/// Every song of a place that can be played, in its order.
pub fn songs_of(lib: &Library, place: &str) -> Vec<String> {
    let ids = |v: &[String]| songs(lib, v).map(|t| t.id.clone()).collect();
    match place.split_once('/') {
        Some(("album", id)) => lib.album(id).map(|a| ids(&a.track_ids)).unwrap_or_default(),
        Some(("playlist", id)) => ids(&playlist_songs(lib, id)),
        Some(("artist", id)) => js::unique(albums_of(lib, id).iter().flat_map(|a| ids(&a.track_ids) as Vec<String>).chain(lib.tracks().filter(|t| plays(t) && t.leads.iter().any(|l| l.id == id)).map(|t| t.id.clone()))),
        None if place == "singles" => singles(lib).iter().map(|t| t.id.clone()).collect(),
        _ => Vec::new(),
    }
}
pub fn albums(lib: &Library) -> Vec<&Album> { let mut v: Vec<&Album> = lib.albums.iter().filter(|a| songs(lib, &a.track_ids).next().is_some()).collect(); v.sort_by(|a, b| lib.by_name(&a.title, &b.title)); v }
pub fn singles(lib: &Library) -> Vec<&Track> { let mut v: Vec<&Track> = lib.singles().filter(|t| plays(t)).collect(); v.sort_by(|a, b| lib.by_name(&a.title, &b.title)); v }
fn leads(a: &Album, artist: &str) -> bool { if a.leads.is_empty() { a.artist_id == artist } else { a.leads.iter().any(|l| l.id == artist) } }
fn albums_of<'a>(lib: &'a Library, artist: &str) -> Vec<&'a Album> { albums(lib).into_iter().filter(|a| leads(a, artist)).collect() }
/// Artists who lead an album or a single that can be played, by name: id, name.
pub fn artists(lib: &Library) -> Vec<(&str, &str)> {
    let mut there = std::collections::HashSet::new();
    for a in lib.albums.iter().filter(|a| songs(lib, &a.track_ids).next().is_some()) { there.insert(a.artist_id.as_str()); there.extend(a.leads.iter().map(|l| l.id.as_str())); }
    for t in lib.singles().filter(|t| plays(t)) { there.insert(t.artist_id.as_str()); there.extend(t.leads.iter().map(|l| l.id.as_str())); }
    let mut v: Vec<(&str, &str)> = lib.artists.iter().filter(|a| there.contains(a.id.as_str())).map(|a| (a.id.as_str(), js::words(&a.data, "name"))).filter(|a| !a.1.is_empty()).collect();
    v.sort_by(|a, b| lib.by_name(a.1, b.1));
    v
}
fn playlists(lib: &Library) -> Vec<(&str, &str)> { let mut v: Vec<(&str, &str)> = lib.playlists.iter().map(|p| (p.id.as_str(), js::text(&p.data, "name").unwrap_or("Playlist"))).collect(); v.sort_by(|a, b| lib.by_name(a.1, b.1)); v }

/// What the car shows under a place. `play` says whether an item is a song (`t/<song>/<place>`) or opens.
pub fn children(lib: &Library, place: &str) -> Option<Value> {
    let folder = |id: &str, title: &str| json!({ "id": id, "title": title, "play": false });
    let album = |a: &&Album| json!({ "id": format!("album/{}", a.id), "title": a.title, "sub": a.artist_name, "cover": a.cover, "play": false, "kind": "album" });
    let song = |t: &Track, place: &str| json!({ "id": format!("t/{}/{place}", t.id), "title": t.title, "sub": t.artist_name, "album": t.album_title, "cover": t.cover, "file": t.file, "play": true });
    Some(match place {
        "root" => json!([folder("albums", "Albums"), folder("artists", "Artists"), folder("playlists", "Playlists"), folder("singles", "Singles")]),
        "albums" => albums(lib).iter().map(album).collect(),
        "artists" => artists(lib).iter().map(|a| folder(&format!("artist/{}", a.0), a.1)).collect(),
        "playlists" => playlists(lib).iter().map(|p| { let mut v = folder(&format!("playlist/{}", p.0), p.1); v["kind"] = "playlist".into(); v["cover"] = json!(lib.playlists.iter().find(|x| x.id == p.0).and_then(|x| js::text(&x.data, "cover"))); v }).collect(),
        "singles" => singles(lib).iter().map(|t| song(t, place)).collect(),
        _ => match place.split_once('/')? {
            // an artist's albums, then the songs of theirs that are on none
            ("artist", id) => albums_of(lib, id).iter().map(album).chain(singles(lib).iter().filter(|t| t.leads.iter().any(|l| l.id == id)).map(|t| song(t, "singles"))).collect(),
            ("t", rest) => { let (id, from) = rest.split_once('/').unwrap_or((rest, "")); song(lib.track(id).filter(|t| plays(t))?, from) }
            ("album" | "playlist", _) => songs_of(lib, place).iter().filter_map(|i| lib.track(i)).map(|t| song(t, place)).collect(),
            _ => return None,
        }
    })
}

/// A name as it is compared with what somebody said: small letters without accents, words apart by one space.
fn heard(s: &str) -> String {
    let flat = icu_normalizer::DecomposingNormalizerBorrowed::new_nfd().normalize(s).to_lowercase();
    let mut out = String::new();
    for c in flat.chars() {
        // an accent on its own, and the apostrophe nobody says
        if matches!(c, '\u{300}'..='\u{36f}' | '\'' | '\u{2019}') { continue; }
        if c.is_alphanumeric() { out.push(c); } else if !out.ends_with(' ') { out.push(' '); }
    }
    out.trim().into()
}
/// 0 to 100: how well a name matches what was said (both as `heard`)
fn score(name: &str, said: &str) -> i32 {
    if name.is_empty() || said.is_empty() { return 0; }
    if name == said { return 100; }
    if name.starts_with(said) || (name.chars().count() >= 3 && said.starts_with(name)) { return 80; }
    if name.contains(said) { return 70; }
    let words: std::collections::HashSet<&str> = name.split(' ').collect();
    let (hits, all) = said.split(' ').fold((0, 0), |(h, n), w| (h + words.contains(w) as i32, n + 1));
    if hits == all { 60 } else { hits * 50 / all }
}

#[derive(Debug, PartialEq)]
pub struct Hit { pub track: String, /** the place it plays from */ pub from: String, /** how to name it in an answer */ pub say: String }

/// "play <song>", "<song> by <artist>", "<album>", "<playlist>" or "<artist>": the best match, the first of equals.
pub fn find(lib: &Library, said: &str) -> Option<Hit> {
    let mut rest = said.trim();
    let small = rest.to_ascii_lowercase();
    let the = small.strip_prefix("the ").unwrap_or(&small);
    for kind in ["song ", "track ", "album ", "playlist ", "artist "] { if let Some(r) = the.strip_prefix(kind) { rest = &rest[rest.len() - r.len()..]; break; } }
    let whole = heard(rest);
    if whole.is_empty() { return None; }
    // "Stand by me" is a song too: what was said is tried whole first, and then as a song by somebody
    let mut best: Option<(i32, Hit)> = None;
    let mut add = |s: i32, track: &str, from: String, say: String| if s >= 50 && best.as_ref().is_none_or(|b| s > b.0) { best = Some((s, Hit { track: track.into(), from, say })); };
    let named = |t: &Track| if t.artist_name.trim().is_empty() { t.title.clone() } else { format!("{} by {}", t.title, t.artist_name) };
    let split = whole.rsplit_once(" by ");
    let mut song = |t: &Track, from: &str| {
        let title = heard(&t.title);
        let own = score(&title, &whole);
        if split.is_none() || own == 100 { add(own + 1, &t.id, from.into(), named(t)); }
        if let Some((name, artist)) = split { if score(&heard(&t.artist_name), artist) >= 50 { add(score(&title, name) + 1, &t.id, from.into(), named(t)); } }
    };
    let (albums, singles) = (albums(lib), singles(lib));
    for a in &albums { let from = format!("album/{}", a.id); for t in songs(lib, &a.track_ids) { song(t, &from); } }
    for t in &singles { song(t, "singles"); }
    for a in &albums {
        let title = heard(&a.title);
        let s = match split { None => score(&title, &whole), Some((name, artist)) => score(&title, &whole).max(if score(&heard(&a.artist_name), artist) >= 50 { score(&title, name) } else { 0 }) };
        // without its artist an album whose name only shares a word with "x by y" is not meant
        if split.is_none() || s >= 80 { if let Some(t) = songs(lib, &a.track_ids).next() { add(s, &t.id, format!("album/{}", a.id), format!("the album {}", a.title)); } }
    }
    let sure = |s: i32| split.is_none() || s >= 80;
    for (id, name) in playlists(lib) { let s = score(&heard(name), &whole); if s >= 50 && sure(s) { if let Some(t) = songs_of(lib, &format!("playlist/{id}")).first() { add(s, t, format!("playlist/{id}"), format!("the playlist {name}")); } } }
    for (id, name) in artists(lib) {
        let s = score(&heard(name), &whole) - 1;
        if s < 50 || !sure(s) { continue; }
        if let Some((a, t)) = albums_of(lib, id).first().and_then(|a| Some((a, songs(lib, &a.track_ids).next()?))) { add(s, &t.id, format!("album/{}", a.id), format!("music by {name}")); }
        else if let Some(t) = songs_of(lib, &format!("artist/{id}")).first() { add(s, t, format!("artist/{id}"), format!("music by {name}")); }
    }
    best.map(|b| b.1)
}

/// The library as short text: playlists, artists, then songs in a mixed order, so that a library too big for `limit` characters is not cut to the same
/// first albums every time. `chance` gives numbers from 0 up to (not including) 1.
pub fn summary(lib: &Library, limit: usize, mut chance: impl FnMut() -> f64) -> String {
    let mut out = String::new();
    let mut size = 0; // in characters as Android counts them
    let mut part = |label: &str, items: &mut dyn Iterator<Item = String>, up_to: usize| {
        let (mut line, mut n) = (String::new(), 0);
        for i in items { let l = js::length(&i); if size + label.len() + n + l + 5 > up_to { break; } if n > 0 { line.push_str("; "); n += 2; } line.push_str(&i); n += l; }
        if n > 0 { out.push_str(&format!("{label}: {line}\n")); size += label.len() + 3 + n; }
    };
    part("Playlists", &mut playlists(lib).into_iter().map(|p| p.1.to_owned()), limit / 8);
    part("Artists", &mut artists(lib).into_iter().map(|a| a.1.to_owned()), limit / 3);
    let mut all: Vec<&Track> = lib.tracks().filter(|t| plays(t)).collect();
    for i in (1..all.len()).rev() { let j = (chance() * (i + 1) as f64) as usize; all.swap(i, j.min(i)); }
    part("Songs", &mut js::unique(all.into_iter().map(|t| if t.artist_name.trim().is_empty() { t.title.clone() } else { format!("{} by {}", t.title, t.artist_name) })).into_iter(), limit);
    out.trim().into()
}
