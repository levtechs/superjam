//! Acoustic guitar: the same plucked strings as the electric, brighter and
//! ringing longer, through a wooden body (the air resonance near 100 Hz, the
//! top plate near 200 Hz and a few higher modes) instead of a pickup, heard by
//! two microphones a little apart. Steel strings are bright; nylon strings
//! are rounder and softer at the attack.

use crate::guitar::{pluck_with, strum};
use crate::util::{Biquad, stem};
use crate::{Instrument, Note};

pub struct Acoustic {
    pub nylon: bool,
}

/// Body modes: (Hz, Q, dB). The right microphone hears them a little apart.
const STEEL: [(f32, f32, f32); 6] = [(98.0, 6.0, 9.0), (196.0, 5.0, 7.0), (390.0, 3.0, 3.0), (700.0, 2.5, -3.0), (2600.0, 1.2, 3.5), (5200.0, 1.0, 2.0)];
const NYLON: [(f32, f32, f32); 6] = [(102.0, 6.0, 9.0), (210.0, 5.0, 6.0), (410.0, 3.0, 3.0), (800.0, 2.0, -2.0), (2200.0, 1.2, 1.0), (4500.0, 1.0, -3.0)];

fn body(x: &[f32], rate: f32, modes: &[(f32, f32, f32)], detune: f32, top: f32) -> Vec<f32> {
    let mut y = x.to_vec();
    for &(f, q, db) in modes {
        Biquad::peak(rate, f * detune, q, db).process(&mut y);
    }
    Biquad::highpass(rate, 65.0, 0.7).process(&mut y);
    Biquad::lowpass(rate, top, 0.7).process(&mut y);
    y
}

impl Instrument for Acoustic {
    fn name(&self) -> &str {
        if self.nylon { "nylon-guitar" } else { "acoustic-guitar" }
    }
    fn range(&self) -> (u8, u8) {
        (40, 88)
    }
    fn render(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64) -> kit::Stem {
        let r = rate as f32;
        let len = (total_s * rate as f64).round() as usize;
        let (bright, ring, pick_shift) = if self.nylon { (-0.08, 1.15, 0.06) } else { (0.14, 1.3, 0.0) };
        let mono = strum(notes, rate, total_s, seed ^ 0xAC00, self.range(), &|f, hold, v, pick, rng| {
            pluck_with(f, hold, v, pick + pick_shift, r, rng, bright, ring)
        });
        let (modes, top) = if self.nylon { (&NYLON, 7000.0) } else { (&STEEL, 11000.0) };
        let l = body(&mono, r, modes, 1.0, top);
        let rr = body(&mono, r, modes, 1.035, top * 0.9);
        let mut st = stem(len);
        let g = if self.nylon { 0.42 } else { 0.24 };
        for i in 0..len.min(l.len()) {
            st.l[i] = g * (0.8 * l[i] + 0.2 * rr[i]);
            st.r[i] = g * (0.2 * l[i] + 0.8 * rr[i]);
        }
        st
    }
}
