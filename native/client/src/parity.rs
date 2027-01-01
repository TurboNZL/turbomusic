//! What each app draws of what the core describes. A new place or deed does not compile here until every app has an answer to it, so nothing can be on one platform and
//! quietly missing on another. When an app learns something, its line here changes in the same commit.

use crate::layout::{self, Layout};
use crate::menus::{Deed, Feature, Part, Shape};

/// `places`: what its dock can hold; `pages`: things that have a page of their own; `most`: how many places fit in its dock.
#[derive(Clone, Copy)]
pub struct Painter { pub name: &'static str, pub places: &'static [&'static str], pub pages: &'static [&'static str], pub most: usize, pub does: fn(Deed) -> bool, /** what its menus can draw besides plain lines */ pub shapes: fn(Shape) -> bool, /** which parts of a page it can draw */ pub draws: fn(Part) -> bool, /** where each page has what it offers */ pub layout: Layout }

pub const PHONE: Painter = Painter {
    name: "Phone", places: &["home", "library", "albums", "artists", "songs", "singles", "eras", "playlists", "queue", "rank", "settings"], pages: &["album", "artist", "era", "playlist"], most: 5,
    does: |d| match d {
        Deed::Play | Deed::Shuffle | Deed::PlayLast | Deed::PlayNext | Deed::Keep | Deed::Drop | Deed::ThumbUp | Deed::ThumbDown | Deed::Remember | Deed::Forget | Deed::Go | Deed::Info | Deed::Unqueue | Deed::Timing | Deed::Resume | Deed::Vote | Deed::Another | Deed::Listen | Deed::Previous | Deed::Toggle | Deed::Next | Deed::Seek | Deed::Face => true,
        Deed::Web | Deed::Volume | Deed::PlayHere | Deed::SendThere | Deed::PlayBoth | Deed::Control | Deed::Disconnect | Deed::PauseThere => false,
    },
    // the kit's menu has them as soon as the shared kit does
    shapes: |s| match s { Shape::Switch | Shape::Counter | Shape::Group => false },
    draws: |p| match p { Part::Resume | Part::Shelf | Part::Rows | Part::Mix | Part::Note | Part::Duel | Part::Blank => true },
    layout: layout::PHONE,
};
pub const DESKTOP: Painter = Painter {
    name: "Desktop", places: &["home", "library", "albums", "songs", "queue", "settings"], pages: &["album"], most: 9,
    does: |d| match d {
        Deed::Play | Deed::Shuffle | Deed::PlayLast | Deed::PlayNext | Deed::ThumbUp | Deed::ThumbDown | Deed::Remember | Deed::Forget | Deed::Go | Deed::Web | Deed::Unqueue | Deed::Resume | Deed::Vote | Deed::Another | Deed::Listen | Deed::Previous | Deed::Toggle | Deed::Next | Deed::Seek | Deed::Volume | Deed::Face | Deed::PlayHere | Deed::SendThere | Deed::PlayBoth | Deed::Control | Deed::Disconnect | Deed::PauseThere => true,
        Deed::Keep | Deed::Drop | Deed::Info | Deed::Timing => false,
    },
    shapes: |s| match s { Shape::Switch | Shape::Counter | Shape::Group => true },
    draws: |p| match p { Part::Resume | Part::Shelf | Part::Rows | Part::Mix | Part::Note | Part::Duel | Part::Blank => true },
    layout: layout::DESKTOP,
};

/// How far a feature is on one platform. `Built` is there and passed its checks here, but nobody has used it for real; `Used` has been.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum State { Missing, Partly, Built, Used, NotHere }
/// Who says what is on the screen for it: the core for both apps, each app by hand (which is what drifts apart), or nobody, because no app has it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By { Nobody, Hand, Partly, Core }
use State::*;
#[cfg(test)]
impl State { fn word(self) -> &'static str { match self { Missing => "missing", Partly => "partly", Built => "built", Used => "**used**", NotHere => "n/a" } } }
#[cfg(test)]
impl By { fn word(self) -> &'static str { match self { By::Nobody => "—", By::Hand => "by hand", By::Partly => "partly", By::Core => "core" } } }

/// Every feature of the web app, as the checklist in NATIVE_PLAN.md has them: who describes it, the phone, the desktop. A test holds the two together.
pub const FEATURES: &[(&str, By, State, State)] = &[
    ("Albums, Artists, Eras, Tracks, Singles lists with search chips, sort, covers/list", By::Hand, Built, Partly),
    ("Album page: releases, discs, cover pool, credits, vault, suggestions", By::Hand, Partly, Partly),
    ("Artist page, era timeline, similar artists", By::Hand, Partly, Missing),
    ("Search across everything", By::Hand, Built, Partly),
    ("Search filters: artist, album, era, genre, tag, has, before, after, rating", By::Hand, Built, Missing),
    ("What lists leave out (hidden, never imported, vault) and the switch that shows it (rule: `library::left_out`)", By::Hand, Built, Partly),
    ("Era page", By::Hand, Built, Missing),
    ("Playlists that fill themselves from the thumbs", By::Hand, Built, Missing),
    ("Song info", By::Hand, Built, Missing),
    ("Playlists: songs or albums, mosaics, notes on entries, reordering", By::Hand, Partly, Missing),
    ("Playlists synced with Spotify", By::Nobody, Missing, Missing),
    ("Merging playlists into one another", By::Nobody, Missing, Missing),
    ("Order an album's songs by preference", By::Nobody, Missing, Missing),
    ("Editors for every entity, paste and re-read credits", By::Nobody, Missing, Missing),
    ("Merging tracks, albums, artists and releases; duplicates; other versions and pre-releases", By::Nobody, Missing, Missing),
    ("Select many, right-click and long-press menus, menu defaults", By::Partly, Partly, Partly),
    ("Library health: gaps, dates, links, dead videos, audio check", By::Nobody, Missing, Missing),
    ("Notes with categories, journal with moods and pins", By::Nobody, Missing, Missing),
    ("Hidden items, aliases, genres, roles, release names, default images", By::Nobody, Missing, Missing),
    ("Cover pool: every picture kept, one locked as the cover", By::Nobody, Missing, Missing),
    ("Release editor: disc names, default release, moving a release to its own album", By::Nobody, Missing, Missing),
    ("Loose links between versions of a song, own title per album entry", By::Nobody, Missing, Missing),
    ("Clean up loose singles; delete an album or songs with a choice of what goes along", By::Nobody, Missing, Missing),
    ("Play, pause, seek, volume, spinner while loading, next song fetched early", By::Hand, Built, Built),
    ("Queue: play next, play last, reorder, set-aside lineups, mini queue", By::Partly, Built, Built),
    ("Playback rules, shuffle that keeps pairs together", By::Hand, Built, Built),
    ("Crossfade, with per-pair length, position and shape", By::Hand, Missing, Partly),
    ("Ten-band equaliser and presets", By::Hand, Missing, Built),
    ("Now playing, synced lyrics", By::Hand, Built, Built),
    ("Media keys, lock screen, notification, Bluetooth", By::Hand, Built, Built),
    ("Pick up where you left off after a restart", By::Hand, Built, Built),
    ("Lyrics: scroll away and back, tap a line, untimed lyrics, timing correction", By::Hand, Built, Partly),
    ("Offline quality (original to 64 kbps), saved copy or stream", By::Hand, Built, Missing),
    ("Playing from search: only that song, or all results", By::Hand, Built, Partly),
    ("A new list replaces the waiting one or sets it aside", By::Hand, Built, Partly),
    ("Offline copies and storage limit", By::Hand, Built, Missing),
    ("Play on a device: pull, push, both, remote control", By::Hand, Missing, Built),
    ("Spotify devices and Soloist", By::Nobody, Missing, Missing),
    ("Plays go into the listening history, also after being offline or a crash", By::Hand, Built, Used),
    ("Pick up where you left off, recently played, latest additions", By::Core, Built, Built),
    ("Something new, rediscover, on this day, the last 30 days", By::Core, Partly, Partly),
    ("Recap announcements, dismissed on every device", By::Nobody, Missing, Missing),
    ("Head to head with previews, swipes and keys", By::Core, Partly, Missing),
    ("Place a song, Albums, Best of three, Best of four, Odd one out, Is it a 10?, Gut check", By::Nobody, Missing, Missing),
    ("Choosing which part of the ranking to compare", By::Nobody, Missing, Missing),
    ("Home page questions, stretched rating", By::Core, Partly, Partly),
    ("Thumbs and memories: on the player bar, in its song menu, in the full-screen player", By::Partly, Built, Used),
    ("Taking back the last thumb or memory (desktop: Ctrl+Z)", By::Hand, Built, Used),
    ("How votes become ratings: preference fit or Elo", By::Nobody, Missing, Missing),
    ("One-handed Rank, only songs with audio", By::Core, Built, Missing),
    ("Stats: Overview, Top, Activity, History, Library; stats for one item", By::Nobody, Missing, Missing),
    ("Weekly and monthly recaps, Wrapped, share cards", By::Nobody, Missing, Missing),
    ("Discover: For you, Genres and decades, Unfinished albums, Artists like yours", By::Nobody, Missing, Missing),
    ("Spotify history import, export and manager", By::Nobody, Missing, Missing),
    ("Add files and tracks by hand", By::Nobody, Missing, Missing),
    ("YouTube import, album finder, missing audio with progress", By::Nobody, Missing, Missing),
    ("Backup, restore, library as files", By::Nobody, Missing, Missing),
    ("Six styles, colours, light and dark, wallpaper, interface size", By::Hand, Partly, Partly),
    ("Page order and layouts", By::Partly, Partly, Partly),
    ("The dock: hold it (or Settings) to choose its pages and their order", By::Core, Built, Used),
    ("Pairing by code, link and QR; address list", By::Hand, Partly, Partly),
    ("Welcome tour", By::Nobody, Missing, Missing),
    ("Plugins page, guides, self-update", By::Hand, Missing, Partly),
    ("Server settings: health, storage, relay, update, speed test", By::Nobody, Missing, Missing),
    ("Server on this device: install, start, stop", By::Nobody, Missing, Missing),
    ("Cloudflare Access service token", By::Hand, Built, Built),
    ("Sync: changes waiting, offline and error states, sync now", By::Hand, Built, Partly),
    ("Extra looks and newer themes without an app update", By::Nobody, Missing, Missing),
    ("Settings page in the seven groups, with search", By::Hand, Partly, Partly),
    ("Bitrate shown in song lists", By::Hand, Built, Missing),
    ("Car: Android Auto browsing, voice, TurboDroid Auto hooks, hiding the own player there", By::Hand, Built, NotHere),
    ("TurboDroid Auto hooks in detail: play/pause/next/previous, play a song, album, playlist or artist by name, what is playing, library summary for Gemini (opt-in there)", By::Hand, Built, NotHere),
    ("Vibration feedback", By::Hand, Built, NotHere),
    ("Taking the Electron app's place: settings, updates, way back", By::Hand, NotHere, Used),
    ("Discord, tray, window frame, connecting to a server on the same computer", By::Nobody, NotHere, Missing),
    ("OBS and KDE now-playing widgets (served by the node)", By::Nobody, NotHere, Missing),
    ("Feedback toolbar: draw on the app and send it (the owner's; a featured plugin for now)", By::Hand, Built, Built),
];

/// Rows that the layouts answer for: what is missing there is read from them, and a word in `FEATURES` that says otherwise stops the build.
pub const ROWS: &[(&str, &[Feature])] = {
    use Feature::*;
    &[
        ("Pick up where you left off, recently played, latest additions", &[HomeResume, HomeRecent, HomeAdded]),
        ("Something new, rediscover, on this day, the last 30 days", &[HomeSomethingNew, HomeRediscover, HomeOnThisDay, HomeLastDays]),
        ("Recap announcements, dismissed on every device", &[HomeRecap]),
        ("Home page questions, stretched rating", &[HomeQuestion]),
        ("Play, pause, seek, volume, spinner while loading, next song fetched early", &[PlayerPlay, PlayerSeek, PlayerVolume]),
        ("Now playing, synced lyrics", &[PlayerCover, PlayerName, PlayerLyrics]),
        ("Lyrics: scroll away and back, tap a line, untimed lyrics, timing correction", &[PlayerLyrics, PlayerLyricsTiming]),
        ("Thumbs and memories: on the player bar, in its song menu, in the full-screen player", &[PlayerThumbs, PlayerMemories]),
        ("Play on a device: pull, push, both, remote control", &[PlayerDevice]),
    ]
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::places::PLACES;
    const PLAN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../docs/development/NATIVE_PLAN.md");
    const FROM: &str = "<!-- parity: written by a test, from here -->";
    const TO: &str = "<!-- parity: to here -->";

    fn yes(b: bool) -> &'static str { if b { "yes" } else { "missing" } }
    /// what the core describes, item by item, and which app draws it
    fn drawn() -> String {
        let mut s = String::from("| What the core describes | Phone | Desktop |\n|---|---|---|\n");
        for p in PLACES { s += &format!("| Place in the dock: {} | {} | {} |\n", p.label, yes(PHONE.places.contains(&p.id)), yes(DESKTOP.places.contains(&p.id))); }
        for k in ["album", "artist", "era", "playlist"] { s += &format!("| Own page: {k} | {} | {} |\n", yes(PHONE.pages.contains(&k)), yes(DESKTOP.pages.contains(&k))); }
        for d in Deed::ALL { s += &format!("| What can be done: {} | {} | {} |\n", d.name(), yes((PHONE.does)(*d)), yes((DESKTOP.does)(*d))); }
        for p in Shape::ALL { s += &format!("| In a menu: {} | {} | {} |\n", p.name().to_lowercase(), yes((PHONE.shapes)(*p)), yes((DESKTOP.shapes)(*p))); }
        for p in Part::ALL { s += &format!("| Part of a page: {} | {} | {} |\n", p.name(), yes((PHONE.draws)(*p)), yes((DESKTOP.draws)(*p))); }
        s += "\n| What a page offers | Phone | Desktop |\n|---|---|---|\n";
        let at = |l: &Layout, f: Feature| [("", l.home), ("", l.player)].iter().flat_map(|p| p.1).filter(|s| s.1.contains(&f)).map(|s| s.0).next().map_or_else(|| l.left.iter().find(|x| x.0 == f).and_then(|x| x.1).map_or("missing".into(), |why| format!("no: {why}")), str::to_owned);
        for f in Feature::ALL { s += &format!("| {} | {} | {} |\n", spaced(f.name()), at(&PHONE.layout, *f), at(&DESKTOP.layout, *f)); }
        s
    }
    /// "HomeLastDays" as "Home: last days"
    fn spaced(s: &str) -> String { let mut out = String::new(); let mut n = 0; for c in s.chars() { if c.is_uppercase() { n += 1; out += match n { 1 => "", 2 => ": ", _ => " " }; if n > 1 { out.push(c.to_ascii_lowercase()); continue; } } out.push(c); } out }
    #[test] fn the_words_agree_with_the_layouts() {
        for (row, of) in ROWS {
            let f = FEATURES.iter().find(|f| f.0 == *row).unwrap_or_else(|| panic!("no such row: {row}"));
            for (p, is) in [(PHONE, f.2), (DESKTOP, f.3)] {
                let gone = of.iter().filter(|x| p.layout.misses(**x)).count();
                let ok = if gone == of.len() { is == Missing } else if gone > 0 { is == Partly } else { is != Missing };
                assert!(ok, "{}, {row}: parity.rs says {is:?}, and the layout misses {gone} of {}", p.name, of.len());
            }
        }
    }
    fn counts() -> String {
        let n = |of: fn(&(&str, By, State, State)) -> State| [Used, Built, Partly, Missing].map(|w| format!("{} {}", FEATURES.iter().filter(|f| of(f) == w).count(), w.word().replace('*', ""))).join(", ");
        format!("{} features. Phone: {}. Desktop: {}. Described by the core: {}, partly: {}, drawn by hand in each app: {}.\n", FEATURES.len(), n(|f| f.2), n(|f| f.3), FEATURES.iter().filter(|f| f.1 == By::Core).count(), FEATURES.iter().filter(|f| f.1 == By::Partly).count(), FEATURES.iter().filter(|f| f.1 == By::Hand).count())
    }
    /// The plan as it should be; an error names the first feature that only one side knows.
    fn right(plan: &str) -> Result<String, String> {
        let (mut out, mut seen, mut inside) = (Vec::new(), Vec::new(), false);
        for l in plan.lines() {
            if l.starts_with("## ") { inside = l == "## Parity checklist"; }
            let c: Vec<&str> = l.trim_matches('|').split(" | ").map(str::trim).collect();
            if !inside || !l.starts_with("| ") || c.len() != 6 || c[0] == "Feature" || c[0].starts_with("**") { out.push(l.to_owned()); continue; }
            let Some(f) = FEATURES.iter().find(|f| f.0 == c[0]) else { return Err(format!("not in parity.rs: {}", c[0])) };
            seen.push(f.0);
            out.push(format!("| {} | {} | {} | {} | {} | {} |", f.0, c[1], f.1.word(), f.2.word(), f.3.word(), c[5]));
        }
        if let Some(f) = FEATURES.iter().find(|f| !seen.contains(&f.0)) { return Err(format!("not in the plan: {}", f.0)); }
        let s = out.join("\n") + "\n";
        let (Some(a), Some(b)) = (s.find(FROM), s.find(TO)) else { return Err("the marks around the written part are gone".into()) };
        Ok(format!("{}{FROM}\n\n{}\n{}\n{}", &s[..a], counts(), drawn(), &s[b..]))
    }
    #[test] fn nothing_drops_out_of_the_checklist() {
        let plan = std::fs::read_to_string(PLAN).unwrap();
        let r = right(&plan).unwrap();
        if std::env::var_os("BLESS").is_some() { std::fs::write(PLAN, &r).unwrap(); println!("{}", counts()); } else { assert!(r == plan, "the checklist is old: BLESS=1 cargo test -p turbomusic-client checklist"); }
        // a row that somebody takes out, or adds without saying where it stands, stops the build
        assert!(right(&plan.replacen("| Song info |", "| Song information |", 1)).unwrap_err().contains("Song information"));
        for (name, by, p, d) in FEATURES { assert_eq!(*by == By::Nobody, [p, d].iter().all(|s| matches!(s, Missing | NotHere)), "{name}: who describes it?"); }
    }
}
