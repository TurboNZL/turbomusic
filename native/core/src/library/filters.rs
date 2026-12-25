//! The search box: words plus chips such as `artist: Kendrick`, `before: 2019`, `has: audio`. Chips all have to match.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq)] pub enum Key { Has, Artist, Album, Era, Genre, Tag, Before, After, Rating }
#[derive(Clone, Copy, Debug, PartialEq)] pub enum Scope { Tracks, Albums, Artists, Eras, Singles }
impl Scope { pub fn read(s: &str) -> Option<Scope> { Some(match s { "tracks" => Self::Tracks, "albums" => Self::Albums, "artists" => Self::Artists, "eras" => Self::Eras, "singles" => Self::Singles, _ => return None }) } }
impl Key {
    pub const ALL: [Key; 9] = [Key::Has, Key::Artist, Key::Album, Key::Era, Key::Genre, Key::Tag, Key::Before, Key::After, Key::Rating];
    pub fn name(self) -> &'static str { match self { Key::Has => "has", Key::Artist => "artist", Key::Album => "album", Key::Era => "era", Key::Genre => "genre", Key::Tag => "tag", Key::Before => "before", Key::After => "after", Key::Rating => "rating" } }
    pub fn read(s: &str) -> Option<Key> { Key::ALL.into_iter().find(|k| k.name() == s) }
    /// whether the chip means anything for this kind of list (`album:` means nothing for albums themselves)
    pub fn applies(self, to: Scope) -> bool {
        use Scope::*;
        match self { Key::Has | Key::Genre | Key::Before | Key::After => true, Key::Artist => to != Artists, Key::Album => matches!(to, Tracks | Artists | Eras), Key::Era => to != Eras, Key::Tag => matches!(to, Tracks | Albums | Singles), Key::Rating => to != Eras }
    }
}
/// `value` is an id when exactly one thing was meant (it then differs from the label), else the words typed.
#[derive(Clone, Debug, PartialEq)] pub struct Chip { pub key: Key, pub value: String, pub label: String }
impl Chip {
    pub fn read(v: &Value) -> Option<Chip> { Some(Chip { key: Key::read(v["key"].as_str()?)?, value: v["value"].as_str()?.into(), label: v["label"].as_str()?.into() }) }
    pub fn json(&self) -> Value { json!({ "key": self.key.name(), "value": self.value, "label": self.label }) }
}

fn digits(s: &str, min: usize, max: usize) -> Option<u32> { ((min..=max).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok()).flatten() }
fn last_day(y: u32, m: u32) -> u32 { match m { 2 => if y.is_multiple_of(4) && (!y.is_multiple_of(100) || y.is_multiple_of(400)) { 29 } else { 28 }, 4 | 6 | 9 | 11 => 30, _ => 31 } }
/// "2019", "2019-06" or "2019-06-14" as the first and last day it covers.
pub fn date_range(text: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = js::trim(text).split('-').collect();
    if parts.len() > 3 { return None; }
    let y = digits(parts[0], 4, 4)?;
    let m = match parts.get(1) { Some(p) => digits(p, 1, 2)?, None => 0 }; let d = match parts.get(2) { Some(p) => digits(p, 1, 2)?, None => 0 };
    if m > 12 || (d > 0 && (m == 0 || d > last_day(y, m))) { return if m == 0 && d > 0 && d <= 31 { Some((format!("{}-01-01", parts[0]), format!("{}-12-31", parts[0]))) } else { None }; }
    let y4 = y; // written without leading zeros, as the web app does
    Some(if m == 0 { (format!("{y4}-01-01"), format!("{y4}-12-31")) } else if d == 0 { (format!("{y4}-{m:02}-01"), format!("{y4}-{m:02}-{:02}", last_day(y, m))) } else { (format!("{y4}-{m:02}-{d:02}"), format!("{y4}-{m:02}-{d:02}")) })
}
fn number(s: &str) -> Option<f64> { let (a, b) = s.split_once('.').map_or((s, None), |(a, b)| (a, Some(b))); let ok = |x: &str| !x.is_empty() && x.bytes().all(|c| c.is_ascii_digit()); (ok(a) && b.is_none_or(ok)).then(|| s.parse().ok()).flatten() }
#[derive(Clone, Copy, Debug)] pub enum RatingTest { Above(f64), From(f64), Below(f64), UpTo(f64), About(f64), Between(f64, f64) }
impl RatingTest {
    /// `>7`, `>=7`, `<4`, `7` or `7-9`
    pub fn read(text: &str) -> Option<RatingTest> {
        let t = js::trim(text);
        if let Some((a, b)) = t.split_once('-') { return Some(Self::Between(number(js::trim(a))?, number(js::trim(b))?)); }
        for (sign, make) in [(">=", Self::From as fn(f64) -> Self), ("<=", Self::UpTo), (">", Self::Above), ("<", Self::Below), ("=", Self::About), ("", Self::About)] { if let Some(rest) = t.strip_prefix(sign) { return number(js::trim(rest)).map(make); } }
        None
    }
    pub fn ok(self, r: f64) -> bool { match self { Self::Above(n) => r > n, Self::From(n) => r >= n, Self::Below(n) => r < n, Self::UpTo(n) => r <= n, Self::About(n) => (r - n).abs() < 0.5, Self::Between(a, b) => r >= a && r <= b } }
}

/// What chips are tested against: a track, or an album, artist or era seen through the tracks it holds.
#[derive(Default)]
struct Subject { artists: Vec<String>, artist_names: String, albums: Vec<String>, album_titles: String, eras: Vec<String>, era_names: String, genres: Vec<String>, tags: Vec<String>, dates: Vec<Option<String>>, audio: bool, cover: bool, memories: f64, rating: Option<f64> }

fn matches(c: &Chip, s: &Subject) -> bool {
    let v = c.value.to_lowercase(); let by_id = c.value != c.label;
    let either = |ids: &[String], names: &str| if by_id { ids.contains(&c.value) } else { names.to_lowercase().contains(&v) };
    let in_time = |before: bool| date_range(&c.value).is_some_and(|(from, to)| s.dates.iter().flatten().filter_map(|d| date_range(d)).any(|d| if before { d.1 < from } else { d.0 > to }));
    match c.key {
        Key::Has => match c.value.as_str() { "audio" => s.audio, "cover" => s.cover, "memories" => s.memories > 0.0, "rating" => s.rating.is_some(), _ => true },
        Key::Artist => either(&s.artists, &s.artist_names), Key::Album => either(&s.albums, &s.album_titles), Key::Era => either(&s.eras, &s.era_names),
        Key::Tag => s.tags.iter().any(|g| g.to_lowercase().contains(&v)), Key::Genre => s.genres.iter().any(|g| g.to_lowercase().contains(&v)),
        Key::Before => in_time(true), Key::After => in_time(false),
        Key::Rating => RatingTest::read(&c.value).is_some_and(|t| s.rating.is_some_and(|r| t.ok(r))),
    }
}
fn all(chips: &[Chip], s: &dyn Fn() -> Subject) -> bool { if chips.is_empty() { return true; } let s = s(); chips.iter().all(|c| matches(c, &s)) }

/// Everything chips need to know that is not on the thing itself.
struct Context<'a> { lib: &'a Library, album_tags: HashMap<&'a str, Vec<String>>, track_tags: HashMap<&'a str, Vec<String>>, by_artist: HashMap<&'a str, Vec<&'a Track>> }
impl<'a> Context<'a> {
    fn new(lib: &'a Library) -> Self {
        let mut c = Context { lib, album_tags: HashMap::new(), track_tags: HashMap::new(), by_artist: HashMap::new() };
        for r in &lib.releases { let tags = js::texts(&r.data, "tags"); if tags.is_empty() { continue; } c.album_tags.entry(&r.album_id).or_default().extend(tags.clone()); for id in &r.track_ids { c.track_tags.entry(id).or_default().extend(tags.clone()); } }
        for t in lib.tracks() { for l in &t.leads { c.by_artist.entry(&l.id).or_default().push(t); } }
        c
    }
    fn artist_names(&self, ids: &[String]) -> String { ids.iter().map(|id| self.lib.artist(id).map_or("", |a| js::words(&a.data, "name"))).collect::<Vec<_>>().join(" ") }
    fn era_names(&self, ids: &[String]) -> String { ids.iter().map(|id| self.lib.era(id).map_or("", |e| &e.name)).collect::<Vec<_>>().join(" ") }
    fn credited(credits: &[Value]) -> impl Iterator<Item = String> + '_ { credits.iter().map(|c| c["artistId"].as_str().unwrap_or("").to_owned()) }
    fn mean(ts: &[&Track]) -> Option<f64> { let r: Vec<f64> = ts.iter().map(|t| t.effective_rating).filter(|x| *x > 0.001).collect(); (!r.is_empty()).then(|| r.iter().sum::<f64>() / r.len() as f64) }

    fn track(&self, t: &Track) -> Subject {
        let artists = js::unique(std::iter::once(t.artist_id.clone()).chain(t.leads.iter().map(|l| l.id.clone())).chain(Self::credited(&t.credits)));
        Subject { artist_names: self.artist_names(&artists), artists, albums: t.album_id.iter().cloned().collect(), album_titles: t.album_title.clone().unwrap_or_default(), era_names: self.era_names(&t.era_ids), eras: t.era_ids.clone(), genres: t.genres.clone(), tags: self.track_tags.get(t.id.as_str()).cloned().unwrap_or_default(),
            dates: vec![t.release_date.clone()], audio: t.file.as_deref().is_some_and(|f| !f.is_empty()), cover: t.cover.is_some(), memories: t.memories(), rating: (t.effective_rating > 0.001).then_some(t.effective_rating) }
    }
    fn album(&self, a: &Album) -> Subject {
        let ts: Vec<&Track> = a.track_ids.iter().filter_map(|id| self.lib.track(id)).collect();
        let artists = js::unique(a.leads.iter().map(|l| l.id.clone()).chain(Self::credited(js::items(&a.data, "credits"))).chain(ts.iter().flat_map(|t| Self::credited(&t.credits))));
        Subject { artist_names: self.artist_names(&artists), artists, albums: vec![a.id.clone()], album_titles: a.title.clone(), era_names: self.era_names(&a.era_ids), eras: a.era_ids.clone(), genres: js::texts(&a.data, "genres"), tags: self.album_tags.get(a.id.as_str()).cloned().unwrap_or_default(),
            dates: vec![a.release_date.clone()], cover: a.cover.is_some(), rating: a.rating, ..Self::heard(&ts) }
    }
    fn heard(ts: &[&Track]) -> Subject { Subject { audio: ts.iter().any(|t| t.file.as_deref().is_some_and(|f| !f.is_empty())), memories: ts.iter().map(|t| t.memories()).sum(), rating: Self::mean(ts), ..Default::default() } }
    /// through everything they are a lead on
    fn artist(&self, a: &Row) -> Subject {
        let ts = self.by_artist.get(a.id.as_str()).map_or(&[][..], Vec::as_slice);
        let albums = js::unique(ts.iter().filter_map(|t| t.album_id.clone())); let eras = js::unique(ts.iter().flat_map(|t| t.era_ids.clone()));
        Subject { artists: vec![a.id.clone()], artist_names: js::words(&a.data, "name").into(), album_titles: albums.iter().map(|id| self.lib.album(id).map_or("", |x| &x.title)).collect::<Vec<_>>().join(" "), albums, era_names: self.era_names(&eras), eras,
            genres: js::unique(ts.iter().flat_map(|t| t.genres.clone())), dates: ts.iter().map(|t| t.release_date.clone()).collect(), cover: js::text(&a.data, "image").is_some(), ..Self::heard(ts) }
    }
    /// through its albums' tracks and its singles
    fn era(&self, e: &Era) -> Subject {
        let albums: Vec<&Album> = e.album_ids.iter().filter_map(|id| self.lib.album(id)).collect();
        let ts: Vec<&Track> = albums.iter().flat_map(|a| &a.track_ids).chain(&e.track_ids).filter_map(|id| self.lib.track(id)).collect();
        let artists = js::unique(ts.iter().flat_map(|t| t.leads.iter().map(|l| l.id.clone())));
        Subject { artist_names: self.artist_names(&artists), artists, albums: albums.iter().map(|a| a.id.clone()).collect(), album_titles: albums.iter().map(|a| a.title.as_str()).collect::<Vec<_>>().join(" "), eras: vec![e.id.clone()], era_names: e.name.clone(), genres: js::unique(ts.iter().flat_map(|t| t.genres.clone())),
            dates: albums.iter().map(|a| a.release_date.clone()).chain(e.track_ids.iter().map(|id| self.lib.track(id).and_then(|t| t.release_date.clone()))).collect(), cover: js::text(&e.data, "cover").is_some() || albums.iter().any(|a| a.cover.is_some()), ..Self::heard(&ts) }
    }
}

/// The ids of the tracks, albums, artists and eras every chip fits.
pub fn filter(lib: &Library, chips: &[Chip]) -> (Vec<String>, Vec<String>, Vec<String>, Vec<String>) {
    let c = Context::new(lib);
    (lib.tracks().filter(|t| all(chips, &|| c.track(t))).map(|t| t.id.clone()).collect(), lib.albums.iter().filter(|a| all(chips, &|| c.album(a))).map(|a| a.id.clone()).collect(),
     lib.artists.iter().filter(|a| all(chips, &|| c.artist(a))).map(|a| a.id.clone()).collect(), lib.eras.iter().filter(|e| all(chips, &|| c.era(e))).map(|e| e.id.clone()).collect())
}

/// None = one of the chips means nothing for that kind.
pub struct Found { pub artists: Option<Vec<String>>, pub albums: Option<Vec<String>>, pub singles: Option<Vec<String>>, pub tracks: Option<Vec<String>>, pub eras: Option<Vec<String>> }
/// The search page: words and chips, every kind at once.
pub fn search(lib: &Library, q: &str, chips: &[Chip]) -> Found {
    let c = Context::new(lib);
    let needle = if split_typed(q, None).is_some() { String::new() } else { js::trim(q).to_lowercase() };
    let has = |s: String| needle.is_empty() || s.to_lowercase().contains(&needle);
    let ok = |k: Scope| chips.iter().all(|c| c.key.applies(k));
    // oldest first, undated last
    let by_date = |a: &Option<String>, b: &Option<String>| match (a, b) { (Some(a), Some(b)) => lib.by_text(a, b), (Some(_), None) => std::cmp::Ordering::Less, (None, Some(_)) => std::cmp::Ordering::Greater, _ => std::cmp::Ordering::Equal };
    let name = |a: &Row| js::words(&a.data, "name").to_owned();
    Found {
        artists: ok(Scope::Artists).then(|| { let mut xs: Vec<&Row> = lib.artists.iter().filter(|a| has(std::iter::once(name(a)).chain(js::texts(&a.data, "aliases")).collect::<Vec<_>>().join(" ")) && all(chips, &|| c.artist(a))).collect(); xs.sort_by(|a, b| lib.by_text(&name(a), &name(b))); xs.iter().map(|a| a.id.clone()).collect() }),
        albums: ok(Scope::Albums).then(|| {
            let found: Vec<&Album> = lib.albums.iter().filter(|a| has(format!("{} {}", a.title, a.artist_name)) && all(chips, &|| c.album(a))).collect();
            // hidden albums only turn up when nothing else matches
            let mut xs: Vec<&Album> = found.iter().copied().filter(|a| !a.hidden()).collect(); if xs.is_empty() { xs = found; }
            xs.sort_by(|a, b| by_date(&a.release_date, &b.release_date)); xs.iter().map(|a| a.id.clone()).collect()
        }),
        singles: ok(Scope::Singles).then(|| { let mut xs: Vec<&Track> = lib.singles().filter(|t| has(format!("{} {} {}", t.title, t.aliases.join(" "), t.artist_name)) && all(chips, &|| c.track(t))).collect(); xs.sort_by(|a, b| by_date(&a.release_date, &b.release_date)); xs.iter().map(|t| t.id.clone()).collect() }),
        tracks: ok(Scope::Tracks).then(|| { let mut xs: Vec<&Track> = lib.tracks().filter(|t| has(format!("{} {} {} {}", t.title, t.aliases.join(" "), t.artist_name, t.album_title.as_deref().unwrap_or(""))) && all(chips, &|| c.track(t))).collect(); xs.sort_by(|a, b| js::order(b.effective_rating - a.effective_rating)); xs.iter().map(|t| t.id.clone()).collect() }),
        eras: ok(Scope::Eras).then(|| { let mut xs: Vec<&Era> = lib.eras.iter().filter(|e| has(e.name.clone()) && all(chips, &|| c.era(e))).collect(); xs.sort_by(|a, b| lib.by_text(&a.name, &b.name)); xs.iter().map(|e| e.id.clone()).collect() }),
    }
}

/// What was typed after `key:` as a chip. None while it is not valid (yet).
pub fn make_chip(lib: &Library, key: Key, typed: &str) -> Option<Chip> {
    let text = js::trim(typed); if text.is_empty() { return None; }
    let low = text.to_lowercase();
    // exactly one thing by that name (or with that in its name) is meant by its id
    let find = |list: Vec<(&str, &str, Vec<String>)>| -> Chip {
        let exact: Vec<_> = list.iter().filter(|(_, n, also)| n.to_lowercase() == low || also.iter().any(|x| x.to_lowercase() == low)).collect();
        let hits = if exact.is_empty() { list.iter().filter(|(_, n, _)| n.to_lowercase().contains(&low)).collect() } else { exact };
        match hits[..] { [(id, n, _)] => Chip { key, value: (*id).into(), label: (*n).into() }, _ => Chip { key, value: text.into(), label: text.into() } }
    };
    let word = |w: String| Chip { key, value: w.clone(), label: w };
    Some(match key {
        Key::Has => word(["audio", "cover", "memories", "rating"].into_iter().find(|x| *x == low)?.into()),
        Key::Artist => find(lib.artists.iter().map(|a| (a.id.as_str(), js::words(&a.data, "name"), js::texts(&a.data, "aliases"))).collect()),
        Key::Album => find(lib.albums.iter().map(|a| (a.id.as_str(), a.title.as_str(), vec![])).collect()),
        Key::Era => find(lib.eras.iter().map(|e| (e.id.as_str(), e.name.as_str(), vec![])).collect()),
        Key::Tag => word(lib.releases.iter().flat_map(|r| js::texts(&r.data, "tags")).find(|t| t.to_lowercase() == low).unwrap_or_else(|| text.into())),
        Key::Genre => word(lib.genres.iter().map(|g| js::words(&g.data, "name")).find(|n| n.to_lowercase() == low).unwrap_or(text).into()),
        Key::Before | Key::After => { date_range(text)?; word(text.into()) }
        Key::Rating => { RatingTest::read(text)?; word(text.into()) }
    })
}

/// "artist: Kendrick" typed as one: the key and the rest. None when it is just words.
pub fn split_typed(text: &str, scope: Option<Scope>) -> Option<(Key, String)> {
    let space = |c: char| c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}');
    let (k, rest) = text.split_once(':')?;
    let key = Key::read(&js::trim(k).to_ascii_lowercase())?;
    let rest = rest.trim_start_matches(space);
    if rest.contains(['\n', '\r', '\u{2028}', '\u{2029}']) || scope.is_some_and(|s| !key.applies(s)) { return None; }
    Some((key, rest.into()))
}
