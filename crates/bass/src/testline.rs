//! Bass-style single-note guitar lines with known notes, for measuring.
//!
//! `analyze::sim` plucks chords and riffs but has no slides or dead notes, so this module has its
//! own plucked string (Karplus-Strong with a delay that can glide) and a set of lines that a
//! guitarist would play as a bass part: roots, walking lines, fast notes, slides, dead notes, low
//! and high positions, octave jumps.

use crate::dsp::Biquad;
use analyze::sim::Rng;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    Pluck,
    /// Picked once, then slid to `to` starting `at_s` into the note, taking `glide_s`.
    Slide { to: u8, at_s: f64, glide_s: f64 },
    /// Fretting hand resting on the string: a short percussive click with little pitch.
    Dead,
}

#[derive(Clone, Copy, Debug)]
pub struct LineNote {
    pub beat: f64,
    pub beats: f64,
    /// Guitar pitch (MIDI).
    pub midi: u8,
    pub vel: f32,
    pub kind: Kind,
}

#[derive(Clone, Debug)]
pub struct Line {
    pub name: String,
    pub bpm: f64,
    pub notes: Vec<LineNote>,
}

/// One sounding note as heard, at guitar pitch.
#[derive(Clone, Copy, Debug, serde::Serialize)]
pub struct Truth {
    pub start: f64,
    pub dur: f64,
    pub midi: u8,
    pub vel: f32,
    pub dead: bool,
    /// Reached by sliding from the previous note rather than picked.
    pub slid: bool,
}

fn n(beat: f64, beats: f64, midi: u8, vel: f32) -> LineNote {
    LineNote { beat, beats, midi, vel, kind: Kind::Pluck }
}

/// Pattern helper: `(midi, beats)` pairs played back to back; midi 0 is a rest.
fn seq(start: f64, items: &[(u8, f64)], vel: f32, rng: &mut Rng) -> Vec<LineNote> {
    let mut b = start;
    let mut out = vec![];
    for &(m, d) in items {
        if m > 0 {
            let v = (vel + rng.range(-0.12, 0.12) as f32).clamp(0.25, 1.0);
            out.push(n(b, d * 0.92, m, v));
        }
        b += d;
    }
    out
}

/// The test lines. Guitar pitches: E2 = 40, A2 = 45, D3 = 50, G3 = 55.
pub fn lines() -> Vec<Line> {
    let mut rng = Rng::new(7);
    let mut out = vec![];
    // 1. roots in quarters, low strings
    {
        let mut v = vec![];
        let roots = [40u8, 40, 43, 45, 45, 45, 47, 43, 40, 40, 38, 38, 45, 45, 47, 40];
        for (i, &m) in roots.iter().enumerate() {
            v.extend(seq(i as f64, &[(m, 1.0)], 0.75, &mut rng));
        }
        out.push(Line { name: "roots-quarters-90".into(), bpm: 90.0, notes: v });
    }
    // 2. walking line, quarters, across the neck
    {
        let w = [43u8, 47, 50, 52, 48, 52, 55, 57, 50, 54, 57, 60, 55, 53, 52, 50, 43, 45, 46, 47];
        let items: Vec<(u8, f64)> = w.iter().map(|&m| (m, 1.0)).collect();
        out.push(Line { name: "walking-120".into(), bpm: 120.0, notes: seq(0.0, &items, 0.7, &mut rng) });
    }
    // 3. eighth-note riff with repeated notes (re-plucks on the same pitch)
    {
        let bar = [(45u8, 0.5), (45, 0.5), (57, 0.5), (45, 0.5), (55, 0.5), (45, 0.5), (52, 0.5), (55, 0.5)];
        let bar2 = [(40u8, 0.5), (40, 0.5), (52, 0.5), (40, 0.5), (50, 0.5), (40, 0.5), (47, 0.5), (50, 0.5)];
        let mut v = vec![];
        for k in 0..4 {
            v.extend(seq(k as f64 * 4.0, if k % 2 == 0 { &bar } else { &bar2 }, 0.8, &mut rng));
        }
        out.push(Line { name: "eighths-riff-140".into(), bpm: 140.0, notes: v });
    }
    // 4. fast sixteenths
    {
        let pat = [45u8, 45, 52, 45, 57, 45, 52, 55, 43, 43, 50, 43, 55, 43, 50, 53];
        let mut v = vec![];
        for k in 0..2 {
            let items: Vec<(u8, f64)> = pat.iter().map(|&m| (m, 0.25)).collect();
            v.extend(seq(k as f64 * 4.0, &items, 0.7, &mut rng));
        }
        out.push(Line { name: "sixteenths-110".into(), bpm: 110.0, notes: v });
    }
    // 5. slides up and down
    {
        let mut v = vec![];
        let sl = [(40u8, 45u8), (45, 47), (47, 52), (52, 50), (43, 48), (48, 45), (40, 43), (50, 55)];
        for (i, &(a, b)) in sl.iter().enumerate() {
            let beat = i as f64 * 2.0;
            v.push(LineNote {
                beat,
                beats: 1.8,
                midi: a,
                vel: 0.8,
                kind: Kind::Slide { to: b, at_s: 0.35, glide_s: 0.08 + 0.02 * (i % 3) as f64 },
            });
        }
        out.push(Line { name: "slides-80".into(), bpm: 80.0, notes: v });
    }
    // 6. dead notes between real ones (funk-style ghost notes)
    {
        let mut v = vec![];
        let pat: [(u8, bool); 8] = [(40, false), (40, true), (52, false), (40, true), (50, false), (40, true), (47, false), (43, false)];
        for k in 0..4 {
            for (i, &(m, dead)) in pat.iter().enumerate() {
                let beat = k as f64 * 4.0 + i as f64 * 0.5;
                let vel = if dead { 0.6 } else { 0.8 + rng.range(-0.1, 0.1) as f32 };
                v.push(LineNote { beat, beats: if dead { 0.1 } else { 0.42 }, midi: m, vel, kind: if dead { Kind::Dead } else { Kind::Pluck } });
            }
        }
        out.push(Line { name: "dead-notes-100".into(), bpm: 100.0, notes: v });
    }
    // 7. high position: a bass part played up the neck (guitar E3..E4)
    {
        let w = [52u8, 55, 57, 59, 60, 59, 57, 55, 64, 62, 60, 59, 57, 59, 60, 62];
        let items: Vec<(u8, f64)> = w.iter().map(|&m| (m, 0.5)).collect();
        let mut v = seq(0.0, &items, 0.65, &mut rng);
        v.extend(seq(8.0, &[(64, 1.0), (67, 1.0), (69, 1.0), (64, 1.0)], 0.6, &mut rng));
        out.push(Line { name: "high-position-100".into(), bpm: 100.0, notes: v });
    }
    // 8. octave jumps and long low notes
    {
        let items = [(40u8, 2.0), (52, 1.0), (40, 1.0), (45, 2.0), (57, 1.0), (45, 1.0), (42, 0.5), (54, 0.5), (42, 0.5), (54, 0.5), (40, 2.0)];
        out.push(Line { name: "octaves-70".into(), bpm: 70.0, notes: seq(0.0, &items, 0.8, &mut rng) });
    }
    out
}

/// A plucked string whose loop delay may change (for slides). `pitch(k)` is the MIDI pitch at
/// sample `k` from the pluck; the string rings for `ring` samples, then is damped.
fn pluck(out: &mut [f32], sr: f32, start: usize, pitch: &dyn Fn(usize) -> f32, vel: f32, ring: usize, dead: bool, rng: &mut Rng) {
    let f0 = analyze::dsp::midi_to_hz(pitch(0));
    let max_len = (sr / 30.0) as usize + 8;
    let mut buf = vec![0.0f32; max_len];
    let d0 = sr / f0 - 0.5;
    let di = d0 as usize;
    // excitation: low-passed noise, brighter when harder, with a pick-position comb
    let bright = 0.3 + 0.6 * vel;
    let mut lp = 0.0f32;
    let mut exc: Vec<f32> = (0..di)
        .map(|_| {
            lp += bright * (rng.range(-1.0, 1.0) as f32 - lp);
            lp
        })
        .collect();
    let pick = ((di as f32) * 0.14) as usize;
    for i in (pick.max(1)..di).rev() {
        exc[i] -= exc[i - pick];
    }
    let mean = exc.iter().sum::<f32>() / di.max(1) as f32;
    for (i, e) in exc.iter().enumerate() {
        buf[i] = (e - mean) * vel;
    }
    // write position w; reading `d` samples behind it
    let mut w = di;
    let t60 = (4.0 * (110.0 / f0).powf(0.4)).clamp(1.2, 6.0);
    let release = (0.03 * sr) as usize;
    let end = if dead { (0.08 * sr) as usize } else { ring + release }.min(out.len().saturating_sub(start));
    let mut prev = 0.0f32;
    for k in 0..end {
        let f = analyze::dsp::midi_to_hz(pitch(k));
        let d = (sr / f - 0.5).clamp(2.0, (max_len - 3) as f32);
        let pos = w as f32 + max_len as f32 - d;
        let i0 = pos.floor() as usize;
        let fr = pos - pos.floor();
        let a = buf[i0 % max_len];
        let b = buf[(i0 + 1) % max_len];
        let cur = a + (b - a) * fr;
        let mut rho = 0.001f32.powf(1.0 / (f * t60));
        if dead {
            rho = 0.55;
        } else if k >= ring {
            rho *= 0.985;
        }
        let avg = 0.5 * (cur + prev);
        prev = cur;
        buf[w % max_len] = rho * avg;
        w += 1;
        out[start + k] += cur * if dead { 1.6 } else { 1.0 };
    }
}

/// Renders a line as a guitar take. `jitter_ms` is the player's timing spread.
pub fn render(line: &Line, sr: u32, seed: u64, jitter_ms: f64) -> (Vec<f32>, Vec<Truth>) {
    let srf = sr as f32;
    let mut rng = Rng::new(seed);
    let spb = 60.0 / line.bpm;
    let lead = 0.5;
    let last = line.notes.iter().map(|n| n.beat + n.beats).fold(0.0, f64::max);
    let total = lead + last * spb + 1.5;
    let mut out = vec![0.0f32; (total * sr as f64) as usize];
    let mut truth = vec![];
    for ln in &line.notes {
        let t = (lead + ln.beat * spb + rng.normal() * jitter_ms / 1000.0).max(0.0);
        let dur = ln.beats * spb;
        let s = (t * sr as f64) as usize;
        let ring = (dur * sr as f64) as usize;
        match ln.kind {
            Kind::Pluck => {
                let m = ln.midi as f32;
                pluck(&mut out, srf, s, &|_| m, ln.vel, ring, false, &mut rng);
                truth.push(Truth { start: t, dur, midi: ln.midi, vel: ln.vel, dead: false, slid: false });
            }
            Kind::Dead => {
                let m = ln.midi as f32;
                pluck(&mut out, srf, s, &|_| m, ln.vel, ring, true, &mut rng);
                truth.push(Truth { start: t, dur: 0.06, midi: ln.midi, vel: ln.vel, dead: true, slid: false });
            }
            Kind::Slide { to, at_s, glide_s } => {
                let (a, b) = (ln.midi as f32, to as f32);
                let (k0, k1) = ((at_s * sr as f64) as usize, ((at_s + glide_s) * sr as f64) as usize);
                let pitch = move |k: usize| {
                    if k <= k0 {
                        a
                    } else if k >= k1 {
                        b
                    } else {
                        a + (b - a) * (k - k0) as f32 / (k1 - k0) as f32
                    }
                };
                pluck(&mut out, srf, s, &pitch, ln.vel, ring, false, &mut rng);
                truth.push(Truth { start: t, dur: at_s, midi: ln.midi, vel: ln.vel, dead: false, slid: false });
                truth.push(Truth { start: t + at_s + glide_s, dur: dur - at_s - glide_s, midi: to, vel: ln.vel, dead: false, slid: true });
            }
        }
    }
    // guitar pickup and cable: high-pass, presence bump, top roll-off, a little saturation, hiss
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
    truth.sort_by(|a, b| a.start.total_cmp(&b.start));
    (out, truth)
}
