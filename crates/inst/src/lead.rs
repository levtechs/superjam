//! A singing lead for melodies: one voice of band-limited saw and pulse with
//! a touch of breath, through a low-pass that opens with each note, delayed
//! vibrato, and a glide when one note runs into the next.

use crate::util::{Biquad, Rng, Svf, add_mono, humanize, stem};
use crate::{Instrument, Note, midi_hz};

pub struct Lead;

#[inline]
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt {
        let x = t / dt;
        x + x - x * x - 1.0
    } else if t > 1.0 - dt {
        let x = (t - 1.0) / dt;
        x * x + x + x + 1.0
    } else {
        0.0
    }
}

impl Instrument for Lead {
    fn name(&self) -> &str {
        "lead"
    }
    fn range(&self) -> (u8, u8) {
        (48, 96)
    }
    fn render(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64) -> kit::Stem {
        let r = rate as f32;
        let len = (total_s * rate as f64).round() as usize;
        let mut rng = Rng::new(seed ^ 0x1EAD_0001);
        let notes = humanize(notes, 0.006, 5.0, &mut rng);
        let mut out = vec![0.0f32; len];
        // Phrases: runs of notes that touch (gap under 30 ms) are sung legato.
        let mut i = 0;
        while i < notes.len() {
            let mut j = i + 1;
            while j < notes.len() && notes[j].start_s - (notes[j - 1].start_s + notes[j - 1].dur_s) < 0.03 {
                j += 1;
            }
            let phrase = &notes[i..j];
            let start = (phrase[0].start_s * rate as f64).round() as usize;
            let last = phrase[phrase.len() - 1];
            let end_s = last.start_s + last.dur_s;
            let rel = 0.18f32;
            let stop = (((end_s as f32) + rel) * r) as usize;
            let (lo, hi) = self.range();
            let mut ph = 0.0f32;
            let mut ph2 = 0.37f32;
            let mut vib_ph = rng.f() as f32;
            let vib_rate = 5.2 + 0.6 * rng.f() as f32;
            let mut pitch = phrase[0].key.clamp(lo, hi) as f32;
            let mut filt = Svf::default();
            let mut noise_lp = Biquad::lowpass(r, 2500.0, 0.7);
            let mut k = 0usize;
            let mut note_t0 = phrase[0].start_s as f32;
            let mut vel = phrase[0].vel as f32 / 127.0;
            let mut cur_vel = vel;
            for n in start..stop.min(len) {
                let t = n as f32 / r;
                while k + 1 < phrase.len() && t >= phrase[k + 1].start_s as f32 {
                    k += 1;
                    note_t0 = phrase[k].start_s as f32;
                    vel = phrase[k].vel as f32 / 127.0;
                }
                let target = phrase[k].key.clamp(lo, hi) as f32;
                // Glide: about 35 ms to reach a new note.
                pitch += (target - pitch) * (1.0 - (-1.0 / (0.012 * r)).exp());
                cur_vel += (vel - cur_vel) * 0.002;
                let nt = t - note_t0;
                let vib_depth = 0.22 * ((nt - 0.25) / 0.4).clamp(0.0, 1.0);
                vib_ph = (vib_ph + vib_rate / r).fract();
                let p = pitch + vib_depth * (vib_ph * std::f32::consts::TAU).sin() + 0.04 * (nt * 1.3 + k as f32).sin();
                let f = midi_hz(p as f64) as f32;
                let dt = f / r;
                ph = (ph + dt).fract();
                ph2 = (ph2 + dt * 1.003).fract();
                let saw = 2.0 * ph - 1.0 - blep(ph, dt);
                let pw = 0.42;
                let p2 = (ph2 + 1.0 - pw).fract();
                let pulse = (if ph2 < pw { 1.0 } else { -1.0 }) + blep(ph2, dt) - blep(p2, dt);
                let breath = noise_lp.run(rng.s()) * 0.06;
                let x = 0.6 * saw + 0.35 * pulse + breath;
                let fc = f * (2.0 + 4.0 * cur_vel) + 1800.0 * cur_vel * (-nt / 0.25).exp() + 400.0;
                let y = filt.lowpass(x, fc.min(12000.0), 1.1, r);
                let attack = ((t - phrase[0].start_s as f32) / 0.02).clamp(0.0, 1.0);
                let release = if t > end_s as f32 { (-(t - end_s as f32) / (rel * 0.3)).exp() } else { 1.0 };
                out[n] += y * attack * release * (0.3 + 0.7 * cur_vel) * 0.25;
            }
            i = j;
        }
        let mut st = stem(len);
        add_mono(&mut st, 0, &out, 1.0, 0.0);
        st
    }
}
