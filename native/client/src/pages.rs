//! What each page shows, as plain data: rows, headings, dates and orders. A screen only draws it, so the phone and the desktop cannot drift apart.
//!
//! A long list is a list of ids; its rows are asked for as they come into view.

use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use turbomusic_core::js;
use turbomusic_core::library::{Album, Era, Library, Release, Track, entities, filters, left_out, sort, voice};

/// The library with what goes around it on this device.
pub struct Shown<'a> { pub lib: &'a Library, pub out: &'a Out, /** whether a sound file is on this device */ pub kept: &'a dyn Fn(&str) -> bool }
/// what lists leave out, worked out once for each library
#[derive(Default)]
pub struct Out { pub tracks: HashSet<String>, pub albums: HashSet<String>, pub artists: HashSet<String>, pub vault_tracks: HashSet<String>, pub vault_albums: HashSet<String> }
impl Out {
    pub fn of(lib: &Library, hide_vault: bool) -> Out {
        let own = |s: HashSet<&str>| s.into_iter().map(str::to_owned).collect();
        let (o, (vt, va)) = (left_out::left_out(lib, hide_vault), left_out::from_the_vault(lib));
        Out { tracks: own(o.tracks), albums: own(o.albums), artists: own(o.artists), vault_tracks: own(vt), vault_albums: own(va) }
    }
}

/// "2026-03-01" as people read it: 1 Mar 2026. A year or a month alone stays that.
pub fn day(s: &str) -> String {
    const M: [&str; 12] = ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"];
    let mut p = s.get(..10).unwrap_or(s).split(['-', '/']);
    let (y, m, d) = (p.next().unwrap_or(""), p.next().and_then(|m| m.parse::<usize>().ok()).and_then(|m| M.get(m.wrapping_sub(1))), p.next().and_then(|d| d.parse::<u32>().ok()));
    match (m, d) { (Some(m), Some(d)) => format!("{d} {m} {y}"), (Some(m), None) => format!("{m} {y}"), _ => y.into() }
}
/// milliseconds since 1970 as a day (in UTC)
pub fn day_of(ms: f64) -> String {
    let z = (ms / 86_400_000.0).floor() as i64 + 719_468;
    let (era, doe) = (z.div_euclid(146_097), z.rem_euclid(146_097));
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, if mp < 10 { mp + 3 } else { mp - 9 });
    day(&format!("{:04}-{m:02}-{d:02}", yoe + era * 400 + (m <= 2) as i64))
}
pub fn clock(s: f64) -> String { let s = s.max(0.0) as u64; if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) } }
fn year(d: Option<&str>) -> Option<&str> { d.and_then(|d| d.get(..4)).filter(|y| y.bytes().all(|b| b.is_ascii_digit())) }
/// one decimal; nothing for a song or album without a rating
fn rating(r: f64) -> Option<String> { (r > 0.001).then(|| if r >= 9.95 { "10".into() } else { format!("{r:.1}") }) }
/// The colour of a rating: every badge in every app has these bands.
fn band(r: f64) -> &'static str { if r < 0.001 { "none" } else if r >= 7.0 { "good" } else if r >= 4.0 { "warn" } else { "bad" } }
/// The rating badge of a song, as in the web app's `Rating.tsx`: "?" until it was compared, its place among the tens, else the number; and how often it was compared.
pub fn badge(t: &Track) -> Value {
    let r = t.effective_rating;
    let text = if t.comparisons == 0 { "?".into() } else if let Some(n) = t.ten_star_rank { format!("#{n}") } else { format!("{r:.1}") };
    json!({ "text": text, "band": if r < 0.001 { "none" } else if t.ten_star_rank.is_some() { "top" } else { band(r) }, "count": match t.comparisons { 0 => String::new(), n if n > 999 => "1k+".into(), n => n.to_string() } })
}
/// The badge of an average (`AvgChip.tsx`). None: nothing in it is rated.
pub fn average(r: f64) -> Option<Value> { (r > 0.001).then(|| json!({ "text": format!("{r:.1}"), "band": band(r), "count": "" })) }
/// "Artist · 2019", without what is missing
fn line<'a>(parts: impl IntoIterator<Item = Option<&'a str>>) -> String { parts.into_iter().flatten().filter(|p| !p.trim().is_empty()).collect::<Vec<_>>().join(" · ") }
/// The bit rate of a song: what was measured if that was this very file, else what was written down, as the nearest usual one.
pub fn kbps(t: &Track) -> Option<u32> {
    let c = t.data.get("audioCheck").filter(|c| c["file"].as_str().is_some() && c["file"].as_str() == t.file.as_deref()).and_then(|c| c["kbps"].as_f64());
    let n = c.or_else(|| match t.data.get("bitrate")? { Value::Number(n) => n.as_f64(), Value::String(s) => s.trim_start().split(|c: char| !c.is_ascii_digit() && c != '.').next()?.parse().ok(), _ => None }).filter(|n| *n > 0.0)?;
    if n > 360.0 { return Some((n / 10.0).round() as u32 * 10); }
    [64, 96, 128, 160, 192, 224, 256, 320].into_iter().min_by(|a, b| (*a as f64 - n).abs().total_cmp(&(*b as f64 - n).abs()))
}
fn seconds(t: &Track) -> Option<f64> { t.data.get("audioCheck").and_then(|c| c["seconds"].as_f64()).or_else(|| js::num(&t.data, "sourceSeconds")).filter(|s| *s > 0.0) }
fn vault_years(d: &js::Data) -> Option<&str> { js::text(d, "vaultYears") }

impl Shown<'_> {
    fn has(&self, t: &Track) -> bool { t.file.as_deref().is_some_and(|f| !f.is_empty() && (self.kept)(f)) }
    fn all_kept(&self, ids: &[String]) -> bool { let mut any = false; ids.iter().filter_map(|i| self.lib.track(i)).filter(|t| t.file.as_deref().is_some_and(|f| !f.is_empty())).all(|t| { any = true; self.has(t) }) && any }

    pub fn song(&self, t: &Track) -> Value {
        json!({ "kind": "song", "id": t.id, "title": t.title, "sub": line([Some(t.artist_name.as_str()), year(t.release_date.as_deref())]), "artist": t.artist_name, "leads": t.leads.iter().map(|l| json!({ "id": l.id, "title": l.name })).collect::<Vec<_>>(), "album": t.album_title, "albumId": t.album_id, "memories": t.memories(), "cover": t.cover,
            "badge": badge(t), "kbps": kbps(t), "plays": t.file.as_deref().is_some_and(|f| !f.is_empty()), "kept": self.has(t), "seconds": seconds(t) })
    }
    /// The row of a song on this album, where it can go by another name.
    fn on(&self, t: &Track, album: &str) -> Value { let mut v = self.song(t); if let Some((_, n)) = t.entry_titles.iter().find(|e| e.0 == album) { v["title"] = json!(n); } v["sub"] = json!(t.artist_name); v }
    pub fn album(&self, a: &Album) -> Value {
        let vault = self.out.vault_albums.contains(&a.id);
        let when = if vault { vault_years(&a.data).or(year(a.release_date.as_deref())) } else { year(a.release_date.as_deref()) };
        json!({ "kind": "album", "id": a.id, "title": a.title, "sub": line([Some(a.artist_name.as_str()), when]), "year": when, "leads": a.leads.iter().map(|l| json!({ "id": l.id, "title": l.name })).collect::<Vec<_>>(), "cover": a.cover, "badge": a.rating.and_then(average), "average": true, "kept": self.all_kept(&a.track_ids), "plays": a.track_ids.iter().any(|i| self.lib.track(i).is_some_and(|t| t.file.is_some())), "hidden": a.hidden() })
    }
    pub fn artist(&self, r: &sort::ArtistRow) -> Value { json!({ "kind": "artist", "id": r.id, "title": r.name, "sub": "", "cover": r.image, "round": true, "badge": r.rating.and_then(average), "average": true, "plays": r.tracks > 0 }) }
    pub fn era(&self, e: &Era) -> Value {
        let cover = js::text(&e.data, "cover").map(str::to_owned).or_else(|| e.album_ids.iter().filter_map(|a| self.lib.album(a)?.cover.clone()).next()).or_else(|| e.track_ids.iter().filter_map(|t| self.lib.track(t)?.cover.clone()).next());
        json!({ "kind": "era", "id": e.id, "title": e.name, "sub": span(e), "cover": cover, "plays": true })
    }
    pub fn playlist(&self, id: &str) -> Option<Value> {
        if let Some(name) = quick(id) { return Some(json!({ "kind": "playlist", "id": id, "title": name, "sub": "", "covers": [], "quick": true, "plays": true })); }
        let p = self.lib.playlists.iter().find(|p| p.id == id)?;
        let own = js::text(&p.data, "cover");
        let mut four: Vec<String> = Vec::new();
        if own.is_none() {
            let mut add = |c: Option<String>| { if let Some(c) = c && !four.contains(&c) { four.push(c); } four.len() >= 4 };
            if albums_only(&p.data) { for a in js::texts(&p.data, "albumIds") { if add(self.entry(&a).and_then(|e| e["cover"].as_str().map(str::to_owned))) { break; } } }
            else { for t in js::texts(&p.data, "trackIds") { if add(self.lib.track(&t).and_then(|t| t.cover.clone())) { break; } } }
            // fewer than four different pictures: a mosaic with repeats looks like a mistake
            if four.len() < 4 { four.truncate(1); }
        }
        Some(json!({ "kind": "playlist", "id": id, "title": js::text(&p.data, "name").unwrap_or("Playlist"), "sub": "", "cover": own, "covers": four, "plays": true }))
    }
    /// an album or one release of it, as a playlist of albums holds them
    fn entry(&self, id: &str) -> Option<Value> {
        if let Some(a) = self.lib.album(id) { return Some(self.album(a)); }
        let r = self.lib.releases.iter().find(|r| r.id == id)?;
        let a = self.lib.album(&r.album_id)?;
        let mut v = self.album(a);
        if r.title != a.title { v["title"] = json!(format!("{} ({})", a.title, r.title)); }
        if let Some(c) = js::text(&r.data, "cover") { v["cover"] = json!(c); }
        v["release"] = json!(r.id);
        v["kept"] = json!(self.all_kept(&r.track_ids));
        Some(v)
    }

    /// The rows of these ids, in their order. What is gone is null, so that a list keeps its places.
    pub fn rows(&self, list: &str, ids: &[String]) -> Value {
        match list {
            "albums" => ids.iter().map(|i| self.lib.album(i).map(|a| self.album(a))).collect(),
            "artists" => { let want: HashSet<&str> = ids.iter().map(String::as_str).collect(); let by: HashMap<String, Value> = sort::artist_rows(self.lib).iter().filter(|r| want.contains(r.id.as_str())).map(|r| (r.id.clone(), self.artist(r))).collect(); ids.iter().map(|i| by.get(i).cloned()).collect() }
            "eras" => ids.iter().map(|i| self.lib.era(i).map(|e| self.era(e))).collect(),
            "playlists" => ids.iter().map(|i| self.playlist(i)).collect(),
            _ => ids.iter().map(|i| self.lib.track(i).map(|t| self.song(t))).collect(),
        }
    }

    /// One of the Library's lists: `{ list, sort, desc, words, chips, hidden }`. Answers the ids, how many are left out, and the orders it can have.
    pub fn list(&self, q: &Value) -> Option<Value> {
        let (lib, list) = (self.lib, q["list"].as_str()?);
        let hidden = q["hidden"] == true;
        let words = q["words"].as_str().unwrap_or("").trim();
        let chips: Vec<filters::Chip> = q["chips"].as_array().into_iter().flatten().filter_map(filters::Chip::read).collect();
        let found = (!words.is_empty() || !chips.is_empty()).then(|| filters::search(lib, words, &chips));
        let orders = orders(list)?;
        let key = q["sort"].as_str().filter(|k| orders.iter().any(|o| o.0 == *k)).unwrap_or(orders[0].0);
        // without a direction: the way this order starts
        let desc = q["desc"].as_bool().unwrap_or_else(|| orders.iter().any(|o| o.0 == key && o.2));
        let mut left = 0;
        // looking for something by name finds what is hidden too when nothing else matches
        let mut keep = |ids: Vec<&str>, out: &HashSet<String>| -> HashSet<String> { let n = ids.iter().filter(|i| out.contains(**i)).count(); left = n; let all = hidden || (found.is_some() && n == ids.len()); ids.into_iter().filter(|i| all || !out.contains(*i)).map(str::to_owned).collect() };
        fn among<'a>(all: impl Iterator<Item = &'a str>, found: Option<Option<&Vec<String>>>) -> Vec<&'a str> { match found { None => all.collect(), Some(f) => { let f: HashSet<&str> = f.into_iter().flatten().map(String::as_str).collect(); all.filter(|i| f.contains(i)).collect() } } }
        let ids: Vec<String> = match list {
            "songs" | "singles" => {
                let all: Vec<&Track> = if list == "songs" { lib.tracks().collect() } else { singles(lib) };
                // the search answers singles and songs apart
                let hits = found.as_ref().map(|f| f.tracks.iter().chain(&f.singles).flatten().cloned().collect::<Vec<_>>());
                let k = keep(among(all.iter().map(|t| t.id.as_str()), hits.as_ref().map(Some)), &self.out.tracks);
                sort::tracks(lib, all.into_iter().filter(|t| k.contains(&t.id)).collect(), key, desc, &|_| 0.0)?.iter().map(|t| t.id.clone()).collect()
            }
            "albums" => { let k = keep(among(lib.albums.iter().map(|a| a.id.as_str()), found.as_ref().map(|f| f.albums.as_ref())), &self.out.albums); sort::albums(lib, lib.albums.iter().filter(|a| k.contains(&a.id)).collect(), key, desc)?.iter().map(|a| a.id.clone()).collect() }
            "artists" => { let k = keep(among(lib.artists.iter().map(|a| a.id.as_str()), found.as_ref().map(|f| f.artists.as_ref())), &self.out.artists); sort::artists(lib, sort::artist_rows(lib).into_iter().filter(|a| k.contains(&a.id)).collect(), key, desc)?.into_iter().map(|a| a.id).collect() }
            "eras" => { let k = keep(among(lib.eras.iter().map(|e| e.id.as_str()), found.as_ref().map(|f| f.eras.as_ref())), &HashSet::new()); sort::eras(lib, sort::era_rows(lib).into_iter().filter(|e| k.contains(&e.era.id)).collect(), key, desc)?.iter().map(|e| e.era.id.clone()).collect() }
            _ => self.playlists(words, key, desc),
        };
        Some(json!({ "ids": ids, "left": left, "sort": key, "desc": desc, "orders": orders.iter().map(|o| json!({ "key": o.0, "label": o.1, "desc": o.2 })).collect::<Vec<_>>() }))
    }
    fn playlists(&self, words: &str, key: &str, desc: bool) -> Vec<String> {
        let lib = self.lib;
        let w = words.to_lowercase();
        let hit = |t: &Track| t.title.to_lowercase().contains(&w) || t.artist_name.to_lowercase().contains(&w);
        let mut v: Vec<(&str, &str, f64, usize)> = lib.playlists.iter().filter(|p| w.is_empty() || ["name", "description"].iter().any(|k| js::words(&p.data, k).to_lowercase().contains(&w)) || voice::playlist_songs(lib, &p.id).iter().filter_map(|t| lib.track(t)).any(hit))
            .map(|p| (p.id.as_str(), js::words(&p.data, "name"), js::num(&p.data, "createdAt").unwrap_or(0.0), if key == "size" { voice::playlist_songs(lib, &p.id).len() } else { 0 })).collect();
        v.sort_by(|a, b| { let o = match key { "name" => lib.by_name(a.1, b.1), "size" => a.3.cmp(&b.3), _ => a.2.total_cmp(&b.2) }; (if desc { o.reverse() } else { o }).then_with(|| lib.by_name(a.1, b.1)) });
        let quick = [LIKED, DISLIKED].into_iter().filter(|i| w.is_empty() && !self.quick_songs(i).is_empty());
        quick.chain(v.iter().map(|p| p.0)).map(str::to_owned).collect()
    }
    /// The playlists that fill themselves: more thumbs up than down, or the other way round, the furthest ahead first.
    pub fn quick_songs(&self, id: &str) -> Vec<String> {
        let sign = if id == LIKED { 1.0 } else { -1.0 };
        let mut v: Vec<&Track> = self.lib.tracks().filter(|t| t.thumbs * sign > 0.0).collect();
        v.sort_by(|a, b| (b.thumbs * sign).total_cmp(&(a.thumbs * sign)).then(b.effective_rating.total_cmp(&a.effective_rating)));
        v.into_iter().map(|t| t.id.clone()).collect()
    }

    fn notes(&self, kind: &str, id: &str) -> Value {
        entities::notes_for(self.lib, kind, id).iter().filter_map(|n| self.lib.groups.iter().find(|g| g.id == *n)).map(|g| json!({ "id": g.id, "title": js::words(&g.data, "name"), "text": entities::note_plain(self.lib, js::words(&g.data, "description")) })).collect()
    }
    /// `release`: one edition, or "all". Without it: the default one, as the web app opens an album.
    pub fn album_page(&self, id: &str, release: Option<&str>) -> Option<Value> {
        let lib = self.lib;
        let a = lib.album(id)?;
        let mut mine: Vec<&Release> = lib.releases.iter().filter(|r| r.album_id == id).collect();
        let default = js::text(&a.data, "defaultReleaseId");
        // the first of the longest, as the web app's sort leaves it
        let first = mine.iter().find(|r| Some(r.id.as_str()) == default).or_else(|| mine.iter().rev().max_by_key(|r| r.track_ids.len())).copied();
        let on = match release { Some("all") => None, Some(r) => mine.iter().find(|x| x.id == r).copied(), None if default == Some("all") => None, None => first };
        let ids: Vec<String> = on.map_or(&a.track_ids, |r| &r.track_ids).iter().filter(|t| lib.track(t).is_some()).cloned().collect();
        let discs: Vec<&Value> = on.map_or(&[][..], |r| js::items(&r.data, "discs")).iter().collect();
        let discs = if discs.is_empty() { js::items(&a.data, "discs").iter().collect() } else { discs };
        let (mut n, mut disc) = (0, 0);
        let songs: Vec<Value> = ids.iter().enumerate().filter_map(|(i, t)| {
            let mut v = self.on(lib.track(t)?, id);
            let here = discs.iter().find(|d| d["trackId"].as_str() == Some(t));
            if here.is_some() || (i == 0 && discs.iter().any(|d| ids.contains(&d["trackId"].as_str().unwrap_or("").to_owned()))) {
                (n, disc) = (0, disc + 1);
                v["disc"] = json!(match here.and_then(|d| d["name"].as_str()).filter(|s| !s.trim().is_empty()) { Some(name) => name.to_owned(), None => format!("Disc {disc}") });
            }
            n += 1;
            v["n"] = json!(n);
            Some(v)
        }).collect();
        mine.sort_by(|x, y| js::words(&x.data, "releaseDate").cmp(js::words(&y.data, "releaseDate")));
        let date = |r: &Release| js::text(&r.data, "releaseDate").map(day);
        let editions: Vec<Value> = mine.iter().map(|r| json!({ "id": r.id, "title": if r.named { r.title.clone() } else { date(r).unwrap_or_else(|| r.title.clone()) }, "sub": if r.named { date(r) } else { None }, "cover": js::text(&r.data, "cover").or(a.cover.as_deref()), "on": on.is_some_and(|o| o.id == r.id) })).collect();
        // "all songs" is only worth a place when no edition holds them all
        let all = on.is_none() || !mine.iter().any(|r| a.track_ids.iter().all(|t| r.track_ids.contains(t)));
        let own: HashSet<&str> = lib.single_releases.iter().filter(|r| r.album_id == id).flat_map(|r| r.track_ids.iter().map(String::as_str)).collect();
        let vault = self.out.vault_albums.contains(id);
        let length: f64 = ids.iter().filter_map(|t| seconds(lib.track(t)?)).sum();
        let known = ids.iter().all(|t| lib.track(t).is_some_and(|t| seconds(t).is_some()));
        let mut v = self.album(a);
        for (k, x) in [
            ("date", json!(if vault { vault_years(&a.data).map(str::to_owned) } else { None }.or_else(|| on.and_then(date)).or_else(|| a.release_date.as_deref().map(day)))),
            ("length", json!((known && length > 0.0).then(|| long(length)))),
            ("vault", json!(vault)), ("songs", json!(songs)), ("ids", json!(ids)), ("allSongs", json!(on.is_none())),
            ("cover", json!(on.and_then(|r| js::text(&r.data, "cover")).or(a.cover.as_deref()))),
            ("editions", if mine.len() > 1 || all && mine.len() == 1 { json!(editions) } else { json!([]) }), ("offerAll", json!(all && !mine.is_empty())),
            ("singles", a.track_ids.iter().filter(|t| own.contains(t.as_str())).filter_map(|t| lib.track(t)).map(|t| { let mut v = self.song(t); if t.single_cover.is_some() { v["cover"] = json!(t.single_cover); } v }).collect()),
            ("genres", json!(js::texts(&a.data, "genres"))), ("eras", a.era_ids.iter().filter_map(|e| lib.era(e)).map(|e| self.era(e)).collect()), ("notes", self.notes("album", id)),
        ] { v[k] = x; }
        Some(v)
    }
    pub fn artist_page(&self, id: &str, hidden: bool) -> Option<Value> {
        let lib = self.lib;
        let me = sort::artist_rows(lib).into_iter().find(|a| a.id == id)?;
        let row = lib.artist(id)?;
        let shown = |a: &&Album| hidden || !self.out.albums.contains(&a.id) || self.out.vault_albums.contains(&a.id) && !a.hidden();
        let leads = |a: &&Album| if a.leads.is_empty() { a.artist_id == id } else { a.leads.iter().any(|l| l.id == id) };
        let albums = sort::albums(lib, lib.albums.iter().filter(leads).filter(shown).collect(), "released", true)?;
        let (vault, albums): (Vec<&Album>, Vec<&Album>) = albums.into_iter().partition(|a| self.out.vault_albums.contains(&a.id));
        let mine: Vec<&Track> = sort::tracks(lib, lib.tracks().filter(|t| t.leads.iter().any(|l| l.id == id)).filter(|t| hidden || !self.out.tracks.contains(&t.id)).collect(), "rating", true, &|_| 0.0)?;
        let singles = sort::tracks(lib, mine.iter().copied().filter(|t| t.album_id.is_none()).collect(), "released", true, &|_| 0.0)?;
        let featured = lib.tracks().filter(|t| t.featured.iter().any(|l| l.id == id) && !t.leads.iter().any(|l| l.id == id));
        let mut eras: Vec<&Era> = lib.eras.iter().filter(|e| js::text(&e.data, "artistId") == Some(id) || e.album_ids.iter().any(|a| lib.album(a).is_some_and(|a| leads(&a)))).collect();
        eras.sort_by(|a, b| js::words(&a.data, "from").cmp(js::words(&b.data, "from")).then_with(|| lib.by_name(&a.name, &b.name)));
        let mut v = self.artist(&me);
        for (k, x) in [
            ("aliases", json!(js::texts(&row.data, "aliases").into_iter().filter(|a| *a != me.name).collect::<Vec<_>>())), ("hidden", json!(js::flag(&row.data, "hidden"))),
            ("albums", albums.iter().map(|a| { let mut v = self.album(a); v["sub"] = v["year"].clone(); v }).collect()), ("vault", vault.iter().map(|a| { let mut v = self.album(a); v["sub"] = v["year"].clone(); v }).collect()),
            ("singles", singles.iter().map(|t| { let mut v = self.song(t); v["sub"] = json!(year(t.release_date.as_deref())); v }).collect()),
            ("songs", json!(mine.iter().map(|t| &t.id).collect::<Vec<_>>())), ("top", mine.iter().take(5).map(|t| self.song(t)).collect()), ("features", json!(featured.map(|t| &t.id).collect::<Vec<_>>())),
            ("eras", eras.iter().map(|e| self.era(e)).collect()), ("notes", self.notes("artist", id)),
        ] { v[k] = x; }
        Some(v)
    }
    pub fn era_page(&self, id: &str, key: &str, desc: bool) -> Option<Value> {
        let lib = self.lib;
        let e = lib.era(id)?;
        let items = sort::in_era(lib, sort::era_items(lib, e), if key.is_empty() { "released" } else { key }, desc)?;
        let mut songs: Vec<String> = Vec::new();
        for i in &items { match i { sort::EraItem::Album(a) => songs.extend(a.track_ids.iter().cloned()), sort::EraItem::Single(t) => songs.push(t.id.clone()) } }
        let mut v = self.era(e);
        for (k, x) in [("items", items.iter().map(|i| match i { sort::EraItem::Album(a) => self.album(a), sort::EraItem::Single(t) => self.song(t) }).collect()), ("ids", json!(js::unique(songs))),
            ("playlists", e.playlist_ids.iter().filter_map(|p| self.playlist(p)).collect()), ("text", json!(js::text(&e.data, "description"))), ("notes", self.notes("era", id))] { v[k] = x; }
        Some(v)
    }
    pub fn playlist_page(&self, id: &str) -> Option<Value> {
        let lib = self.lib;
        let mut v = self.playlist(id)?;
        if quick(id).is_some() { let ids = self.quick_songs(id); v["items"] = self.rows("songs", &ids); v["ids"] = json!(ids); return Some(v); }
        let p = lib.playlists.iter().find(|p| p.id == id)?;
        let albums = albums_only(&p.data);
        let notes = p.data.get(if albums { "albumNotes" } else { "trackNotes" });
        let items: Vec<Value> = js::texts(&p.data, if albums { "albumIds" } else { "trackIds" }).iter().filter_map(|i| { let mut r = if albums { self.entry(i)? } else { self.song(lib.track(i)?) }; if let Some(n) = notes.and_then(|n| n[i].as_str()).filter(|n| !n.trim().is_empty()) { r["note"] = json!(n); } Some(r) }).collect();
        for (k, x) in [("items", json!(items)), ("ids", json!(voice::playlist_songs(lib, id))), ("text", json!(js::text(&p.data, "description"))), ("notes", self.notes("playlist", id))] { v[k] = x; }
        Some(v)
    }

    /// Everything that matches, a few of each kind, best first.
    pub fn search(&self, q: &Value) -> Value {
        let words = q["words"].as_str().unwrap_or("").trim();
        let chips: Vec<filters::Chip> = q["chips"].as_array().into_iter().flatten().filter_map(filters::Chip::read).collect();
        if words.is_empty() && chips.is_empty() { return json!({ "groups": [] }); }
        let f = filters::search(self.lib, words, &chips);
        // hidden things only show when nothing else matches
        let seen = |ids: Option<Vec<String>>, out: &HashSet<String>| -> Vec<String> { let ids = ids.unwrap_or_default(); if ids.iter().all(|i| out.contains(i)) { ids } else { ids.into_iter().filter(|i| !out.contains(i)).collect() } };
        let mut songs = f.tracks.unwrap_or_default();
        let have: HashSet<String> = songs.iter().cloned().collect();
        songs.extend(f.singles.unwrap_or_default().into_iter().filter(|s| !have.contains(s)));
        let none = HashSet::new();
        let lists = if chips.is_empty() { self.playlists(words, "name", false) } else { Vec::new() };
        let groups = [("songs", "Tracks", seen(Some(songs), &self.out.tracks)), ("albums", "Albums", seen(f.albums, &self.out.albums)), ("artists", "Artists", seen(f.artists, &self.out.artists)), ("playlists", "Playlists", lists), ("eras", "Eras", seen(f.eras, &none))];
        let most = q["most"].as_u64().unwrap_or(6) as usize;
        json!({ "groups": groups.into_iter().filter(|g| !g.2.is_empty()).map(|(list, title, ids)| json!({ "list": list, "title": title, "count": ids.len(), "rows": self.rows(list, &ids[..ids.len().min(most)]), "ids": if list == "songs" { json!(ids) } else { Value::Null } })).collect::<Vec<_>>() })
    }
    /// Filters to offer for what is being typed: names of filters ("ar" -> artist:), or what one can hold ("artist: ken" -> Kendrick Lamar).
    pub fn suggest(&self, text: &str, list: Option<&str>) -> Value {
        let lib = self.lib;
        let scope = list.and_then(|l| filters::Scope::read(if l == "songs" { "tracks" } else { l }));
        let last = text.trim_start();
        // the filter being typed is the last one; the words before it stay
        let from = last.rfind(':').map_or(0, |c| last[..c].trim_end().rfind(char::is_whitespace).map_or(0, |i| i + last[i..].chars().next().map_or(1, char::len_utf8)));
        let (before, typing) = last.split_at(from);
        let Some((key, rest)) = filters::split_typed(typing, scope) else {
            let w = last.rsplit(' ').next().unwrap_or("").to_lowercase();
            if w.is_empty() { return json!([]); }
            return filters::Key::ALL.iter().filter(|k| k.name().starts_with(&w) && *k != &filters::Key::Tag && scope.is_none_or(|s| k.applies(s))).map(|k| json!({ "label": format!("{}:", k.name()), "text": format!("{}{}: ", &last[..last.len() - w.len().min(last.len())], k.name()) })).collect();
        };
        let r = rest.trim().to_lowercase();
        let pick = |names: Vec<(String, String)>| -> Vec<Value> {
            let mut v: Vec<(bool, String, String)> = names.into_iter().filter(|n| n.1.to_lowercase().contains(&r)).map(|n| (!n.1.to_lowercase().starts_with(&r), n.0, n.1)).collect();
            v.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| lib.by_name(&a.2, &b.2)));
            v.dedup_by(|a, b| a.2 == b.2);
            v.into_iter().take(8).map(|(_, id, name)| json!({ "label": name, "text": before, "chip": { "key": key.name(), "value": id, "label": name } })).collect()
        };
        let same = |xs: Vec<String>| xs.into_iter().map(|x| (x.clone(), x)).collect::<Vec<_>>();
        let typed = || filters::make_chip(lib, key, rest.trim()).map(|c| vec![json!({ "label": c.label, "text": before, "chip": c.json() })]).unwrap_or_default();
        json!(match key {
            filters::Key::Artist => pick(lib.artists.iter().map(|a| (a.id.clone(), js::words(&a.data, "name").to_owned())).collect()),
            filters::Key::Album => pick(lib.albums.iter().map(|a| (a.id.clone(), a.title.clone())).collect()),
            filters::Key::Era => pick(lib.eras.iter().map(|e| (e.id.clone(), e.name.clone())).collect()),
            filters::Key::Genre => pick(same(js::unique(lib.tracks().flat_map(|t| t.genres.iter().cloned())))),
            filters::Key::Has => pick(same(["audio", "cover", "memories", "rating"].map(String::from).to_vec())),
            _ => typed(),
        })
    }

    /// Song info: the few numbers people look for, then where it comes from.
    pub fn info(&self, id: &str, plays: (usize, Option<f64>)) -> Option<Value> {
        let t = self.lib.track(id)?;
        let mut lines: Vec<(&str, String)> = Vec::new();
        let mut add = |k, v: Option<String>| if let Some(v) = v.filter(|v| !v.is_empty()) { lines.push((k, v)); };
        add("Rating", rating(t.effective_rating));
        add("Times compared", (t.comparisons > 0).then(|| t.comparisons.to_string()));
        add("Plays", (plays.0 > 0).then(|| crate::times::thousands(plays.0)));
        add("Last played", plays.1.map(day_of));
        add("Memories", (t.memories() > 0.0).then(|| t.memories().to_string()));
        add("Album", t.album_title.clone());
        add("Also on", Some(t.also_on.iter().map(|a| a.1.as_str()).collect::<Vec<_>>().join(", ")));
        add(if t.album_id.is_some() { "First released" } else { "Released" }, t.release_date.as_deref().map(day));
        add("Genres", Some(t.genres.join(", ")));
        add("Length", seconds(t).map(clock));
        let c = t.data.get("audioCheck").filter(|c| c["file"].as_str() == t.file.as_deref());
        add("Sound", kbps(t).map(|k| line([Some(format!("{k} kbps").as_str()), c.and_then(|c| c["codec"].as_str())])).or_else(|| t.file.is_none().then(|| "No sound file".into())));
        add("Other names", Some(t.aliases.join(", ")));
        // who did what; one person's roles together
        let who: Vec<Value> = t.credits.iter().filter_map(|c| { let a = self.lib.artist(c["artistId"].as_str()?)?; Some(json!({ "id": a.id, "title": js::words(&a.data, "name"), "sub": js::list(&c["role"]).join(", "), "cover": js::text(&a.data, "image"), "kind": "artist", "round": true, "plays": true })) }).collect();
        let mut v = self.song(t);
        for (k, x) in [("lines", lines.iter().map(|l| json!([l.0, l.1])).collect()), ("credits", json!(who)), ("notes", self.notes("track", id))] { v[k] = x; }
        Some(v)
    }

    /// Home: albums heard lately (`plays`, the newest first) and the ones that came last.
    pub fn home(&self, plays: &[turbomusic_core::library::Row]) -> Value {
        let lib = self.lib;
        let mut seen = HashSet::new();
        let recent: Vec<Value> = plays.iter().filter(|p| !js::flag(&p.data, "hidden")).filter_map(|p| { let t = lib.track(js::text(&p.data, "trackId")?)?; match t.album_id.as_deref().and_then(|a| lib.album(a)) { Some(a) => seen.insert(a.id.clone()).then(|| self.album(a)), None => seen.insert(t.id.clone()).then(|| self.song(t)) } }).take(12).collect();
        let mut journal: HashMap<&str, f64> = HashMap::new();
        for e in lib.other.get("timeline").into_iter().flatten().filter(|e| js::text(&e.data, "type") == Some("add")) { if let (Some(id), Some(at)) = (js::text(&e.data, "entityId"), js::num(&e.data, "timestamp")) { let o = journal.entry(id).or_insert(at); *o = o.min(at); } }
        let mut new: Vec<(f64, &Album)> = lib.albums.iter().filter(|a| !self.out.albums.contains(&a.id)).map(|a| (journal.get(a.id.as_str()).copied().unwrap_or_else(|| made(&a.id)), a)).collect();
        new.sort_by(|a, b| b.0.total_cmp(&a.0));
        json!({ "recent": recent, "added": new.iter().take(12).map(|a| self.album(a.1)).collect::<Vec<_>>() })
    }
}

/// the songs of the Singles list: on no album, or out as a single of their own as well
fn singles(lib: &Library) -> Vec<&Track> { let own: HashSet<&str> = lib.single_releases.iter().flat_map(|r| r.track_ids.iter().map(String::as_str)).collect(); lib.tracks().filter(|t| t.album_id.is_none() || own.contains(t.id.as_str())).collect() }
fn long(s: f64) -> String { let m = (s / 60.0).round() as u64; if m >= 60 { format!("{} h {} min", m / 60, m % 60) } else { format!("{m} min") } }
fn albums_only(d: &js::Data) -> bool { js::text(d, "kind") == Some("albums") }
/// "2015 – 2018" of an era that has dates
fn span(e: &Era) -> String { let y = |k: &str| js::text(&e.data, k).map(|d| d.get(..4).unwrap_or(d)); match (y("from"), y("to")) { (Some(a), Some(b)) if a != b => format!("{a} – {b}"), (Some(a), Some(_)) => a.into(), (Some(a), None) => format!("since {a}"), (None, Some(b)) => format!("until {b}"), _ => String::new() } }
/// the time inside a UUIDv7; 0 for older ids, which are random
fn made(id: &str) -> f64 { let b = id.as_bytes(); if b.len() == 36 && b[14] == b'7' { u64::from_str_radix(&format!("{}{}", &id[..8], &id[9..13]), 16).unwrap_or(0) as f64 } else { 0.0 } }
use turbomusic_core::library::lineups::{DISLIKED, LIKED, own_label, quick};
use turbomusic_core::queue::Source;
/// key, name, whether it starts with the highest
pub type Order = (&'static str, &'static str, bool);
/// The orders of a list; the first is the one it opens with. The web app's own names.
pub fn orders(list: &str) -> Option<&'static [Order]> {
    const ALBUMS: &[Order] = &[("title", "Title", false), ("artist", "Artist", false), ("rating", "Rating", true), ("released", "Release date", true), ("tracks", "Track count", true), ("memories", "Memories", true)];
    const ARTISTS: &[Order] = &[("tracks", "Track count", true), ("name", "Name", false), ("albums", "Album count", true), ("rating", "Rating", true), ("memories", "Memories", true)];
    const SONGS: &[Order] = &[("rating", "Rating", true), ("title", "Title", false), ("artist", "Artist", false), ("album", "Album", false), ("released", "Release date", true), ("memories", "Memories", true), ("comparisons", "Times compared", true)];
    const SINGLES: &[Order] = &[("title", "Title", false), ("artist", "Artist", false), ("rating", "Rating", true), ("released", "Release date", true), ("memories", "Memories", true), ("comparisons", "Times compared", true)];
    const ERAS: &[Order] = &[("name", "Name", false), ("newest", "Newest release", true), ("albums", "Album count", true), ("items", "Albums + singles", true)];
    const LISTS: &[Order] = &[("new", "Date made", true), ("name", "Name", false), ("size", "Most songs", true)];
    Some(match list { "albums" => ALBUMS, "artists" => ARTISTS, "songs" => SONGS, "singles" => SINGLES, "eras" => ERAS, "playlists" => LISTS, _ => return None })
}
/// What plays when somebody presses Play on a thing, in its order, and what the queue calls it. `release`: only that edition of an album.
pub fn songs_of(s: &Shown, kind: &str, id: &str, release: Option<&str>) -> Vec<String> {
    let lib = s.lib;
    match kind {
        "song" => vec![id.to_owned()],
        "album" => release.filter(|r| *r != "all").and_then(|r| lib.releases.iter().find(|x| x.id == r)).map(|r| r.track_ids.clone()).or_else(|| lib.album(id).map(|a| a.track_ids.clone())).unwrap_or_default(),
        "playlist" if quick(id).is_some() => s.quick_songs(id),
        "playlist" => voice::playlist_songs(lib, id),
        "artist" => js::unique(sort::albums(lib, lib.albums.iter().filter(|a| a.leads.iter().any(|l| l.id == id)).collect(), "released", true).unwrap_or_default().iter().flat_map(|a| a.track_ids.clone()).chain(lib.tracks().filter(|t| t.leads.iter().any(|l| l.id == id)).map(|t| t.id.clone())).filter(|t| !s.out.tracks.contains(t))),
        "era" => s.era_page(id, "released", false).map(|p| js::list(&p["ids"])).unwrap_or_default(),
        _ => Vec::new(),
    }
}
/// The source of what plays when somebody presses Play on a thing. The other apps know albums and playlists by their id and everything else by its words.
pub fn source_of(lib: &Library, kind: &str, id: &str, name: Option<&str>) -> Source {
    let words = |k: &str, n: &str| Source { kind: "search".into(), id: Some(format!("{k}: {n}")) };
    match kind {
        "album" | "playlist" => Source { kind: kind.into(), id: Some(id.into()) },
        "artist" => words("Artist", lib.artists.iter().find(|a| a.id == id).map(|a| js::words(&a.data, "name")).or(name).unwrap_or("")),
        "era" => words("Era", lib.eras.iter().find(|e| e.id == id).map(|e| js::words(&e.data, "name")).or(name).unwrap_or("")),
        "song" => Source { kind: "search".into(), id: Some(own_label(lib, id)) },
        _ => Source { kind: "search".into(), id: name.map(str::to_owned) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use turbomusic_core::library::Tables;
    fn library() -> Library {
        let mut t = Tables::default();
        let by = |a: &str| json!([{ "artistId": a, "role": ["Lead artist", "Producer"] }]);
        for (table, id, d) in [
            ("artists", "a1", json!({ "name": "Kendrick", "aliases": ["K.Dot"] })), ("artists", "a2", json!({ "name": "Ken Only", "hidden": true })),
            ("albums", "x", json!({ "title": "Double", "credits": by("a1"), "cover": "cx", "coverPicked": true, "genres": ["Rap"], "discs": [] })),
            ("albums", "y", json!({ "title": "Demos", "credits": by("a1"), "vault": true, "vaultYears": "2010-2012" })), ("albums", "z", json!({ "title": "Put away", "credits": by("a1"), "hidden": true })),
            ("releases", "r1", json!({ "albumId": "x", "title": "", "releaseDate": "2015-03-15", "trackIds": ["t1", "t2", "t3"], "discs": [{ "trackId": "t3", "name": "Live" }] })),
            ("releases", "r2", json!({ "albumId": "x", "title": "Deluxe", "releaseDate": "2016-01-01", "cover": "cr", "trackIds": ["t1", "t2", "t3", "t4"] })),
            ("tracks", "t1", json!({ "title": "One", "syncWithAlbumCredits": true, "file": "f1", "bitrate": "254 kbps", "genres": [], "albums": [{ "albumId": "x", "title": "One (Intro)" }] })),
            ("tracks", "t2", json!({ "title": "Two", "syncWithAlbumCredits": true, "file": "f2", "audioCheck": { "kbps": 131, "file": "f2", "codec": "mp3", "seconds": 125 }, "bitrate": "320", "albums": [{ "albumId": "x" }] })),
            ("tracks", "t3", json!({ "title": "Three", "syncWithAlbumCredits": true, "file": "f3", "memories": 2, "albums": [{ "albumId": "x" }] })), ("tracks", "t4", json!({ "title": "Four", "syncWithAlbumCredits": true, "file": "f4", "albums": [{ "albumId": "x" }] })),
            ("tracks", "t5", json!({ "title": "Loose", "credits": by("a1"), "file": "f5", "releaseDate": "2020", "cover": "c5" })), ("tracks", "t6", json!({ "title": "Never here", "credits": by("a1") })),
            ("votes", "v1", json!({ "trackAId": "t5", "trackBId": "", "winnerId": null, "isEqual": false, "boost": 1, "timestamp": 5 })),
            ("eras", "e", json!({ "name": "First years", "from": "2010-01-01", "to": "2015-01-01", "artistId": "a1", "albumIds": ["x"], "trackIds": ["t5"], "description": "Early" })),
            ("playlists", "p", json!({ "name": "Gym", "createdAt": 5, "trackIds": ["t5", "t1", "gone"], "trackNotes": { "t1": "loud" } })), ("playlists", "q", json!({ "name": "Whole", "createdAt": 9, "kind": "albums", "albumIds": ["r1", "y"], "trackIds": [] })),
            ("groups", "g", json!({ "name": "On Double", "description": "See {{artist:a1}}", "members": [{ "entityType": "album", "entityId": "x", "showOnEntityPage": true }] })),
            ("timeline", "l", json!({ "type": "add", "entityId": "y", "timestamp": 9 })),
        ] { t.add(table, id, d.as_object().unwrap()); }
        Library::build(t)
    }
    fn with<T>(f: impl FnOnce(&Shown) -> T) -> T { let lib = library(); let out = Out::of(&lib, true); f(&Shown { lib: &lib, out: &out, kept: &|f| f != "f4" && f != "f5" }) }
    fn names(v: &Value) -> Vec<&str> { v.as_array().unwrap().iter().map(|x| x["title"].as_str().unwrap_or("-")).collect() }

    #[test] fn lists_leave_out_what_is_hidden_and_say_so() { with(|s| {
        let l = s.list(&json!({ "list": "albums" })).unwrap();
        assert_eq!((&l["ids"], l["left"].as_u64()), (&json!(["x"]), Some(2)));
        assert_eq!(s.list(&json!({ "list": "albums", "hidden": true })).unwrap()["ids"].as_array().unwrap().len(), 3);
        assert_eq!(s.list(&json!({ "list": "albums", "words": "put away" })).unwrap()["ids"], json!(["z"]), "looked for by name it is found");
        assert_eq!(s.list(&json!({ "list": "songs", "sort": "title" })).unwrap()["ids"], json!(["t4", "t5", "t1", "t3", "t2"]));
        assert_eq!(s.list(&json!({ "list": "singles" })).unwrap()["ids"], json!(["t5"]));
        assert_eq!(s.list(&json!({ "list": "playlists" })).unwrap()["ids"], json!(["quick:liked", "q", "p"]));
        assert_eq!(s.list(&json!({ "list": "songs", "chips": [{ "key": "has", "value": "memories", "label": "memories" }] })).unwrap()["ids"], json!(["t3"]));
        assert!(s.list(&json!({ "list": "eras" })).is_some() && s.list(&json!({ "list": "artists" })).unwrap()["ids"] == json!(["a1"]));
    }) }
    #[test] fn rows_say_what_people_look_for() { with(|s| {
        let r = s.rows("songs", &["t1".into(), "gone".into(), "t2".into(), "t5".into()]);
        assert_eq!((r[0]["sub"].as_str(), r[0]["kbps"].as_u64(), r[2]["kbps"].as_u64(), r[1].is_null()), (Some("Kendrick · 2015"), Some(256), Some(128), true));
        assert_eq!((r[0]["kept"].as_bool(), r[3]["kept"].as_bool(), s.rows("albums", &["x".into()])[0]["kept"].as_bool()), (Some(true), Some(false), Some(false)));
        assert_eq!(s.rows("albums", &["y".into()])[0]["sub"], "Kendrick · 2010-2012");
        assert_eq!(s.rows("playlists", &["q".into()])[0]["covers"], json!(["cx"]));
    }) }
    #[test] fn an_album_opens_on_its_longest_edition() { with(|s| {
        let a = s.album_page("x", None).unwrap();
        assert_eq!((names(&a["songs"]), a["cover"].as_str(), a["date"].as_str(), a["offerAll"].as_bool()), (vec!["One (Intro)", "Two", "Three", "Four"], Some("cr"), Some("1 Jan 2016"), Some(false)));
        assert_eq!(a["editions"].as_array().unwrap().iter().map(|e| (e["title"].as_str().unwrap(), e["on"] == true)).collect::<Vec<_>>(), [("15 Mar 2015", false), ("Deluxe", true)]);
        assert_eq!(a["notes"][0]["text"].as_str().map(|t| t.contains("Kendrick")), Some(true));
        let r = s.album_page("x", Some("r1")).unwrap();
        assert_eq!(r["songs"].as_array().unwrap().iter().map(|x| (x["n"].as_u64().unwrap(), x["disc"].as_str())).collect::<Vec<_>>(), [(1, Some("Disc 1")), (2, None), (1, Some("Live"))]);
        assert!(s.album_page("gone", None).is_none());
    }) }
    #[test] fn the_other_pages() { with(|s| {
        let a = s.artist_page("a1", false).unwrap();
        assert_eq!((names(&a["albums"]), names(&a["vault"]), names(&a["singles"]), names(&a["eras"])), (vec!["Double"], vec!["Demos"], vec!["Loose"], vec!["First years"]));
        let e = s.era_page("e", "", false).unwrap();
        assert_eq!((names(&e["items"]), e["sub"].as_str(), e["ids"].as_array().unwrap().len()), (vec!["Double", "Loose"], Some("2010 – 2015"), 5));
        let p = s.playlist_page("p").unwrap();
        assert_eq!((names(&p["items"]), p["items"][1]["note"].as_str()), (vec!["Loose", "One"], Some("loud")));
        assert_eq!((names(&s.playlist_page("q").unwrap()["items"]), songs_of(s, "playlist", "q", None).len()), (vec!["Double", "Demos"], 3));
        assert_eq!(names(&s.playlist_page("quick:liked").unwrap()["items"]), ["Loose"]);
        let i = s.info("t2", (3, Some(1_773_532_800_000.0))).unwrap();
        for l in [json!(["Plays", "3"]), json!(["Last played", "15 Mar 2026"]), json!(["Length", "2:05"]), json!(["Sound", "128 kbps · mp3"]), json!(["Album", "Double"])] { assert!(i["lines"].as_array().unwrap().contains(&l), "{l} in {}", i["lines"]); }
        assert_eq!(i["credits"][0]["sub"], "Lead artist, Producer");
        let h = s.home(&[turbomusic_core::library::Row { id: "1".into(), data: json!({ "trackId": "t5" }).as_object().unwrap().clone() }, turbomusic_core::library::Row { id: "2".into(), data: json!({ "trackId": "t2" }).as_object().unwrap().clone() }]);
        assert_eq!((names(&h["recent"]), names(&h["added"])), (vec!["Loose", "Double"], vec!["Double"]));
    }) }
    #[test] fn search_and_its_filters() { with(|s| {
        let g = s.search(&json!({ "words": "double" }));
        assert!(g["groups"].as_array().unwrap().iter().any(|g| g["list"] == "albums" && g["count"] == 1), "{g}");
        assert_eq!(s.search(&json!({ "words": " " }))["groups"], json!([]));
        assert_eq!(s.suggest("ar", None)[0]["text"], "artist: ");
        assert_eq!(s.suggest("love ar", None)[0]["text"], "love artist: ");
        assert_eq!(s.suggest("artist: ken", None).as_array().unwrap().iter().map(|x| x["chip"]["value"].as_str().unwrap()).collect::<Vec<_>>(), ["a2", "a1"]);
        assert_eq!((s.suggest("love artist: ken", None)[0]["text"].as_str(), s.suggest("artist: ken", None)[0]["text"].as_str()), (Some("love "), Some("")));
        assert_eq!((s.suggest("before: 2019", None)[0]["chip"]["value"].as_str(), s.suggest("genre: r", None)[0]["label"].as_str()), (Some("2019"), Some("Rap")));
        assert_eq!(s.suggest("album: ", Some("albums")), json!([]));
    }) }
    #[test] fn dates() { assert_eq!((day("2026-03-01"), day("2026"), day_of(0.0), day_of(1_709_164_800_000.0)), ("1 Mar 2026".into(), "2026".into(), "1 Jan 1970".into(), "29 Feb 2024".into())); }
}
