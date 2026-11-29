//! Simulated guitarist: plucked-string (Karplus-Strong) synthesis of notes and strummed chords at a
//! known tempo, with timing errors added in known amounts. Every render comes with its ground truth.

use crate::chords::{Quality, chord_label};
use crate::dsp::{Biquad, midi_to_hz};
use crate::key::{Key, Mode};
use serde::{Deserialize, Serialize};

/// Small deterministic RNG (xorshift64*), so test data is reproducible without a dependency.
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) | 1)
    }
    pub fn next_u64(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }
    pub fn uniform(&mut self) -> f64 {
        (self.next_u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn range(&mut self, a: f64, b: f64) -> f64 {
        a + (b - a) * self.uniform()
    }
    pub fn below(&mut self, n: usize) -> usize {
        (self.uniform() * n as f64) as usize % n.max(1)
    }
    pub fn normal(&mut self) -> f64 {
        let u1 = self.uniform().max(1e-12);
        let u2 = self.uniform();
        (-2.0 * u1.ln()).sqrt() * (2.0 * std::f64::consts::PI * u2).cos()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Strum {
    None,
    Down,
    Up,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Event {
    /// Position in beats from bar one.
    pub beat: f64,
    pub dur_beats: f64,
    pub midis: Vec<u8>,
    pub velocity: f32,
    pub strum: Strum,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Score {
    pub bpm: f64,
    pub beats_per_bar: u32,
    pub length_beats: f64,
    pub events: Vec<Event>,
    /// Chord label per beat ("N" where there is no chord, for single lines).
    pub chord_per_beat: Vec<String>,
    pub key: Key,
    pub style: String,
    pub single_line: bool,
}

/// Timing (and pitch) errors added to a performance, in known amounts.
#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Timing {
    /// Standard deviation of random per-event timing error, ms.
    pub random_ms: f64,
    /// Constant offset, ms (negative = ahead of the beat).
    pub bias_ms: f64,
    /// Tempo change over the whole piece as a fraction (+0.04 = rushes to 4% faster, -0.04 = drags).
    pub drift: f64,
    /// Probability that an event gets a wrong note.
    pub wrong_note_prob: f64,
    pub seed: u64,
}

impl Timing {
    pub fn tight(seed: u64) -> Self {
        Timing { random_ms: 0.0, bias_ms: 0.0, drift: 0.0, wrong_note_prob: 0.0, seed }
    }
    pub fn human(seed: u64, random_ms: f64) -> Self {
        Timing { random_ms, bias_ms: 0.0, drift: 0.0, wrong_note_prob: 0.0, seed }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TruthNote {
    pub start: f64,
    pub length: f64,
    pub midi: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Truth {
    /// Nominal tempo of the score.
    pub bpm: f64,
    /// Mean tempo actually played (differs from `bpm` when there is drift).
    pub played_bpm: f64,
    pub beats_per_bar: u32,
    /// Time of bar one as played.
    pub bar_one: f64,
    /// As-played time of every beat 0..length_beats (from the tempo curve, without random error).
    pub beat_times: Vec<f64>,
    /// As-played event onset times (first string of a strum).
    pub onsets: Vec<f64>,
    /// Beat position of each onset in the score.
    pub onset_beats: Vec<f64>,
    /// Steady-grid time of each onset (where it should have been at the nominal tempo).
    pub grid_onsets: Vec<f64>,
    pub key: Key,
    pub chord_per_beat: Vec<String>,
    pub notes: Vec<TruthNote>,
    /// Indices of events that were given a wrong note.
    pub wrong_notes: Vec<usize>,
    pub duration: f64,
    pub style: String,
    pub single_line: bool,
    pub timing: Timing,
}

/// One plucked string added into `out` starting at sample `start`.
#[allow(clippy::too_many_arguments)]
fn pluck(out: &mut [f32], sr: f32, start: usize, midi: f32, vel: f32, ring_samples: usize, rng: &mut Rng) {
    let f = midi_to_hz(midi);
    let total = sr / f;
    // loop delay = integer delay + 0.5 (two-point average) + allpass fraction
    let mut d = total - 0.5;
    let mut di = d.floor() as usize;
    let mut frac = d - di as f32;
    if frac < 0.15 {
        di -= 1;
        frac += 1.0;
    }
    d = di as f32 + frac;
    let _ = d;
    let c = (1.0 - frac) / (1.0 + frac);
    // T60 shrinks with pitch; brightness with velocity
    let t60 = (4.0 * (110.0 / f).powf(0.4)).clamp(1.2, 6.0);
    let rho = 0.001f32.powf(1.0 / (f * t60));
    let mut line = vec![0.0f32; di + 2];
    // excitation: lowpassed noise with pick-position comb
    let bright = 0.35 + 0.6 * vel;
    let mut lp = 0.0f32;
    let mut exc: Vec<f32> = (0..di)
        .map(|_| {
            let n = rng.range(-1.0, 1.0) as f32;
            lp += bright * (n - lp);
            lp
        })
        .collect();
    let pick = ((di as f32) * 0.13) as usize;
    for i in (pick..di).rev() {
        exc[i] -= exc[i - pick];
    }
    let mean = exc.iter().sum::<f32>() / di as f32;
    for (i, e) in exc.iter().enumerate() {
        line[i] = (e - mean) * vel;
    }
    let mut idx = 0usize;
    let len = line.len() - 1; // circular buffer size di+1
    let _ = len;
    let n = di + 1;
    let mut prev = 0.0f32;
    let mut ap_x1 = 0.0f32;
    let mut ap_y1 = 0.0f32;
    let release = (0.03 * sr) as usize;
    let end = (ring_samples + release).min(out.len().saturating_sub(start));
    let mut g = rho;
    for k in 0..end {
        let cur = line[idx];
        let avg = 0.5 * (cur + prev);
        prev = cur;
        if k >= ring_samples {
            // damped by the fretting hand / palm
            g = rho * 0.985;
        }
        let ap = c * avg + ap_x1 - c * ap_y1;
        ap_x1 = avg;
        ap_y1 = ap;
        line[idx] = g * ap;
        out[start + k] += cur;
        idx += 1;
        if idx >= n {
            idx = 0;
        }
    }
}

/// Mean-tempo time of beat `b` with linear tempo drift over `len` beats.
fn beat_time(b: f64, bpm: f64, drift: f64, len: f64) -> f64 {
    let p = 60.0 / bpm;
    if drift.abs() < 1e-9 {
        b * p
    } else {
        p * len / drift * (1.0 + drift * b / len).ln()
    }
}

/// Renders a score. `lead_in` seconds of silence (with a little noise) precede bar one.
pub fn render(score: &Score, timing: &Timing, sr: u32, lead_in: f64) -> (Vec<f32>, Truth) {
    let srf = sr as f32;
    let mut rng = Rng::new(timing.seed);
    let len = score.length_beats;
    let end_t = lead_in + beat_time(len, score.bpm, timing.drift, len) + 2.0;
    let mut out = vec![0.0f32; (end_t * sr as f64) as usize];
    let mut onsets = vec![];
    let mut onset_beats = vec![];
    let mut grid_onsets = vec![];
    let mut notes = vec![];
    let mut wrong = vec![];
    let scale = score.key.scale();
    for (ei, ev) in score.events.iter().enumerate() {
        let mut t = lead_in + beat_time(ev.beat, score.bpm, timing.drift, len) + timing.bias_ms / 1000.0;
        if timing.random_ms > 0.0 {
            t += rng.normal() * timing.random_ms / 1000.0;
        }
        t = t.max(0.0);
        let t_end = lead_in + beat_time(ev.beat + ev.dur_beats, score.bpm, timing.drift, len);
        let mut midis = ev.midis.clone();
        if timing.wrong_note_prob > 0.0 && rng.uniform() < timing.wrong_note_prob && !midis.is_empty() {
            // move one note to the nearest out-of-scale neighbour
            let i = if midis.len() == 1 { 0 } else { 1 + rng.below(midis.len() - 1) };
            let m = midis[i];
            let up = m + 1;
            let down = m - 1;
            midis[i] = if !scale.contains(&(up % 12)) { up } else { down };
            wrong.push(ei);
        }
        onsets.push(t);
        onset_beats.push(ev.beat);
        grid_onsets.push(lead_in + ev.beat * 60.0 / score.bpm);
        let order: Vec<usize> = match ev.strum {
            Strum::Up => (0..midis.len()).rev().collect(),
            _ => (0..midis.len()).collect(),
        };
        let spread = if ev.strum == Strum::None { 0.0 } else { rng.range(0.006, 0.014) };
        for (k, &i) in order.iter().enumerate() {
            let st = t + k as f64 * spread;
            let ring = ((t_end - st).max(0.05) * sr as f64) as usize;
            let v = ev.velocity * if ev.strum == Strum::Up { 0.75 } else { 1.0 } * rng.range(0.85, 1.0) as f32;
            pluck(&mut out, srf, (st * sr as f64) as usize, midis[i] as f32, v, ring, &mut rng);
            if score.single_line {
                notes.push(TruthNote { start: st, length: t_end - st, midi: midis[i] });
            }
        }
    }
    // pickup-ish tone: high-pass, a presence bump, gentle saturation, a little noise floor
    let mut hp = Biquad::highpass(srf, 70.0, 0.7);
    let mut pk = Biquad::peak(srf, 2500.0, 0.8, 3.0);
    let mut lpf = Biquad::lowpass(srf, 7000.0, 0.7);
    for s in out.iter_mut() {
        let y = lpf.tick(pk.tick(hp.tick(*s)));
        *s = (0.25 * y * 1.5).tanh() / 1.5 + rng.normal() as f32 * 1e-4;
    }
    let peak = out.iter().fold(0.0f32, |m, v| m.max(v.abs())).max(1e-6);
    for s in out.iter_mut() {
        *s *= 0.5 / peak;
    }
    let beat_times: Vec<f64> =
        (0..=len as usize).map(|b| lead_in + beat_time(b as f64, score.bpm, timing.drift, len)).collect();
    let played = len / (beat_time(len, score.bpm, timing.drift, len) / 60.0);
    let truth = Truth {
        bpm: score.bpm,
        played_bpm: played,
        beats_per_bar: score.beats_per_bar,
        bar_one: lead_in,
        beat_times,
        onsets,
        onset_beats,
        grid_onsets,
        key: score.key,
        chord_per_beat: score.chord_per_beat.clone(),
        notes,
        wrong_notes: wrong,
        duration: out.len() as f64 / sr as f64,
        style: score.style.clone(),
        single_line: score.single_line,
        timing: *timing,
    };
    (out, truth)
}

// ---------------------------------------------------------------- scores

/// Guitar voicing (E-shape barre style) of a chord with the root between E2 and D#3.
pub fn voicing(root: u8, q: Quality) -> Vec<u8> {
    let r = 40 + ((root as i32 - 4).rem_euclid(12)) as u8;
    let offs: &[u8] = match q {
        Quality::Power => &[0, 7, 12],
        Quality::Major => &[0, 7, 12, 16, 19, 24],
        Quality::Minor => &[0, 7, 12, 15, 19, 24],
        Quality::Dominant7 => &[0, 7, 10, 16, 19, 24],
        Quality::Major7 => &[0, 7, 11, 16, 19],
        Quality::Minor7 => &[0, 7, 10, 15, 19, 24],
    };
    offs.iter().map(|o| r + o).collect()
}

/// A chord of a key by scale degree (1-based) and quality.
pub fn degree(key: Key, deg: u8, q: Quality) -> (u8, Quality) {
    ((key.scale()[(deg - 1) as usize]), q)
}

pub fn progressions(key: Key) -> Vec<(&'static str, Vec<(u8, Quality)>)> {
    use Quality::*;
    let d = |n, q| degree(key, n, q);
    match key.mode {
        Mode::Major => vec![
            ("I-V-vi-IV", vec![d(1, Major), d(5, Major), d(6, Minor), d(4, Major)]),
            ("I-IV-V-I", vec![d(1, Major), d(4, Major), d(5, Major), d(1, Major)]),
            ("I-vi-IV-V", vec![d(1, Major), d(6, Minor), d(4, Major), d(5, Major)]),
            ("ii7-V7-Imaj7-Imaj7", vec![d(2, Minor7), d(5, Dominant7), d(1, Major7), d(1, Major7)]),
            ("I7-IV7-I7-V7", vec![d(1, Dominant7), d(4, Dominant7), d(1, Dominant7), d(5, Dominant7)]),
        ],
        Mode::Minor => vec![
            ("i-VI-III-VII", vec![d(1, Minor), d(6, Major), d(3, Major), d(7, Major)]),
            ("i-iv-v-i", vec![d(1, Minor), d(4, Minor), d(5, Minor), d(1, Minor)]),
            ("i-VII-VI-VII", vec![d(1, Minor), d(7, Major), d(6, Major), d(7, Major)]),
            ("i5-VII5-VI5-VII5", vec![d(1, Power), d(7, Power), d(6, Power), d(7, Power)]),
            ("i-iv-VII-III", vec![d(1, Minor), d(4, Minor), d(7, Major), d(3, Major)]),
        ],
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Style {
    StrumQuarters,
    StrumEighths,
    Arpeggio,
    PowerRiff,
    SingleLine,
    Sparse,
}

impl Style {
    pub const ALL: [Style; 6] =
        [Style::StrumQuarters, Style::StrumEighths, Style::Arpeggio, Style::PowerRiff, Style::SingleLine, Style::Sparse];
}

/// Builds a score of `bars` bars (4/4), one chord per bar cycling through `prog`.
pub fn make_score(style: Style, key: Key, prog: &[(u8, Quality)], bpm: f64, bars: usize, rng: &mut Rng) -> Score {
    let bpb = 4u32;
    let mut events = vec![];
    let mut chord_per_beat = vec![];
    let single = style == Style::SingleLine;
    // a single-line riff: fixed motif of scale tones repeated each bar with small variation
    let pent: Vec<u8> = {
        let s = key.scale();
        let idx: &[usize] = if key.mode == Mode::Minor { &[0, 2, 3, 4, 6] } else { &[0, 1, 2, 4, 5] };
        idx.iter().map(|&i| s[i]).collect()
    };
    let base = 52 + ((key.tonic as i32 - 4).rem_euclid(12)) as u8; // tonic between E3 and D#4
    let motif: Vec<(f64, f64, u8)> = {
        let mut m = vec![];
        let mut b = 0.0;
        while b < 4.0 - 1e-9 {
            let dur: f64 = if rng.uniform() < 0.6 { 0.5 } else { 1.0 };
            let step = rng.below(pent.len() + 2);
            let pc = pent[step % pent.len()];
            let oct = if step >= pent.len() { 12 } else { 0 };
            let note = base + ((pc as i32 - key.tonic as i32).rem_euclid(12)) as u8 + oct;
            m.push((b, dur.min(4.0 - b), note));
            b += dur;
        }
        m[0].2 = base; // start on the tonic
        m
    };
    for bar in 0..bars {
        let (root, q) = prog[bar % prog.len()];
        let label = chord_label(root, q);
        let b0 = (bar * bpb as usize) as f64;
        for _ in 0..bpb {
            chord_per_beat.push(if single { "N".to_string() } else { label.clone() });
        }
        let v = voicing(root, q);
        let accent = |b: f64| if b.fract() == 0.0 && (b as usize) % 2 == 0 { 0.95 } else { 0.8 };
        match style {
            Style::StrumQuarters => {
                for k in 0..4 {
                    events.push(Event { beat: b0 + k as f64, dur_beats: 0.95, midis: v.clone(), velocity: accent(k as f64), strum: Strum::Down });
                }
            }
            Style::StrumEighths => {
                for k in 0..8 {
                    let b = k as f64 * 0.5;
                    // skip an off-beat now and then, like a real pattern (keep beat 1)
                    if k % 2 == 1 && rng.uniform() < 0.25 {
                        continue;
                    }
                    let strum = if k % 2 == 0 { Strum::Down } else { Strum::Up };
                    let midis = if strum == Strum::Up { v[v.len().saturating_sub(4)..].to_vec() } else { v.clone() };
                    events.push(Event { beat: b0 + b, dur_beats: 0.48, midis, velocity: accent(b) * 0.9, strum });
                }
            }
            Style::Arpeggio => {
                let order = [0usize, 2, 3, 4, 1, 3, 4, 2];
                for k in 0..8 {
                    let n = v[order[k] % v.len()];
                    events.push(Event { beat: b0 + k as f64 * 0.5, dur_beats: 1.5, midis: vec![n], velocity: 0.7 + 0.1 * (k % 2 == 0) as u8 as f32, strum: Strum::None });
                }
            }
            Style::PowerRiff => {
                let pat = [1, 0, 1, 1, 0, 1, 1, 0];
                let pc = voicing(root, Quality::Power);
                for (k, &on) in pat.iter().enumerate() {
                    if on == 1 || k == 0 {
                        events.push(Event { beat: b0 + k as f64 * 0.5, dur_beats: 0.4, midis: pc.clone(), velocity: if k == 0 { 1.0 } else { 0.85 }, strum: Strum::Down });
                    }
                }
            }
            Style::SingleLine => {
                for &(b, dur, n) in &motif {
                    let n = if bar % 2 == 1 && b >= 3.0 { n + 2 } else { n };
                    events.push(Event { beat: b0 + b, dur_beats: dur * 0.95, midis: vec![n], velocity: 0.85, strum: Strum::None });
                }
            }
            Style::Sparse => {
                events.push(Event { beat: b0, dur_beats: 1.9, midis: v.clone(), velocity: 0.95, strum: Strum::Down });
                events.push(Event { beat: b0 + 2.0, dur_beats: 1.9, midis: v.clone(), velocity: 0.8, strum: Strum::Down });
            }
        }
    }
    Score {
        bpm,
        beats_per_bar: bpb,
        length_beats: (bars * bpb as usize) as f64,
        events,
        chord_per_beat,
        key,
        style: format!("{style:?}"),
        single_line: single,
    }
}

/// Swings a score: every off-beat eighth (beat position x.5) moves to the last third of its beat
/// (x.667), the long-short feel of a shuffle. Durations are shortened to fit.
pub fn swing(mut score: Score) -> Score {
    for e in score.events.iter_mut() {
        if (e.beat.fract() - 0.5).abs() < 1e-6 {
            e.beat = e.beat.floor() + 2.0 / 3.0;
            e.dur_beats = e.dur_beats.min(0.3);
        } else if e.beat.fract().abs() < 1e-6 && e.dur_beats > 0.45 && e.dur_beats < 0.6 {
            e.dur_beats = 0.62;
        }
    }
    score.style = format!("{}Swing", score.style);
    score
}

/// A reproducible test set: `count` items across styles, keys, tempos 70-160, 2-8 bars (4-16 s),
/// random timing error 5-25 ms, some with drift (rushing or dragging) and bias.
pub fn dataset(seed: u64, count: usize) -> Vec<(String, Score, Timing)> {
    let mut rng = Rng::new(seed);
    let mut out = vec![];
    for i in 0..count {
        let style = Style::ALL[i % Style::ALL.len()];
        let mode = if rng.uniform() < 0.5 { Mode::Major } else { Mode::Minor };
        let key = Key { tonic: rng.below(12) as u8, mode };
        let progs = progressions(key);
        let (pname, prog) = progs[rng.below(progs.len())].clone();
        let bpm = (rng.range(70.0, 160.0) * 2.0).round() / 2.0;
        // 4-16 seconds
        let bar_s = 240.0 / bpm;
        let bars = ((rng.range(4.0, 16.0) / bar_s).round() as usize).clamp(2, 8);
        let score = make_score(style, key, &prog, bpm, bars, &mut rng);
        let drift = match rng.below(4) {
            0 => rng.range(0.01, 0.04),
            1 => -rng.range(0.01, 0.04),
            _ => 0.0,
        };
        let timing = Timing {
            random_ms: rng.range(5.0, 25.0),
            bias_ms: rng.range(-10.0, 10.0),
            drift,
            wrong_note_prob: 0.0,
            seed: seed.wrapping_add(i as u64 * 7919),
        };
        let name = format!("sim{:03}-{:?}-{}-{}-{:.0}bpm", i, style, key.name().replace(' ', ""), pname, bpm);
        out.push((name, score, timing));
    }
    out
}
