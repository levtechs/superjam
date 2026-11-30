//! Clean electric guitar: extended Karplus-Strong strings through a pickup
//! resonance. Notes that start within a few milliseconds of each other are a
//! strum: the strings are staggered from low to high (down stroke) or high to
//! low (up stroke). Strokes alternate as the strumming hand keeps moving; a
//! chord the caller already staggered keeps its own order.

use crate::util::{Biquad, Rng, add_mono, humanize, stem};
use crate::{Instrument, Note, midi_hz};

pub struct Guitar;

/// One plucked string: a noise burst shaped by pick position, circulating in a
/// damped delay line. `hold_s` rings at the string's own decay, then the fret
/// hand damps it.
pub fn pluck(freq: f32, hold_s: f32, vel: f32, pick_pos: f32, rate: f32, rng: &mut Rng) -> Vec<f32> {
    pluck_with(freq, hold_s, vel, pick_pos, rate, rng, 0.0, 1.0)
}

/// `pluck` with a brightness (0 = electric guitar, up to about 0.3 brighter
/// strings) and a ring time factor.
#[allow(clippy::too_many_arguments)]
pub fn pluck_with(freq: f32, hold_s: f32, vel: f32, pick_pos: f32, rate: f32, rng: &mut Rng, bright: f32, ring: f32) -> Vec<f32> {
    // Loss in the loop: a gentle low-pass, so the upper harmonics fade only a
    // little faster than the fundamental, as on a real string (measured against
    // GuitarSet steel and FreePats recordings: brightness falls by a factor of
    // 1 to 1.5 over the first second, not 3 to 6).
    let a = (0.93 + 0.05 * vel + 0.3 * bright).clamp(0.5, 0.997);
    // Real strings lose 6 to 25 dB a second, low to high.
    let t60 = ring * 7.5 * (110.0 / freq).powf(0.6);
    // Loop delay: whole samples, then an all-pass for the fraction. (A linear
    // interpolation there would be a low-pass on every trip round the loop and
    // dull the string in a fraction of a second.)
    let d = (rate / freq - (1.0 - a) / a).max(2.2);
    let len = ((d - 0.1).floor() as usize).max(2);
    let frac = d - len as f32;
    let ap_c = (1.0 - frac) / (1.0 + frac);
    let mut buf = vec![0.0f32; len];
    let period = ((rate / freq) as usize).max(2);
    // The string pulled aside at the pick: a triangle peaking there, which gives
    // the strong fundamental and the pick-position notches of a real pluck, plus
    // a little noise for the pick scraping the string.
    let pick = ((period as f32) * pick_pos).round().clamp(1.0, period as f32 - 1.0) as usize;
    let mut exc: Vec<f32> = (0..period)
        .map(|i| if i < pick { i as f32 / pick as f32 } else { (period - i) as f32 / (period - pick) as f32 })
        .collect();
    let mean = exc.iter().sum::<f32>() / period as f32;
    let scrape = 0.12 + 0.18 * vel;
    for e in exc.iter_mut() {
        *e = *e - mean + scrape * rng.s();
    }
    // Softer strokes are rounder: the pick (or finger) is smoothed by more.
    let c = 0.18 + 0.6 * vel + bright;
    let c = c.clamp(0.05, 1.0);
    let mut lp = 0.0f32;
    for e in exc.iter_mut() {
        lp += c * (*e - lp);
        *e = lp * vel * 0.9;
    }
    let hold = (hold_s * rate) as usize;
    let total = hold + (0.09 * rate) as usize;
    let g_hold = 10f32.powf(-3.0 / (t60 * freq));
    let g_rel = 10f32.powf(-3.0 / (0.04 * freq));
    let mut out = vec![0.0f32; total];
    let mut w = 0usize;
    let mut loop_lp = 0.0f32;
    let (mut ap_x, mut ap_y) = (0.0f32, 0.0f32);
    for (n, o) in out.iter_mut().enumerate() {
        let s = buf[w];
        let y = ap_c * s + ap_x - ap_c * ap_y;
        ap_x = s;
        ap_y = y;
        loop_lp += a * (y - loop_lp);
        let g = if n < hold { g_hold } else { g_rel };
        let e = if n < exc.len() { exc[n] } else { 0.0 };
        buf[w] = e + loop_lp * g;
        *o = buf[w];
        w = (w + 1) % len;
    }
    out
}

/// Splits notes into gestures: notes starting within 60 ms form one gesture
/// when there are at least two of them.
fn gestures(notes: &[Note]) -> Vec<Vec<Note>> {
    let mut out: Vec<Vec<Note>> = Vec::new();
    for n in notes {
        if let Some(g) = out.last_mut() {
            if n.start_s - g[0].start_s < 0.06 {
                g.push(*n);
                continue;
            }
        }
        out.push(vec![*n]);
    }
    out
}

impl Instrument for Guitar {
    fn name(&self) -> &str {
        "guitar"
    }
    fn range(&self) -> (u8, u8) {
        (40, 88)
    }
    fn render(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64) -> kit::Stem {
        let r = rate as f32;
        let len = (total_s * rate as f64).round() as usize;
        let mut mono = strum(notes, rate, total_s, seed, self.range(), &|f, hold, v, pick, rng| pluck(f, hold, v, pick, r, rng));
        // Pickup and cable: a resonant roll-off near 4 kHz and a little low cut.
        let mut lp = Biquad::lowpass(r, 4200.0, 1.6);
        let mut hp = Biquad::highpass(r, 70.0, 0.7);
        lp.process(&mut mono);
        hp.process(&mut mono);
        let mut st = stem(len);
        add_mono(&mut st, 0, &mono, 0.5, 0.0);
        st
    }
}

/// The strummed notes as one mono line: gestures found, strokes alternated,
/// each string made by `voice(freq, hold_s, vel 0..1, pick_pos, rng)`.
pub(crate) fn strum(notes: &[Note], rate: u32, total_s: f64, seed: u64, range: (u8, u8), voice: &dyn Fn(f32, f32, f32, f32, &mut Rng) -> Vec<f32>) -> Vec<f32> {
        let len = (total_s * rate as f64).round() as usize;
        let mut rng = Rng::new(seed ^ 0x6017_A800);
        let mut sorted: Vec<Note> = notes.iter().copied().filter(|n| n.dur_s > 0.0).collect();
        sorted.sort_by(|a, b| a.start_s.partial_cmp(&b.start_s).unwrap().then(a.key.cmp(&b.key)));
        let mut mono = vec![0.0f32; len];
        let mut down = true;
        let mut last_t = f64::NEG_INFINITY;
        for g in gestures(&sorted) {
            let mut g = g;
            let t0 = g.iter().map(|n| n.start_s).fold(f64::INFINITY, f64::min);
            let spread = g.iter().map(|n| n.start_s).fold(f64::NEG_INFINITY, f64::max) - t0;
            if g.len() >= 2 && spread < 0.003 {
                // Simultaneous: strum it. The hand keeps moving, so strokes
                // alternate when chords come quickly; a long gap resets to down.
                if t0 - last_t > 0.45 {
                    down = true;
                }
                g.sort_by_key(|n| n.key);
                if !down {
                    g.reverse();
                }
                let vel = g.iter().map(|n| n.vel as f64).sum::<f64>() / g.len() as f64 / 127.0;
                // A harder stroke is faster: 30 ms at loud, 50 ms soft, for six strings.
                let step = (0.010 - 0.004 * vel) * (1.0 + 0.25 * rng.s() as f64);
                let n_str = g.len();
                for (i, n) in g.iter_mut().enumerate() {
                    n.start_s = t0 + i as f64 * step * (6.0 / n_str.max(2) as f64).min(1.5);
                    // Up strokes catch the high strings harder and the low ones less.
                    let shade = if down { 1.0 - 0.15 * (i as f64 / n_str as f64) } else { 1.0 - 0.35 * (i as f64 / n_str as f64) };
                    n.vel = (n.vel as f64 * shade).round().clamp(1.0, 127.0) as u8;
                }
                down = !down;
            }
            last_t = t0;
            let g = humanize(&g, 0.0, 3.0, &mut rng);
            // The whole gesture moves in time together.
            let shift = (rng.gauss() * 0.004).clamp(-0.012, 0.012);
            for n in &g {
                let (lo, hi) = range;
                let key = n.key.clamp(lo, hi);
                let start = ((n.start_s + shift).max(0.0) * rate as f64).round() as usize;
                if start >= len {
                    continue;
                }
                let v = n.vel as f32 / 127.0;
                let pick_pos = 0.13 + 0.08 * rng.f() as f32;
                let s = voice(midi_hz(key as f64) as f32 * (1.0 + 0.0008 * rng.s()), n.dur_s as f32, v, pick_pos, &mut rng);
                let end = (start + s.len()).min(len);
                for (o, x) in mono[start..end].iter_mut().zip(&s) {
                    *o += x;
                }
            }
        }
        mono
}
