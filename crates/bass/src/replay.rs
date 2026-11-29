//! Way 3: the notes read from the take, played on the sampled bass.
//!
//! Timing, loudness and lengths come from the player. A slide is one pluck whose pitch then
//! glides: the first note is rendered for the whole chain and read back at a varying speed, so
//! the slide keeps the single attack and the decay of a real slide. Dead notes are short, soft
//! notes (the sample set has no muted plucks).

use crate::read::ReadNote;
use inst::{Instrument, Note};
use kit::Stem;

/// Longest glide into a slid note (s).
const GLIDE_S: f64 = 0.08;

/// The bass key for a guitar note: an octave down, folded into the instrument's range.
pub fn bass_key(midi: u8, range: (u8, u8)) -> u8 {
    let mut k = midi as i32 - 12;
    while k < range.0 as i32 {
        k += 12;
    }
    while k > range.1 as i32 {
        k -= 12;
    }
    k.clamp(0, 127) as u8
}

pub fn render(inst: &dyn Instrument, notes: &[ReadNote], rate: u32, total_s: f64, seed: u64) -> Stem {
    let range = inst.range();
    let n = (total_s * rate as f64) as usize;
    let mut out = Stem { l: vec![0.0; n], r: vec![0.0; n] };
    // plain notes in one batch; each slide chain on its own
    let mut plain = vec![];
    let mut i = 0;
    while i < notes.len() {
        let mut j = i + 1;
        while j < notes.len() && notes[j].slid {
            j += 1;
        }
        let a = notes[i];
        let key = bass_key(a.midi, range);
        if j == i + 1 {
            let (dur, vel) = if a.dead { (0.035, (a.vel as f32 * 0.7) as u8) } else { (a.dur_s, a.vel) };
            plain.push(Note { start_s: a.start_s, dur_s: dur, key, vel: vel.max(1) });
        } else {
            let chain = &notes[i..j];
            let end = chain.last().map(|c| c.start_s + c.dur_s).unwrap_or(a.start_s + a.dur_s);
            let one = [Note { start_s: 0.0, dur_s: end - a.start_s, key, vel: a.vel.max(1) }];
            let len_s = end - a.start_s + 1.5;
            let st = inst.render(&one, rate, len_s * 1.6, seed.wrapping_add(i as u64));
            // pitch curve in semitones from the first key, per output sample
            let bends: Vec<(f64, f64, f64)> = chain
                .iter()
                .skip(1)
                .enumerate()
                .map(|(k, c)| {
                    let prev = chain[k];
                    let glide = GLIDE_S.min(0.5 * prev.dur_s).max(0.02);
                    (c.start_s - a.start_s - glide, glide, bass_key(c.midi, range) as f64 - key as f64)
                })
                .collect();
            let semis = |t: f64| {
                let mut cur = 0.0;
                for &(t0, g, s) in &bends {
                    if t >= t0 + g {
                        cur = s;
                    } else if t > t0 {
                        cur += (s - cur) * (t - t0) / g;
                        break;
                    } else {
                        break;
                    }
                }
                cur
            };
            let s0 = (a.start_s * rate as f64) as usize;
            let mut pos = 0.0f64;
            let frames = ((len_s * rate as f64) as usize).min(n.saturating_sub(s0));
            for k in 0..frames {
                if pos as usize + 3 >= st.l.len() {
                    break;
                }
                out.l[s0 + k] += kit::hermite(&st.l, pos);
                out.r[s0 + k] += kit::hermite(&st.r, pos);
                pos += 2f64.powf(semis(k as f64 / rate as f64) / 12.0);
            }
        }
        i = j;
    }
    let st = inst.render(&plain, rate, total_s, seed);
    for k in 0..n.min(st.l.len()) {
        out.l[k] += st.l[k];
        out.r[k] += st.r[k];
    }
    out
}
