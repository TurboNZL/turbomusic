//! Ratings: every vote in, a strength and a 0-10 rating out. From `packages/core/src/elo.ts` and `preference.ts`, where the reasons are written down.
//! Nothing here is ever stored: it is worked out again from the votes, which is what makes votes from several devices mergeable.
use crate::js;
use serde_json::{json, Value};
use std::collections::HashMap;

pub const ELO_START: f64 = 1000.0;
pub const ELO_K: f64 = 32.0;
/// Elo points per natural-log unit of strength
pub const PREF_SCALE: f64 = 400.0 / std::f64::consts::LN_10;
/// how many "virtual games" against an average opponent hold a track near its start while it has few real votes
pub const PRIOR_GAMES: f64 = 1.5;
/// worth of one thumb, in natural-log strength units
pub const THUMB_STEP: f64 = 0.3;
const ITERATIONS: usize = 80;

#[derive(Clone, Debug, Default)]
pub struct Vote { pub id: String, pub a: String, pub b: String, pub winner: String, pub equal: bool, /** a thumb on `a` alone: +1 or -1 (0 = a comparison) */ pub boost: f64, pub weight: f64, pub timestamp: f64 }
impl Vote {
    pub fn read(id: &str, d: &js::Data) -> Vote {
        Vote { id: id.into(), a: js::words(d, "trackAId").into(), b: js::words(d, "trackBId").into(), winner: js::words(d, "winnerId").into(), equal: js::flag(d, "isEqual"), boost: js::num(d, "boost").unwrap_or(0.0), weight: js::num(d, "weight").unwrap_or(1.0), timestamp: js::num(d, "timestamp").unwrap_or(0.0) }
    }
}
/// `fitted`, `thumbs` and `sigma` only come from the preference model (0 with Elo).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Ranked { pub elo: f64, pub comparisons: u32, pub fitted: f64, pub thumbs: f64, pub sigma: f64 }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Model { Elo, Preference }

fn expected(ra: f64, rb: f64) -> f64 { 1.0 / (1.0 + 10f64.powf((rb - ra) / 400.0)) }

/// Where a track starts when its album has been ranked: half of the album's lead, at most 150 either way.
pub fn album_start(album_elo: f64) -> f64 { ELO_START + ((album_elo - ELO_START) * 0.5).clamp(-150.0, 150.0) }

/// Replays every vote in time order. One answer per id, in the order asked. Votes against tracks that are gone still count.
pub fn replay(votes: &[Vote], ids: &[String], starts: &HashMap<String, f64>) -> Vec<Ranked> {
    let mut all: HashMap<&str, Ranked> = HashMap::new();
    let start = |id: &str| Ranked { elo: starts.get(id).copied().unwrap_or(ELO_START), ..Default::default() };
    let mut ordered: Vec<&Vote> = votes.iter().collect();
    ordered.sort_by(|x, y| js::order(x.timestamp - y.timestamp).then_with(|| js::compare(&x.id, &y.id)));
    for v in ordered {
        if v.boost != 0.0 { let r = all.entry(&v.a).or_insert_with(|| start(&v.a)); r.elo += ELO_K * 0.5 * v.boost; r.comparisons += 1; continue; }
        let (ra, rb) = (all.get(v.a.as_str()).copied().unwrap_or_else(|| start(&v.a)).elo, all.get(v.b.as_str()).copied().unwrap_or_else(|| start(&v.b)).elo);
        let sa = if v.equal { 0.5 } else if v.winner == v.a { 1.0 } else { 0.0 };
        let (na, nb) = (ra + ELO_K * (sa - expected(ra, rb)), rb + ELO_K * (1.0 - sa - expected(rb, ra)));
        for (id, elo) in [(&v.a, na), (&v.b, nb)] { let r = all.entry(id).or_insert_with(|| start(id)); r.elo = elo; r.comparisons += 1; }
    }
    ids.iter().map(|id| all.get(id.as_str()).copied().unwrap_or_else(|| start(id))).collect()
}

/// Elo to 0-10: lowest to highest over all tracks. A floor (a rating typed in by hand) lifts a track that would be below it.
pub fn balanced(ranked: &[Ranked], floors: &[f64]) -> Vec<f64> {
    let (min, max) = ranked.iter().fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), r| (lo.min(r.elo), hi.max(r.elo)));
    ranked.iter().enumerate().map(|(i, r)| (if max > min { (r.elo - min) / (max - min) * 10.0 } else { 5.0 }).max(floors.get(i).copied().unwrap_or(0.0))).collect()
}

/// The bonus of a net number of thumbs: diminishing, so ten thumbs are not ten times one.
pub fn thumb_bonus(net: f64) -> f64 { if net == 0.0 { 0.0 } else { net.signum() * THUMB_STEP * (1.0 + net.abs()).log2() } }

/// Fits every vote at once (a Bradley-Terry model): the strengths that explain all the answers best, whatever order they came in.
pub fn fit(votes: &[Vote], ids: &[String], starts: &HashMap<String, f64>) -> Vec<Ranked> {
    struct Game { i: usize, j: usize, wi: f64, w: f64 }
    let mut index: HashMap<&str, usize> = HashMap::new();
    fn at<'a>(index: &mut HashMap<&'a str, usize>, id: &'a str) -> usize { let n = index.len(); *index.entry(id).or_insert(n) }
    let real: Vec<usize> = ids.iter().map(|id| at(&mut index, id)).collect();
    let (mut games, mut comparisons, mut thumbs) = (Vec::new(), Vec::<u32>::new(), Vec::<f64>::new());
    for v in votes {
        let i = at(&mut index, &v.a);
        if v.boost != 0.0 { comparisons.resize(comparisons.len().max(i + 1), 0); thumbs.resize(thumbs.len().max(i + 1), 0.0); comparisons[i] += 1; thumbs[i] += v.boost; continue; }
        let j = at(&mut index, &v.b);
        if i == j { continue; }
        games.push(Game { i, j, wi: if v.equal { 0.5 } else if v.winner == v.a { 1.0 } else { 0.0 }, w: if v.weight > 0.0 { v.weight.min(5.0) } else { 1.0 } });
        comparisons.resize(comparisons.len().max(i.max(j) + 1), 0); comparisons[i] += 1; comparisons[j] += 1;
    }
    let n = index.len();
    comparisons.resize(n, 0); thumbs.resize(n, 0.0);
    // each track's start and the virtual average opponent that holds it there
    let mut held = vec![1.0f64; n];
    for (id, elo) in starts { if let Some(&i) = index.get(id.as_str()) { held[i] = ((elo - ELO_START) / PREF_SCALE).exp(); } }
    let mut g = held.clone();
    let mut wins = vec![0.0f64; n];
    for x in &games { wins[x.i] += x.wi * x.w; wins[x.j] += (1.0 - x.wi) * x.w; }
    for w in &mut wins { *w += PRIOR_GAMES / 2.0; }
    let mut denom = vec![0.0f64; n];
    for _ in 0..ITERATIONS {
        denom.fill(0.0);
        for x in &games { let d = x.w / (g[x.i] + g[x.j]); denom[x.i] += d; denom[x.j] += d; }
        let mut delta = 0.0f64;
        for i in 0..n {
            let next = wins[i] / (denom[i] + PRIOR_GAMES / (g[i] + held[i]));
            delta = delta.max((next / g[i]).ln().abs());
            g[i] = next;
        }
        // the average real track stays at the neutral point so scores keep their meaning as votes arrive
        if !real.is_empty() { let shift = (real.iter().map(|&i| g[i].ln()).sum::<f64>() / real.len() as f64).exp(); for x in &mut g { *x /= shift; } }
        if delta < 1e-6 { break; }
    }
    real.iter().map(|&i| {
        let fitted = g[i].ln() * PREF_SCALE;
        Ranked { elo: ELO_START + fitted + thumb_bonus(thumbs[i]) * PREF_SCALE, comparisons: comparisons[i], fitted, thumbs: thumbs[i], sigma: 2.0 / (comparisons[i] as f64 + PRIOR_GAMES).sqrt() * PREF_SCALE * 0.5 }
    }).collect()
}

/// Strengths to 0-10 on a bell curve: 5.5 is your average, the best one is the 10, and one outlier does not squash the rest.
pub fn curved(fitted: &[Ranked], floors: &[f64]) -> Vec<f64> {
    let voted: Vec<f64> = fitted.iter().filter(|r| r.comparisons >= 3).map(|r| r.elo).collect();
    let pool = if voted.len() >= 3 { voted } else { fitted.iter().map(|r| r.elo).collect() };
    let n = pool.len().max(1) as f64;
    let mean = pool.iter().sum::<f64>() / n;
    let sd = (pool.iter().map(|e| (e - mean).powi(2)).sum::<f64>() / n).sqrt();
    let sd = if sd == 0.0 { 1.0 } else { sd };
    let raw = |elo: f64| 5.5 + 1.8 * ((elo - mean) / sd);
    let hi = pool.iter().map(|&e| raw(e)).fold(f64::NEG_INFINITY, f64::max);
    let stretch = if hi > 5.5 { 4.5 / (hi - 5.5).max(0.5) } else { 1.0 };
    fitted.iter().enumerate().map(|(i, r)| { let v = raw(r.elo); (if v > 5.5 { 5.5 + (v - 5.5) * stretch } else { v }).clamp(0.0, 10.0).max(floors.get(i).copied().unwrap_or(0.0)) }).collect()
}

/// Both steps of a model: the strength of every track and its 0-10 rating, in the order asked.
pub fn rate(model: Model, votes: &[Vote], ids: &[String], starts: &HashMap<String, f64>, floors: &[f64]) -> (Vec<Ranked>, Vec<f64>) {
    match model { Model::Elo => { let r = replay(votes, ids, starts); let x = balanced(&r, floors); (r, x) } Model::Preference => { let r = fit(votes, ids, starts); let x = curved(&r, floors); (r, x) } }
}

pub(crate) fn call(op: &str, q: &Value) -> Option<Value> {
    match op {
        // { model: "elo" | "preference", ids: [..], votes: [..], starts: { id: elo }, floors: { id: rating } } -> columns, one entry per id
        "ratings.rate" => {
            let ids = js::list(&q["ids"]);
            let map = |k: &str| -> HashMap<String, f64> { q[k].as_object().map(|m| m.iter().filter_map(|(k, v)| Some((k.clone(), v.as_f64()?))).collect()).unwrap_or_default() };
            let votes: Vec<Vote> = q["votes"].as_array().map(|a| a.iter().filter_map(Value::as_object).map(|d| Vote::read(js::words(d, "id"), d)).collect()).unwrap_or_default();
            let floors = map("floors"); let floors: Vec<f64> = ids.iter().map(|id| floors.get(id).copied().unwrap_or(0.0)).collect();
            let model = if q["model"] == "elo" { Model::Elo } else { Model::Preference };
            let (r, rating) = rate(model, &votes, &ids, &map("starts"), &floors);
            let col = |f: fn(&Ranked) -> f64| r.iter().map(f).collect::<Vec<_>>();
            Some(json!({ "elo": col(|x| x.elo), "comparisons": r.iter().map(|x| x.comparisons).collect::<Vec<_>>(), "fitted": col(|x| x.fitted), "thumbs": col(|x| x.thumbs), "sigma": col(|x| x.sigma), "rating": rating }))
        }
        "ratings.albumStart" => Some(json!(album_start(q["elo"].as_f64().unwrap_or(ELO_START)))),
        _ => None,
    }
}
