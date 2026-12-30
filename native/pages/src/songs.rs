//! Every song there is, or those that were looked for: one row each. A row's menu is described only once it is asked for.
use serde_json::{Value, json};
use turbo_screens::{Amount, Band, Cut, Icon, Line, MenuItem, Part, Picture, Rating, Screen, Set, act, section};

#[derive(Default)]
pub struct State {
    pub rows: Vec<Song>,
    /// said instead of the rows when there are none
    pub empty: String,
}
pub struct Song {
    pub id: String, pub title: String, pub under: String, /** where its cover is, or nothing */ pub cover: String,
    /// whether there is a sound file
    pub has: bool,
    /// it is the one that is on: playing, or paused
    pub playing: Option<bool>,
    /// "?" until it was compared, its place among the tens, else the number
    pub rating: String, /** how often it was compared */ pub count: String, /** "top", "good", "warn", "bad" or "none" */ pub band: String,
    /// only on the row whose menu was asked for
    pub menu: Vec<Entry>,
}
/// A line of a song's menu, as the app has it.
pub struct Entry { pub label: String, pub icon: Option<Icon>, /** a line above it */ pub apart: bool, pub kind: Kind }
pub enum Kind { Plain, Switch(bool), /** a number with less and more */ Counter(i64), Group(Vec<Entry>) }

/// What using the page asks of the app. `path`: which line of the menu, then which line of the group under it. `by`: of a counter, 1 or -1.
#[derive(Debug, PartialEq)]
pub enum Deed { Play(String), Menu(String), Choose { id: String, path: Vec<usize>, by: i32 } }

fn band(b: &str) -> Band { match b { "top" => Band::Top, "good" => Band::Good, "warn" => Band::Warn, "bad" => Band::Bad, _ => Band::Muted } }

/// `what`: the action a chosen line sends.
pub(crate) fn menu(what: &str, id: &str, all: &[Entry], above: &[usize]) -> Vec<MenuItem> {
    all.iter().enumerate().map(|(i, e)| {
        let path: Vec<usize> = above.iter().copied().chain([i]).collect();
        let choose = |by: i32| act(what).of(json!({ "id": id, "path": path, "by": by }));
        let mut m = turbo_screens::item(&e.label, choose(1));
        m.icon = e.icon;
        m.group = e.apart;
        match &e.kind {
            Kind::Plain => {}
            Kind::Switch(on) => m.switch = Some(*on),
            Kind::Counter(n) => m.amount = Some(Amount { text: n.to_string(), of: e.label.clone(), less: (*n > 0).then(|| choose(-1)), more: Some(choose(1)), ..Amount::default() }),
            Kind::Group(under) => m.under = menu(what, id, under, &path),
        }
        m
    }).collect()
}

/// The one row of a song. `number`: its place on its album, where the album's cover stands over the list and not on each row.
pub(crate) fn line(r: &Song, number: Option<usize>) -> Line {
    Line {
        id: r.id.clone(),
        rank: number.map_or(String::new(), |n| n.to_string()),
        title: r.title.clone(),
        note: if r.has { r.under.clone() } else { format!("{} · no sound file", r.under) },
        dim: !r.has,
        playing: r.playing,
        picture: number.is_none().then(|| Picture { url: r.cover.clone(), icon: Some(Icon::Disc), shape: Cut::Square, ..Picture::default() }),
        rating: Some(rating(&r.rating, &r.count, &r.band, "")),
        act: Some(act("play").of(r.id.as_str())),
        menu: menu("choose", &r.id, &r.menu, &[]),
        menu_act: Some(act("menu").of(r.id.as_str())),
        ..Line::default()
    }
}
pub(crate) fn rating(number: &str, count: &str, of: &str, word: &str) -> Rating {
    let label = if !word.is_empty() { format!("Average rating {number}") } else if count.is_empty() { format!("Rating {number}") } else { format!("Rating {number}, compared {count} times") };
    Rating { label, number: number.into(), count: count.into(), word: word.into(), band: band(of) }
}

pub fn page(s: &State) -> Screen {
    let parts: Vec<Part> = if s.rows.is_empty() {
        vec![Part::Blank { icon: Icon::Music, text: s.empty.clone() }]
    } else {
        s.rows.iter().map(|r| line(r, None).into()).collect()
    };
    Screen { title: String::new(), sections: vec![section("songs", "", Set::Lines, parts)], ..Screen::default() }
}

pub fn heard(name: &str, of: &Value) -> Option<Deed> {
    match name {
        "play" => Some(Deed::Play(of.as_str()?.into())),
        "menu" => Some(Deed::Menu(of.as_str()?.into())),
        "choose" => Some(Deed::Choose { id: of["id"].as_str()?.into(), path: of["path"].as_array()?.iter().map(|i| i.as_u64().map(|i| i as usize)).collect::<Option<_>>()?, by: of["by"].as_i64().unwrap_or(1) as i32 }),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn song(menu: Vec<Entry>) -> Song { Song { id: "a".into(), title: "One".into(), under: "Ann".into(), cover: String::new(), has: true, playing: None, rating: "?".into(), count: String::new(), band: "none".into(), menu } }
    #[test] fn a_menu_line_is_heard_as_the_line_it_was() {
        let entries = vec![Entry { label: "Memories".into(), icon: None, apart: false, kind: Kind::Counter(0) }, Entry { label: "Go to".into(), icon: None, apart: true, kind: Kind::Group(vec![Entry { label: "Go to Ann".into(), icon: None, apart: false, kind: Kind::Plain }]) }];
        let m = menu("choose", "a", &entries, &[]);
        let amount = m[0].amount.as_ref().unwrap();
        assert!(amount.less.is_none(), "nothing to take from none");
        let more = amount.more.as_ref().unwrap();
        assert_eq!(heard(&more.act, &more.of), Some(Deed::Choose { id: "a".into(), path: vec![0], by: 1 }));
        let under = &m[1].under[0].act;
        assert_eq!(heard(&under.act, &under.of), Some(Deed::Choose { id: "a".into(), path: vec![1, 0], by: 1 }));
    }
    #[test] fn an_empty_list_says_why_and_a_row_asks_for_its_menu() {
        let none = page(&State { rows: vec![], empty: "There are no songs here".into() });
        assert!(matches!(none.sections[0].parts[..], [Part::Blank { .. }]));
        let one = page(&State { rows: vec![song(vec![])], empty: String::new() });
        let Part::Line(l) = &one.sections[0].parts[0] else { panic!() };
        assert!(l.menu.is_empty());
        assert_eq!(heard("menu", &l.menu_act.as_ref().unwrap().of), Some(Deed::Menu("a".into())));
    }
}
