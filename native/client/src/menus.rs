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
    Icon { House Library Disc3 Disc User Music Clock ListMusic ListOrdered Settings Play Shuffle ListEnd ListStart ArrowDownToLine Trash2 ThumbsUp ThumbsDown Plus Minus Info ExternalLink X Timer Brain RefreshCw Pause SkipBack SkipForward MicVocal Volume2 ChartColumn Cast Copy Smartphone }
    /// `of` says to what. `Go`: `kind` and `id` of a page. `Web`: `path` of a page in the web app. `Resume`: the song `id` from `at` seconds on. `Play` of `kind` list: its `ids` under its `name`, from `first` on.
    /// `Vote`: of the songs `a` and `b`, `winner` is the better one, or neither is. `Another`: two other songs. `Listen`: a few seconds of the song `first`, and once more to stop them.
    /// The player's own come with a value: `Seek` in seconds, `Volume` from 0 to 1, `Face` with what stands in the cover's place, nothing for the cover.
    Deed { Play Shuffle PlayLast PlayNext Keep Drop ThumbUp ThumbDown Remember Forget Go Info Web Unqueue Timing Resume Vote Another Listen Previous Toggle Next Seek Volume Face PlayHere SendThere PlayBoth Control Disconnect PauseThere }
    /// What a line of a menu can be besides a plain one. `Switch`: it turns something on or off and the menu stays; `Counter`: a number with less and more beside it;
    /// `Group`: more lines in a menu beside it, and pressing the line itself does the first of them.
    Shape { Switch Counter Group }
    /// What a page is made of; an app has one way to draw each. `Rows`: songs one under the other; `Mix`: covers, two lines and a play button; `Note`: a title, a picture and a text that opens in its place;
    /// `Duel`: two covers beside each other that are pressed to listen, and what can be answered under them.
    Part { Resume Shelf Rows Mix Note Duel Blank }
    /// What a page offers, whatever it looks like. Each app's layout (layout.rs) says where it has each of them, or why not.
    Feature { HomeResume HomeRecent HomeAdded HomeEmpty HomeSomethingNew HomeRediscover HomeOnThisDay HomeLastDays HomeRecap HomeQuestion HomeDiscover HomeNotes
        PlayerClose PlayerMenu PlayerCover PlayerName PlayerSeek PlayerPrevious PlayerPlay PlayerNext PlayerLyrics PlayerQueue PlayerVolume PlayerThumbs PlayerMemories PlayerShuffleRest PlayerAlbum PlayerArtist PlayerLyricsTiming PlayerDevice PlayerCrossfade PlayerEqualiser }
}
/// The enums as Kotlin; a test keeps the phone's copy of it up to date.
pub fn kotlin() -> String {
    let one = |n: &str, all: Vec<&str>| format!("enum class {n} {{ {} }}\n", all.join(", "));
    format!("// Written by a test in native/client (menus.rs): BLESS=1 cargo test -p turbomusic-client names_for_kotlin\npackage app.turbomusic.core\n\n{}{}{}", one("Icon", Icon::ALL.iter().map(|i| i.name()).collect()), one("Deed", Deed::ALL.iter().map(|d| d.name()).collect()), one("Part", Part::ALL.iter().map(|p| p.name()).collect()) + &one("Shape", Shape::ALL.iter().map(|p| p.name()).collect()))
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Act { pub act: Deed, pub of: Value }
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct MenuItem {
    pub label: String, pub icon: Icon, pub act: Act, /** a line above it */ pub group: bool, /** a plain line without it */ pub shape: Option<Shape>,
    /** a switch that is on */ pub on: bool, /** a counter's number */ pub count: i64, /** what is in a group; a counter's more, and its less when there is something to take */ pub under: Vec<MenuItem>,
}
impl MenuItem { fn new(label: &str, icon: Icon, act: Deed, of: Value) -> MenuItem { MenuItem { label: label.into(), icon, act: Act { act, of }, group: false, shape: None, on: false, count: 0, under: Vec::new() } } }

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
    pub marks: Marks, /** it stands in the queue */ pub queued: bool, /** Play and Shuffle are in sight as buttons: nothing is in two places on one screen */ pub buttons: bool, /** the full-screen player */ pub player: bool, /** the shuffle switch of this device is on */ pub shuffled: bool,
}

/// An item that `app` cannot do yet is left out, and the parity table says so. A shape it cannot draw yet becomes plain lines, so that nothing in it is lost.
pub fn menu(lib: &Library, q: Asked, app: &Painter) -> Vec<MenuItem> {
    let own = json!({ "kind": q.kind, "id": q.id, "release": q.release });
    let one = |label: &str, icon: Icon, act: Deed| MenuItem::new(label, icon, act, own.clone());
    let song = (q.kind == "song").then(|| lib.track(q.id)).flatten();
    // each block stands apart from the next by a line
    let mut all: Vec<Vec<MenuItem>> = Vec::new();

    if q.queued { all.push(vec![one("Remove from the queue", Icon::X, Deed::Unqueue)]); }
    if q.plays {
        let mut v = Vec::new();
        if !q.buttons { v.push(one("Play", Icon::Play, Deed::Play)); }
        let list = q.kind != "song";
        if list {
            let switch = (app.shapes)(Shape::Switch);
            if switch { v.push(MenuItem { shape: Some(Shape::Switch), on: q.shuffled, ..one("Shuffle", Icon::Shuffle, Deed::Shuffle) }); } else if !q.buttons { v.push(one("Shuffle", Icon::Shuffle, Deed::Shuffle)); }
        }
        let how = if list && q.shuffled && (app.shapes)(Shape::Switch) { " (shuffled)" } else { "" };
        v.push(group("Queue", Icon::ListEnd, vec![one(&format!("Play last{how}"), Icon::ListEnd, Deed::PlayLast), one(&format!("Play next{how}"), Icon::ListStart, Deed::PlayNext)]));
        all.push(v);
        if !matches!(q.kind, "artist" | "era") { all.push(vec![if q.kept { one("Remove the offline copy", Icon::Trash2, Deed::Drop) } else { one("Keep offline", Icon::ArrowDownToLine, Deed::Keep) }]); }
    }
    if song.is_some() && q.marks != Marks::None {
        if q.marks == Marks::All { all.push(vec![one("Thumbs up", Icon::ThumbsUp, Deed::ThumbUp), one("Thumbs down", Icon::ThumbsDown, Deed::ThumbDown)]); }
        let mut under = vec![one("Add a memory", Icon::Plus, Deed::Remember)];
        if q.memories > 0 { under.push(one("Remove a memory", Icon::Minus, Deed::Forget)); }
        all.push(vec![MenuItem { shape: Some(Shape::Counter), count: q.memories, under, ..one("Memories", Icon::Brain, Deed::Remember) }]);
    }
    let mut v = Vec::new();
    if song.is_some() { v.push(one("Info", Icon::Info, Deed::Info)); }
    if q.player { v.push(one("Lyrics timing", Icon::Timer, Deed::Timing)); }
    all.push(v);

    let mut to = Vec::new();
    let mut go = |label: String, icon: Icon, kind: &str, id: &str| if (kind, id) != q.page { to.push(MenuItem::new(&label, icon, Deed::Go, json!({ "kind": kind, "id": id }))); };
    if let Some(t) = song {
        if let Some(a) = t.album_id.as_deref() {
            // on several albums: each by its name
            let name = |id: &str, or: &str| lib.album(id).map_or_else(|| or.to_owned(), |a| a.title.clone());
            go(if t.also_on.is_empty() { "Go to album".into() } else { format!("Go to {}", name(a, "album")) }, Icon::Disc3, "album", a);
            for (id, title) in &t.also_on { go(format!("Go to {}", name(id, title)), Icon::Disc3, "album", id); }
        }
        for l in &t.leads { go(format!("Go to {}", l.name), Icon::User, "artist", &l.id); }
    } else if q.kind == "album" && let Some(a) = lib.album(q.id) { for l in &a.leads { go(format!("Go to {}", l.name), Icon::User, "artist", &l.id); } }
    all.push(vec![group("Go to", Icon::Disc3, to)]);

    let path = match q.kind { "song" => Some(format!("/tracks?track={}", q.id)), "album" => Some(format!("/albums/{}", q.id)), "artist" => Some(format!("/artists/{}", q.id)), "era" => Some(format!("/eras/{}", q.id)), "playlist" => Some(format!("/playlists/{}", q.id)), _ => None };
    if let Some(p) = path { all.push(vec![MenuItem::new("Edit in the web app", Icon::ExternalLink, Deed::Web, json!({ "path": p }))]); }

    let mut out: Vec<MenuItem> = Vec::new();
    for block in all { for (i, mut m) in block.into_iter().flat_map(|m| fit(m, app)).enumerate() { m.group = i == 0 && !out.is_empty(); out.push(m); } }
    out
}
fn group(label: &str, icon: Icon, under: Vec<MenuItem>) -> MenuItem { let act = under.first().map_or(Act { act: Deed::Go, of: Value::Null }, |m| m.act.clone()); MenuItem { label: label.into(), icon, act, group: false, shape: Some(Shape::Group), on: false, count: 0, under } }
/// The item as this app can have it: without what it cannot do, and in lines when it cannot draw the shape. A group of one is just that one.
fn fit(mut m: MenuItem, app: &Painter) -> Vec<MenuItem> {
    let can = |m: &MenuItem| (app.does)(m.act.act) && (m.act.act != Deed::Go || app.pages.contains(&m.act.of["kind"].as_str().unwrap_or("")));
    m.under.retain(can);
    match m.shape {
        Some(Shape::Group) if m.under.len() < 2 || !(app.shapes)(Shape::Group) => m.under,
        Some(Shape::Group) => { m.act = m.under[0].act.clone(); vec![m] }
        Some(Shape::Counter) if !(app.shapes)(Shape::Counter) => m.under,
        _ if can(&m) => vec![m],
        _ => Vec::new(),
    }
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
    fn words(v: &[MenuItem]) -> String { v.iter().map(|i| format!("{}{}{}", if i.group { "| " } else { "" }, i.label, match i.shape { None => String::new(), Some(Shape::Group) => format!(" [{}]", words(&i.under)), Some(Shape::Counter) => format!(" {}", i.count), Some(Shape::Switch) => format!(" {}", if i.on { "on" } else { "off" }) })).collect::<Vec<_>>().join(", ") }
    fn song(id: &str) -> Asked<'_> { Asked { kind: "song", id, plays: true, ..Default::default() } }

    #[test] fn one_menu_for_every_thing() {
        let l = lib();
        let all = Painter { name: "", places: &[], pages: &["album", "artist"], most: 9, shapes: |_| false, does: |_| true, draws: |_| true, layout: crate::layout::PHONE };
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
        // the same as the web app has it: side menus, a counter and a switch
        let whole = Painter { shapes: |_| true, ..all };
        for (q, want) in [
            (Asked { memories: 2, ..song("one") }, "Play, Queue [Play last, Play next], | Keep offline, | Memories 2, | Info, | Go to [Go to album, Go to Ann, Go to Bo], | Edit in the web app"),
            (Asked { page: ("artist", "a"), ..song("two") }, "Play, Queue [Play last, Play next], | Keep offline, | Memories 0, | Info, | Go to [Go to First, Go to Best of], | Edit in the web app"),
            (Asked { kind: "album", id: "x", plays: true, ..Default::default() }, "Play, Shuffle off, Queue [Play last, Play next], | Keep offline, | Go to Ann, | Edit in the web app"),
            (Asked { kind: "album", id: "x", plays: true, shuffled: true, buttons: true, ..Default::default() }, "Shuffle on, Queue [Play last (shuffled), Play next (shuffled)], | Keep offline, | Go to Ann, | Edit in the web app"),
        ] { assert_eq!(words(&menu(&l, q, &whole)), want, "{q:?}"); }
        // a side menu with one line in it is that line
        assert_eq!(words(&menu(&l, song("one"), &Painter { pages: &["album"], does: |d| !matches!(d, Deed::PlayLast | Deed::Info | Deed::Web | Deed::Keep), ..whole })), "Play, Play next, | Memories 0, | Go to album");
    }
    #[test] fn names_for_kotlin() {
        let file = concat!(env!("CARGO_MANIFEST_DIR"), "/../../apps/phone/app/src/main/kotlin/app/turbomusic/core/Names.kt");
        if std::env::var_os("BLESS").is_some() { std::fs::write(file, kotlin()).unwrap(); }
        assert!(std::fs::read_to_string(file).unwrap_or_default() == kotlin(), "Names.kt is old: BLESS=1 cargo test -p turbomusic-client names_for_kotlin");
    }
}
