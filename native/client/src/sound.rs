//! How the music is shaped on this device: the ten-band equaliser, its presets, and what sits on top of it. The numbers are the web app's
//! (`apps/web/src/lib/eqPresets.ts`); the native apps run them through `equaliser.rs`.
use serde_json::{Value, json};

pub const FREQS: [f32; 10] = [31.0, 62.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0, 16000.0];
/// how far a band, and the overall level, go either way, in dB
pub const RANGE: f32 = 12.0;
pub const BASS_MOST: f32 = 12.0;
pub const SOFT_MOST: f32 = 9.0;
/// how much of "Softer highs" each band takes: nothing below 1 kHz, most where hi-hats and "s" sounds are
const SOFT: [f32; 10] = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.1, 0.4, 1.0, 0.85];
pub type Bands = [f32; 10];

pub struct Preset { pub id: &'static str, pub label: &'static str, pub bands: Bands, /** bass boost, softer highs and level, for the presets that set them */ pub also: Option<(f32, f32, f32)> }
const fn p(id: &'static str, label: &'static str, bands: Bands, also: Option<(f32, f32, f32)>) -> Preset { Preset { id, label, bands, also } }

pub const PRESETS: [Preset; 18] = [
    p("flat", "Flat", [0.0; 10], None),
    p("bass", "Bass boost", [6.0, 5.0, 4.0, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], None),
    p("bass-lover", "Bass lover (deep, soft highs)", [1.0, 2.0, 2.0, 0.0, -2.0, -1.0, 0.0, -1.0, -2.0, -2.0], Some((6.0, 2.0, 2.0))),
    p("bass-clean", "Bass, clean mids", [2.0, 3.0, 2.0, -1.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0], Some((2.0, 0.0, 0.0))),
    p("bass-harman", "Bass shelf (Harman-style)", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, -1.0, -1.0], Some((5.0, 0.0, 0.0))),
    p("bass-club", "Bass, heavy (club)", [3.0, 3.0, 1.0, -2.0, -2.0, 0.0, 0.0, 0.0, 1.0, 1.0], Some((6.0, 1.0, 0.0))),
    p("bass-cut", "Bass reducer", [-6.0, -5.0, -4.0, -2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0], None),
    p("treble", "Treble boost", [0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 4.0, 5.0, 6.0], None),
    p("soft-highs", "Softer highs", [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, -1.0, -3.0, -4.0, -4.0], None),
    p("hiphop", "Hip-hop", [5.0, 4.0, 2.0, 3.0, -1.0, -1.0, 1.0, -1.0, 2.0, 3.0], None),
    p("rock", "Rock", [4.0, 3.0, 2.0, -1.0, -2.0, -1.0, 1.0, 3.0, 4.0, 4.0], None),
    p("pop", "Pop", [-1.0, 1.0, 3.0, 4.0, 3.0, 0.0, -1.0, -1.0, 1.0, 2.0], None),
    p("electronic", "Electronic", [4.0, 3.0, 1.0, 0.0, -2.0, 2.0, 1.0, 2.0, 4.0, 5.0], None),
    p("acoustic", "Acoustic", [3.0, 3.0, 2.0, 1.0, 1.0, 1.0, 2.0, 3.0, 3.0, 2.0], None),
    p("classical", "Classical", [3.0, 2.0, 1.0, 1.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0], None),
    p("vocal", "Vocal", [-2.0, -2.0, -1.0, 1.0, 3.0, 4.0, 3.0, 1.0, 0.0, -1.0], None),
    p("loudness", "Loudness", [5.0, 3.0, 0.0, 0.0, -1.0, 0.0, 0.0, -1.0, 3.0, 4.0], None),
    p("speech", "Podcast / speech", [-4.0, -3.0, -1.0, 0.0, 2.0, 3.0, 3.0, 2.0, 0.0, -2.0], None),
];

/// the longest crossfade, in seconds
pub const FADE_MOST: f64 = 12.0;
/// A crossfade length as it is kept: in half seconds.
pub fn fade_length(seconds: f64) -> f64 { if seconds.is_finite() { ((seconds * 2.0).round() / 2.0).clamp(0.0, FADE_MOST) } else { 0.0 } }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sound { pub on: bool, pub bands: Bands, pub bass: f32, pub soft: f32, pub preamp: f32 }
impl Default for Sound { fn default() -> Sound { Sound { on: true, bands: [0.0; 10], bass: 0.0, soft: 0.0, preamp: 0.0 } } }

impl Sound {
    /// Saved settings may be old or edited by hand: always inside the ranges.
    pub fn read(v: &Value) -> Sound {
        let n = |v: &Value, low: f32, high: f32| (v.as_f64().unwrap_or(0.0) as f32).clamp(low, high);
        let mut bands = [0.0; 10];
        for (i, b) in bands.iter_mut().enumerate() { *b = n(&v["bands"][i], -RANGE, RANGE); }
        Sound { on: v["eqOn"] != false, bands, bass: n(&v["bass"], 0.0, BASS_MOST), soft: n(&v["soft"], 0.0, SOFT_MOST), preamp: n(&v["preamp"], -RANGE, RANGE) }
    }
    /// into the settings it is saved among
    pub fn write(&self, v: &mut Value) { (v["eqOn"], v["bands"], v["bass"], v["soft"], v["preamp"]) = (json!(self.on), json!(self.bands), json!(self.bass), json!(self.soft), json!(self.preamp)); }
    /// the preset whose curve this is; none: a curve of one's own
    pub fn preset(&self) -> Option<&'static Preset> { PRESETS.iter().find(|p| p.bands == self.bands && p.also.is_none_or(|a| a == (self.bass, self.soft, self.preamp))) }
    pub fn take(&mut self, id: &str) {
        let Some(p) = PRESETS.iter().find(|p| p.id == id) else { return };
        self.bands = p.bands;
        if let Some(a) = p.also { (self.bass, self.soft, self.preamp) = a; }
    }
    /// A slider let go: the value goes into its range here, the same on every platform. Bass, softer highs and level go in whole dB, a band in halves.
    pub fn bass_to(&mut self, db: f32) { self.bass = db.round().clamp(0.0, BASS_MOST); }
    pub fn soft_to(&mut self, db: f32) { self.soft = db.round().clamp(0.0, SOFT_MOST); }
    pub fn level_to(&mut self, db: f32) { self.preamp = db.round().clamp(-RANGE, RANGE); }
    pub fn band_to(&mut self, i: usize, db: f32) { if let Some(b) = self.bands.get_mut(i) { *b = ((db * 2.0).round() / 2.0).clamp(-RANGE, RANGE); } }
    pub fn reset(&mut self) { *self = Sound { on: self.on, ..Sound::default() }; }
    pub fn changed(&self) -> bool { *self != Sound { on: self.on, ..Sound::default() } }
    /// What the ten filters are set to: the curve with the softer highs taken off the top; all flat while it is off.
    pub fn filters(&self) -> Bands { if !self.on { return [0.0; 10]; } std::array::from_fn(|i| (self.bands[i] - SOFT[i] * self.soft).clamp(-RANGE, RANGE)) }
    pub fn shelf(&self) -> f32 { if self.on { self.bass } else { 0.0 } }
    /// The level in dB before the filters: the one chosen, less most of the loudest boost (peaks rise by about 55% of it in ordinary music).
    pub fn level(&self) -> f32 { if !self.on { return 0.0; } self.preamp - 0.55 * (self.filters().iter().fold(0.0f32, |m, b| m.max(*b)) + self.bass) }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn a_preset_is_known_again_and_sets_what_it_carries() {
        let mut s = Sound::default();
        assert_eq!(s.preset().map(|p| p.id), Some("flat"));
        for p in &PRESETS { let mut s = Sound::default(); s.take(p.id); assert_eq!(s.preset().map(|x| x.id), Some(p.id)); }
        s.take("bass-lover");
        assert_eq!((s.bass, s.soft, s.preamp), (6.0, 2.0, 2.0));
        s.take("rock");
        assert_eq!((s.bass, s.preset().map(|p| p.id)), (6.0, Some("rock")), "a curve alone leaves the rest");
        s.bands[3] += 0.5;
        assert!(s.preset().is_none());
    }
    #[test] fn off_changes_nothing_and_saved_values_stay_in_range() {
        let s = Sound::read(&json!({ "bands": [40, -40], "bass": 99, "soft": -3, "preamp": "x" }));
        assert_eq!((s.on, s.bands[0], s.bands[1], s.bass, s.soft, s.preamp), (true, 12.0, -12.0, 12.0, 0.0, 0.0));
        let off = Sound { on: false, ..s };
        assert_eq!((off.filters(), off.shelf(), off.level()), ([0.0; 10], 0.0, 0.0));
        let mut v = json!({});
        off.write(&mut v);
        assert_eq!(Sound::read(&v), off);
    }
    #[test] fn softer_highs_come_off_the_top_and_boosts_get_room() {
        let s = Sound { soft: 9.0, bass: 6.0, preamp: 2.0, ..Sound::default() };
        assert_eq!((s.filters()[0], s.filters()[8]), (0.0, -9.0));
        assert!((s.level() - (2.0 - 3.3)).abs() < 0.001);
    }
}
