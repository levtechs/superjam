//! Key: pitch-class profile matched to (harmonic-expanded) Krumhansl-Kessler key templates,
//! optionally combined with evidence from the detected chords.

use crate::chords::{ChordSpan, Quality};
use crate::chroma::{harmonic_template, pearson};
use crate::dsp::NOTE_NAMES;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Mode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Key {
    /// Pitch class of the tonic, C = 0.
    pub tonic: u8,
    pub mode: Mode,
}

impl Key {
    pub fn name(&self) -> String {
        format!("{} {}", NOTE_NAMES[self.tonic as usize], if self.mode == Mode::Major { "major" } else { "minor" })
    }
    pub fn relative(&self) -> Key {
        match self.mode {
            Mode::Major => Key { tonic: (self.tonic + 9) % 12, mode: Mode::Minor },
            Mode::Minor => Key { tonic: (self.tonic + 3) % 12, mode: Mode::Major },
        }
    }
    /// Scale pitch classes.
    pub fn scale(&self) -> [u8; 7] {
        let steps: [u8; 7] = match self.mode {
            Mode::Major => [0, 2, 4, 5, 7, 9, 11],
            Mode::Minor => [0, 2, 3, 5, 7, 8, 10],
        };
        steps.map(|s| (self.tonic + s) % 12)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KeyEstimate {
    pub key: Key,
    /// 0..1: how clearly the winner beats the runner-up.
    pub confidence: f32,
    /// Next best keys with their scores.
    pub alternatives: Vec<(Key, f32)>,
    pub score: f32,
}

const KK_MAJOR: [f32; 12] = [6.35, 2.23, 3.48, 2.33, 4.38, 4.09, 2.52, 5.19, 2.39, 3.66, 2.29, 2.88];
const KK_MINOR: [f32; 12] = [6.33, 2.68, 3.52, 5.38, 2.60, 3.53, 2.54, 4.75, 3.98, 2.69, 3.34, 3.17];

/// Tunables for [`estimate_with`].
#[derive(Debug, Clone, Copy)]
pub struct KeyParams {
    /// Use the harmonic-expanded templates (true) or the plain profiles.
    pub harmonics: bool,
    /// Weight of the chord-sequence fit relative to the profile correlation.
    pub chord_weight: f32,
}

impl Default for KeyParams {
    fn default() -> Self {
        KeyParams { harmonics: false, chord_weight: 1.5 }
    }
}

fn key_template(k: Key, harmonics: bool) -> [f32; 12] {
    let prof = if k.mode == Mode::Major { KK_MAJOR } else { KK_MINOR };
    let pcs: Vec<usize> = (0..12).map(|i| (i + k.tonic as usize) % 12).collect();
    if !harmonics {
        let mut t = [0.0f32; 12];
        for i in 0..12 {
            t[pcs[i]] = prof[i];
        }
        return t;
    }
    let w: Vec<f32> = (0..12).map(|i| prof[i] - 2.0).collect();
    harmonic_template(&pcs, Some(&w))
}

fn all_keys() -> Vec<Key> {
    let mut v = vec![];
    for t in 0..12u8 {
        v.push(Key { tonic: t, mode: Mode::Major });
        v.push(Key { tonic: t, mode: Mode::Minor });
    }
    v
}

/// How well a chord sequence fits a key: diatonic chords score, the tonic chord scores extra,
/// especially first and last.
fn chord_fit(k: Key, chords: &[ChordSpan]) -> f32 {
    let scale = k.scale();
    let mut s = 0.0;
    let mut total = 0.0;
    let n = chords.len();
    for (i, c) in chords.iter().enumerate() {
        let Some((root, q)) = c.chord else { continue };
        let d = (c.end - c.start) as f32;
        total += d;
        let tones = q.intervals().iter().map(|&iv| (root + iv) % 12).collect::<Vec<u8>>();
        let diatonic = tones.iter().all(|t| scale.contains(t));
        if diatonic {
            s += d;
        }
        let tonic_q = match k.mode {
            Mode::Major => matches!(q, Quality::Major | Quality::Power | Quality::Major7),
            Mode::Minor => matches!(q, Quality::Minor | Quality::Power | Quality::Minor7),
        };
        if root == k.tonic && tonic_q {
            let edge = if i == 0 || i + 1 == n { 1.5 } else { 0.5 };
            s += d * edge;
        }
        // V7 in minor keys is "non-diatonic" but common; accept dominant of the tonic
        if !diatonic && q == Quality::Dominant7 && root == (k.tonic + 7) % 12 {
            s += 0.7 * d;
        }
    }
    if total == 0.0 { 0.0 } else { s / total }
}

pub fn estimate(chroma_total: &[f32; 12], chords: &[ChordSpan]) -> KeyEstimate {
    estimate_with(chroma_total, chords, &KeyParams::default())
}

pub fn estimate_with(chroma_total: &[f32; 12], chords: &[ChordSpan], kp: &KeyParams) -> KeyEstimate {
    let mut scored: Vec<(Key, f32)> = all_keys()
        .into_iter()
        .map(|k| {
            let p = pearson(chroma_total, &key_template(k, kp.harmonics));
            let c = if chords.is_empty() { 0.0 } else { chord_fit(k, chords) };
            (k, p + kp.chord_weight * c)
        })
        .collect();
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    let best = scored[0];
    let second = scored[1].1;
    let confidence = ((best.1 - second) / best.1.abs().max(1e-3) * 4.0).clamp(0.0, 1.0);
    KeyEstimate { key: best.0, confidence, alternatives: scored[1..4].to_vec(), score: best.1 }
}
