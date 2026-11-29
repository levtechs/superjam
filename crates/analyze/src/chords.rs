//! Chords: mean chroma per segment (beat or half bar) matched to harmonic-aware chord templates,
//! smoothed over time with a Viterbi pass that favours staying on the same chord.

use crate::chroma::{Chroma, cosine, harmonic_template};
use crate::dsp::NOTE_NAMES;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Quality {
    Major,
    Minor,
    Power,
    Dominant7,
    Major7,
    Minor7,
}

impl Quality {
    pub const ALL: [Quality; 6] =
        [Quality::Major, Quality::Minor, Quality::Power, Quality::Dominant7, Quality::Major7, Quality::Minor7];
    pub fn intervals(&self) -> &'static [u8] {
        match self {
            Quality::Major => &[0, 4, 7],
            Quality::Minor => &[0, 3, 7],
            Quality::Power => &[0, 7],
            Quality::Dominant7 => &[0, 4, 7, 10],
            Quality::Major7 => &[0, 4, 7, 11],
            Quality::Minor7 => &[0, 3, 7, 10],
        }
    }
    pub fn suffix(&self) -> &'static str {
        match self {
            Quality::Major => "",
            Quality::Minor => "m",
            Quality::Power => "5",
            Quality::Dominant7 => "7",
            Quality::Major7 => "maj7",
            Quality::Minor7 => "m7",
        }
    }
    /// Penalty against richer chords so they win only with clear evidence.
    fn prior(&self) -> f32 {
        match self {
            Quality::Major | Quality::Minor => 0.0,
            Quality::Power => 0.01,
            Quality::Dominant7 | Quality::Major7 | Quality::Minor7 => 0.025,
        }
    }
    pub fn from_suffix(s: &str) -> Option<Quality> {
        Quality::ALL.iter().copied().find(|q| q.suffix() == s)
    }
}

pub fn chord_label(root: u8, q: Quality) -> String {
    format!("{}{}", NOTE_NAMES[root as usize % 12], q.suffix())
}

/// Parse labels like "C", "F#m", "Bb7", "E5", "Amaj7", "Dm7", "N".
pub fn parse_label(s: &str) -> Option<(u8, Quality)> {
    let s = s.trim();
    if s == "N" || s.is_empty() {
        return None;
    }
    let b = s.as_bytes();
    let base = match b[0] {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };
    let (acc, rest) = match b.get(1) {
        Some(b'#') => (1, &s[2..]),
        Some(b'b') => (-1, &s[2..]),
        _ => (0, &s[1..]),
    };
    let root = ((base + acc + 12) % 12) as u8;
    Quality::from_suffix(rest).map(|q| (root, q))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChordSpan {
    pub start: f64,
    pub end: f64,
    /// None = no chord (silence or unclear).
    pub chord: Option<(u8, Quality)>,
    pub label: String,
    /// Template match of the chosen chord, 0..1.
    pub confidence: f32,
}

struct State {
    chord: Option<(u8, Quality)>,
    template: [f32; 12],
}

fn states() -> Vec<State> {
    let mut v = vec![State { chord: None, template: [0.0; 12] }];
    for q in Quality::ALL {
        for r in 0..12u8 {
            let pcs: Vec<usize> = q.intervals().iter().map(|&i| ((r + i) % 12) as usize).collect();
            // root is usually doubled on guitar: weight it a little more
            let w: Vec<f32> = (0..pcs.len()).map(|i| if i == 0 { 1.3 } else { 1.0 }).collect();
            v.push(State { chord: Some((r, q)), template: harmonic_template(&pcs, Some(&w)) });
        }
    }
    v
}

#[derive(Debug, Clone, Copy)]
pub struct ChordParams {
    /// Probability of staying on the same chord from one segment to the next.
    pub stay: f32,
    /// Emission sharpness.
    pub beta: f32,
    /// Weight of the bass-note-equals-root bonus.
    pub bass_weight: f32,
}

impl Default for ChordParams {
    fn default() -> Self {
        ChordParams { stay: 0.55, beta: 25.0, bass_weight: 0.08 }
    }
}

/// One chord per segment between consecutive `edges` (seconds).
pub fn chords(ch: &Chroma, edges: &[f64], p: &ChordParams) -> Vec<ChordSpan> {
    if edges.len() < 2 {
        return vec![];
    }
    let st = states();
    let ns = st.len();
    let segs: Vec<([f32; 12], [f32; 12], f32)> = edges.windows(2).map(|w| ch.mean(w[0], w[1])).collect();
    let emax = segs.iter().map(|s| s.2).fold(1e-12f32, f32::max);
    // emission log-likelihoods
    let em: Vec<Vec<f32>> = segs
        .iter()
        .map(|(c, b, e)| {
            let quiet = *e < emax * 1e-3;
            let bsum: f32 = b.iter().sum();
            st.iter()
                .map(|s| match s.chord {
                    None => {
                        if quiet {
                            p.beta * 1.0
                        } else {
                            p.beta * 0.45
                        }
                    }
                    Some((r, q)) => {
                        let mut sc = cosine(c, &s.template) - q.prior();
                        if bsum > 1e-6 {
                            let bmax = b.iter().cloned().fold(0.0, f32::max);
                            if (b[r as usize] - bmax).abs() < 1e-6 {
                                sc += p.bass_weight;
                            }
                        }
                        if quiet {
                            sc -= 0.5;
                        }
                        p.beta * sc
                    }
                })
                .collect()
        })
        .collect();
    let ls = p.stay.ln();
    let lm = ((1.0 - p.stay) / (ns - 1) as f32).ln();
    let n = segs.len();
    let mut delta = em[0].clone();
    let mut back = vec![vec![0usize; ns]; n];
    for t in 1..n {
        let (bi, bv) = delta.iter().enumerate().fold((0, f32::MIN), |a, (i, &v)| if v > a.1 { (i, v) } else { a });
        let mut nd = vec![0.0f32; ns];
        for j in 0..ns {
            let stay = delta[j] + ls;
            let mv = bv + lm;
            if stay >= mv {
                nd[j] = stay + em[t][j];
                back[t][j] = j;
            } else {
                nd[j] = mv + em[t][j];
                back[t][j] = bi;
            }
        }
        delta = nd;
    }
    let mut path = vec![0usize; n];
    path[n - 1] = delta.iter().enumerate().fold((0, f32::MIN), |a, (i, &v)| if v > a.1 { (i, v) } else { a }).0;
    for t in (1..n).rev() {
        path[t - 1] = back[t][path[t]];
    }
    (0..n)
        .map(|t| {
            let s = &st[path[t]];
            ChordSpan {
                start: edges[t],
                end: edges[t + 1],
                chord: s.chord,
                label: s.chord.map(|(r, q)| chord_label(r, q)).unwrap_or_else(|| "N".into()),
                confidence: s.chord.map(|_| cosine(&segs[t].0, &s.template)).unwrap_or(0.0),
            }
        })
        .collect()
}
