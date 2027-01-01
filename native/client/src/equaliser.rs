//! The ten-band equaliser and the bass boost that the native apps run over their sound, as the web app's (`apps/web/src/lib/eq.ts`): shelves at the two ends, peaks between them, a low shelf at
//! 110 Hz, room made for the boosts, and a limiter. What they are set to is worked out in `sound.rs`.

use crate::sound::{FREQS, Sound};

/// one moment of stereo sound
pub type Frame = [f32; 2];

#[derive(Clone, Copy, Default)]
struct Filter { b: [f32; 3], a: [f32; 2], z: [[f32; 2]; 2] }

impl Filter {
    /// the Audio EQ Cookbook's filters, which Web Audio uses too
    fn tune(&mut self, kind: Shape, hz: f32, db: f32, rate: f32) {
        let hz = hz.min(rate * 0.45);
        let a = 10f32.powf(db / 40.0);
        let (sin, cos) = (std::f32::consts::TAU * hz / rate).sin_cos();
        let shelf = |sign: f32| {
            let alpha = sin / 2.0 * 2f32.sqrt();
            let r = 2.0 * a.sqrt() * alpha;
            let (p, m) = (a + 1.0, a - 1.0);
            ([a * (p - sign * m * cos + r), sign * 2.0 * a * (m - sign * p * cos), a * (p - sign * m * cos - r)], [p + sign * m * cos + r, sign * -2.0 * (m + sign * p * cos), p + sign * m * cos - r])
        };
        let (b, d) = match kind {
            Shape::Low => shelf(1.0),
            Shape::High => shelf(-1.0),
            Shape::Peak => { let alpha = sin / (2.0 * Q); ([1.0 + alpha * a, -2.0 * cos, 1.0 - alpha * a], [1.0 + alpha / a, -2.0 * cos, 1.0 - alpha / a]) }
        };
        self.b = b.map(|x| x / d[0]);
        self.a = [d[1] / d[0], d[2] / d[0]];
    }
    fn run(&mut self, f: &mut Frame) {
        for (x, z) in f.iter_mut().zip(&mut self.z) {
            let y = self.b[0] * *x + z[0];
            z[0] = self.b[1] * *x - self.a[0] * y + z[1];
            z[1] = self.b[2] * *x - self.a[1] * y;
            *x = y;
        }
    }
}
const Q: f32 = 1.1;
#[derive(Clone, Copy)]
enum Shape { Low, Peak, High }
/// where the bass boost's shelf is
const BASS: f32 = 110.0;
/// the ten bands and, last, the bass boost
const ALL: usize = 11;

fn tune(filter: &mut Filter, i: usize, db: f32, rate: f32) {
    match i { 10 => filter.tune(Shape::Low, BASS, db, rate), 0 => filter.tune(Shape::Low, FREQS[0], db, rate), 9 => filter.tune(Shape::High, FREQS[9], db, rate), _ => filter.tune(Shape::Peak, FREQS[i], db, rate) }
}

pub struct Equaliser { filters: [Filter; ALL], now: [f32; ALL], want: [f32; ALL], level: f32, pre: f32, rate: f32, gain: f32 }

impl Equaliser {
    pub fn new(rate: f32) -> Equaliser { Equaliser { filters: Default::default(), now: [0.0; ALL], want: [0.0; ALL], level: 0.0, pre: 1.0, rate, gain: 1.0 } }
    pub fn set(&mut self, sound: Sound) {
        self.want[..10].copy_from_slice(&sound.filters());
        self.want[10] = sound.shelf();
        self.level = sound.level();
    }

    /// 16-bit sound as Android hands it over: one or two channels, changed where it lies. Anything else stays as it is.
    pub fn run_pcm16(&mut self, pcm: &mut [u8], channels: usize) {
        if !(1..=2).contains(&channels) { return; }
        let mut frames = [[0.0f32; 2]; 256];
        for block in pcm.chunks_mut(frames.len() * channels * 2) {
            let n = block.len() / (channels * 2);
            for (f, b) in frames.iter_mut().zip(block.chunks_exact(channels * 2)) { for (c, x) in f.iter_mut().enumerate() { let at = if c < channels { c * 2 } else { 0 }; *x = i16::from_ne_bytes([b[at], b[at + 1]]) as f32 / 32768.0; } }
            self.run(&mut frames[..n]);
            for (f, b) in frames.iter().zip(block.chunks_exact_mut(channels * 2)) { for (c, x) in b.chunks_exact_mut(2).enumerate() { x.copy_from_slice(&((f[c] * 32768.0).round().clamp(-32768.0, 32767.0) as i16).to_ne_bytes()); } }
        }
    }

    pub fn run(&mut self, frames: &mut [Frame]) {
        // in blocks, so that moving a slider glides instead of clicking
        for block in frames.chunks_mut(256) {
            for i in 0..ALL {
                let d = self.want[i] - self.now[i];
                if d != 0.0 { self.now[i] = if d.abs() < 0.02 { self.want[i] } else { self.now[i] + d * 0.15 }; tune(&mut self.filters[i], i, self.now[i], self.rate); }
            }
            let flat = self.now == [0.0; ALL];
            if flat && self.level == 0.0 && (self.pre - 1.0).abs() < 0.0001 && self.gain == 1.0 { continue; }
            let pre = 10f32.powf(self.level / 20.0);
            for f in block {
                self.pre += (pre - self.pre) * 0.002;
                *f = f.map(|x| x * self.pre);
                if !flat { for (i, q) in self.filters.iter_mut().enumerate() { if self.now[i] != 0.0 { q.run(f); } } }
                // the limiter: down at once, back up over a quarter of a second
                let top = f[0].abs().max(f[1].abs());
                self.gain = if top * self.gain > LIMIT { LIMIT / top } else { (self.gain + 4.0 / self.rate * (1.0 - self.gain) + 1e-7).min(1.0) };
                *f = f.map(|x| x * self.gain);
            }
        }
    }
}
const LIMIT: f32 = 0.98;

#[cfg(test)]
mod test {
    use super::*;
    fn gain(eq: &mut Equaliser, hz: f32) -> f32 {
        let mut b: Vec<[f32; 2]> = (0..48000).map(|i| [(std::f32::consts::TAU * hz * i as f32 / 48000.0).sin() * 0.05; 2]).collect();
        eq.run(&mut b);
        20.0 * (b[24000..].iter().map(|f| f[0] * f[0]).sum::<f32>() / 24000.0 * 2.0).sqrt().log10() - 20.0 * 0.05f32.log10()
    }
    #[test]
    fn each_band_does_its_own() {
        let mut eq = Equaliser::new(48000.0);
        assert!(gain(&mut eq, 1000.0).abs() < 0.05, "flat changes nothing");
        for (i, hz) in FREQS.iter().enumerate().skip(1).take(8) {
            let mut b = [0.0; 10];
            b[i] = -12.0;
            let mut eq = Equaliser::new(48000.0);
            eq.set(Sound { bands: b, ..Sound::default() });
            let (at, far) = (gain(&mut eq, *hz as f32), gain(&mut eq, if *hz as f32 > 700.0 { 60.0 } else { 8000.0 }));
            assert!((at + 12.0).abs() < 0.6 && far.abs() < 0.6, "{hz} Hz: {at} dB, far away {far} dB");
        }
    }
    #[test]
    fn bass_and_level_do_their_own() {
        let mut eq = Equaliser::new(48000.0);
        eq.set(Sound { bass: 6.0, ..Sound::default() });
        // the shelf lifts the bottom by 6 dB, and everything is turned down by 3.3 to make room
        let (low, high) = (gain(&mut eq, 30.0), gain(&mut eq, 4000.0));
        assert!((low - 2.7).abs() < 0.8 && (high + 3.3).abs() < 0.4, "{low} {high}");
        let mut eq = Equaliser::new(48000.0);
        eq.set(Sound { preamp: -6.0, ..Sound::default() });
        assert!((gain(&mut eq, 1000.0) + 6.0).abs() < 0.2);
    }
    #[test]
    fn android_sound_goes_through_the_same_filters() {
        let tone: Vec<u8> = (0..48000).flat_map(|i| (((1000.0 * std::f32::consts::TAU * i as f32 / 48000.0).sin() * 8000.0).round() as i16).to_ne_bytes()).collect();
        let loudest = |b: &[u8]| b[b.len() / 2..].chunks_exact(2).map(|x| i16::from_ne_bytes([x[0], x[1]]).unsigned_abs()).max().unwrap();
        for channels in [1, 2] {
            let mut same = tone.clone();
            Equaliser::new(48000.0).run_pcm16(&mut same, channels);
            assert_eq!(same, tone, "flat changes no sample");
            let mut eq = Equaliser::new(48000.0);
            eq.set(Sound { preamp: -6.0, ..Sound::default() });
            let mut less = tone.clone();
            eq.run_pcm16(&mut less, channels);
            assert!((loudest(&less) as f32 / loudest(&tone) as f32 - 0.501).abs() < 0.02, "{}", loudest(&less));
        }
    }
    #[test]
    fn it_never_clips() {
        let mut eq = Equaliser::new(48000.0);
        eq.set(Sound { bands: [12.0; 10], bass: 12.0, preamp: 12.0, ..Sound::default() });
        let mut b: Vec<[f32; 2]> = (0..48000).map(|i| [(i as f32 * 0.05).sin(); 2]).collect();
        eq.run(&mut b);
        assert!(b.iter().all(|f| f[0].abs() <= 1.0 && f[0].is_finite()));
    }
}
