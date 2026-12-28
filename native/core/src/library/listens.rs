//! Which song of the library a play from Spotify's history belongs to: by the song's Spotify links first, then by title and main artist (`trackMatcher` in `apps/web/src/lib/listens.ts`).
use super::Library;
use crate::js::{self, Data};
use std::collections::{HashMap, HashSet};

/// The 22 letters and digits after "track/" or "track:", with nothing of the kind after them.
pub fn spotify_id(s: &str) -> Option<&str> {
    s.match_indices("track").find_map(|(i, w)| {
        let id = s[i + w.len()..].strip_prefix(['/', ':'])?;
        let n = id.bytes().take_while(u8::is_ascii_alphanumeric).count();
        (n == 22).then(|| &id[..22])
    })
}
/// Small letters a to z and digits, without accents and what is in brackets.
fn flat(s: &str) -> String {
    let s = icu_normalizer::DecomposingNormalizerBorrowed::new_nfkd().normalize(&s.to_lowercase()).into_owned();
    let mut plain = s.replace(|c| matches!(c, '\u{300}'..='\u{36f}'), "");
    for (open, close) in [('(', ')'), ('[', ']')] {
        let mut from = 0;
        while let Some(a) = plain[from..].find(open).map(|i| i + from) { let Some(b) = plain[a..].find(close).map(|i| i + a) else { break }; plain.replace_range(a..=b, " "); from = a + 1; }
    }
    let mut out = String::new();
    for c in plain.chars() { if c.is_ascii_lowercase() || c.is_ascii_digit() { out.push(c); } else if !out.is_empty() && !out.ends_with(' ') { out.push(' '); } }
    out.trim_end().into()
}

/// It keeps nothing of the library itself, so the library can go elsewhere meanwhile.
pub struct Matcher { ids: HashSet<String>, links: HashMap<String, String>, names: HashMap<(String, String), String> }
impl Matcher {
    pub fn of(lib: &Library) -> Matcher {
        let mut m = Matcher { ids: lib.all.iter().map(|t| t.id.clone()).collect(), links: HashMap::new(), names: HashMap::new() };
        for t in lib.tracks() {
            for u in js::text(&t.data, "spotifyUrl").map(str::to_owned).into_iter().chain(js::texts(&t.data, "spotifyUrls")) { if let Some(i) = spotify_id(&u) { m.links.entry(i.into()).or_insert_with(|| t.id.clone()); } }
            let by = flat(t.leads.first().map_or(t.artist_name.as_str(), |l| &l.name));
            for n in std::iter::once(&t.title).chain(&t.aliases) { m.names.entry((flat(n), by.clone())).or_insert_with(|| t.id.clone()); }
        }
        m
    }
    /// The song a play is of. None: it is not in the library.
    pub fn song<'a>(&'a self, play: &'a Data) -> Option<&'a str> {
        let named = js::text(play, "trackId");
        let id = if js::text(play, "imported") != Some("spotify") { named? } else {
            named.or_else(|| self.links.get(spotify_id(js::text(play, "uri")?)?).map(String::as_str))
                .or_else(|| self.names.get(&(flat(js::words(play, "name")), flat(js::words(play, "artist")))).map(String::as_str))?
        };
        self.ids.get(id).map(String::as_str)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Tables;
    use serde_json::json;
    #[test] fn a_play_finds_its_song() {
        assert_eq!((spotify_id("https://open.spotify.com/track/4uLU6hMCjMI75M1A2tKUQC?si=1"), spotify_id("spotify:track:4uLU6hMCjMI75M1A2tKUQC"), spotify_id("spotify:album:4uLU6hMCjMI75M1A2tKUQC"), spotify_id("track/4uLU6hMCjMI75M1A2tKUQCx")), (Some("4uLU6hMCjMI75M1A2tKUQC"), Some("4uLU6hMCjMI75M1A2tKUQC"), None, None));
        assert_eq!((flat("Déjà Vu (Live) [2019]!"), flat("  A(b"), flat("((x) y)")), ("deja vu".into(), "a b".into(), "y".into()));
        let mut t = Tables::default();
        for (table, id, d) in [("artists", "m", json!({ "name": "Maren Holt" })), ("roleCategories", "r", json!({ "name": "Lead artist" })),
            ("tracks", "one", json!({ "title": "One (Live)", "spotifyUrls": ["spotify:track:4uLU6hMCjMI75M1A2tKUQC"], "credits": [{ "artistId": "m", "role": ["Lead artist"] }] }))] { t.add(table, id, d.as_object().unwrap()); }
        let l = Library::build(t);
        let m = Matcher::of(&l);
        for (d, want) in [
            (json!({ "trackId": "one" }), Some("one")), (json!({ "trackId": "gone" }), None), (json!({ "trackId": "", "name": "One", "artist": "Maren Holt" }), None),
            (json!({ "imported": "spotify", "trackId": "", "uri": "spotify:track:4uLU6hMCjMI75M1A2tKUQC", "name": "Another" }), Some("one")),
            (json!({ "imported": "spotify", "name": "ONE", "artist": "Máren Holt" }), Some("one")), (json!({ "imported": "spotify", "name": "One", "artist": "Someone" }), None),
        ] { assert_eq!(m.song(d.as_object().unwrap()), want, "{d}"); }
    }
}
