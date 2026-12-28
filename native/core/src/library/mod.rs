//! The library as the screens show it: titles, credits, covers, dates, ratings and lists, worked out from the records. Nothing derived is ever stored.
//! From `apps/web/src/lib/{library,covers,defaults,filters,listSort,trackSort,entities,search}.ts`, where the reasons are written down.
//!
//! Records keep fields this app does not know: they sit in `data` and come out again with everything else.
pub mod covers;
mod derive;
pub mod entities;
pub mod filters;
pub mod left_out;
pub mod lineups;
pub mod listens;
pub mod sort;
pub mod voice;

use crate::js::{self, Data};
use crate::ratings::{Model, Ranked, Vote};
use serde_json::{json, Map, Value};
use std::collections::HashMap;

/// One record: its id and what was written in it.
#[derive(Clone, Debug)]
pub struct Row { pub id: String, pub data: Data }
impl Row { fn json(&self) -> Map<String, Value> { let mut m = self.data.clone(); m.insert("id".into(), json!(self.id)); m } }

/// The records that are not deleted, by table, in the order they first came.
#[derive(Default)]
pub struct Tables(pub HashMap<String, Vec<Row>>);
impl Tables {
    pub fn add(&mut self, table: &str, id: &str, data: &Data) { self.0.entry(table.into()).or_default().push(Row { id: id.into(), data: data.clone() }); }
    /// `{ tracks: [{ id, deleted, data }], ... }`
    pub fn read(v: &Value) -> Tables {
        let mut t = Tables::default();
        for (name, rows) in v.as_object().into_iter().flatten() { for r in rows.as_array().into_iter().flatten() { if !js::truthy(r.get("deleted")) { if let (Some(id), Some(d)) = (r["id"].as_str(), r["data"].as_object()) { t.add(name, id, d); } } } }
        t
    }
    fn take(&mut self, table: &str) -> Vec<Row> { self.0.remove(table).unwrap_or_default() }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lead { pub id: String, pub name: String }

#[derive(Clone, Debug)]
pub struct Track {
    pub id: String, pub data: Data,
    /// ends in " [U]" on a tied pre-release
    pub title: String,
    /// what is played: the released track's own file, or that of a pre-release chosen by hand
    pub file: Option<String>,
    pub pre_release_of: Option<String>, pub pre_release_ids: Vec<String>,
    /// as shown: the album's when the track follows it
    pub credits: Vec<Value>, pub stored_credits: Vec<Value>,
    pub artist_id: String, pub leads: Vec<Lead>, pub featured: Vec<Lead>, pub artist_name: String,
    pub elo: f64, pub comparisons: u32, pub thumbs: f64,
    /// from the votes, whatever their number; `effective_rating` is the one to show (0 = unrated)
    pub rating: f64, pub effective_rating: f64, pub ten_star_rank: Option<u32>,
    pub entry_titles: Vec<(String, String)>, pub aliases: Vec<String>, pub also_on: Vec<(String, String)>,
    pub version_of: Option<String>, pub versions: Vec<String>,
    pub album_id: Option<String>, pub album_title: Option<String>,
    pub cover: Option<String>, pub single_cover: Option<String>, pub release_date: Option<String>,
    pub era_ids: Vec<String>, pub genres: Vec<String>,
}
#[derive(Clone, Debug)]
pub struct Album {
    pub id: String, pub data: Data, pub title: String, pub cover: Option<String>, pub artist_id: String, pub leads: Vec<Lead>, pub artist_name: String, pub track_ids: Vec<String>,
    /// the average of its rated songs, unrated ones weighing half; None without any
    pub rating: Option<f64>,
    /// how much good music it holds: what Rating sorts by
    pub strength: f64,
    pub era_ids: Vec<String>, pub release_date: Option<String>, pub cover_pool: Vec<String>,
}
#[derive(Clone, Debug)]
pub struct Era { pub id: String, pub data: Data, pub name: String, pub album_ids: Vec<String>, pub track_ids: Vec<String>, pub playlist_ids: Vec<String> }
#[derive(Clone, Debug)]
pub struct Release { pub id: String, pub data: Data, pub album_id: String, /** its name, else the album's (`named` false) */ pub title: String, pub named: bool, pub track_ids: Vec<String> }

/// How ratings are worked out: `ratings::rate`, or another implementation of that piece.
pub type Rater<'a> = &'a dyn Fn(Model, &[Vote], &[String], &HashMap<String, f64>, &[f64]) -> (Vec<Ranked>, Vec<f64>);

pub struct Library {
    all: Vec<Track>, at: HashMap<String, usize>,
    pub albums: Vec<Album>, album_at: HashMap<String, usize>,
    pub artists: Vec<Row>, artist_at: HashMap<String, usize>,
    pub eras: Vec<Era>,
    pub releases: Vec<Release>, /** a song's own single: not among `releases` */ pub single_releases: Vec<Release>,
    pub album_rank: Vec<(String, Ranked)>,
    pub playlists: Vec<Row>, pub genres: Vec<Row>, /** the notes */ pub groups: Vec<Row>,
    /** ids: votes between tracks, plays, plays that are hidden */
    pub votes: Vec<String>, pub logs: Vec<String>, pub hidden_logs: Vec<String>,
    pub profile: Option<Row>,
    /// tables that need nothing worked out
    pub other: HashMap<&'static str, Vec<Row>>,
    collate: sort::Collate,
}

impl Library {
    pub fn build(tables: Tables) -> Library { derive::build(tables, &crate::ratings::rate) }
    pub fn build_with(tables: Tables, rater: Rater) -> Library { derive::build(tables, rater) }

    /// every track that is its own entry; tied pre-releases are not
    pub fn tracks(&self) -> impl Iterator<Item = &Track> { self.all.iter().filter(|t| t.pre_release_of.is_none()) }
    pub fn pre_releases(&self) -> impl Iterator<Item = &Track> { self.all.iter().filter(|t| t.pre_release_of.is_some()) }
    /// tracks that are on no album
    pub fn singles(&self) -> impl Iterator<Item = &Track> { self.tracks().filter(|t| t.album_id.is_none()) }
    pub fn track(&self, id: &str) -> Option<&Track> { self.at.get(id).map(|&i| &self.all[i]) }
    pub fn album(&self, id: &str) -> Option<&Album> { self.album_at.get(id).map(|&i| &self.albums[i]) }
    pub fn artist(&self, id: &str) -> Option<&Row> { self.artist_at.get(id).map(|&i| &self.artists[i]) }
    pub fn era(&self, id: &str) -> Option<&Era> { self.eras.iter().find(|e| e.id == id) }

    /// Answers a question about this library by name (the ones in `library.vectors.json`).
    pub fn ask(&self, op: &str, q: &Value) -> Option<Value> {
        let chips = || q["chips"].as_array().map(|a| a.iter().filter_map(filters::Chip::read).collect::<Vec<_>>()).unwrap_or_default();
        let (kind, id) = (q["type"].as_str().unwrap_or(""), q["id"].as_str().unwrap_or(""));
        Some(match op {
            "library.chip" => json!(filters::make_chip(self, filters::Key::read(q["key"].as_str()?)?, q["text"].as_str()?).map(|c| c.json())),
            "library.filter" => { let r = filters::filter(self, &chips()); json!({ "tracks": r.0, "albums": r.1, "artists": r.2, "eras": r.3 }) }
            "library.sort" => json!(sort::ids(self, q["list"].as_str()?, id, q["key"].as_str()?, q["dir"] == "desc", &q["plays"])?),
            "library.rows" => if q["list"] == "artists" { json!(sort::artist_rows(self).iter().map(sort::ArtistRow::json).collect::<Vec<_>>()) } else { json!(sort::era_rows(self).iter().map(|r| r.json()).collect::<Vec<_>>()) },
            "library.search" => { let r = filters::search(self, q["q"].as_str().unwrap_or(""), &chips()); json!({ "artists": r.artists, "albums": r.albums, "singles": r.singles, "tracks": r.tracks, "eras": r.eras }) }
            "library.lineups" => {
                let read = |k: &str| q[k].clone();
                let (state, source) = (serde_json::from_value(read("queue")).ok()?, serde_json::from_value(read("source")).ok()?);
                json!(lineups::lineups(self, &state, &source, &serde_json::from_value(read("labels")).unwrap_or_default()).iter().map(lineups::Lineup::json).collect::<Vec<_>>())
            }
            "library.leftOut" => left_out::left_out(self, js::truthy(q.get("hideVault"))).json(self),
            "library.find" => json!(voice::find(self, q["said"].as_str().unwrap_or("")).map(|h| json!({ "track": h.track, "from": h.from, "say": h.say }))),
            "library.car" => voice::children(self, id)?,
            "library.entity" => json!(entities::resolve(self, kind, id).map(|e| e.json())),
            "library.notesFor" => json!(entities::notes_for(self, kind, id)),
            "library.note" => { let t = q["text"].as_str().unwrap_or(""); json!({ "parts": entities::note_parts(self, t).iter().map(|p| p.json()).collect::<Vec<_>>(), "plain": entities::note_plain(self, t) }) }
            _ => return None,
        })
    }

    /// Everything as plain data, as the web app has it.
    pub fn json(&self) -> Value {
        let rows = |xs: &[Row]| xs.iter().map(|r| Value::Object(r.json())).collect::<Vec<_>>();
        let other = |k: &str| rows(self.other.get(k).map_or(&[], Vec::as_slice));
        json!({
            "tracks": self.tracks().map(Track::json).collect::<Vec<_>>(), "preReleases": self.pre_releases().map(Track::json).collect::<Vec<_>>(), "albums": self.albums.iter().map(Album::json).collect::<Vec<_>>(),
            "artists": rows(&self.artists), "eras": self.eras.iter().map(Era::json).collect::<Vec<_>>(), "singles": self.singles().map(|t| &t.id).collect::<Vec<_>>(),
            "releases": self.releases.iter().map(Release::json).collect::<Vec<_>>(), "singleReleases": self.single_releases.iter().map(Release::json).collect::<Vec<_>>(),
            "releaseNames": other("releaseNames"), "playlists": rows(&self.playlists), "genres": rows(&self.genres), "roles": other("roleCategories"), "timeline": other("timeline"), "groups": rows(&self.groups),
            "noteCategories": other("noteCategories"), "legacyNotes": other("notes"), "memoryLogs": other("memoryLogs"), "votes": self.votes, "logs": self.logs, "hiddenLogs": self.hidden_logs,
            "albumRank": self.album_rank.iter().map(|(id, r)| (id.clone(), json!({ "elo": r.elo, "comparisons": r.comparisons }))).collect::<Map<_, _>>(),
            "profile": self.profile.as_ref().map(Row::json), "rules": self.profile.as_ref().and_then(|p| p.data.get("playbackRules")).filter(|r| !r.is_null()).cloned().unwrap_or_else(|| json!([])),
        })
    }
}

/// the record's own fields with what was worked out over them
fn over(id: &str, data: &Data, derived: Value) -> Value { let mut m = data.clone(); m.insert("id".into(), json!(id)); if let Value::Object(d) = derived { m.extend(d); } Value::Object(m) }
fn leads(xs: &[Lead]) -> Value { json!(xs.iter().map(|l| json!({ "id": l.id, "name": l.name })).collect::<Vec<_>>()) }
impl Track {
    pub fn memories(&self) -> f64 { js::num(&self.data, "memories").unwrap_or(0.0) }
    pub fn json(&self) -> Value {
        let mut v = over(&self.id, &self.data, json!({
            "title": self.title, "preReleaseOf": self.pre_release_of, "preReleaseIds": self.pre_release_ids, "credits": self.credits, "storedCredits": self.stored_credits, "artistId": self.artist_id,
            "leads": leads(&self.leads), "featured": leads(&self.featured), "artistName": self.artist_name, "elo": self.elo, "comparisons": self.comparisons, "thumbs": self.thumbs, "rating": self.rating, "effectiveRating": self.effective_rating,
            "tenStarRank": self.ten_star_rank, "entryTitles": self.entry_titles.iter().map(|(k, v)| (k.clone(), json!(v))).collect::<Map<_, _>>(), "aliases": self.aliases, "alsoOn": self.also_on.iter().map(|(id, title)| json!({ "id": id, "title": title })).collect::<Vec<_>>(),
            "versionOf": self.version_of, "versions": self.versions, "albumId": self.album_id, "albumTitle": self.album_title, "cover": self.cover, "singleCover": self.single_cover, "releaseDate": self.release_date, "eraIds": self.era_ids, "allGenres": self.genres,
        }));
        if self.file.is_some() || self.data.contains_key("file") { v["file"] = json!(self.file); }
        v
    }
}
impl Album { pub fn hidden(&self) -> bool { js::flag(&self.data, "hidden") } pub fn json(&self) -> Value { over(&self.id, &self.data, json!({ "cover": self.cover, "artistId": self.artist_id, "leads": leads(&self.leads), "artistName": self.artist_name, "trackIds": self.track_ids, "rating": self.rating, "strength": self.strength, "eraIds": self.era_ids, "releaseDate": self.release_date, "coverPool": self.cover_pool })) } }
impl Era { pub fn json(&self) -> Value { over(&self.id, &self.data, json!({ "albumIds": self.album_ids, "trackIds": self.track_ids, "playlistIds": self.playlist_ids })) } }
impl Release { pub fn json(&self) -> Value { over(&self.id, &self.data, json!({ "title": self.title, "named": self.named })) } }

pub(crate) fn call(op: &str, q: &Value) -> Option<Value> {
    Some(match op {
        "library.build" => Library::build(Tables::read(&q["tables"])).json(),
        "library.typed" => json!(filters::split_typed(q["text"].as_str()?, q["scope"].as_str().and_then(filters::Scope::read)).map(|(k, rest)| json!({ "key": k.name(), "rest": rest }))),
        "library.dates" => json!(filters::date_range(q["text"].as_str()?).map(|(from, to)| json!({ "from": from, "to": to }))),
        "library.covers" => covers::call(q)?,
        _ => return None,
    })
}
