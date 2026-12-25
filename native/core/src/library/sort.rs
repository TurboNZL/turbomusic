//! Every list's sort orders. A missing rating, date or album goes last whichever way the column runs.
use super::*;
use derive::strength;
use icu_collator::{options::{CollatorOptions, Strength}, preferences::CollationNumericOrdering, Collator, CollatorBorrowed, CollatorPreferences};
use std::cmp::Ordering::{self, *};

/// Text order as people expect it. `names`: accents and capitals do not count and "9" comes before "10". `exact`: they do.
pub struct Collate { names: CollatorBorrowed<'static>, exact: CollatorBorrowed<'static> }
impl Collate {
    pub fn new() -> Collate {
        // the order for no language in particular; the web app uses the browser's own language, which only differs for letters like the Swedish ones
        let make = |s: Strength, numeric: bool| { let mut o = CollatorOptions::default(); o.strength = Some(s); let mut p = CollatorPreferences::default(); if numeric { p.numeric_ordering = Some(CollationNumericOrdering::True); } Collator::try_new(p, o).expect("built in") };
        Collate { names: make(Strength::Primary, true), exact: make(Strength::Tertiary, false) }
    }
}
impl Default for Collate { fn default() -> Self { Self::new() } }
impl Library {
    pub fn by_name(&self, a: &str, b: &str) -> Ordering { self.collate.names.compare(a, b) }
    pub(super) fn by_text(&self, a: &str, b: &str) -> Ordering { self.collate.exact.compare(a, b) }
}
fn turn(o: Ordering, desc: bool) -> Ordering { if desc { o.reverse() } else { o } }
fn num(a: f64, b: f64) -> Ordering { js::order(a - b) }
/// something before nothing; None when both or neither have it
fn missing_last<T>(a: Option<T>, b: Option<T>) -> Option<Ordering> { match (a.is_some(), b.is_some()) { (true, false) => Some(Less), (false, true) => Some(Greater), _ => None } }
fn there(s: &Option<String>) -> Option<&str> { s.as_deref().filter(|x| !x.is_empty()) }

pub fn tracks<'a>(lib: &Library, mut xs: Vec<&'a Track>, key: &str, desc: bool, plays: &dyn Fn(&str) -> f64) -> Option<Vec<&'a Track>> {
    if !["rating", "title", "artist", "album", "comparisons", "memories", "released", "plays"].contains(&key) { return None; }
    xs.sort_by(|a, b| {
        let last = match key { "album" => missing_last(there(&a.album_title), there(&b.album_title)), "released" => missing_last(there(&a.release_date), there(&b.release_date)), _ => None };
        last.unwrap_or_else(|| turn(match key {
            "rating" => num(a.effective_rating, b.effective_rating).then_with(|| num(a.elo, b.elo)),
            "title" => lib.by_name(&a.title, &b.title),
            "artist" => lib.by_name(&a.artist_name, &b.artist_name).then_with(|| lib.by_name(&a.title, &b.title)),
            "album" => lib.by_name(a.album_title.as_deref().unwrap_or(""), b.album_title.as_deref().unwrap_or("")).then_with(|| lib.by_name(&a.title, &b.title)),
            "comparisons" => a.comparisons.cmp(&b.comparisons),
            "memories" => num(a.memories(), b.memories()).then_with(|| num(a.effective_rating, b.effective_rating)),
            "plays" => num(plays(&a.id), plays(&b.id)).then_with(|| num(a.effective_rating, b.effective_rating)),
            _ => lib.by_text(a.release_date.as_deref().unwrap_or(""), b.release_date.as_deref().unwrap_or("")),
        }, desc))
    });
    Some(xs)
}
fn memories(lib: &Library, ids: &[String]) -> f64 { ids.iter().filter_map(|id| lib.track(id)).map(Track::memories).sum() }

pub fn albums<'a>(lib: &Library, mut xs: Vec<&'a Album>, key: &str, desc: bool) -> Option<Vec<&'a Album>> {
    if !["title", "artist", "rating", "tracks", "memories", "released"].contains(&key) { return None; }
    xs.sort_by(|a, b| match key { "rating" => missing_last(a.rating, b.rating), "released" => missing_last(there(&a.release_date), there(&b.release_date)), _ => None }.unwrap_or_else(|| turn(match key {
        "title" => lib.by_name(&a.title, &b.title),
        "artist" => lib.by_name(&a.artist_name, &b.artist_name).then_with(|| lib.by_name(&a.title, &b.title)),
        "rating" => num(a.strength, b.strength).then_with(|| num(a.rating.unwrap_or(0.0), b.rating.unwrap_or(0.0))), // by how many good tracks, then by the average
        "tracks" => a.track_ids.len().cmp(&b.track_ids.len()),
        "memories" => num(memories(lib, &a.track_ids), memories(lib, &b.track_ids)),
        _ => lib.by_text(a.release_date.as_deref().unwrap_or(""), b.release_date.as_deref().unwrap_or("")),
    }, desc)));
    Some(xs)
}

pub struct ArtistRow { pub id: String, pub name: String, pub image: Option<Value>, pub tracks: usize, pub albums: usize, pub memories: f64, pub rating: Option<f64>, pub strength: f64 }
impl ArtistRow { pub fn json(&self) -> Value { let mut v = json!({ "id": self.id, "name": self.name, "tracks": self.tracks, "albums": self.albums, "memories": self.memories, "rating": self.rating, "strength": self.strength }); if let Some(i) = &self.image { v["image"] = i.clone(); } v } }
/// Every artist with what they lead.
pub fn artist_rows(lib: &Library) -> Vec<ArtistRow> {
    let mut by: HashMap<&str, Vec<&Track>> = HashMap::new();
    for t in lib.tracks() { for l in &t.leads { by.entry(&l.id).or_default().push(t); } }
    lib.artists.iter().map(|a| {
        let ts = by.get(a.id.as_str()).map_or(&[][..], Vec::as_slice);
        let rated: Vec<f64> = ts.iter().map(|t| t.effective_rating).filter(|x| *x > 0.001).collect();
        ArtistRow { id: a.id.clone(), name: js::words(&a.data, "name").into(), image: a.data.get("image").cloned(), tracks: ts.len(), albums: ts.iter().filter_map(|t| t.album_id.as_ref()).collect::<std::collections::HashSet<_>>().len(), memories: ts.iter().map(|t| t.memories()).sum(), rating: (!rated.is_empty()).then(|| rated.iter().sum::<f64>() / rated.len() as f64), strength: strength(rated) }
    }).collect()
}
pub fn artists(lib: &Library, mut xs: Vec<ArtistRow>, key: &str, desc: bool) -> Option<Vec<ArtistRow>> {
    if !["name", "tracks", "albums", "rating", "memories"].contains(&key) { return None; }
    xs.sort_by(|a, b| (if key == "rating" { missing_last(a.rating, b.rating) } else { None }).unwrap_or_else(|| turn(match key {
        "name" => lib.by_name(&a.name, &b.name), "tracks" => a.tracks.cmp(&b.tracks), "albums" => a.albums.cmp(&b.albums), "memories" => num(a.memories, b.memories),
        _ => num(a.strength, b.strength).then_with(|| num(a.rating.unwrap_or(0.0), b.rating.unwrap_or(0.0))),
    }, desc).then_with(|| lib.by_name(&a.name, &b.name))));
    Some(xs)
}

pub struct EraRow<'a> { pub era: &'a Era, pub albums: Vec<&'a Album>, pub singles: Vec<&'a Track>, pub cover: Option<String>, /** its newest release date, "" without any */ pub newest: String }
impl EraRow<'_> { pub fn json(&self) -> Value { json!({ "id": self.era.id, "albums": self.albums.iter().map(|a| &a.id).collect::<Vec<_>>(), "singles": self.singles.iter().map(|t| &t.id).collect::<Vec<_>>(), "cover": self.cover, "newest": self.newest }) } }
pub fn era_rows(lib: &Library) -> Vec<EraRow<'_>> {
    lib.eras.iter().map(|e| {
        let albums: Vec<&Album> = e.album_ids.iter().filter_map(|id| lib.album(id)).collect(); let singles: Vec<&Track> = e.track_ids.iter().filter_map(|id| lib.track(id)).collect();
        let newest = albums.iter().filter_map(|a| there(&a.release_date)).chain(singles.iter().filter_map(|t| there(&t.release_date))).max_by(|x, y| js::compare(x, y)).unwrap_or("").to_owned();
        EraRow { cover: js::text(&e.data, "cover").map(Into::into).or_else(|| albums.iter().find_map(|a| there(&a.cover).map(Into::into))), era: e, albums, singles, newest }
    }).collect()
}
pub fn eras<'a>(lib: &Library, mut xs: Vec<EraRow<'a>>, key: &str, desc: bool) -> Option<Vec<EraRow<'a>>> {
    if !["name", "albums", "items", "newest"].contains(&key) { return None; }
    let some = |s: &str| (!s.is_empty()).then_some(());
    xs.sort_by(|a, b| (if key == "newest" { missing_last(some(&a.newest), some(&b.newest)) } else { None }).unwrap_or_else(|| turn(match key {
        "name" => lib.by_name(&a.era.name, &b.era.name), "albums" => a.albums.len().cmp(&b.albums.len()), "items" => (a.albums.len() + a.singles.len()).cmp(&(b.albums.len() + b.singles.len())), _ => lib.by_text(&a.newest, &b.newest),
    }, desc).then_with(|| lib.by_name(&a.era.name, &b.era.name))));
    Some(xs)
}

/// What an era holds, side by side: albums and singles in one list.
#[derive(Clone, Copy)]
pub enum EraItem<'a> { Album(&'a Album), Single(&'a Track) }
impl<'a> EraItem<'a> {
    pub fn id(&self) -> &'a str { match self { Self::Album(a) => &a.id, Self::Single(t) => &t.id } }
    fn title(&self) -> &'a str { match self { Self::Album(a) => &a.title, Self::Single(t) => &t.title } }
    fn artist(&self) -> &'a str { match self { Self::Album(a) => &a.artist_name, Self::Single(t) => &t.artist_name } }
    fn date(&self) -> Option<&'a str> { match self { Self::Album(a) => there(&a.release_date), Self::Single(t) => there(&t.release_date) } }
    fn rating(&self) -> Option<f64> { match self { Self::Album(a) => a.rating, Self::Single(t) => (t.effective_rating > 0.001).then_some(t.effective_rating) } }
    fn strength(&self) -> f64 { match self { Self::Album(a) => a.strength, Self::Single(t) => strength([t.effective_rating]) } }
    fn memories(&self, lib: &Library) -> f64 { match self { Self::Album(a) => memories(lib, &a.track_ids), Self::Single(t) => t.memories() } }
    fn tracks(&self) -> usize { match self { Self::Album(a) => a.track_ids.len(), Self::Single(_) => 1 } }
}
pub fn era_items<'a>(lib: &'a Library, era: &Era) -> Vec<EraItem<'a>> { era.album_ids.iter().filter_map(|id| lib.album(id).map(EraItem::Album)).chain(era.track_ids.iter().filter_map(|id| lib.track(id).map(EraItem::Single))).collect() }
pub fn in_era<'a>(lib: &Library, mut xs: Vec<EraItem<'a>>, key: &str, desc: bool) -> Option<Vec<EraItem<'a>>> {
    if !["released", "title", "artist", "rating", "memories", "tracks"].contains(&key) { return None; }
    xs.sort_by(|a, b| match key { "released" => missing_last(a.date(), b.date()), "rating" => missing_last(a.rating(), b.rating()), _ => None }.unwrap_or_else(|| turn(match key {
        "released" => lib.by_text(a.date().unwrap_or(""), b.date().unwrap_or("")), "title" => lib.by_name(a.title(), b.title()), "artist" => lib.by_name(a.artist(), b.artist()),
        "rating" => num(a.strength(), b.strength()).then_with(|| num(a.rating().unwrap_or(0.0), b.rating().unwrap_or(0.0))), "memories" => num(a.memories(lib), b.memories(lib)), _ => a.tracks().cmp(&b.tracks()),
    }, desc).then_with(|| lib.by_name(a.title(), b.title()))));
    Some(xs)
}

/// The ids of a list in this order.
pub(super) fn ids(lib: &Library, list: &str, id: &str, key: &str, desc: bool, plays: &Value) -> Option<Vec<String>> {
    Some(match list {
        "tracks" => tracks(lib, lib.tracks().collect(), key, desc, &|id| plays[id].as_f64().unwrap_or(0.0))?.into_iter().map(|t| t.id.clone()).collect(),
        "albums" => albums(lib, lib.albums.iter().collect(), key, desc)?.into_iter().map(|a| a.id.clone()).collect(),
        "artists" => artists(lib, artist_rows(lib), key, desc)?.into_iter().map(|a| a.id).collect(),
        "eras" => eras(lib, era_rows(lib), key, desc)?.into_iter().map(|e| e.era.id.clone()).collect(),
        "era" => in_era(lib, era_items(lib, lib.era(id)?), key, desc)?.into_iter().map(|x| x.id().to_owned()).collect(),
        _ => return None,
    })
}
