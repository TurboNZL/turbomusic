//! The play queue: what you queued, the rest of the list, lineups set aside, and the "play B after A" rules. From `packages/core/src/queue.ts`.
use crate::js;
use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Source { #[serde(rename = "type")] pub kind: String, #[serde(default)] pub id: Option<String> }

/// `extra` keeps whatever a newer app wrote that this one does not know.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Parked {
    pub source: Source,
    #[serde(default)] pub ids: Vec<String>,
    /// put there by hand with Play last
    #[serde(default, skip_serializing_if = "Option::is_none")] pub queued: Option<bool>,
    #[serde(flatten)] pub extra: Map<String, Value>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct State {
    /// what you queued: plays first
    #[serde(default)] pub user: Vec<String>,
    /// the rest of the album or list
    #[serde(default)] pub active: Vec<String>,
    #[serde(default)] pub current_id: Option<String>,
    /// what plays after those, the nearest first
    #[serde(default, skip_serializing_if = "Option::is_none")] pub parked: Option<Vec<Parked>>,
    #[serde(flatten)] pub extra: Map<String, Value>,
}
impl State { fn set_aside(&self) -> Vec<Parked> { self.parked.clone().unwrap_or_default() } }

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Rule {
    pub track_a_id: String,
    pub track_b_id: String,
    pub play_first_on_shuffle: bool,
    #[serde(skip_serializing_if = "Option::is_none")] pub first_if_second_shuffled: Option<bool>,
    pub apply_to_album_source: bool,
    #[serde(skip_serializing_if = "Option::is_none")] pub crossfade_sec: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub crossfade_shift_sec: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")] pub crossfade_out: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")] pub crossfade_in: Option<bool>,
    #[serde(flatten)] pub extra: Map<String, Value>,
}

fn some(xs: Vec<Parked>) -> Option<Vec<Parked>> { (!xs.is_empty()).then_some(xs) }

/// The "play B after A" rule of this track, if it counts for what is playing.
pub fn rule_for<'a>(rules: &'a [Rule], track: &str, source: Option<&str>) -> Option<&'a Rule> {
    rules.iter().find(|r| r.track_a_id == track).filter(|r| !r.apply_to_album_source || source == Some("album"))
}
fn bring_in(rules: &[Rule], track: &str, source: Option<&str>, user: &mut Vec<String>, active: &[String]) {
    if let Some(r) = rule_for(rules, track, source) { if user.first() != Some(&r.track_b_id) && active.first() != Some(&r.track_b_id) { user.insert(0, r.track_b_id.clone()); } }
}

#[derive(Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Crossfade { pub seconds: f64, /** seconds earlier than the end of the first song */ pub shift: f64, pub fade_out: bool, pub fade_in: bool }
/// How the change from one song to the next sounds: that pair's rule if it says, else the device's setting.
pub fn crossfade(rules: &[Rule], from: &str, to: &str, device_sec: f64, source: Option<&str>) -> Crossfade {
    let r = rule_for(rules, from, source).filter(|r| r.track_b_id == to);
    let device = if device_sec.is_finite() { device_sec } else { 0.0 };
    Crossfade {
        seconds: r.and_then(|r| r.crossfade_sec).filter(|x| x.is_finite()).unwrap_or(device).clamp(0.0, 12.0),
        shift: r.and_then(|r| r.crossfade_shift_sec).filter(|x| x.is_finite()).unwrap_or(0.0).clamp(0.0, 12.0),
        fade_out: r.and_then(|r| r.crossfade_out) != Some(false), fade_in: r.and_then(|r| r.crossfade_in) != Some(false),
    }
}

/// Plays a track out of an ordered list. What was set aside stays.
pub fn start(s: &State, track: &str, list: &[String], rules: &[Rule], source: Option<&str>) -> State {
    let active = list.iter().position(|x| x == track).map(|i| list[i + 1..].to_vec()).unwrap_or_default();
    let mut user = s.user.clone();
    bring_in(rules, track, source, &mut user, &active);
    State { user, active, current_id: Some(track.into()), parked: some(s.set_aside()), extra: Map::new() }
}

/// Starts another list by hand: what was left of the one that was playing is set aside under it (see the TypeScript for the why).
pub fn play_list(s: &State, playing: &Source, track: &str, list: &[String], source: &Source, rules: &[Rule], replace: bool) -> State {
    let mut parked = s.set_aside();
    if replace { parked.retain(|g| g.queued == Some(true)); }
    else if playing != source && s.current_id.as_deref().is_some_and(|c| !c.is_empty()) && !s.active.is_empty() { parked.insert(0, Parked { source: playing.clone(), ids: s.active.clone(), queued: None, extra: Map::new() }); }
    State { parked: some(parked), ..start(s, track, list, rules, Some(&source.kind)) }
}

/// The next track: your queue, then the list, then what was set aside. The second answer is the list that plays from now on, when that changed.
pub fn advance(s: &State, rules: &[Rule], source: Option<&str>) -> (State, Option<Source>) {
    let (mut user, mut active) = (s.user.clone(), s.active.clone());
    let mut parked: Vec<Parked> = s.set_aside().into_iter().filter(|g| !g.ids.is_empty()).collect();
    let mut carried = None;
    let next = if !user.is_empty() { Some(user.remove(0)) } else if !active.is_empty() { Some(active.remove(0)) }
        else if !parked.is_empty() { let mut g = parked.remove(0); carried = Some(g.source); let n = g.ids.remove(0); active = g.ids; Some(n) } else { None };
    if let Some(n) = &next { bring_in(rules, n, source, &mut user, &active); }
    (State { user, active, current_id: next, parked: some(parked), extra: Map::new() }, carried)
}

/// Previous. The track you leave goes to the front of the list, not into your own queue. None when there is no history.
pub fn back(s: &State, history: &[String], rules: &[Rule], source: Option<&str>) -> Option<(State, Vec<String>)> {
    let id = history.last()?;
    let mut out = s.clone();
    if let Some(cur) = s.current_id.as_ref().filter(|c| !c.is_empty()) { out.active.retain(|x| x != cur); out.active.insert(0, cur.clone()); }
    out.current_id = Some(id.clone());
    let active = out.active.clone();
    bring_in(rules, id, source, &mut out.user, &active);
    Some((out, history[..history.len() - 1].to_vec()))
}

/// Play last: after everything that is waiting. Songs added one after another from the same place make one lineup.
pub fn play_last(s: &State, track: &str, label: Option<&str>) -> State {
    let id = label.filter(|l| !l.is_empty()).unwrap_or("Songs you added");
    let mut parked: Vec<Parked> = s.set_aside().into_iter().filter(|g| !g.ids.is_empty()).collect();
    match parked.last_mut().filter(|g| g.queued == Some(true) && g.source.id.as_deref() == Some(id)) {
        Some(end) => end.ids.push(track.into()),
        None => parked.push(Parked { source: Source { kind: "search".into(), id: Some(id.into()) }, ids: vec![track.into()], queued: Some(true), extra: Map::new() }),
    }
    State { parked: Some(parked), ..s.clone() }
}

/// A fair shuffle that keeps the pairs the rules ask for. `chance` gives numbers from 0 up to (not including) 1.
pub fn shuffle(ids: &[String], rules: &[Rule], mut chance: impl FnMut() -> f64) -> Vec<String> {
    let mut out = ids.to_vec();
    for i in (1..out.len()).rev() { let j = (chance() * (i + 1) as f64).floor() as usize; out.swap(i, j.min(i)); }
    let find = |xs: &[String], id: &str| xs.iter().position(|x| x == id);
    for r in rules.iter().filter(|r| r.play_first_on_shuffle) {
        if let (Some(_), Some(b)) = (find(&out, &r.track_a_id), find(&out, &r.track_b_id)) { out.remove(b); let at = find(&out, &r.track_a_id).map_or(0, |i| i + 1); out.insert(at, r.track_b_id.clone()); }
    }
    for r in rules.iter().filter(|r| r.first_if_second_shuffled == Some(true) && r.track_a_id != r.track_b_id) {
        let Some(b) = find(&out, &r.track_b_id) else { continue };
        let a = find(&out, &r.track_a_id);
        if a.is_some_and(|a| a + 1 == b) { continue; }
        if let Some(a) = a { out.remove(a); }
        let at = find(&out, &r.track_b_id).unwrap_or(0);
        out.insert(at, r.track_a_id.clone());
    }
    out
}

pub fn push_history(history: &[String], id: Option<&str>, max: usize) -> Vec<String> {
    let mut out = history.to_vec();
    if let Some(id) = id.filter(|x| !x.is_empty()) { out.push(id.into()); if out.len() > max { out.drain(..out.len() - max); } }
    out
}

pub(crate) fn call(op: &str, q: &Value) -> Option<Value> {
    fn get<T: serde::de::DeserializeOwned>(q: &Value, k: &str) -> Option<T> { serde_json::from_value(q[k].clone()).ok() }
    let rules: Vec<Rule> = get(q, "rules").unwrap_or_default();
    let source = q["source"].as_str();
    let track = q["trackId"].as_str().unwrap_or("");
    let state = || get::<State>(q, "state").unwrap_or_default();
    Some(match op {
        "queue.rule" => json!(rule_for(&rules, track, source).and_then(|r| rules.iter().position(|x| std::ptr::eq(x, r))).map_or(-1, |i| i as i64)),
        "queue.crossfade" => json!(crossfade(&rules, q["from"].as_str()?, q["to"].as_str()?, q["deviceSec"].as_f64().unwrap_or(0.0), source)),
        "queue.start" => json!(start(&state(), track, &js::list(&q["list"]), &rules, source)),
        "queue.playList" => json!(play_list(&state(), &get(q, "playing")?, track, &js::list(&q["list"]), &get(q, "source")?, &rules, js::truthy(q.get("replace")))),
        "queue.advance" => json!(advance(&state(), &rules, source).0),
        "queue.back" => match back(&state(), &js::list(&q["history"]), &rules, source) { Some((state, history)) => json!({ "state": state, "history": history }), None => Value::Null },
        "queue.playLast" => json!(play_last(&state(), track, q["label"].as_str())),
        "queue.history" => json!(push_history(&js::list(&q["history"]), q["id"].as_str(), q["max"].as_u64().unwrap_or(100) as usize)),
        "queue.shuffle" => { let mut rolls = q["random"].as_array()?.iter().filter_map(Value::as_f64); json!(shuffle(&js::list(&q["ids"]), &rules, || rolls.next().unwrap_or(0.0))) }
        _ => return None,
    })
}
