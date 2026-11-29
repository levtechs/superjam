//! A trumpet (and a softer flugelhorn), synthesised, plus the horn voice the
//! saxophone shares.
//!
//! The source is a sum of harmonics, never more than the rate allows, so it
//! cannot alias. A real horn's lips (or reed) are a non-linearity whose output
//! grows richer as it is blown harder: the upper harmonics rise faster than
//! the fundamental. That is modelled directly: each harmonic falls off by a
//! factor that depends on how hard the note is blown at that instant, so soft
//! notes are dark and round, loud ones brassy, and every attack starts dark and
//! blooms (the upper harmonics build up a little later than the lower ones, as
//! on a real horn). A body curve shapes it (the trumpet's bell, the sax's bore
//! and its low-mid body). Around it: breath noise at the start, a small pitch
//! scoop up into each note, delayed vibrato on long notes, a fall-off at the
//! end of short detached notes, and a slur (no restart) when notes touch.
//! Monophonic: when notes start together the top one is played.

use crate::util::{Biquad, Rng, add_mono, humanize, stem};
use crate::{Instrument, Note, midi_hz};

/// How a horn behaves. The trumpet, flugelhorn, tenor and alto sax are four
/// settings of one voice.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Spec {
    pub name: &'static str,
    pub range: (u8, u8),
    pub seed_salt: u64,
    /// Harmonic fall-off per harmonic (`exp(-k)`) when blown softly and when blown hard.
    pub k_soft: f32,
    pub k_loud: f32,
    /// How much loudness opens the tone (1 = fully, the flugelhorn less).
    pub bright: f32,
    /// Body: (centre Hz, width in octaves, gain) bumps added to a flat response.
    pub body: [(f32, f32, f32); 2],
    /// Upper roll-off (Hz) when soft and when loud, and its steepness.
    pub roll_soft: f32,
    pub roll_loud: f32,
    pub roll_pow: i32,
    /// Below this the fundamental and low harmonics radiate less (the bell), 0 for none.
    pub bell_hz: f32,
    /// Attack (s), release (s), time for the top harmonics to bloom (s).
    pub attack: f32,
    pub release: f32,
    pub bloom: f32,
    /// Scoop into a note (semitones, at most) and how fast it settles (s).
    pub scoop: f32,
    pub scoop_tau: f32,
    /// Fall-off at the end of short detached notes (semitones, at most).
    pub fall: f32,
    /// Vibrato depth (semitones), rate (Hz), delay and ramp (s).
    pub vib_depth: f32,
    pub vib_rate: f32,
    pub vib_delay: f32,
    pub vib_ramp: f32,
    /// Breath: steady level, extra at each onset, band (Hz) and how much rides on the tone.
    pub breath: f32,
    pub breath_onset: f32,
    pub breath_hz: (f32, f32),
    /// Breath that lingers after a note ends (the sax's air between notes).
    pub breath_tail: f32,
    /// Growl (roughness) on loud notes, 0 for none.
    pub growl: f32,
    /// Slur time between touching notes (s).
    pub slur: f32,
    pub gain: f32,
}

pub(crate) const TRUMPET: Spec = Spec {
    name: "trumpet",
    range: (52, 86), // E3..D6
    seed_salt: 0x7A0_3E7,
    k_soft: 0.95,
    k_loud: 0.13,
    bright: 1.0,
    body: [(1250.0, 1.1, 1.2), (2900.0, 0.8, 0.5)],
    roll_soft: 2600.0,
    roll_loud: 9000.0,
    roll_pow: 3,
    bell_hz: 500.0,
    attack: 0.022,
    release: 0.07,
    bloom: 0.035,
    scoop: 0.7,
    scoop_tau: 0.022,
    fall: 0.9,
    vib_depth: 0.16,
    vib_rate: 5.6,
    vib_delay: 0.35,
    vib_ramp: 0.45,
    breath: 0.006,
    breath_onset: 0.10,
    breath_hz: (2200.0, 6500.0),
    breath_tail: 0.0,
    growl: 0.0,
    slur: 0.010,
    gain: 0.24,
};

pub(crate) const FLUGELHORN: Spec = Spec {
    name: "flugelhorn",
    k_soft: 1.4,
    k_loud: 0.32,
    bright: 0.85,
    body: [(900.0, 1.2, 0.9), (2400.0, 0.8, 0.15)],
    roll_soft: 1900.0,
    roll_loud: 4800.0,
    bell_hz: 300.0,
    attack: 0.032,
    release: 0.10,
    bloom: 0.05,
    scoop: 0.5,
    fall: 0.6,
    breath: 0.006,
    breath_onset: 0.12,
    breath_hz: (1500.0, 4500.0),
    gain: 0.29,
    ..TRUMPET
};

pub struct Trumpet {
    pub(crate) spec: Spec,
}

impl Trumpet {
    pub fn trumpet() -> Self {
        Trumpet { spec: TRUMPET }
    }
    /// Softer and darker, the same range.
    pub fn flugelhorn() -> Self {
        Trumpet { spec: FLUGELHORN }
    }
}

impl Instrument for Trumpet {
    fn name(&self) -> &str {
        self.spec.name
    }
    fn range(&self) -> (u8, u8) {
        self.spec.range
    }
    fn render(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64) -> kit::Stem {
        render(&self.spec, notes, rate, total_s, seed)
    }
}

const MAX_H: usize = 48;

/// Keeps the top note of notes that start together (a horn plays one at a time)
/// and cuts each note where the next begins.
fn monophonic(notes: Vec<Note>) -> Vec<Note> {
    let mut v: Vec<Note> = Vec::with_capacity(notes.len());
    for n in notes {
        match v.last_mut() {
            Some(l) if (n.start_s - l.start_s).abs() < 0.03 => {
                if n.key > l.key {
                    let start = l.start_s;
                    *l = n;
                    l.start_s = start;
                }
            }
            _ => v.push(n),
        }
    }
    for i in 0..v.len().saturating_sub(1) {
        let next = v[i + 1].start_s;
        if v[i].start_s + v[i].dur_s > next {
            v[i].dur_s = (next - v[i].start_s).max(0.01);
        }
    }
    v
}

/// Harmonic amplitudes for fundamental `f` blown at `b` (0..1), normalised to
/// unit power, then scaled by `level`.
fn harmonics(s: &Spec, f: f32, b: f32, level: f32, rate: f32, out: &mut [f32; MAX_H]) -> usize {
    let top = (0.45 * rate).min(16000.0);
    let n = ((top / f) as usize).clamp(1, MAX_H);
    let k = s.k_soft + (s.k_loud - s.k_soft) * b;
    let roll = s.roll_soft + (s.roll_loud - s.roll_soft) * b;
    let mut pow = 0.0f32;
    for h in 0..n {
        let fh = f * (h + 1) as f32;
        let mut a = (-k * h as f32).exp();
        let mut body = 1.0;
        for (c, w, g) in s.body {
            let d = (fh / c).log2() / w;
            body += g * (-d * d).exp();
        }
        a *= body;
        a /= 1.0 + (fh / roll).powi(s.roll_pow);
        if s.bell_hz > 0.0 {
            let x = fh / s.bell_hz;
            a *= x / (1.0 + x * x).sqrt() * 0.7 + 0.3;
        }
        // Fade harmonics out before the top so a glide cannot switch one on with a click.
        a *= ((top - fh) / (0.06 * rate)).clamp(0.0, 1.0);
        out[h] = a;
        pow += a * a;
    }
    let g = level / pow.max(1e-9).sqrt();
    for v in out[..n].iter_mut() {
        *v *= g;
    }
    for v in out[n..].iter_mut() {
        *v = 0.0;
    }
    n
}

pub(crate) fn render(s: &Spec, notes: &[Note], rate: u32, total_s: f64, seed: u64) -> kit::Stem {
    let r = rate as f32;
    let len = (total_s * rate as f64).round() as usize;
    let mut rng = Rng::new(seed ^ s.seed_salt);
    // Which notes touch is decided on the written notes, so the player's
    // timing spread cannot break a slur into two attacks.
    let mut written: Vec<Note> = notes.iter().copied().filter(|n| n.dur_s > 0.0 && n.start_s.is_finite() && n.dur_s.is_finite()).collect();
    written.sort_by(|a, b| a.start_s.partial_cmp(&b.start_s).unwrap().then(a.key.cmp(&b.key)));
    let written = monophonic(written);
    let tied: Vec<bool> = written.windows(2).map(|w| w[1].start_s - (w[0].start_s + w[0].dur_s) < 0.03).collect();
    let mut notes = humanize(&written, 0.008, 5.0, &mut rng);
    for i in 0..notes.len().saturating_sub(1) {
        let next = notes[i + 1].start_s;
        if tied[i] || notes[i].start_s + notes[i].dur_s > next {
            notes[i].dur_s = (next - notes[i].start_s).max(0.01);
        }
    }
    let mut out = vec![0.0f32; len];
    let (lo, hi) = s.range;
    let mut i = 0;
    while i < notes.len() {
        // A phrase: notes that touch (gap under 30 ms) are slurred.
        let mut j = i + 1;
        while j < notes.len() && notes[j].start_s - (notes[j - 1].start_s + notes[j - 1].dur_s) < 0.03 {
            j += 1;
        }
        let phrase = &notes[i..j];
        let start = (phrase[0].start_s.max(0.0) * rate as f64).round() as usize;
        let last = phrase[phrase.len() - 1];
        let end_s = (last.start_s + last.dur_s) as f32;
        let tail = s.release.max(s.breath_tail * 0.4) * 6.0;
        let stop = (((end_s + tail) * r) as usize).min(len);
        // A short last note, not tied to anything, falls off at its end.
        let fall = if last.dur_s < 0.32 { s.fall * (0.5 + 0.5 * rng.f() as f32) * (0.32 - last.dur_s as f32) / 0.24 } else { 0.0 };
        let fall = fall.clamp(0.0, s.fall);
        let vib_rate = s.vib_rate * (0.93 + 0.14 * rng.f() as f32);
        let mut vib_ph = rng.f() as f32;
        let mut ph = 0.0f64;
        let mut k = 0usize;
        let mut note_t0 = phrase[0].start_s as f32;
        let mut vel = phrase[0].vel as f32 / 127.0;
        let mut cur_vel = vel;
        let mut pitch = phrase[0].key.clamp(lo, hi) as f32;
        let mut scoop = s.scoop * (0.6 + 0.4 * rng.f() as f32) * (1.0 - 0.4 * vel);
        // Re-articulation when a touching note repeats the same key: a soft tongue dip.
        let mut dip_t0 = f32::NEG_INFINITY;
        let mut bp1 = Biquad::highpass(r, s.breath_hz.0, 0.7);
        let mut bp2 = Biquad::lowpass(r, s.breath_hz.1, 0.7);
        let mut growl_lp = Biquad::lowpass(r, 45.0, 0.7);
        let growl_rate = 28.0 + 8.0 * rng.f() as f32;
        let mut growl_ph = 0.0f32;
        let mut amps = [0.0f32; MAX_H];
        let mut next_amps = [0.0f32; MAX_H];
        let mut nh = 0usize;
        let mut nh_next = 0usize;
        let block = 32usize;
        let slur_c = 1.0 - (-1.0 / (s.slur.max(0.002) * r)).exp();
        let mut env = 0.0f32;
        let mut bloom = 0.0f32;
        for n in start..stop {
            let t = n as f32 / r;
            while k + 1 < phrase.len() && t >= phrase[k + 1].start_s as f32 {
                k += 1;
                let same = phrase[k].key == phrase[k - 1].key;
                note_t0 = phrase[k].start_s as f32;
                vel = phrase[k].vel as f32 / 127.0;
                if same {
                    dip_t0 = t;
                }
                // A small scoop on slurred notes too, smaller than on a fresh attack.
                scoop = s.scoop * 0.35 * (0.5 + 0.5 * rng.f() as f32) * (1.0 - 0.4 * vel);
            }
            let nt = t - note_t0;
            let target = phrase[k].key.clamp(lo, hi) as f32;
            pitch += (target - pitch) * slur_c;
            cur_vel += (vel - cur_vel) * (1.0 / (0.03 * r));
            // Amplitude: attack from the phrase start, a tongue dip on repeats, release at the end.
            let pt = t - phrase[0].start_s as f32;
            let want = if t > end_s { 0.0 } else { 1.0 };
            let tau = if want > env { s.attack * 0.45 } else { s.release * 0.35 };
            env += (want - env) * (1.0 / (tau * r)).min(1.0);
            let dt_dip = t - dip_t0;
            let dip = if (0.0..0.06).contains(&dt_dip) { 1.0 - 0.45 * (dt_dip * std::f32::consts::PI / 0.06).sin() } else { 1.0 };
            // Upper harmonics bloom a little after the attack.
            let bl_want = if pt < 0.0 { 0.0 } else { 1.0 };
            bloom += (bl_want - bloom) * (1.0 / (s.bloom * r));
            let vib = s.vib_depth * ((nt - s.vib_delay) / s.vib_ramp).clamp(0.0, 1.0) * (0.7 + 0.3 * cur_vel);
            vib_ph = (vib_ph + vib_rate / r).fract();
            let scoop_now = -scoop * (-nt / s.scoop_tau).exp();
            let fall_now = if t > end_s - 0.04 { -fall * ((t - (end_s - 0.04)) / (0.04 + s.release)).min(1.5) } else { 0.0 };
            let p = pitch + scoop_now + fall_now + vib * (vib_ph * std::f32::consts::TAU).sin() + 0.02 * (nt * 1.1 + k as f32).sin();
            let f = midi_hz(p as f64) as f32;
            let a_env = env * dip;
            let b = (cur_vel * s.bright * (0.35 + 0.65 * bloom) * (0.55 + 0.45 * a_env)).clamp(0.0, 1.0);
            let level = 0.15 + 0.85 * cur_vel.powf(1.4);
            let bi = (n - start) % block;
            if bi == 0 {
                let had = if n == start {
                    harmonics(s, f, b, level, r, &mut amps)
                } else {
                    amps = next_amps;
                    nh_next
                };
                nh_next = harmonics(s, f, b, level, r, &mut next_amps);
                nh = had.max(nh_next);
            }
            let w = bi as f32 / block as f32;
            ph = (ph + f as f64 / rate as f64).fract();
            let x = ph * std::f64::consts::TAU;
            let (sn, cs) = x.sin_cos();
            // sin(h x) by the Chebyshev recurrence.
            let (mut s0, mut s1) = (0.0f64, sn);
            let c2 = 2.0 * cs;
            let mut tone = 0.0f32;
            for h in 0..nh {
                let a = amps[h] + (next_amps[h] - amps[h]) * w;
                tone += a * s1 as f32;
                let s2 = c2 * s1 - s0;
                s0 = s1;
                s1 = s2;
            }
            // Growl: a rough flutter on hard-blown notes.
            if s.growl > 0.0 {
                growl_ph = (growl_ph + growl_rate / r).fract();
                let rough = 0.6 * (growl_ph * std::f32::consts::TAU).sin() + 2.5 * growl_lp.run(rng.s());
                let depth = s.growl * ((cur_vel - 0.65) / 0.3).clamp(0.0, 1.0);
                tone *= 1.0 + depth * rough.clamp(-1.0, 1.0);
            }
            // Breath: a burst at the onset, a little all along (riding on the tone), a tail after.
            let onset = (-pt.max(0.0) / 0.035).exp();
            let after = if t > end_s { s.breath_tail * (-(t - end_s) / 0.12).exp() } else { 0.0 };
            let noise = bp2.run(bp1.run(rng.s()));
            let ride = 0.6 + 0.4 * (tone / level.max(0.05)).clamp(-1.0, 1.0);
            let breath = noise * (s.breath_onset * onset * (0.5 + 0.5 * cur_vel) + s.breath * ride * a_env + after);
            out[n] += (tone * a_env + breath * level.powf(0.75)) * s.gain;
        }
        i = j;
    }
    let mut st = stem(len);
    add_mono(&mut st, 0, &out, 1.0, 0.0);
    st
}
