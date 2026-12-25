//! Links in notes: `{{artist:<id>}}` in a note's text stands for that artist, and so on.
use super::*;

#[derive(Clone, Debug)]
pub struct Entity { pub kind: String, pub id: String, pub label: String, /** the page it has, as the web app addresses it */ pub to: Option<String>, /** None = the record says nothing about a picture */ pub image: Option<Value> }
impl Entity { pub fn json(&self) -> Value { let mut v = json!({ "type": self.kind, "id": self.id, "label": self.label, "to": self.to }); if let Some(i) = &self.image { v["image"] = i.clone(); } v } }

fn uri(s: &str) -> String { s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect() }

pub fn resolve(lib: &Library, kind: &str, id: &str) -> Option<Entity> {
    let e = |label: String, to: Option<String>, image: Option<Value>| Some(Entity { kind: kind.into(), id: id.into(), label, to, image });
    match kind {
        "artist" => { let a = lib.artist(id)?; e(js::words(&a.data, "name").into(), Some(format!("/artists/{id}")), a.data.get("image").cloned()) }
        "album" => { let a = lib.album(id)?; e(a.title.clone(), Some(format!("/albums/{id}")), Some(json!(a.cover))) }
        // a single has no album page: its stats page is where it lives
        "track" => { let t = lib.track(id)?; e(format!("{} · {}", t.title, t.artist_name), Some(match &t.album_id { Some(a) => format!("/albums/{a}?release=all&track={}", uri(id)), None => format!("/stats/track/{id}") }), Some(json!(t.cover))) }
        "era" => { let x = lib.era(id)?; e(x.name.clone(), Some(format!("/eras/{id}")), x.data.get("cover").cloned()) }
        "release" => { let r = lib.releases.iter().find(|r| r.id == id)?; e(r.title.clone(), (!r.album_id.is_empty()).then(|| format!("/albums/{}", r.album_id)), r.data.get("cover").cloned()) }
        "playlist" => { let p = lib.playlists.iter().find(|p| p.id == id)?; e(js::words(&p.data, "name").into(), Some(format!("/playlists/{id}")), p.data.get("cover").cloned()) }
        _ => None,
    }
}

/// Notes tied to this thing that want to appear on its page.
pub fn notes_for(lib: &Library, kind: &str, id: &str) -> Vec<String> {
    lib.groups.iter().filter(|g| js::items(&g.data, "members").iter().any(|m| m["entityType"] == kind && m["entityId"] == id && js::truthy(m.get("showOnEntityPage")))).map(|g| g.id.clone()).collect()
}

pub enum Part { Text(String), Link { kind: String, id: String, /** None = it no longer exists */ entity: Option<Entity> } }
impl Part { pub fn json(&self) -> Value { match self { Part::Text(t) => json!({ "text": t }), Part::Link { kind, id, entity } => json!({ "ref": entity.as_ref().map(Entity::json), "type": kind, "id": id }) } } }

/// `{{kind:id}}` at the start of `s`: the kind, the id and how long it is
fn token(s: &str) -> Option<(&str, &str, usize)> {
    let body = s.strip_prefix("{{")?; let (kind, rest) = body.split_once(':')?;
    if !["artist", "album", "track", "release", "era", "playlist"].contains(&kind) { return None; }
    let id = &rest[..rest.find(|c: char| c == '}' || c == '\u{feff}' || (c.is_whitespace() && c != '\u{85}'))?];
    (!id.is_empty() && rest[id.len()..].starts_with("}}")).then_some((kind, id, 2 + kind.len() + 1 + id.len() + 2))
}
pub fn note_parts(lib: &Library, text: &str) -> Vec<Part> {
    let (mut out, mut last, mut i) = (Vec::new(), 0, 0);
    while let Some(at) = text[i..].find("{{").map(|x| x + i) {
        let Some((kind, id, len)) = token(&text[at..]) else { i = at + 1; continue };
        if at > last { out.push(Part::Text(text[last..at].into())); }
        out.push(Part::Link { entity: resolve(lib, kind, id), kind: kind.into(), id: id.into() });
        last = at + len; i = last;
    }
    if last < text.len() { out.push(Part::Text(text[last..].into())); }
    out
}
/// With every link written out as "ARTIST · Name", for places that show only text.
pub fn note_plain(lib: &Library, text: &str) -> String {
    note_parts(lib, text).into_iter().map(|p| match p { Part::Text(t) => t, Part::Link { kind, entity: Some(e), .. } => format!("{} · {}", kind.to_uppercase(), e.label), _ => String::new() }).collect()
}
