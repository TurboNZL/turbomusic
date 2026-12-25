//! What the car and a voice can reach. The first two are the first Android app's own tests (LibraryIndexTest.kt).
use serde_json::{json, Value};
use turbomusic_core::library::{voice, Library, Tables};

fn library(records: &[(&str, &str, Value)]) -> Library { let mut t = Tables::default(); for (table, id, data) in records { t.add(table, id, data.as_object().unwrap()); } Library::build(t) }
fn by(a: &str) -> Value { json!([{ "artistId": a, "role": ["Lead artist"] }]) }
fn small() -> Library {
    library(&[
        ("artists", "a1", json!({ "name": "Isaiah Rashad" })), ("artists", "a2", json!({ "name": "Nobody" })), ("artists", "a3", json!({ "name": "Beyoncé" })),
        ("albums", "al1", json!({ "title": "Sun", "credits": by("a1") })), ("albums", "al2", json!({ "title": "Empty", "credits": by("a2") })), ("albums", "al3", json!({ "title": "Ordered", "credits": by("a1") })),
        ("releases", "r1", json!({ "albumId": "al1", "trackIds": ["t2", "t1"] })),
        ("tracks", "t1", json!({ "title": "One", "credits": by("a1"), "file": "f1", "albums": [{ "albumId": "al1" }] })),
        ("tracks", "t2", json!({ "title": "Two", "credits": by("a1"), "file": "f2", "albums": [{ "albumId": "al1" }] })),
        ("tracks", "t3", json!({ "title": "Alone", "credits": by("a1"), "file": "f3" })),
        ("tracks", "t4", json!({ "title": "No file", "credits": by("a2"), "albums": [{ "albumId": "al2" }] })),
        ("tracks", "t5", json!({ "title": "Later", "credits": by("a1"), "file": "f5", "albums": [{ "albumId": "al3", "order": 2 }] })),
        ("tracks", "t6", json!({ "title": "First", "credits": by("a1"), "file": "f6", "albums": [{ "albumId": "al3", "order": 1 }] })),
        ("tracks", "t7", json!({ "title": "Stand by Me", "credits": by("a3"), "file": "f7" })),
        ("tracks", "t8", json!({ "title": "Déjà Vu", "credits": by("a3"), "file": "f8" })),
        ("playlists", "p1", json!({ "name": "Drive", "trackIds": ["t3", "t4", "gone"] })), ("playlists", "p2", json!({ "name": "Records", "kind": "albums", "albumIds": ["al3", "r1"] })),
    ])
}
fn titles(v: Value) -> Vec<String> { v.as_array().unwrap().iter().map(|x| x["title"].as_str().unwrap().to_owned()).collect() }

#[test] fn lists_what_can_be_played() {
    let l = small();
    let under = |p: &str| titles(voice::children(&l, p).unwrap());
    assert_eq!(under("root"), ["Albums", "Artists", "Playlists", "Singles"]);
    assert_eq!(under("albums"), ["Ordered", "Sun"]);
    assert_eq!(under("album/al1"), ["Two", "One"], "the release's order");
    assert_eq!(under("album/al3"), ["First", "Later"], "each song's own order");
    assert_eq!(under("artists"), ["Beyoncé", "Isaiah Rashad"]);
    assert_eq!(under("artist/a1"), ["Ordered", "Sun", "Alone"]);
    assert_eq!(under("singles"), ["Alone", "Déjà Vu", "Stand by Me"]);
    assert_eq!((under("playlist/p1"), under("playlist/p2")), (vec!["Alone".to_string()], vec!["First".into(), "Later".into(), "Two".into(), "One".into()]));
    let song = voice::children(&l, "t/t2/album/al1").unwrap();
    assert_eq!((song["id"].as_str(), song["file"].as_str(), song["sub"].as_str()), (Some("t/t2/album/al1"), Some("f2"), Some("Isaiah Rashad")));
    assert!(voice::children(&l, "t/t4/singles").is_none() && voice::children(&l, "nonsense").is_none());
}
#[test] fn names_everything_and_keeps_to_its_limit() {
    let l = small();
    let text = voice::summary(&l, 2000, || 0.3);
    assert!(text.contains("Playlists: Drive") && text.contains("Alone by Isaiah Rashad") && !text.contains("No file"), "{text}");
    for limit in [40, 120, 300] { assert!(voice::summary(&l, limit, || 0.9).len() <= limit); }
}
#[test] fn finds_what_somebody_said() {
    let l = small();
    let f = |s: &str| voice::find(&l, s).map(|h| format!("{} {} {}", h.track, h.from, h.say)).unwrap_or_default();
    assert_eq!(f("two"), "t2 album/al1 Two by Isaiah Rashad");
    assert_eq!(f("the song alone by isaiah rashad"), "t3 singles Alone by Isaiah Rashad");
    assert_eq!(f("The Album Sun"), "t2 album/al1 the album Sun");
    assert_eq!(f("sun by isaiah rashad"), "t2 album/al1 the album Sun");
    assert_eq!(f("drive"), "t3 playlist/p1 the playlist Drive");
    assert_eq!(f("Isaiah Rashad"), "t6 album/al3 music by Isaiah Rashad");
    assert_eq!(f("beyonce"), "t7 artist/a3 music by Beyoncé");
    assert_eq!(f("stand by me"), "t7 singles Stand by Me by Beyoncé");
    assert_eq!(f("stand by me by beyonce"), "t7 singles Stand by Me by Beyoncé");
    assert_eq!(f("deja vu"), "t8 singles Déjà Vu by Beyoncé");
    assert_eq!((f("no file"), f("something else entirely"), f("  "), f("the song ")), Default::default());
}
/// TurboDroid Auto waits five seconds.
#[test] fn a_big_library_is_quick() {
    let mut r = Vec::new();
    let ids: Vec<[String; 4]> = (0..15000).map(|t| [format!("t{t}"), format!("al{}", t / 10), format!("a{}", t / 10 % 400), format!("r{}", t / 10)]).collect();
    for a in 0..400 { r.push(("artists", ids[a * 10][2].as_str(), json!({ "name": format!("Artist {a}") }))); }
    for al in 0..1500 { let i = &ids[al * 10]; r.push(("albums", i[1].as_str(), json!({ "title": format!("Album {al}"), "credits": by(&i[2]) }))); r.push(("releases", i[3].as_str(), json!({ "albumId": i[1], "trackIds": (0..10).map(|n| format!("t{}", al * 10 + n)).collect::<Vec<_>>() }))); }
    for (t, i) in ids.iter().enumerate() { r.push(("tracks", i[0].as_str(), json!({ "title": format!("Song {t}"), "credits": by(&i[2]), "file": format!("f{t}"), "albums": [{ "albumId": i[1] }] }))); }
    let l = library(&r);
    let t = std::time::Instant::now();
    assert!((15_000..=20_000).contains(&voice::summary(&l, 20_000, || 0.5).len()));
    assert_eq!(voice::find(&l, "song 14999 by artist 299").unwrap().track, "t14999");
    assert_eq!(voice::find(&l, "the artist artist 12").unwrap().say, "music by Artist 12");
    for a in voice::artists(&l) { assert!(!a.1.is_empty()); }
    assert!(t.elapsed().as_secs_f64() < 5.0, "{:?}", t.elapsed());
}
