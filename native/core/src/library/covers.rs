//! An album's cover pool: every image of the album in one list, and the album and its releases each point at one of them, or at nothing (= inherit).
use crate::js::{self, Data};
use serde_json::{json, Value};

/// Unique images: album uploads first, then the picked cover, then the releases' covers.
pub fn pool<'a>(album: &Data, releases: impl IntoIterator<Item = &'a Data>) -> Vec<String> {
    let own = js::texts(album, "covers").into_iter().chain(js::text(album, "cover").map(str::to_owned));
    js::unique(own.chain(releases.into_iter().filter_map(|r| js::text(r, "cover").map(str::to_owned)).collect::<Vec<_>>()).filter(|h| !h.is_empty()))
}
/// Old records have no flag: a cover that is set counts as chosen.
pub fn picked(album: &Data) -> bool { js::flag_or(album, "coverPicked", js::text(album, "cover").is_some()) }
/// What the album shows: its picked cover, else that of its default release, else any it has.
pub fn shown<'a>(album: &'a Data, releases: impl IntoIterator<Item = &'a Data>, default: Option<&'a Data>) -> Option<String> {
    let own = js::text(album, "cover");
    if picked(album) && own.is_some() { return own.map(Into::into); }
    default.and_then(|r| js::text(r, "cover")).or_else(|| releases.into_iter().find_map(|r| js::text(r, "cover"))).map(str::to_owned).or_else(|| js::texts(album, "covers").into_iter().next().filter(|h| !h.is_empty())).or_else(|| own.map(Into::into))
}
/// The album's `covers` with one added, unless it is in the pool already.
pub fn kept<'a>(album: &Data, releases: impl IntoIterator<Item = &'a Data>, hash: &str) -> Vec<String> { let mut c = js::texts(album, "covers"); if !pool(album, releases).iter().any(|h| h == hash) { c.push(hash.into()); } c }

pub struct Removal { pub covers: Vec<String>, pub cover: Option<String>, pub picked: bool, /** releases that go back to inheriting */ pub release_ids: Vec<String> }
/// Deleting an image for good: nothing is left pointing at it.
pub fn removal<'a>(album: &Data, releases: impl IntoIterator<Item = (&'a str, &'a Data)>, hash: &str) -> Removal {
    let was = js::text(album, "cover") == Some(hash);
    Removal { covers: js::texts(album, "covers").into_iter().filter(|h| h != hash).collect(), cover: if was { None } else { album.get("cover").and_then(Value::as_str).map(Into::into) }, picked: !was && picked(album), release_ids: releases.into_iter().filter(|(_, r)| js::text(r, "cover") == Some(hash)).map(|(id, _)| id.into()).collect() }
}

pub(super) fn call(q: &Value) -> Option<Value> {
    let (album, hash) = (q["album"].as_object()?, q["hash"].as_str()?);
    let rs: Vec<&Data> = q["releases"].as_array()?.iter().filter_map(Value::as_object).collect();
    let gone = removal(album, rs.iter().map(|r| (js::words(r, "id"), *r)), hash);
    Some(json!({ "pool": pool(album, rs.iter().copied()), "kept": kept(album, rs.iter().copied(), hash), "without": { "album": { "covers": gone.covers, "cover": gone.cover, "coverPicked": gone.picked }, "releaseIds": gone.release_ids }, "dropped": js::text(album, "cover").filter(|c| *c != hash) }))
}
