//! A soft voice-like lead: a glottal pulse (a rounded saw) and some breath
//! through three formant filters, sung on an "oo" that opens toward "ah" as a
//! note is held or sung harder. Delayed vibrato, a glide between touching
//! notes, a breathy onset. Monophonic, for melodies.

use crate::util::{Biquad, Rng, add_mono, humanize, stem};
use crate::{Instrument, Note, midi_hz};

pub struct Voice;

/// Formants (Hz, bandwidth Hz, gain) of "oo" and "ah".
/// The upper two are stronger than a textbook "oo" so the voice is not boxy
/// (with 0.35 and 0.08 it measured 20 dB more at 250-1000 Hz than at 2 kHz).
const OO: [(f32, f32, f32); 3] = [(320.0, 70.0, 1.0), (800.0, 90.0, 0.55), (2400.0, 160.0, 0.2)];
const AH: [(f32, f32, f32); 3] = [(720.0, 90.0, 1.0), (1150.0, 110.0, 0.6), (2600.0, 170.0, 0.3)];

impl Instrument for Voice {
    fn name(&self) -> &str {
        "voice"
    }
    fn range(&self) -> (u8, u8) {
        (48, 84)
    }
    fn render(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64) -> kit::Stem {
        let r = rate as f32;
        let len = (total_s * rate as f64).round() as usize;
        let mut rng = Rng::new(seed ^ 0x0F0C_A1);
        let notes = humanize(notes, 0.010, 4.0, &mut rng);
        let mut out = vec![0.0f32; len];
        let (lo, hi) = self.range();
        let mut i = 0;
        while i < notes.len() {
            let mut j = i + 1;
            while j < notes.len() && notes[j].start_s - (notes[j - 1].start_s + notes[j - 1].dur_s) < 0.03 {
                j += 1;
            }
            let phrase = &notes[i..j];
            let start = (phrase[0].start_s.max(0.0) * rate as f64).round() as usize;
            let last = phrase[phrase.len() - 1];
            let end_s = (last.start_s + last.dur_s) as f32;
            let rel = 0.22f32;
            let stop = ((end_s + rel) * r) as usize;
            let mut ph = 0.0f32;
            let mut vib_ph = rng.f() as f32;
            let vib_rate = 5.0 + 0.5 * rng.f() as f32;
            let mut pitch = phrase[0].key.clamp(lo, hi) as f32 - 0.3; // a slight scoop into the first note
            let mut k = 0usize;
            let mut note_t0 = phrase[0].start_s as f32;
            let mut vel = phrase[0].vel as f32 / 127.0;
            let mut cur_vel = vel * 0.6;
            let mut glottal = Biquad::lowpass(r, 2000.0, 0.6);
            let mut breath_hp = Biquad::highpass(r, 900.0, 0.7);
            let mut bank: Vec<Biquad> = OO.iter().map(|f| Biquad::bandpass(r, f.0, f.0 / f.1)).collect();
            let mut open = 0.0f32;
            for n in start..stop.min(len) {
                let t = n as f32 / r;
                while k + 1 < phrase.len() && t >= phrase[k + 1].start_s as f32 {
                    k += 1;
                    note_t0 = phrase[k].start_s as f32;
                    vel = phrase[k].vel as f32 / 127.0;
                }
                let target = phrase[k].key.clamp(lo, hi) as f32;
                pitch += (target - pitch) * (1.0 - (-1.0 / (0.02 * r)).exp());
                cur_vel += (vel - cur_vel) * 0.0015;
                let nt = t - note_t0;
                // The mouth opens with time held and with loudness.
                let want = (0.25 + 0.5 * cur_vel + 0.25 * (nt / 0.8).min(1.0)).min(1.0);
                open += (want - open) * 0.0008;
                if n % 64 == 0 {
                    for (b, (o, a)) in bank.iter_mut().zip(OO.iter().zip(AH.iter())) {
                        let f = o.0 + (a.0 - o.0) * open;
                        let bw = o.1 + (a.1 - o.1) * open;
                        let mut nb = Biquad::bandpass(r, f, f / bw);
                        nb.copy_state(b);
                        *b = nb;
                    }
                }
                let vib_depth = 0.25 * ((nt - 0.3) / 0.5).clamp(0.0, 1.0);
                vib_ph = (vib_ph + vib_rate / r).fract();
                let p = pitch + vib_depth * (vib_ph * std::f32::consts::TAU).sin() + 0.05 * (nt * 1.7 + k as f32).sin();
                let f = midi_hz(p as f64) as f32;
                ph = (ph + f / r).fract();
                // Rounded glottal pulse: a saw with a soft fall, low-passed.
                let src = glottal.run(2.0 * ph - 1.0 - 2.0 * (ph * ph * ph));
                let onset = (-(t - phrase[0].start_s as f32).max(0.0) / 0.08).exp();
                let breath = breath_hp.run(rng.s()) * (0.10 + 0.35 * onset);
                let x = src * (1.0 - 0.6 * onset) + breath;
                let mut y = 0.0;
                for (bq, (o, a)) in bank.iter_mut().zip(OO.iter().zip(AH.iter())) {
                    y += bq.run(x) * (o.2 + (a.2 - o.2) * open);
                }
                let attack = ((t - phrase[0].start_s as f32) / 0.06).clamp(0.0, 1.0);
                let release = if t > end_s { (-(t - end_s) / (rel * 0.35)).exp() } else { 1.0 };
                out[n] += y * attack * release * (0.35 + 0.65 * cur_vel) * 1.6;
            }
            i = j;
        }
        let mut st = stem(len);
        add_mono(&mut st, 0, &out, 1.0, 0.0);
        st
    }
}
