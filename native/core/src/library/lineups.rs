//! The queue as people see it: a lineup is a song or a group of songs from one source, and the queue is every lineup in the order they play.
//! From `apps/web/src/lib/queueGroups.ts` and `sourceLabel.ts`. Both painters draw what this says and add no headings of their own.
use super::Library;
use crate::js;
use crate::queue::{Source, State};
use serde_json::{json, Value};
use std::collections::BTreeMap;

/// Where a lineup sits in the queue's state.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Part { /** put at the front with Play next */ User, /** the rest of what is playing */ List, /** waiting under it, the nearest first */ Parked(usize) }
impl Part {
    pub fn read(s: &str) -> Part { match s.strip_prefix("parked:") { Some(n) => Part::Parked(n.parse().unwrap_or(usize::MAX)), None if s == "user" => Part::User, None => Part::List } }
    pub fn text(self) -> String { match self { Part::User => "user".into(), Part::List => "list".into(), Part::Parked(n) => format!("parked:{n}") } }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Lineup {
    pub part: Part,
    /// where it starts in that part
    pub from: usize,
    pub ids: Vec<String>,
    /// "Album", "Artist"... when the source is one
    pub kind: Option<String>,
    pub name: String,
}
impl Lineup {
    pub fn json(&self) -> Value { json!({ "part": self.part.text(), "from": self.from, "ids": self.ids, "kind": self.kind, "name": self.name }) }
    /// The grey part of the heading, before the name. `small`: the heading of a small queue, which names the kind of place and not which one.
    pub fn heading(&self, small: bool) -> String {
        match &self.kind { Some(k) if small => format!("Lineup · {k}"), Some(k) => format!("Lineup · from {k}:"), None if small => format!("Lineup · {}", self.name), None => "Lineup · from".into() }.to_uppercase()
    }
}

/// The playlists that fill themselves from the thumbs.
pub const LIKED: &str = "quick:liked";
pub const DISLIKED: &str = "quick:disliked";
pub fn quick(id: &str) -> Option<&'static str> { match id { LIKED => Some("Thumbs up"), DISLIKED => Some("Thumbs down"), _ => None } }

/// "Album: X", "Playlist: Gym"; None when the source is nothing in particular.
pub fn source_label(lib: &Library, s: &Source) -> Option<String> {
    let id = s.id.as_deref().filter(|i| !i.is_empty());
    match (s.kind.as_str(), id) {
        ("album", Some(i)) => Some(format!("Album: {}", lib.album(i)?.title)),
        ("playlist", Some(i)) => Some(format!("Playlist: {}", quick(i).or_else(|| lib.playlists.iter().find(|p| p.id == i).map(|p| js::words(&p.data, "name")))?)),
        ("shuffle", _) => Some("Shuffle".into()),
        ("search", i) => Some(i.unwrap_or("A list of tracks").into()),
        _ => None,
    }
}
/// What a song counts as coming from when nothing was said: its album.
pub fn own_label(lib: &Library, id: &str) -> String { lib.track(id).and_then(|t| t.album_title.as_deref()).filter(|t| !t.is_empty()).map_or_else(|| "Singles".into(), |t| format!("Album: {t}")) }

/// "Artist: Kendrick" is a kind and a name
fn halves(label: &str) -> (Option<String>, String) {
    if let Some((k, n)) = label.split_once(':') {
        let name = n.trim_start();
        if (2..=14).contains(&k.len()) && k.bytes().all(|b| b.is_ascii_alphabetic() || b == b' ') && name.len() < n.len() && !name.is_empty() { return (Some(k.into()), name.into()); }
    }
    (None, label.into())
}

/// `labels`: what each song that was put at the front came from. Neighbours from the same source are one lineup.
pub fn lineups(lib: &Library, s: &State, source: &Source, labels: &BTreeMap<String, String>) -> Vec<Lineup> {
    let here = |ids: &[String]| ids.iter().filter(|i| lib.track(i).is_some()).cloned().collect::<Vec<_>>();
    let one = |part, from, ids: Vec<String>, label: String| { let (kind, name) = halves(&label); Lineup { part, from, ids, kind, name } };
    let mut out: Vec<Lineup> = Vec::new();
    let mut last: Option<String> = None;
    for (i, id) in here(&s.user).into_iter().enumerate() {
        let label = labels.get(&id).filter(|l| !l.is_empty()).cloned().unwrap_or_else(|| own_label(lib, &id));
        if last.as_ref() == Some(&label) { if let Some(l) = out.last_mut() { l.ids.push(id); } } else { out.push(one(Part::User, i, vec![id], label.clone())); last = Some(label); }
    }
    let mut rest = |part, ids: &[String], source: &Source| { let ids = here(ids); if let Some(first) = ids.first() { let label = source_label(lib, source).unwrap_or_else(|| own_label(lib, first)); out.push(one(part, 0, ids, label)); } };
    rest(Part::List, &s.active, source);
    for (n, p) in s.parked.iter().flatten().enumerate() { rest(Part::Parked(n), &p.ids, &p.source); }
    out
}
