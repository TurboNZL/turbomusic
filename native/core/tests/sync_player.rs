//! The player's side of syncing, which in the web app is tangled up with its database, so it has no answer file: a player and a node talking to each other.
use serde_json::{json, Map, Value};
use turbomusic_core::sync::{node, read, Memory, Record, Replica};

fn data(v: Value) -> Map<String, Value> { v.as_object().unwrap().clone() }
fn sync(p: &mut Replica, n: &mut Memory, library: &str) {
    loop { let sent = p.to_push(2); if sent.is_empty() { break; } node::push(n, library, sent.clone()); p.pushed(&sent); }
    loop { let page = node::pull(n, library, p.cursor, 3); p.pulled(page.records.into_iter().map(|r| r.record).collect(), page.cursor); if !page.more { break; } }
}

#[test]
fn two_devices_end_up_the_same_and_nothing_is_lost() {
    let mut n = Memory::default();
    let (mut a, mut b) = (Replica::load("me", "a", vec![], vec![], 0), Replica::load("me", "b", vec![], vec![], 0));
    for i in 0..5 { a.put("tracks", &format!("t{i}"), data(json!({ "title": i })), 10 + i); }
    sync(&mut a, &mut n, "me"); sync(&mut b, &mut n, "me");
    assert_eq!(b.table("tracks").len(), 5);
    a.patch("tracks", "t1", data(json!({ "title": "from a" })), 50).unwrap(); b.patch("tracks", "t1", data(json!({ "title": "from b" })), 50).unwrap(); // the same moment: the higher device id wins on both
    b.remove("tracks", "t2", 60).unwrap();
    for _ in 0..2 { sync(&mut a, &mut n, "me"); sync(&mut b, &mut n, "me"); }
    for p in [&a, &b] { assert_eq!(p.get("tracks", "t1").unwrap().data["title"], "from b"); assert!(p.get("tracks", "t2").unwrap().deleted); assert_eq!(p.waiting(), 0); }
}

#[test]
fn an_edit_during_the_push_is_sent_again() {
    let mut a = Replica::load("me", "a", vec![], vec![], 0);
    a.put("tracks", "t", data(json!({ "title": 1 })), 1);
    let sent = a.to_push(10);
    a.put("tracks", "t", data(json!({ "title": 2 })), 2);
    assert!(a.pushed(&sent).is_empty());
    assert_eq!(a.to_push(10)[0].data["title"], 2);
}

#[test]
fn our_own_push_coming_back_changes_nothing() {
    let (mut a, mut n) = (Replica::load("me", "a", vec![], vec![], 0), Memory::default());
    a.put("tracks", "t", data(json!({})), 1);
    let sent = a.to_push(10); node::push(&mut n, "me", sent.clone()); a.pushed(&sent);
    let page = node::pull(&n, "me", 0, 10);
    assert!(a.pulled(page.records.into_iter().map(|r| r.record).collect(), page.cursor).is_empty());
}

#[test]
fn what_a_newer_app_wrote_is_kept_and_passed_on() {
    let newer = read(&json!({ "table": "moods", "id": "m", "updatedAt": 5, "deviceId": "z", "data": { "deep": [1, { "x": null }] }, "beside": 7 })).unwrap();
    let track = read(&json!({ "table": "tracks", "id": "t", "updatedAt": 5, "data": { "title": "One", "later": { "kept": true } }, "beside": "too" })).unwrap();
    let mut n = Memory::default();
    node::push(&mut n, "me", vec![newer.clone(), track]);
    let mut p = Replica::load("me", "p", vec![], vec![], 0); sync(&mut p, &mut n, "me");
    p.patch("tracks", "t", data(json!({ "title": "Two" })), 9).unwrap(); sync(&mut p, &mut n, "me");
    let all: Vec<Record> = node::pull(&n, "me", 0, 10).records.into_iter().map(|r| r.record).collect();
    assert_eq!(all[0], newer);
    assert_eq!(json!(all[1]), json!({ "table": "tracks", "id": "t", "updatedAt": 9, "deviceId": "p", "deleted": false, "data": { "title": "Two", "later": { "kept": true } }, "beside": "too" }));
}

#[test]
fn libraries_on_one_node_never_mix() {
    let mut n = Memory::default();
    let (mut a, mut b) = (Replica::load("anna", "d", vec![], vec![], 0), Replica::load("ben", "d", vec![], vec![], 0));
    a.put("tracks", "same-id", data(json!({ "title": "Anna's" })), 1); b.put("tracks", "same-id", data(json!({ "title": "Ben's" })), 2);
    for _ in 0..2 { sync(&mut a, &mut n, "anna"); sync(&mut b, &mut n, "ben"); }
    assert_eq!(a.get("tracks", "same-id").unwrap().data["title"], "Anna's"); assert_eq!(b.get("tracks", "same-id").unwrap().data["title"], "Ben's");
    node::replace(&mut n, "ben", vec![], 9);
    assert_eq!(node::pull(&n, "anna", 0, 10).records.len(), 1); assert!(!node::pull(&n, "anna", 0, 10).records[0].record.deleted);
    assert!(node::pull(&n, "nobody", 0, 10).records.is_empty());
}
