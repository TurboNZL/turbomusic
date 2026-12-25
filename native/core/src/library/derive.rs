use super::*;
use crate::ratings;
use std::collections::HashSet;

/// how much a song without a rating weighs in its album's average, next to 1 for a rated one
const UNRATED_WEIGHT: f64 = 0.5;
/// How much highly rated music a set holds: rewards many good songs, and a mediocre one adds nothing.
pub(super) fn strength(ratings: impl IntoIterator<Item = f64>) -> f64 { ratings.into_iter().map(|r| (r - 5.5).max(0.0)).sum() }

fn who(c: &Value) -> &str { c["artistId"].as_str().unwrap_or("") }
fn has_role(c: &Value, test: impl Fn(&str) -> bool) -> bool { c["role"].as_array().is_some_and(|a| a.iter().filter_map(Value::as_str).any(test)) }
fn is_lead(c: &Value) -> bool { !who(c).is_empty() && has_role(c, |r| r.to_lowercase() == "lead artist") }
fn features(c: &Value) -> bool { has_role(c, |r| js::trim(r).get(..6).is_some_and(|x| x.eq_ignore_ascii_case("featur"))) }
fn is_featured(c: &Value) -> bool { !who(c).is_empty() && !is_lead(c) && features(c) }
fn lead_ids(credits: &[Value]) -> Vec<String> { js::unique(credits.iter().filter(|c| is_lead(c)).map(|c| who(c).to_owned())) }
/// The first lead artist, else the artist old records kept beside the credits, else the first credit.
fn lead_id(credits: &[Value], legacy: &str) -> String {
    lead_ids(credits).into_iter().next().or_else(|| (!legacy.is_empty()).then(|| legacy.to_owned())).or_else(|| credits.iter().map(who).find(|a| !a.is_empty()).map(Into::into)).unwrap_or_default()
}
fn names(leads: &[Lead]) -> String { if leads.is_empty() { "Unknown artist".into() } else { leads.iter().map(|l| l.name.as_str()).collect::<Vec<_>>().join(", ") } }

pub(super) fn build(mut t: Tables, rater: Rater) -> Library {
    let (artists, albums, tracks, votes) = (t.take("artists"), t.take("albums"), t.take("tracks"), t.take("votes"));
    let profile = t.take("profiles").into_iter().next();
    let empty = Data::new();
    let settings = profile.as_ref().and_then(|p| p.data.get("settings")).and_then(Value::as_object).unwrap_or(&empty);
    let index = |rows: &[Row]| -> HashMap<String, usize> { rows.iter().enumerate().map(|(i, r)| (r.id.clone(), i)).collect() };
    let (artist_at, album_at, track_at) = (index(&artists), index(&albums), index(&tracks));
    let artist_name = |id: &str| artist_at.get(id).map(|&i| js::words(&artists[i].data, "name")).filter(|n| !n.is_empty());
    let track_ids: Vec<String> = tracks.iter().map(|t| t.id.clone()).collect();
    let links = |t: &Row| -> Vec<Value> { js::items(&t.data, "albums").to_vec() };

    // votes between albums rank the albums; a ranked album lifts the start of its tracks a little
    let between = |album: bool| votes.iter().filter(move |v| js::flag(&v.data, "album") == album);
    let album_votes: Vec<Vote> = between(true).map(|v| Vote::read(&v.id, &v.data)).collect();
    let album_rank: Vec<(String, Ranked)> = { let ids: Vec<String> = albums.iter().map(|a| a.id.clone()).collect(); ids.iter().cloned().zip(rater(Model::Elo, &album_votes, &ids, &HashMap::new(), &[]).0).collect() };
    let mut starts = HashMap::new();
    if !album_votes.is_empty() { for t in &tracks { if let Some(r) = js::items(&t.data, "albums").first().and_then(|l| l["albumId"].as_str()).and_then(|id| album_at.get(id)).map(|&i| album_rank[i].1).filter(|r| r.comparisons > 0) { starts.insert(t.id.clone(), ratings::album_start(r.elo)); } } }

    // other recordings of a song share the main version's votes: every id in the votes is read as its main version. Only a main version can be pointed at
    let mut root_of: Vec<(String, String)> = Vec::new();
    for t in &tracks { if let Some(to) = js::text(&t.data, "versionOf") { if to != t.id && track_at.get(to).is_some_and(|&i| js::text(&tracks[i].data, "versionOf").is_none()) { root_of.push((t.id.clone(), to.into())); } } }
    let roots: HashMap<&str, &str> = root_of.iter().map(|(a, b)| (a.as_str(), b.as_str())).collect();
    let root = |id: &str| -> String { roots.get(id).copied().unwrap_or(id).to_owned() };
    let mut track_votes: Vec<(Vote, bool)> = between(false).map(|v| { let mut x = Vote::read(&v.id, &v.data); x.a = root(&x.a); x.b = root(&x.b); x.winner = root(&x.winner); (x, js::flag(&v.data, "order")) })
        .filter(|(v, _)| v.boost != 0.0 || v.a != v.b).collect(); // two versions of one song against each other say nothing
    // a vote from "order by preference" goes stale the more the song has been compared the ordinary way
    let mut head_to_head: HashMap<String, f64> = HashMap::new();
    for (v, order) in &track_votes { if v.boost == 0.0 && !order { for id in [&v.a, &v.b] { *head_to_head.entry(id.clone()).or_default() += 1.0; } } }
    let met = |id: &str| head_to_head.get(id).copied().unwrap_or(0.0);
    for (v, order) in &mut track_votes { if *order { v.weight /= 1.0 + 0.35 * ((met(&v.a) + met(&v.b)) / 2.0); } }
    let track_votes: Vec<Vote> = track_votes.into_iter().map(|(v, _)| v).collect();
    let mut thumbs: HashMap<&str, f64> = HashMap::new();
    for v in track_votes.iter().filter(|v| v.boost != 0.0) { *thumbs.entry(&v.a).or_default() += v.boost; }
    let model = if settings.get("ratingModel").and_then(Value::as_str) == Some("elo") { Model::Elo } else { Model::Preference };
    let (ranked, rating) = rater(model, &track_votes, &track_ids, &starts, &[]);
    let rank_of = |id: &str| { let i = track_at[roots.get(id).copied().unwrap_or(id)]; (ranked[i], rating[i]) };

    // "stretched rating": the lowest song called a 10 reads exactly 10, the rest is scaled up with it
    let mut stretch = 1.0f64;
    if settings.get("ratingView").and_then(Value::as_str) == Some("stretched") {
        let calls = settings.get("tenCalls").and_then(Value::as_object).unwrap_or(&empty);
        let lowest = tracks.iter().filter(|t| calls.get(&t.id) == Some(&Value::Bool(true))).map(|t| rank_of(&t.id)).filter(|(r, x)| r.comparisons > 0 && *x > 1.0).map(|(_, x)| x).fold(f64::INFINITY, f64::min);
        if lowest.is_finite() { stretch = 10.0 / lowest; }
    }
    let bend = |r: f64| if stretch > 1.0 { (r * stretch).min(10.0) } else { r };

    // a release of one song on an album with other songs IS that song's single, unless it was unmarked; a longer one never is
    let all_releases: Vec<Release> = t.take("releases").into_iter().map(|r| {
        let album_id = js::words(&r.data, "albumId").to_owned(); let own = js::trim(js::words(&r.data, "title")).to_owned();
        let title = if own.is_empty() { album_at.get(&album_id).map(|&i| js::words(&albums[i].data, "title").to_owned()).unwrap_or_default() } else { own.clone() };
        Release { track_ids: js::texts(&r.data, "trackIds"), named: !own.is_empty(), title, album_id, id: r.id, data: r.data }
    }).collect();
    let mut songs: HashMap<String, HashSet<String>> = HashMap::new();
    for r in &all_releases { songs.entry(r.album_id.clone()).or_default().extend(r.track_ids.iter().cloned()); }
    // a song's own date is its earliest release's (a deluxe edition of 2024 does not make a 2019 song newer)
    let mut earliest: HashMap<String, String> = HashMap::new();
    for r in &all_releases { if let Some(d) = js::text(&r.data, "releaseDate") { for id in &r.track_ids { if earliest.get(id).is_none_or(|c| js::compare(d, c).is_lt()) { earliest.insert(id.clone(), d.into()); } } } }
    let (single_releases, releases): (Vec<_>, Vec<_>) = all_releases.into_iter().partition(|r| r.track_ids.len() == 1 && js::flag_or(&r.data, "single", songs[&r.album_id].len() > 1));

    let mut mine: HashMap<&str, Vec<&Release>> = HashMap::new();
    for r in &releases { mine.entry(&r.album_id).or_default().push(r); }
    let of = |album: &str| mine.get(album).map_or(&[][..], Vec::as_slice);
    // the default release: the chosen one, else the longest (the first of those)
    let default_of = |a: &Row| -> Option<&Release> { let rs = of(&a.id); let want = js::text(&a.data, "defaultReleaseId"); rs.iter().find(|r| Some(r.id.as_str()) == want).copied().or_else(|| rs.iter().copied().reduce(|best, r| if r.track_ids.len() > best.track_ids.len() { r } else { best })) };
    let album_cover: Vec<Option<String>> = albums.iter().map(|a| covers::shown(&a.data, of(&a.id).iter().map(|r| &r.data), default_of(a).map(|r| &r.data))).collect();
    let album_date: Vec<Option<String>> = albums.iter().map(|a| default_of(a).and_then(|r| js::text(&r.data, "releaseDate")).or_else(|| of(&a.id).iter().filter_map(|r| js::text(&r.data, "releaseDate")).min_by(|x, y| js::compare(x, y))).map(Into::into)).collect();

    let gather = |e: &Row, k: &str, rows: &[Row], known: &HashMap<String, usize>| -> Vec<String> { js::unique(js::texts(&e.data, k).into_iter().chain(rows.iter().filter(|r| js::text(&r.data, "eraId") == Some(&e.id)).map(|r| r.id.clone()))).into_iter().filter(|id| known.contains_key(id)).collect() };
    let eras: Vec<Era> = t.take("eras").into_iter().map(|e| Era { album_ids: gather(&e, "albumIds", &albums, &album_at), track_ids: gather(&e, "trackIds", &tracks, &track_at), playlist_ids: js::texts(&e.data, "playlistIds"), name: js::words(&e.data, "name").into(), id: e.id, data: e.data }).collect();
    let (mut eras_of_album, mut eras_of_track): (HashMap<&str, Vec<String>>, HashMap<&str, Vec<String>>) = Default::default();
    for e in &eras { for id in &e.album_ids { eras_of_album.entry(id).or_default().push(e.id.clone()); } for id in &e.track_ids { eras_of_track.entry(id).or_default().push(e.id.clone()); } }

    // the cover each song shows as a single
    let mut single_cover: HashMap<&str, String> = HashMap::new();
    for r in &single_releases { if let Some(c) = js::text(&r.data, "cover").map(str::to_owned).or_else(|| album_at.get(&r.album_id).and_then(|&i| album_cover[i].clone())) { single_cover.entry(&r.track_ids[0]).or_insert(c); } }

    // pre-releases: tied to a released track that exists and is not one itself
    let mut tied: HashMap<&str, &str> = HashMap::new(); let mut pre_of: HashMap<&str, Vec<String>> = HashMap::new();
    for t in &tracks { if let Some(to) = js::text(&t.data, "preReleaseOf") { if to != t.id && track_at.get(to).is_some_and(|&i| js::text(&tracks[i].data, "preReleaseOf").is_none()) { tied.insert(&t.id, to); pre_of.entry(to).or_default().push(t.id.clone()); } } }
    // which album a track belongs to (the first it lists), and every album's tracks
    let mut album_of: HashMap<&str, usize> = HashMap::new(); let mut on_album: HashMap<&str, Vec<(String, f64)>> = HashMap::new();
    for t in &tracks { for l in js::items(&t.data, "albums") { let Some(&i) = l["albumId"].as_str().and_then(|id| album_at.get(id)) else { continue }; album_of.entry(&t.id).or_insert(i); if !tied.contains_key(t.id.as_str()) { on_album.entry(&albums[i].id).or_default().push((t.id.clone(), l["order"].as_f64().unwrap_or(0.0))); } } }
    let mut versions_of: HashMap<&str, Vec<String>> = HashMap::new();
    for (v, main) in &root_of { versions_of.entry(main).or_default().push(v.clone()); }

    let leads_of = |credits: &[Value], legacy: Option<&str>| -> Vec<Lead> { let ids = lead_ids(credits); let ids = if ids.is_empty() { legacy.map(str::to_owned).into_iter().collect() } else { ids }; ids.into_iter().filter_map(|id| artist_name(&id).map(|n| Lead { name: n.into(), id: id.clone() })).collect() };
    let mut all: Vec<Track> = tracks.iter().map(|t| {
        let d = &t.data; let id = t.id.as_str();
        let (r, x) = rank_of(id); let rating = bend(x);
        let ai = album_of.get(id).copied(); let album = ai.map(|i| &albums[i]);
        let sync = js::flag(d, "syncWithAlbumCredits");
        let genres = match album { Some(a) if js::flag_or(d, "genresFromAlbum", sync) => js::texts(&a.data, "genres"), _ => js::texts(d, "genres") };
        // a track that follows its album has the album's credits, plus the featured artists it adds itself
        let own = js::items(d, "credits"); let theirs = album.map_or(&[][..], |a| js::items(&a.data, "credits"));
        let credits: Vec<Value> = if sync && theirs.iter().any(is_lead) { theirs.iter().cloned().chain(own.iter().filter(|c| !theirs.iter().any(|a| who(a) == who(c)) && is_featured(c)).cloned()).collect() } else { own.to_vec() };
        let legacy = js::text(d, "artistId"); let leads = leads_of(&credits, legacy);
        let mut seen: HashSet<&str> = leads.iter().map(|l| l.id.as_str()).collect();
        let featured: Vec<Lead> = credits.iter().filter(|c| !who(c).is_empty() && features(c)).filter_map(|c| { let id = who(c); if seen.contains(id) { return None; } let n = artist_name(id)?; seen.insert(id); Some(Lead { id: id.into(), name: n.into() }) }).collect();
        let own_cover = js::text(d, "cover").map(str::to_owned); let theirs_cover = ai.and_then(|i| album_cover[i].clone()); let single = single_cover.get(id).cloned();
        // a song left off its album's default release shows its single's cover everywhere
        let left_off = album.is_some_and(|a| default_of(a).is_some_and(|r| !r.track_ids.iter().any(|x| x == id)));
        let audio = js::text(d, "primaryAudioFrom").filter(|p| tied.get(p) == Some(&id)).and_then(|p| tracks[track_at[p]].data.get("file")).and_then(Value::as_str).or_else(|| d.get("file").and_then(Value::as_str));
        Track {
            title: { let own = js::words(d, "title"); if tied.contains_key(id) { format!("{own} [U]") } else { own.into() } },
            file: audio.map(Into::into), pre_release_of: tied.get(id).map(|x| (*x).into()), pre_release_ids: pre_of.get(id).cloned().unwrap_or_default(),
            stored_credits: own.to_vec(), artist_id: lead_id(&credits, legacy.unwrap_or("")), artist_name: names(&leads), leads, featured, credits,
            elo: r.elo, comparisons: r.comparisons, thumbs: thumbs.get(root(id).as_str()).copied().unwrap_or(0.0), rating, effective_rating: if r.comparisons > 0 { rating } else { 0.0 }, ten_star_rank: None,
            entry_titles: links(t).iter().filter_map(|l| Some((l["albumId"].as_str()?.to_owned(), l["title"].as_str().filter(|x| !x.is_empty())?.to_owned()))).collect(), aliases: js::texts(d, "aliases"),
            also_on: links(t).iter().filter_map(|l| { let i = *album_at.get(l["albumId"].as_str()?)?; (Some(i) != ai).then(|| (albums[i].id.clone(), js::words(&albums[i].data, "title").to_owned())) }).collect(),
            version_of: roots.get(id).map(|x| (*x).into()), versions: versions_of.get(id).cloned().unwrap_or_default(),
            album_id: album.map(|a| a.id.clone()), album_title: album.map(|a| js::words(&a.data, "title").into()),
            cover: own_cover.clone().or_else(|| if left_off { single.clone() } else { None }).or_else(|| theirs_cover.clone()), single_cover: own_cover.or(single).or(theirs_cover),
            release_date: match ai { Some(i) => earliest.get(id).cloned().or_else(|| album_date[i].clone()), None => js::text(d, "releaseDate").map(Into::into) },
            era_ids: js::unique(album.and_then(|a| eras_of_album.get(a.id.as_str())).into_iter().chain(eras_of_track.get(id)).flatten().cloned()), genres, id: t.id.clone(), data: t.data.clone(),
        }
    }).collect();

    // 10s are shown by rank: #1 is the strongest
    let mut top: Vec<usize> = (0..all.len()).filter(|&i| { let t = &all[i]; t.pre_release_of.is_none() && t.version_of.is_none() && t.rating >= 9.95 && t.comparisons > 0 }).collect();
    top.sort_by(|&a, &b| js::order(all[b].elo - all[a].elo));
    for (n, i) in top.into_iter().enumerate() { all[i].ten_star_rank = Some(n as u32 + 1); }

    let shown: Vec<Album> = albums.iter().enumerate().map(|(i, a)| {
        // an order made by hand wins, then the default release's; a track in neither comes last, by the order in its record
        let by_hand = js::texts(&a.data, "trackOrder");
        let list = if by_hand.is_empty() { default_of(a).map(|r| r.track_ids.clone()).unwrap_or_default() } else { by_hand };
        let place: HashMap<&str, usize> = list.iter().enumerate().map(|(i, id)| (id.as_str(), i)).collect();
        let at = |id: &str| place.get(id).copied().unwrap_or(usize::MAX);
        let mut on = on_album.get(a.id.as_str()).cloned().unwrap_or_default();
        on.sort_by(|x, y| at(&x.0).cmp(&at(&y.0)).then_with(|| js::order(x.1 - y.1)));
        let track_ids: Vec<String> = on.into_iter().map(|x| x.0).collect();
        let rated: Vec<f64> = track_ids.iter().map(|id| all[track_at[id]].effective_rating).filter(|x| *x > 0.0).collect();
        let credits = js::items(&a.data, "credits"); let legacy = js::text(&a.data, "artistId"); let leads = leads_of(credits, legacy);
        Album {
            title: js::words(&a.data, "title").into(), cover: album_cover[i].clone(), artist_id: lead_id(credits, legacy.unwrap_or("")), artist_name: names(&leads), leads,
            rating: (!rated.is_empty()).then(|| rated.iter().sum::<f64>() / (rated.len() as f64 + UNRATED_WEIGHT * (track_ids.len() - rated.len()) as f64)), strength: strength(rated.iter().copied()), track_ids,
            era_ids: eras_of_album.get(a.id.as_str()).cloned().unwrap_or_default(), release_date: album_date[i].clone(), cover_pool: covers::pool(&a.data, of(&a.id).iter().map(|r| &r.data)), id: a.id.clone(), data: a.data.clone(),
        }
    }).collect();

    let track_vote_ids = between(false).map(|v| v.id.clone()).collect();
    let (hidden, logs): (Vec<Row>, Vec<Row>) = t.take("playbackLogs").into_iter().partition(|l| js::flag(&l.data, "hidden"));
    let ids = |rows: Vec<Row>| rows.into_iter().map(|r| r.id).collect();
    drop((mine, single_cover, tied, pre_of, album_of, on_album, versions_of, eras_of_album, eras_of_track));
    Library {
        all, at: track_at.clone(), albums: shown, album_at: album_at.clone(), artist_at: artist_at.clone(), eras, releases, single_releases, album_rank,
        playlists: t.take("playlists"), genres: t.take("genres"), groups: t.take("groups"), votes: track_vote_ids, logs: ids(logs), hidden_logs: ids(hidden),
        other: ["releaseNames", "roleCategories", "timeline", "noteCategories", "notes", "memoryLogs"].into_iter().map(|k| (k, t.take(k))).collect(), artists: artists.clone(), profile: profile.clone(), collate: sort::Collate::new(),
    }
}
