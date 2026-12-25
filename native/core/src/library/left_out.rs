//! What a list leaves out until its "Hidden" switch is on: what somebody hid by hand, what was never imported, and (a setting) what is from the vault.
//! From `apps/web/src/lib/{unimported,vault}.ts`. Things are only left out of lists: looking them up by id still finds them.
use super::{js, json, Library, Release, Value};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub struct LeftOut<'a> { pub tracks: HashSet<&'a str>, pub albums: HashSet<&'a str>, pub artists: HashSet<&'a str> }

fn vault(r: &Release) -> bool { js::flag(&r.data, "vault") }

/// Unreleased, leaked or otherwise unofficial: marked so, or held by nothing but vault releases.
pub fn from_the_vault(lib: &Library) -> (HashSet<&str>, HashSet<&str>) {
    let mut on: HashMap<&str, bool> = HashMap::new();
    for r in &lib.releases { *on.entry(&r.album_id).or_insert(true) &= vault(r); }
    let albums: HashSet<&str> = lib.albums.iter().filter(|a| js::flag(&a.data, "vault") || on.get(a.id.as_str()) == Some(&true)).map(|a| a.id.as_str()).collect();
    let mut held: HashMap<&str, bool> = HashMap::new();
    for r in lib.releases.iter().chain(&lib.single_releases) { for t in &r.track_ids { *held.entry(t).or_insert(true) &= vault(r); } }
    let tracks = lib.tracks().filter(|t| js::flag(&t.data, "vault") || t.album_id.as_deref().is_some_and(|a| albums.contains(a)) || held.get(t.id.as_str()) == Some(&true)).map(|t| t.id.as_str()).collect();
    (tracks, albums)
}

/// No sound file and no YouTube Music link: from a Spotify import, or made from the listening history. An artist is unimported when all they are credited on is.
pub fn unimported(lib: &Library) -> LeftOut<'_> {
    let tracks: HashSet<&str> = lib.tracks().filter(|t| t.file.as_deref().is_none_or(str::is_empty) && !js::flag(&t.data, "youtubeMusicUrl")).map(|t| t.id.as_str()).collect();
    let albums: HashSet<&str> = lib.albums.iter().filter(|a| js::flag(&a.data, "needsSource") || (!a.track_ids.is_empty() && a.track_ids.iter().all(|t| tracks.contains(t.as_str())))).map(|a| a.id.as_str()).collect();
    let (mut any, mut real) = (HashSet::new(), HashSet::new());
    let mut see = |credits: &'_ [Value], gone: bool| for id in credits.iter().filter_map(|c| c["artistId"].as_str()) { any.insert(id.to_owned()); if !gone { real.insert(id.to_owned()); } };
    for t in lib.tracks() { see(&t.credits, tracks.contains(t.id.as_str())); }
    for a in &lib.albums { see(js::items(&a.data, "credits"), albums.contains(a.id.as_str())); }
    let artists = lib.artists.iter().map(|a| a.id.as_str()).filter(|a| any.contains(*a) && !real.contains(*a)).collect();
    LeftOut { tracks, albums, artists }
}

/// All of it together. A song is not left out because its album was hidden.
pub fn left_out(lib: &Library, hide_vault: bool) -> LeftOut<'_> {
    let mut out = unimported(lib);
    out.albums.extend(lib.albums.iter().filter(|a| a.hidden()).map(|a| a.id.as_str()));
    out.artists.extend(lib.artists.iter().filter(|a| js::flag(&a.data, "hidden")).map(|a| a.id.as_str()));
    if hide_vault { let (tracks, albums) = from_the_vault(lib); out.tracks.extend(tracks); out.albums.extend(albums); }
    out
}

impl LeftOut<'_> {
    /// the ids in the library's own order
    pub fn json(&self, lib: &Library) -> Value {
        json!({ "tracks": lib.tracks().map(|t| t.id.as_str()).filter(|i| self.tracks.contains(i)).collect::<Vec<_>>(), "albums": lib.albums.iter().map(|a| a.id.as_str()).filter(|i| self.albums.contains(i)).collect::<Vec<_>>(),
            "artists": lib.artists.iter().map(|a| a.id.as_str()).filter(|i| self.artists.contains(i)).collect::<Vec<_>>() })
    }
}
