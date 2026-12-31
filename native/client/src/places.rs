//! Which pages there are, what they are called, and the rules of the dock. Both apps draw their dock and its sheet from this.
//! Names are the web app's (`Layout.tsx`); what is in the dock at first, and that it can be changed, is the owner's (NATIVE_PLAN.md, "The dock").

use crate::menus::Icon;
use crate::parity::Painter;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Tab { pub id: &'static str, pub label: &'static str, pub icon: Icon, /** a list of the library, which can also be in the dock by itself */ pub list: bool }
const fn tab(id: &'static str, label: &'static str, icon: Icon, list: bool) -> Tab { Tab { id, label, icon, list } }
/// In the order in which the dock's sheet offers them; the lists as the library's own row has them.
pub const PLACES: &[Tab] = &[
    tab("home", "Home", Icon::House, false), tab("library", "Library", Icon::Library, false), tab("rank", "Rank", Icon::ChartColumn, false),
    tab("albums", "Albums", Icon::Disc3, true), tab("artists", "Artists", Icon::User, true), tab("songs", "Tracks", Icon::Music, true),
    tab("singles", "Singles", Icon::Disc, true), tab("eras", "Eras", Icon::Clock, true), tab("playlists", "Playlists", Icon::ListMusic, true),
    tab("queue", "Queue", Icon::ListOrdered, false), tab("settings", "Settings", Icon::Settings, false),
];
pub fn place(id: &str) -> Option<&'static Tab> { PLACES.iter().find(|p| p.id == id) }
/// a way to the music
fn music(id: &str) -> bool { id == "library" || place(id).is_some_and(|p| p.list) }

/// The dock as it is set, without what is unknown or not drawn here. The settings and one way to the music are always in it.
pub fn dock(set: &[String], room: &Painter) -> Vec<&'static str> {
    let mut v: Vec<&'static str> = Vec::new();
    for s in set { if let Some(p) = place(s) && room.places.contains(&p.id) && !v.contains(&p.id) { v.push(p.id); } }
    if !v.iter().any(|p| music(p)) { v.insert(v.len().min(1), "library"); }
    if !v.contains(&"settings") { v.push("settings"); }
    while v.len() > room.most.max(2) {
        let ways = v.iter().filter(|p| music(p)).count();
        let Some(i) = v.iter().rposition(|p| *p != "settings" && !(music(p) && ways == 1)) else { break };
        v.remove(i);
    }
    v
}
/// One line of the sheet that chooses the dock's places. `fixed`: it cannot be taken out; `full`: there is no room to put it in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Choice { pub tab: &'static Tab, pub on: bool, pub fixed: bool, pub full: bool }
/// Everything that can be in the dock: first what is in it, in its order.
pub fn choices(set: &[String], room: &Painter) -> Vec<Choice> {
    let on = dock(set, room);
    let ways = on.iter().filter(|p| music(p)).count();
    let rest = PLACES.iter().map(|p| p.id).filter(|p| room.places.contains(p) && !on.contains(p));
    on.iter().copied().chain(rest).filter_map(place).map(|tab| { let is = on.contains(&tab.id); Choice { tab, on: is, fixed: tab.id == "settings" || (is && music(tab.id) && ways == 1), full: !is && on.len() >= room.most } }).collect()
}
/// A place goes in, before the settings when they are last, or out of it.
pub fn flip(set: &[String], room: &Painter, id: &str) -> Vec<&'static str> {
    let mut v = dock(set, room);
    match choices(set, room).into_iter().find(|c| c.tab.id == id) {
        Some(c) if c.on && !c.fixed => v.retain(|p| *p != id),
        Some(c) if !c.on && !c.full => { let at = if v.last() == Some(&"settings") { v.len() - 1 } else { v.len() }; v.insert(at, c.tab.id); }
        _ => {}
    }
    v
}
/// The same places in another order: `id` becomes the one at `to`.
pub fn shift(set: &[String], room: &Painter, id: &str, to: usize) -> Vec<&'static str> {
    let mut v = dock(set, room);
    if let Some(i) = v.iter().position(|p| *p == id) && to < v.len() { let p = v.remove(i); v.insert(to, p); }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: &[&str] = &["home", "library", "albums", "artists", "songs", "singles", "eras", "playlists", "queue", "settings"];
    fn room(places: &'static [&'static str], most: usize) -> Painter { Painter { name: "", places, pages: &[], most, shapes: |_| true, does: |_| true, draws: |_| true, layout: crate::layout::PHONE } }
    fn set(s: &str) -> Vec<String> { s.split_whitespace().map(String::from).collect() }
    fn is(s: &str, most: usize) -> String { dock(&set(s), &room(ALL, most)).join(" ") }
    #[test] fn the_dock_keeps_the_settings_and_a_way_to_the_music() {
        for (from, most, to) in [("home library settings", 5, "home library settings"), ("", 5, "library settings"), ("home", 5, "home library settings"), ("settings songs", 5, "settings songs"), ("nonsense albums albums", 5, "albums settings"),
            ("home albums artists songs singles eras settings", 5, "home albums artists songs settings"), ("home queue settings albums", 3, "home settings albums"), ("queue home settings", 2, "library settings")] { assert_eq!(is(from, most), to, "{from}"); }
        assert_eq!(dock(&set("home queue library settings"), &room(&["library", "albums", "settings"], 9)), ["library", "settings"]);
    }
    #[test] fn the_sheet() {
        let r = &room(ALL, 3);
        let c = choices(&set("home library settings"), r);
        assert_eq!((c.len(), c[0].fixed, c[1].fixed, c[2].fixed, c[3].full), (ALL.len(), false, true, true, true));
        assert_eq!(flip(&set("home library settings"), r, "library"), ["home", "library", "settings"]);
        assert_eq!(flip(&set("library settings"), r, "eras"), ["library", "eras", "settings"]);
        assert_eq!(flip(&set("home library settings"), r, "home"), ["library", "settings"]);
        assert_eq!(flip(&set("home library settings"), r, "eras"), ["home", "library", "settings"]);
        assert_eq!(shift(&set("home library settings"), r, "settings", 0), ["settings", "home", "library"]);
        assert_eq!(shift(&set("home library settings"), r, "home", 9), ["home", "library", "settings"]);
    }
}
