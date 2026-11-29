//! Bass shaping for an octave-down guitar (way 2), offline.
//!
//! What differs between a guitar note slowed down and a bass note:
//! - Brightness over time: a bass string's upper harmonics die much faster than its fundamental,
//!   so a note starts with a bright pluck and settles into a round tone within a few hundred
//!   milliseconds. A guitar keeps its upper harmonics longer. Here a low-pass follows each note:
//!   open at the pluck, closing with a time constant.
//! - Spectrum: a bass pickup on a long, thick string has a strong fundamental, a weak top and a
//!   little "growl" around 0.7 to 1 kHz. A fixed EQ moves the shifted guitar's long-term
//!   spectrum toward the sampled bass's (the gains in [`EQ`] were measured, see `bass-eval`).
//! - Sustain and evenness: bass is played compressed; a slow-release compressor evens the notes
//!   and lengthens the ring.

use crate::dsp::Biquad;
use std::f32::consts::PI;

#[derive(Clone, Copy, Debug)]
pub struct Shape {
    /// Low-pass cutoff the note settles to (Hz).
    pub base_hz: f32,
    /// Extra cutoff right at the pluck (Hz).
    pub pluck_hz: f32,
    /// How fast the brightness closes (s).
    pub close_s: f32,
    /// Compressor ratio, threshold below the take's peak level (dB), release (s).
    pub ratio: f32,
    pub thresh_db: f32,
    pub release_s: f32,
    /// Apply the measured fixed EQ.
    pub eq: bool,
    /// Boost of the bass fundamental by a filter that follows the pitch (dB). A guitar pickup
    /// hears little of the string's fundamental; a bass is mostly fundamental and second harmonic.
    pub fund_db: f32,
    /// Pluck envelope: share of the level that dies away after each pluck, and how fast (s). A
    /// bass note drops about 13 dB in its first 100 ms and then rings; an electric guitar
    /// sustains flatter, and slowing it down keeps that flat envelope.
    pub punch: f32,
    pub punch_s: f32,
}

impl Default for Shape {
    fn default() -> Self {
        Shape { base_hz: 1000.0, pluck_hz: 2000.0, close_s: 0.12, ratio: 1.0, thresh_db: -12.0, release_s: 0.12, eq: true, fund_db: 9.0, punch: 0.65, punch_s: 0.08 }
    }
}

/// Third-octave centres (Hz) and gains (dB) moving the shifted guitar's long-term spectrum toward
/// the sampled bass playing the same notes. Measured by `bass-eval calibrate` over the test
/// lines; smoothed and limited to +-9 dB.
pub const EQ: [(f32, f32); 20] = [(40.0, -2.2), (50.0, -2.2), (80.0, 1.5), (100.0, 1.5), (125.0, 3.8), (160.0, 6.0), (200.0, 4.5), (250.0, 3.0), (400.0, -2.2), (500.0, -3.8), (630.0, -4.5), (800.0, -1.5), (1000.0, -5.2), (1250.0, -6.8), (1600.0, -4.5), (2000.0, -4.5), (2500.0, -1.5), (3150.0, 1.5), (4000.0, 7.5), (5000.0, 9.0)];

/// Topology-preserving state-variable low-pass with a cutoff that may change every sample.
struct Svf {
    ic1: f32,
    ic2: f32,
}

impl Svf {
    fn lp(&mut self, x: f32, sr: f32, fc: f32, q: f32) -> f32 {
        let g = (PI * fc.min(0.45 * sr) / sr).tan();
        let k = 1.0 / q;
        let a1 = 1.0 / (1.0 + g * (g + k));
        let a2 = g * a1;
        let a3 = g * a2;
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        v2
    }
}

/// Shapes an octave-down signal into a bass. `onsets` are pluck times in seconds; `track` is the
/// guitar's pitch track (the bass fundamental is half its f0), used for the fundamental boost.
pub fn shape(x: &[f32], sr: u32, onsets: &[f64], track: Option<&analyze::notes::PitchTrack>, s: &Shape) -> Vec<f32> {
    let srf = sr as f32;
    let boosted;
    let x = match track {
        Some(tr) if s.fund_db.abs() > 0.01 => {
            boosted = fundamental_boost(x, sr, tr, s.fund_db);
            &boosted[..]
        }
        _ => x,
    };
    let mut hp1 = Biquad::highpass(srf, 32.0, 0.7);
    let mut hp2 = Biquad::highpass(srf, 32.0, 0.7);
    let mut svf1 = Svf { ic1: 0.0, ic2: 0.0 };
    let mut svf2 = Svf { ic1: 0.0, ic2: 0.0 };
    let mut ons: Vec<usize> = onsets.iter().map(|&t| (t * sr as f64).max(0.0) as usize).collect();
    ons.sort();
    let mut oi = 0usize;
    let mut since = f32::INFINITY;
    let close = (-1.0 / (s.close_s * srf)).exp();
    let mut bright = 0.0f32;
    let pdec = (-1.0 / (s.punch_s.max(1e-3) * srf)).exp();
    let mut pk = 0.0f32;
    let mut y: Vec<f32> = Vec::with_capacity(x.len());
    for (k, &v) in x.iter().enumerate() {
        while oi < ons.len() && ons[oi] <= k {
            bright = 1.0;
            pk = 1.0;
            since = 0.0;
            oi += 1;
        }
        let _ = since;
        bright *= close;
        pk *= pdec;
        let v = v * ((1.0 - s.punch) + s.punch * pk);
        let fc = s.base_hz + s.pluck_hz * bright;
        let z = hp2.tick(hp1.tick(v));
        y.push(svf2.lp(svf1.lp(z, srf, fc, 0.6), srf, fc * 1.3, 0.75));
    }
    // fixed EQ: weight, growl, measured third-octave correction
    let mut eqs: Vec<Biquad> = vec![Biquad::low_shelf(srf, 110.0, 3.0), Biquad::peak(srf, 800.0, 1.0, 2.0)];
    if s.eq {
        for &(f, g) in EQ.iter() {
            eqs.push(Biquad::peak(srf, f, 4.3, g));
        }
    }
    for v in y.iter_mut() {
        let mut z = *v;
        for b in eqs.iter_mut() {
            z = b.tick(z);
        }
        *v = z;
    }
    compress(&mut y, sr, s);
    y
}

/// A peak filter that sits on the bass fundamental (half the guitar's f0), retuned every 32
/// samples and held through unvoiced gaps.
pub fn fundamental_boost(x: &[f32], sr: u32, tr: &analyze::notes::PitchTrack, gain_db: f32) -> Vec<f32> {
    let srf = sr as f32;
    let t0 = tr.times.first().copied().unwrap_or(0.0);
    let hop = tr.hop_s.max(1e-4);
    let mut f = 0.0f32;
    let mut bq = Biquad::default();
    let mut started = false;
    let mut out = Vec::with_capacity(x.len());
    for (k, &v) in x.iter().enumerate() {
        if k % 32 == 0 {
            let i = (((k as f64 / sr as f64) - t0) / hop).round().max(0.0) as usize;
            let g = tr.f0.get(i.min(tr.f0.len().saturating_sub(1))).copied().unwrap_or(0.0);
            if g > 0.0 {
                let target = 0.5 * g;
                // glide rather than jump, so the filter does not click
                f = if f > 0.0 { f + 0.5 * (target - f) } else { target };
                bq.retune(Biquad::peak(srf, f, 1.4, gain_db));
                started = true;
            }
        }
        out.push(if started { bq.tick(v) } else { v });
    }
    out
}

/// Feed-forward compressor with a smoothed peak detector; threshold relative to the take's peak.
pub fn compress(y: &mut [f32], sr: u32, s: &Shape) {
    let srf = sr as f32;
    let pk = y.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-9);
    let th = pk * 10f32.powf(s.thresh_db / 20.0);
    let att = (-1.0 / (0.004 * srf)).exp();
    let rel = (-1.0 / (s.release_s * srf)).exp();
    let mut env = 0.0f32;
    for v in y.iter_mut() {
        let a = v.abs();
        env = if a > env { att * env + (1.0 - att) * a } else { rel * env + (1.0 - rel) * a };
        let g = if env > th { (env / th).powf(1.0 / s.ratio - 1.0) } else { 1.0 };
        *v *= g;
    }
}
