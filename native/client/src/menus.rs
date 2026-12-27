//! What can be done to one thing: the same menu wherever that thing appears, on every platform. An app shows the items and does the deeds; it adds none of its own.
//! Words and order are the web app's (`TrackMenu.tsx`, `entityMenus.tsx`); where thumbs and memories are is the owner's (NATIVE_PLAN.md, "The owner's answers").
//! `Tab`, `MenuItem` and `Act` have the names of the shared screens module, which is to take their place.

use crate::parity::Painter;
use serde::Serialize;
use serde_json::{Value, json};
use turbomusic_core::library::Library;

/// Names that both sides know: Rust's, and the same written for Kotlin, so that an icon or a deed that an app does not know does not compile there.
macro_rules! names { ($($(#[$m:meta])* $n:ident { $($v:ident)* })*) => { $($(#[$m])* #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize)] pub enum $n { $($v),* } impl $n { pub const ALL: &'static [$n] = &[$($n::$v),*]; pub fn name(self) -> &'static str { match self { $($n::$v => stringify!($v)),* } } })* } }
names! {
    /// Lucide's names.
    Icon { House Library Disc3 Disc User Music Clock ListMusic ListOrdered Settings Play Shuffle ListEnd ListStart ArrowDownToLine Trash2 ThumbsUp ThumbsDown Plus Minus Info ExternalLink X Timer }
    /// `of` says to what. `Go`: `kind` and `id` of a page. `Web`: `path` of a page in the web app. `Resume`: the song `id` from `at` seconds on; `held`: the player still has it, with its queue.
    Deed { Play Shuffle PlayLast PlayNext Keep Drop ThumbUp ThumbDown Remember Forget Go Info Web Unqueue Timing Resume }
    /// What a page is made of; an app has one way to draw each.
    Part { Resume Shelf Blank }
    /// What a page offers, whatever it looks like. Each app's layout (layout.rs) says where it has each of them, or why not.
    Feature { HomeResume HomeRecent HomeAdded HomeEmpty HomeSomethingNew HomeRediscover HomeOnThisDay HomeLastDays HomeRecap HomeQuestion HomeDiscover HomeNotes
        PlayerClose PlayerMenu PlayerCover PlayerName PlayerSeek PlayerPrevious PlayerPlay PlayerNext PlayerLyrics PlayerQueue PlayerVolume PlayerThumbs PlayerMemories PlayerShuffleRest PlayerAlbum PlayerArtist PlayerLyricsTiming PlayerDevice PlayerCrossfade PlayerEqualiser }
}
/// The enums as Kotlin; a test keeps the phone's copy of it up to date.
pub fn kotlin() -> String {
    let one = |n: &str, all: Vec<&str>| format!("enum class {n} {{ {} }}\n", all.join(", "));
    format!("// Written by a test in native/client (menus.rs): BLESS=1 cargo test -p turbomusic-client names_for_kotlin\npackage app.turbomusic.core\n\n{}{}{}", one("Icon", Icon::ALL.iter().map(|i| i.name()).collect()), one("Deed", Deed::ALL.iter().map(|d| d.name()).collect()), one("Part", Part::ALL.iter().map(|p| p.name()).collect()))
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Act { pub act: Deed, pub of: Value }
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MenuItem { pub label: String, pub icon: Icon, pub act: Act, /** a line above it */ pub group: bool }

/// Thumbs are only in the menu of the song that is on, and only when they have no buttons in sight; memories are in every song's menu, unless they have.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Marks { None, #[default] Memories, All }
impl Marks { pub fn read(s: &str) -> Marks { match s { "none" => Marks::None, "all" => Marks::All, _ => Marks::Memories } } }

/// Where the menu is opened, and on what.
#[derive(Clone, Copy, Debug, Default)]
pub struct Asked<'a> {
    pub kind: &'a str, pub id: &'a str, /** the edition of an album that is shown */ pub release: Option<&'a str>,
    /// what the list already knows of it
    pub plays: bool, pub kept: bool, pub memories: i64,
    /// the page it is on: a menu does not lead to where one is
    pub page: (&'a str, &'a str),
    pub marks: Marks, /** it stands in the queue */ pub queued: bool, /** Play and Shuffle are in sight as buttons: nothing is in two places on one screen */ pub buttons: bool, /** the full-screen player */ pub player: bool,
}

/// An item that `app` cannot do yet is left out, and the parity table says so.
pub fn menu(lib: &Library, q: Asked, app: &Painter) -> Vec<MenuItem> {
    let mut v: Vec<MenuItem> = Vec::new();
    let mut group = false;
    let own = json!({ "kind": q.kind, "id": q.id, "release": q.release });
    let mut add = |group: &mut bool, label: &str, icon: Icon, act: Deed, of: Value| if (app.does)(act) && (act != Deed::Go || app.pages.contains(&of["kind"].as_str().unwrap_or(""))) { v.push(MenuItem { label: label.into(), icon, act: Act { act, of }, group: std::mem::take(group) && !v.is_empty() }); };
    let song = (q.kind == "song").then(|| lib.track(q.id)).flatten();

    if q.queued { add(&mut group, "Remove from the queue", Icon::X, Deed::Unqueue, own.clone()); group = true; }
    if q.plays {
        if !q.buttons { add(&mut group, "Play", Icon::Play, Deed::Play, own.clone()); }
        if q.kind != "song" && !q.buttons { add(&mut group, "Shuffle", Icon::Shuffle, Deed::Shuffle, own.clone()); }
        add(&mut group, "Play last", Icon::ListEnd, Deed::PlayLast, own.clone());
        add(&mut group, "Play next", Icon::ListStart, Deed::PlayNext, own.clone());
        group = true;
        if !matches!(q.kind, "artist" | "era") { if q.kept { add(&mut group, "Remove the offline copy", Icon::Trash2, Deed::Drop, own.clone()) } else { add(&mut group, "Keep offline", Icon::ArrowDownToLine, Deed::Keep, own.clone()) } }
    }
    if song.is_some() && q.marks != Marks::None {
        group = true;
        if q.marks == Marks::All { add(&mut group, "Thumbs up", Icon::ThumbsUp, Deed::ThumbUp, own.clone()); add(&mut group, "Thumbs down", Icon::ThumbsDown, Deed::ThumbDown, own.clone()); group = true; }
        add(&mut group, "Add a memory", Icon::Plus, Deed::Remember, own.clone());
        if q.memories > 0 { add(&mut group, "Remove a memory", Icon::Minus, Deed::Forget, own.clone()); }
    }
    group = true;
    if song.is_some() { add(&mut group, "Info", Icon::Info, Deed::Info, own.clone()); }
    if q.player { add(&mut group, "Lyrics timing", Icon::Timer, Deed::Timing, own.clone()); }

    group = true;
    let mut go = |label: String, icon: Icon, kind: &str, id: &str| if (kind, id) != q.page { add(&mut group, &label, icon, Deed::Go, json!({ "kind": kind, "id": id })); };
    if let Some(t) = song {
        if let Some(a) = t.album_id.as_deref() {
            // on several albums: each by its name
            let name = |id: &str, or: &str| lib.album(id).map_or_else(|| or.to_owned(), |a| a.title.clone());
            go(if t.also_on.is_empty() { "Go to album".into() } else { format!("Go to {}", name(a, "album")) }, Icon::Disc3, "album", a);
            for (id, title) in &t.also_on { go(format!("Go to {}", name(id, title)), Icon::Disc3, "album", id); }
        }
        for l in &t.leads { go(format!("Go to {}", l.name), Icon::User, "artist", &l.id); }
    } else if q.kind == "album" && let Some(a) = lib.album(q.id) { for l in &a.leads { go(format!("Go to {}", l.name), Icon::User, "artist", &l.id); } }

    let path = match q.kind { "song" => Some(format!("/tracks?track={}", q.id)), "album" => Some(format!("/albums/{}", q.id)), "artist" => Some(format!("/artists/{}", q.id)), "era" => Some(format!("/eras/{}", q.id)), "playlist" => Some(format!("/playlists/{}", q.id)), _ => None };
    group = true;
    if let Some(p) = path { add(&mut group, "Edit in the web app", Icon::ExternalLink, Deed::Web, json!({ "path": p })); }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use turbomusic_core::library::Tables;
    fn lib() -> Library {
        let mut t = Tables::default();
        let by = |all: &[&str]| all.iter().map(|a| json!({ "artistId": a, "role": ["Lead artist"] })).collect::<Vec<_>>();
        for (table, id, d) in [("artists", "a", json!({ "name": "Ann" })), ("artists", "b", json!({ "name": "Bo" })), ("albums", "x", json!({ "title": "First", "credits": by(&["a"]) })), ("albums", "y", json!({ "title": "Best of" })),
            ("tracks", "one", json!({ "title": "One", "file": "f", "albums": [{ "albumId": "x" }], "credits": by(&["a", "b"]) })), ("tracks", "two", json!({ "title": "Two", "file": "g", "albums": [{ "albumId": "x" }, { "albumId": "y" }] })), ("tracks", "lone", json!({ "title": "Lone" }))] { t.add(table, id, d.as_object().unwrap()); }
        Library::build(t)
    }
    fn words(v: &[MenuItem]) -> String { v.iter().map(|i| format!("{}{}", if i.group { "| " } else { "" }, i.label)).collect::<Vec<_>>().join(", ") }
    fn song(id: &str) -> Asked<'_> { Asked { kind: "song", id, plays: true, ..Default::default() } }

    #[test] fn one_menu_for_every_thing() {
        let l = lib();
        let all = Painter { name: "", places: &[], pages: &["album", "artist"], most: 9, does: |_| true, draws: |_| true, layout: crate::layout::PHONE };
        for (q, want) in [
            (song("one"), "Play, Play last, Play next, | Keep offline, | Add a memory, | Info, | Go to album, Go to Ann, Go to Bo, | Edit in the web app"),
            (Asked { page: ("album", "x"), memories: 2, kept: true, ..song("one") }, "Play, Play last, Play next, | Remove the offline copy, | Add a memory, Remove a memory, | Info, | Go to Ann, Go to Bo, | Edit in the web app"),
            (Asked { marks: Marks::None, ..song("two") }, "Play, Play last, Play next, | Keep offline, | Info, | Go to First, Go to Best of, | Edit in the web app"),
            (Asked { plays: false, ..song("lone") }, "Add a memory, | Info, | Edit in the web app"),
            (Asked { queued: true, marks: Marks::None, page: ("album", "x"), ..song("one") }, "Remove from the queue, | Play, Play last, Play next, | Keep offline, | Info, | Go to Ann, Go to Bo, | Edit in the web app"),
            (Asked { buttons: true, player: true, marks: Marks::All, ..song("one") }, "Play last, Play next, | Keep offline, | Thumbs up, Thumbs down, | Add a memory, | Info, Lyrics timing, | Go to album, Go to Ann, Go to Bo, | Edit in the web app"),
            (Asked { kind: "album", id: "x", plays: true, ..Default::default() }, "Play, Shuffle, Play last, Play next, | Keep offline, | Go to Ann, | Edit in the web app"),
            (Asked { kind: "artist", id: "a", plays: true, ..Default::default() }, "Play, Shuffle, Play last, Play next, | Edit in the web app"),
            (Asked { kind: "song", id: "gone", ..Default::default() }, "Edit in the web app"),
        ] { assert_eq!(words(&menu(&l, q, &all)), want, "{q:?}"); }
        // what an app cannot do is left out, with the lines where they belong
        assert_eq!(words(&menu(&l, song("one"), &Painter { pages: &["album"], does: |d| !matches!(d, Deed::Play | Deed::Keep | Deed::Info | Deed::Web), ..all })), "Play last, Play next, | Add a memory, | Go to album");
    }
    #[test] fn names_for_kotlin() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/phone/app/src/main/kotlin/app/turbomusic/core/Names.kt");
        if std::env::var_os("BLESS").is_some() { std::fs::write(file, kotlin()).unwrap(); }
        assert!(std::fs::read_to_string(file).unwrap_or_default() == kotlin(), "Names.kt is old: BLESS=1 cargo test -p turbomusic-client names_for_kotlin");
    }
}
