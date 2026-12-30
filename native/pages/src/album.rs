//! One album: its cover with what can be done with all of it, and its songs by their numbers.
use crate::songs::{self, Entry, Song};
use serde_json::{Value, json};
use turbo_screens::{Cut, Header, Icon, Picture, Screen, Set, act, button, menu_key, section};

#[derive(Default)]
pub struct State {
    pub id: String, pub title: String, pub by: String, /** "11 Feb 2012 · 10 songs" */ pub facts: String, /** where its large cover is, or nothing */ pub cover: String,
    /// the average of its rated songs and its band; nothing when none is rated
    pub average: Option<(String, String)>,
    /// the menu of the whole album
    pub menu: Vec<Entry>,
    pub songs: Vec<Song>,
}

/// What the header asks of the app; the rows ask what rows ask (`songs::Deed`).
#[derive(Debug, PartialEq)]
pub enum Deed { PlayAll, ShuffleAll, Choose { path: Vec<usize>, by: i32 } }

pub fn page(s: &State) -> Screen {
    let header = Header {
        picture: Picture { url: s.cover.clone(), icon: Some(Icon::Disc), shape: Cut::Square, ..Picture::default() },
        title: s.title.clone(), by: s.by.clone(), facts: s.facts.clone(),
        rating: s.average.as_ref().map(|(n, band)| songs::rating(n, "", band, "AVG")),
        buttons: vec![button("Play", act("playAlbum")).strong().icon(Icon::Play), button("Shuffle", act("shuffleAlbum")).icon(Icon::Shuffle)],
        keys: vec![menu_key(Icon::Ellipsis, "More for this album", songs::menu("chooseAlbum", &s.id, &s.menu, &[]))],
        ..Header::default()
    };
    let rows = s.songs.iter().enumerate().map(|(i, r)| songs::line(r, Some(i + 1)).into()).collect();
    Screen { title: String::new(), sections: vec![section("album", "", Set::Bare, vec![header.into()]), section("songs", "", Set::Lines, rows)], ..Screen::default() }
}

pub fn heard(name: &str, of: &Value) -> Option<Deed> {
    match name {
        "playAlbum" => Some(Deed::PlayAll),
        "shuffleAlbum" => Some(Deed::ShuffleAll),
        "chooseAlbum" => match songs::heard("choose", &json!({ "id": of["id"], "path": of["path"], "by": of["by"] }))? { songs::Deed::Choose { path, by, .. } => Some(Deed::Choose { path, by }), _ => None },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use turbo_screens::Part;
    #[test] fn a_song_on_an_album_has_its_number_and_no_cover() {
        let song = Song { id: "a".into(), title: "One".into(), under: "Ann".into(), cover: "c".into(), has: false, playing: Some(false), rating: "?".into(), count: String::new(), band: "none".into(), menu: vec![] };
        let p = page(&State { id: "x".into(), average: Some(("5.6".into(), "warn".into())), songs: vec![song], ..State::default() });
        let Part::Line(l) = &p.sections[1].parts[0] else { panic!() };
        assert_eq!((l.rank.as_str(), l.picture.is_none(), l.note.as_str()), ("1", true, "Ann · no sound file"));
        assert_eq!(heard("chooseAlbum", &json!({ "id": "x", "path": [2], "by": 1 })), Some(Deed::Choose { path: vec![2], by: 1 }));
    }
}
