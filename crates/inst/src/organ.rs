//! Drawbar organ: sine partials at 16', 8', 4', 2 2/3' and 2', a key click
//! and second-harmonic percussion on notes that start from silence.

use crate::util::{Biquad, Rng, add_mono, humanize, stem};
use crate::{Instrument, Note, midi_hz};

pub struct Organ;

/// (harmonic ratio, level): a rock setting, 16' 8' 4' 2 2/3' 2' with a touch of
/// 1 1/3' and 1' so chords cut through (without them nothing sounded above 2 kHz).
const BARS: [(f32, f32); 7] = [(0.5, 0.5), (1.0, 1.0), (2.0, 0.55), (3.0, 0.35), (4.0, 0.25), (6.0, 0.14), (8.0, 0.12)];

impl Instrument for Organ {
    fn name(&self) -> &str {
        "organ"
    }
    fn range(&self) -> (u8, u8) {
        (36, 96)
    }
    fn render(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64) -> kit::Stem {
        let r = rate as f32;
        let len = (total_s * rate as f64).round() as usize;
        let mut rng = Rng::new(seed ^ 0x0E64_A100);
        let notes = humanize(notes, 0.004, 0.0, &mut rng);
        let mut st = stem(len);
        let tau = std::f32::consts::TAU;
        let mut buf: Vec<f32> = Vec::new();
        // Percussion only fires when no other key is held (single-trigger).
        let mut held_until = f64::NEG_INFINITY;
        for n in &notes {
            let (lo, hi) = self.range();
            let key = n.key.clamp(lo, hi);
            let f = midi_hz(key as f64) as f32;
            let start = (n.start_s * rate as f64).round() as usize;
            if start >= len {
                continue;
            }
            let perc = n.start_s > held_until - 0.01;
            held_until = held_until.max(n.start_s + n.dur_s);
            let hold = (n.dur_s * rate as f64) as usize;
            let rel = (0.025 * r) as usize;
            buf.clear();
            buf.resize(hold + rel, 0.0);
            let phases: Vec<f32> = BARS.iter().map(|_| rng.f() as f32 * tau).collect();
            let click_len = (0.004 * r) as usize;
            let mut click_lp = Biquad::lowpass(r, 3000.0 + 2000.0 * rng.f() as f32, 0.7);
            for (i, o) in buf.iter_mut().enumerate() {
                let t = i as f32 / r;
                let mut y = 0.0;
                for (b, &(h, lvl)) in BARS.iter().enumerate() {
                    let fh = f * h;
                    if fh < r * 0.45 {
                        y += lvl * (tau * fh * t + phases[b]).sin();
                    }
                }
                if perc && 3.0 * f < r * 0.45 {
                    y += 0.5 * (tau * 3.0 * f * t).sin() * (-t / 0.2).exp();
                }
                let mut env = (t / 0.004).min(1.0);
                if i >= hold {
                    env *= 1.0 - (i - hold) as f32 / rel as f32;
                }
                let click = if i < click_len { click_lp.run(rng.s()) * 0.6 * (1.0 - i as f32 / click_len as f32) } else { 0.0 };
                *o = y * env + click;
            }
            add_mono(&mut st, start, &buf, 0.07, 0.0);
        }
        st
    }
}
