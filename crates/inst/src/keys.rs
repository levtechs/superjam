//! Electric piano: two-operator FM for the tone bar and hammer, plus a short
//! high tine. Harder notes bark (more modulation); low notes ring longer.

use crate::util::{Biquad, Rng, add_mono, humanize, stem};
use crate::{Instrument, Note, midi_hz};

pub struct Keys;

impl Instrument for Keys {
    fn name(&self) -> &str {
        "keys"
    }
    fn range(&self) -> (u8, u8) {
        (28, 103)
    }
    fn render(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64) -> kit::Stem {
        let r = rate as f32;
        let len = (total_s * rate as f64).round() as usize;
        let mut rng = Rng::new(seed ^ 0x4B45_5953);
        let notes = humanize(notes, 0.004, 5.0, &mut rng);
        let mut st = stem(len);
        let tau = std::f32::consts::TAU;
        let mut buf: Vec<f32> = Vec::new();
        for n in &notes {
            let (lo, hi) = self.range();
            let key = n.key.clamp(lo, hi);
            let f = midi_hz(key as f64) as f32;
            let v = n.vel as f32 / 127.0;
            let start = (n.start_s * rate as f64).round() as usize;
            if start >= len {
                continue;
            }
            let hold = n.dur_s as f32;
            let decay = 2.2 * (220.0 / f).powf(0.45);
            let rel = 0.14 + 0.1 * (220.0 / f).min(2.0);
            let total = ((hold + rel * 1.2).min(hold + 8.0) * r) as usize;
            buf.clear();
            buf.resize(total, 0.0);
            // Each note slightly detuned (a real instrument is never perfectly in tune).
            let det = 1.0 + 0.0006 * rng.s();
            let fc = f * det;
            let index0 = 0.6 + 2.6 * v * v;
            let tine_on = 7.03 * fc < r * 0.45;
            let ph0 = rng.f() as f32 * tau;
            for (i, o) in buf.iter_mut().enumerate() {
                let t = i as f32 / r;
                let index = index0 * (-t / (0.25 + 0.2 * (1.0 - v))).exp() + 0.25 + 0.3 * v;
                let m = (tau * fc * t + ph0).sin();
                let body = (tau * fc * t + index * m).sin();
                let tine = if tine_on { 0.16 * v * (tau * 7.03 * fc * t).sin() * (-t / 0.05).exp() } else { 0.0 };
                let mut env = (1.0 - (-t / 0.0015).exp()) * ((-t / decay).exp() * 0.85 + 0.15 * (-t / (decay * 3.0)).exp());
                if t > hold {
                    env *= (-(t - hold) / (rel * 0.3)).exp();
                }
                *o = (body + tine) * env;
            }
            // Low notes sit a little left, high notes a little right.
            let pan = ((key as f32 - 64.0) / 40.0).clamp(-0.5, 0.5);
            add_mono(&mut st, start, &buf, 0.16 * (0.25 + 0.75 * v), pan);
        }
        let mut hl = Biquad::highpass(r, 40.0, 0.7);
        let mut hr = Biquad::highpass(r, 40.0, 0.7);
        hl.process(&mut st.l);
        hr.process(&mut st.r);
        st
    }
}
