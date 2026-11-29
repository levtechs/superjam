//! Pitch-class profiles (chroma) from a long-window STFT, plus harmonic-aware templates.

use crate::dsp::{self, Spectrogram};

pub struct Chroma {
    /// Frame times (seconds, centre of window).
    pub times: Vec<f64>,
    /// [frame][pitch class], log-compressed energy (C = 0).
    pub frames: Vec<[f32; 12]>,
    /// Pitch classes of the low register only (below ~E3), for the bass / chord root.
    pub bass: Vec<[f32; 12]>,
    /// Frame energy (sum before compression), to weight frames.
    pub energy: Vec<f32>,
}

/// Lowest and highest note considered (E2 .. C6).
const MIDI_LO: i32 = 40;
const MIDI_HI: i32 = 84;
/// Harmonic weights for the salience sum.
const HARM_W: [f32; 6] = [1.0, 0.6, 0.45, 0.35, 0.25, 0.2];

/// Chroma from harmonic salience: for every note E2..C6 the energy at its first six harmonics
/// (peak-picked, whitened spectrum) is summed, a note only counts when its fundamental is a
/// spectral peak, and a note's harmonics are explained away (subtracted) before higher notes are
/// scored. This stops bright guitar tone (strong 3rd harmonic) pulling the profile a fifth up.
pub fn chroma(x: &[f32], sr: u32) -> Chroma {
    let n_fft = dsp::fft_size(sr, 0.17);
    let hop = n_fft / 4;
    let spec = Spectrogram::new(x, sr, n_fft, hop);
    let nb = n_fft / 2;
    let bin_of = |f: f32| f / spec.bin_hz(1);
    let notes: Vec<(i32, f32)> = (MIDI_LO..=MIDI_HI).map(|m| (m, bin_of(dsp::midi_to_hz(m as f32)))).collect();
    let mut frames = Vec::with_capacity(spec.frames.len());
    let mut bass = Vec::with_capacity(spec.frames.len());
    let mut energy = Vec::with_capacity(spec.frames.len());
    let mut times = Vec::with_capacity(spec.frames.len());
    let mut pk = vec![0.0f32; nb];
    for (fi, fr) in spec.frames.iter().enumerate() {
        // peak-picked magnitude, whitened by a moving average over ~1/3 octave
        let mut e = 0.0f32;
        for k in 0..nb {
            pk[k] = 0.0;
            if k > 0 && k + 1 < nb && fr[k] >= fr[k - 1] && fr[k] >= fr[k + 1] {
                pk[k] = fr[k];
                e += fr[k] * fr[k];
            }
        }
        // take energy near a bin (+-1 bin around a fractional position)
        let take = |pk: &[f32], b: f32| -> (usize, f32) {
            let c = b.round() as isize;
            let mut best = (0usize, 0.0f32);
            for d in -1..=1isize {
                let k = c + d;
                if k > 0 && (k as usize) < nb && pk[k as usize] > best.1 {
                    best = (k as usize, pk[k as usize]);
                }
            }
            best
        };
        let mut sal = [0.0f32; (MIDI_HI - MIDI_LO + 1) as usize];
        let mut work = pk.clone();
        for (i, &(_, b0)) in notes.iter().enumerate() {
            let (_, f0mag) = take(&work, b0);
            if f0mag <= 0.0 {
                continue;
            }
            let mut s = 0.0;
            let mut used = [(0usize, 0.0f32); 6];
            for h in 0..6 {
                let (k, m) = take(&work, b0 * (h + 1) as f32);
                s += HARM_W[h] * m;
                used[h] = (k, m);
            }
            sal[i] = s;
            // explain away: remove what this note accounts for, in proportion to its fundamental
            for (h, &(k, m)) in used.iter().enumerate().skip(1) {
                if k > 0 {
                    let expect = f0mag * HARM_W[h] * 1.2;
                    work[k] = (m - expect).max(0.0);
                }
            }
        }
        let mut c = [0.0f32; 12];
        let mut bs = [0.0f32; 12];
        for (i, &(m, _)) in notes.iter().enumerate() {
            let pc = (m.rem_euclid(12)) as usize;
            let v = sal[i] * sal[i];
            c[pc] += v;
            if m < 53 {
                bs[pc] += v;
            }
        }
        let cm = c.iter().cloned().fold(1e-12f32, f32::max);
        let bm = bs.iter().cloned().fold(1e-12f32, f32::max).max(cm * 1e-3);
        for v in c.iter_mut() {
            *v = (1.0 + 20.0 * *v / cm).ln();
        }
        for v in bs.iter_mut() {
            *v = (1.0 + 20.0 * *v / bm).ln();
        }
        frames.push(c);
        bass.push(bs);
        energy.push(e);
        times.push(spec.frame_time(fi));
    }
    Chroma { times, frames, bass, energy }
}

impl Chroma {
    /// Energy-weighted mean chroma of the frames whose centre lies in [t0, t1).
    pub fn mean(&self, t0: f64, t1: f64) -> ([f32; 12], [f32; 12], f32) {
        let mut c = [0.0f32; 12];
        let mut b = [0.0f32; 12];
        let mut n = 0.0;
        let mut e = 0.0;
        for i in 0..self.times.len() {
            if self.times[i] >= t0 && self.times[i] < t1 {
                for k in 0..12 {
                    c[k] += self.frames[i][k];
                    b[k] += self.bass[i][k];
                }
                n += 1.0;
                e += self.energy[i];
            }
        }
        if n == 0.0 {
            // segment shorter than a hop: take the nearest frame
            let mid = 0.5 * (t0 + t1);
            if let Some(i) = (0..self.times.len()).min_by(|&a, &b| {
                (self.times[a] - mid).abs().partial_cmp(&(self.times[b] - mid).abs()).unwrap()
            }) {
                return (self.frames[i], self.bass[i], self.energy[i]);
            }
            return (c, b, 0.0);
        }
        for k in 0..12 {
            c[k] /= n;
            b[k] /= n;
        }
        (c, b, e / n)
    }

    /// Sum of the frames, skipping near-silent frames (more than 40 dB below the loudest), which
    /// would otherwise add normalised noise.
    pub fn total(&self) -> [f32; 12] {
        let emax = self.energy.iter().cloned().fold(0.0f32, f32::max);
        let mut c = [0.0f32; 12];
        for (f, &e) in self.frames.iter().zip(&self.energy) {
            if e < emax * 1e-4 {
                continue;
            }
            for k in 0..12 {
                c[k] += f[k];
            }
        }
        c
    }
}

/// Chroma a set of notes would produce, including the first harmonics of each note.
pub fn harmonic_template(pcs: &[usize], weights: Option<&[f32]>) -> [f32; 12] {
    const HARM: [(i32, f32); 6] = [(0, 1.0), (12, 0.6), (19, 0.4), (24, 0.25), (28, 0.15), (31, 0.1)];
    let mut t = [0.0f32; 12];
    for (i, &pc) in pcs.iter().enumerate() {
        let w = weights.map(|w| w[i]).unwrap_or(1.0);
        for (semi, a) in HARM {
            t[((pc as i32 + semi).rem_euclid(12)) as usize] += w * a;
        }
    }
    t
}

pub fn cosine(a: &[f32; 12], b: &[f32; 12]) -> f32 {
    let dot: f32 = a.iter().zip(b).map(|(x, y)| x * y).sum();
    let na: f32 = a.iter().map(|x| x * x).sum::<f32>().sqrt();
    let nb: f32 = b.iter().map(|x| x * x).sum::<f32>().sqrt();
    if na < 1e-9 || nb < 1e-9 { 0.0 } else { dot / (na * nb) }
}

pub fn pearson(a: &[f32; 12], b: &[f32; 12]) -> f32 {
    let ma = a.iter().sum::<f32>() / 12.0;
    let mb = b.iter().sum::<f32>() / 12.0;
    let mut s = 0.0;
    let mut sa = 0.0;
    let mut sb = 0.0;
    for k in 0..12 {
        s += (a[k] - ma) * (b[k] - mb);
        sa += (a[k] - ma).powi(2);
        sb += (b[k] - mb).powi(2);
    }
    if sa < 1e-12 || sb < 1e-12 { 0.0 } else { s / (sa * sb).sqrt() }
}
