//! The player of the song that is on, described once: its keys, what they are called and what they do. A painter draws each of these in the look that is worn, and where
//! they stand is each app's layout. The names of the fields are agreed with the shared screens module, which is to have these parts too.
//! What changes by itself (the place in the song, whether it plays, the volume) is not in here: `live` says which of the app's own values a part follows.

use crate::marks::Mark;
use crate::menus::{Act, Deed, Feature, Icon};
use crate::pages::badge;
use crate::parity::Painter;
use serde::Serialize;
use serde_json::{Value, json};
use turbomusic_core::library::{Library, Track};

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Key { pub icon: Icon, pub label: String, pub act: Act, pub enabled: bool, /** drawn filled */ pub on: bool }
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Named { pub text: String, pub act: Option<Act> }
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Song { pub id: String, pub title: String, pub act: Option<Act>, /** each artist with a page of its own */ pub by: Vec<Named>, /** the album, when it is not called like the song */ pub from: String, pub picture: Option<String> }
/// `act` gets the seconds once the finger lets go.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Seek { pub live: &'static str, pub label: &'static str, pub act: Act }
/// One key with two faces: `play` while it is quiet, `pause` while it sounds.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Toggle { pub play: Key, pub pause: Key, pub live: &'static str }
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Transport { pub back: Key, pub toggle: Toggle, pub next: Key }
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Badge { pub text: String, /** none, bad, warn, good or top */ pub mark: String, pub count: String }
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Memories { pub count: i64, pub said: String, pub less: Key, pub more: Key }
/// `pressed`: which thumb was pressed last here, -1, 0 or 1.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Thumbs { pub up: Key, pub down: Key, pub pressed: i8, pub badge: Badge, pub memories: Memories }
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Volume { pub live: &'static str, pub label: &'static str, pub icon: Icon, pub act: Act }
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Face { pub id: &'static str, pub label: &'static str, pub icon: Icon }
/// What can stand in the cover's place. The one that is on is pressed again to have the cover back: `act` gets its id, or nothing.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Faces { pub options: Vec<Face>, pub act: Act }
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Player { pub song: Song, pub seek: Seek, pub transport: Transport, pub thumbs: Thumbs, #[serde(skip_serializing_if = "Option::is_none")] pub volume: Option<Volume>, pub faces: Faces }

fn act(act: Deed, of: Value) -> Act { Act { act, of } }
pub(crate) fn key(icon: Icon, label: &str, deed: Deed, of: Value) -> Key { Key { icon, label: label.into(), act: act(deed, of), enabled: true, on: false } }

/// The same three keys in the player and in the bar.
pub fn transport() -> Transport {
    let k = |icon, label, deed| key(icon, label, deed, json!({}));
    Transport { back: k(Icon::SkipBack, "Previous", Deed::Previous), toggle: Toggle { play: k(Icon::Play, "Play", Deed::Toggle), pause: k(Icon::Pause, "Pause", Deed::Toggle), live: "playing" }, next: k(Icon::SkipForward, "Next", Deed::Next) }
}
/// How the song stands right now, with what was pressed a moment ago and the library does not count yet.
fn thumbs(t: &Track, m: &Mark) -> Thumbs {
    let song = || json!({ "kind": "song", "id": t.id });
    let b = badge(t);
    let word = |k: &str| b[k].as_str().unwrap_or("").to_owned();
    let n = t.comparisons as i64 + m.thumbs as i64;
    let count = if m.thumbs == 0 || t.comparisons > 999 { word("count") } else if n > 0 { n.to_string() } else { String::new() };
    let has = (t.memories() as i64 + m.memories as i64).max(0);
    let mut less = key(Icon::Minus, "Remove a memory", Deed::Forget, song());
    less.enabled = has > 0;
    Thumbs {
        up: Key { on: m.last > 0, ..key(Icon::ThumbsUp, "Thumbs up", Deed::ThumbUp, song()) }, down: Key { on: m.last < 0, ..key(Icon::ThumbsDown, "Thumbs down", Deed::ThumbDown, song()) }, pressed: m.last,
        badge: Badge { text: word("text"), mark: word("band"), count },
        memories: Memories { count: has, said: if has == 1 { "1 memory".into() } else { format!("{has} memories") }, less, more: key(Icon::Plus, "Add a memory", Deed::Remember, song()) },
    }
}

pub fn player(lib: &Library, t: &Track, m: &Mark, app: &Painter) -> Player {
    let go = |kind: &str, id: &str| app.pages.contains(&kind).then(|| act(Deed::Go, json!({ "kind": kind, "id": id })));
    let faces = [(Feature::PlayerLyrics, Face { id: "lyrics", label: "Lyrics", icon: Icon::MicVocal }), (Feature::PlayerQueue, Face { id: "queue", label: "Queue", icon: Icon::ListMusic })];
    Player {
        song: Song {
            id: t.id.clone(), title: t.title.clone(), act: t.album_id.as_deref().filter(|a| lib.album(a).is_some()).and_then(|a| go("album", a)),
            by: t.leads.iter().map(|l| Named { text: l.name.clone(), act: go("artist", &l.id) }).collect(), from: t.album_title.clone().filter(|a| *a != t.title).unwrap_or_default(), picture: t.cover.clone(),
        },
        seek: Seek { live: "position", label: "Place in the song", act: act(Deed::Seek, json!({})) },
        transport: transport(), thumbs: thumbs(t, m),
        volume: app.layout.has(Feature::PlayerVolume).then(|| Volume { live: "volume", label: "Volume", icon: Icon::Volume2, act: act(Deed::Volume, json!({})) }),
        faces: Faces { options: faces.into_iter().filter(|f| app.layout.has(f.0)).map(|f| f.1).collect(), act: act(Deed::Face, json!({})) },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parity::{DESKTOP, PHONE};
    use turbomusic_core::library::Tables;
    #[test] fn the_player_says_what_it_offers() {
        let mut t = Tables::default();
        for (table, id, d) in [
            ("artists", "ar", json!({ "name": "Kindred" })), ("albums", "al", json!({ "title": "Long Way", "credits": [{ "artistId": "ar", "role": ["Lead artist"] }] })),
            ("tracks", "a", json!({ "title": "One", "albums": [{ "albumId": "al" }], "syncWithAlbumCredits": true, "memories": 1 })), ("tracks", "b", json!({ "title": "Two" })),
            ("votes", "v", json!({ "trackAId": "a", "trackBId": "b", "winnerId": "a", "timestamp": 5 })),
        ] { t.add(table, id, d.as_object().unwrap()); }
        let lib = Library::build(t);
        let song = lib.track("a").unwrap();
        let p = player(&lib, song, &Mark::default(), &PHONE);
        assert_eq!((p.song.from.as_str(), p.song.by[0].text.as_str(), p.song.act.is_some(), p.song.by[0].act.is_some()), ("Long Way", "Kindred", true, true));
        assert_eq!((p.volume.is_none(), p.faces.options.len(), p.thumbs.badge.count.as_str(), p.thumbs.memories.said.as_str(), p.thumbs.memories.less.enabled), (true, 2, "1", "1 memory", true));
        // what was pressed counts at once
        let p = player(&lib, song, &Mark { thumbs: 1, last: 1, memories: -1 }, &DESKTOP);
        assert_eq!((p.volume.is_some(), p.song.by[0].act.is_none(), p.thumbs.up.on, p.thumbs.badge.count.as_str(), p.thumbs.memories.count, p.thumbs.memories.less.enabled), (true, true, true, "2", 0, false));
        assert_eq!(json!(p)["transport"]["toggle"]["pause"], json!({ "icon": "Pause", "label": "Pause", "act": { "act": "Toggle", "of": {} }, "enabled": true, "on": false }));
        // a single has no album to go to
        assert_eq!(player(&lib, lib.track("b").unwrap(), &Mark::default(), &PHONE).song.act, None);
    }
}
