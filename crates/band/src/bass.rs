//! Bass styles as data, not code. A style (see `data/bass-styles.json`) is a
//! one-bar rhythm template whose events name a note role (root, fifth, third,
//! seventh, octave, chord, approach) and a keep level (0 always, 1 dropped by
//! "simpler", 2 only with "busier"). The code here only turns roles into
//! pitches from the chords and adds a small human feel.

use crate::pattern::{Inst, Pattern};
use crate::rng::Rng;
use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Event {
    /// Position in beats from the bar start.
    pub at: f64,
    /// Length in beats.
    pub len: f64,
    pub note: String,
    pub vel: u8,
    #[serde(default)]
    pub keep: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct BassStyle {
    pub name: String,
    pub label: String,
    pub genres: Vec<String>,
    /// Tempo range it suits, bpm.
    pub tempo: [f64; 2],
    /// 0 straight .. 1 triplet swing (applied to offbeat eighths).
    pub swing: f64,
    pub beats_per_bar: f64,
    pub events: Vec<Event>,
}

const BUILTIN: &str = include_str!("../data/bass-styles.json");

pub fn builtin_styles() -> Vec<BassStyle> {
    serde_json::from_str(BUILTIN).expect("built-in bass styles")
}

pub fn styles_from_json(text: &str) -> Result<Vec<BassStyle>> {
    let v: Vec<BassStyle> = serde_json::from_str(text)?;
    for s in &v {
        for e in &s.events {
            if !ROLES.contains(&e.note.as_str()) {
                bail!("style {}: unknown note role {:?}", s.name, e.note);
            }
        }
    }
    Ok(v)
}

pub const ROLES: [&str; 7] = ["root", "fifth", "third", "seventh", "octave", "chord", "approach"];

/// A chord symbol reduced to what a bassist needs.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Chord {
    /// Pitch class of the root, 0 = C.
    pub root: u8,
    /// Bass note pitch class (slash chords), else the root.
    pub bass: u8,
    pub third: u8,
    pub fifth: u8,
    pub seventh: u8,
}

/// Parses "C", "Am", "F#m7", "Bb7", "Dm7b5", "G/B", "Csus4", "Edim", "Faug", "Cmaj7".
pub fn parse_chord(s: &str) -> Result<Chord> {
    let s = s.trim();
    let (main, slash) = match s.split_once('/') {
        Some((a, b)) => (a, Some(b)),
        None => (s, None),
    };
    let (root, rest) = pc(main).with_context(|| format!("chord {s:?}"))?;
    let r = rest.to_lowercase();
    let minor = (r.starts_with('m') && !r.starts_with("maj")) || r.starts_with('-');
    let dim = r.contains("dim") || r.contains('o') || r.contains("b5") || r.contains('ø');
    let aug = r.contains("aug") || r.contains('+') || r.contains("#5");
    let sus2 = r.contains("sus2");
    let sus4 = r.contains("sus");
    let third = if sus2 {
        2
    } else if sus4 {
        5
    } else if minor || dim {
        3
    } else {
        4
    };
    let fifth = if dim {
        6
    } else if aug {
        8
    } else {
        7
    };
    let seventh = if r.contains("maj7") || r.contains("ma7") || r.contains('Δ') {
        11
    } else if r.contains("dim7") || r == "o7" {
        9
    } else if r.contains('6') {
        9
    } else {
        10
    };
    let bass = match slash {
        Some(b) => pc(b).map(|x| x.0).unwrap_or(root),
        None => root,
    };
    Ok(Chord { root, bass, third, fifth, seventh })
}

fn pc(s: &str) -> Option<(u8, &str)> {
    let mut ch = s.chars();
    let base: i32 = match ch.next()?.to_ascii_uppercase() {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest = &s[1..];
    let (acc, rest) = if let Some(r) = rest.strip_prefix('#') {
        (1, r)
    } else if let Some(r) = rest.strip_prefix('b') {
        (-1, r)
    } else {
        (0, rest)
    };
    Some((((base + acc).rem_euclid(12)) as u8, rest))
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct BassOptions {
    pub busier: bool,
    pub simpler: bool,
    /// Lock note starts to the kick drum of this groove (see `generate_with_kick`).
    pub follow_kick: bool,
    /// Every other offbeat note jumps up an octave.
    pub octave_jumps: bool,
    /// Lowest and highest MIDI note (default E1 28 to E3 52).
    pub low: u8,
    pub high: u8,
    /// Human feel: timing spread in ms, and lean (negative = ahead).
    pub spread_ms: f64,
    pub lean_ms: f64,
}

impl Default for BassOptions {
    fn default() -> Self {
        BassOptions { busier: false, simpler: false, follow_kick: false, octave_jumps: false, low: 28, high: 52, spread_ms: 7.0, lean_ms: 4.0 }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct BassNote {
    pub beat: f64,
    pub len: f64,
    pub key: u8,
    pub vel: u8,
}

/// Nearest pitch with pitch class `pcl` to `near`, inside [low, high].
fn place(pcl: u8, near: i32, low: u8, high: u8) -> i32 {
    let mut best = 0;
    let mut bd = i32::MAX;
    for k in low as i32..=high as i32 {
        if k.rem_euclid(12) == pcl as i32 && (k - near).abs() < bd {
            bd = (k - near).abs();
            best = k;
        }
    }
    best
}

/// Notes for `bars` bars, one chord per bar (cycled if fewer).
pub fn generate(style: &BassStyle, chords: &[Chord], bpm: f64, beats_per_bar: f64, bars: u32, o: &BassOptions, seed: u64) -> Vec<BassNote> {
    generate_with_kick(style, chords, bpm, beats_per_bar, bars, o, None, seed)
}

/// Like `generate`, and with `follow_kick` set and a groove given, the rhythm is
/// taken from the groove's kick drum (its human offsets included) instead of the
/// template, with the template's note roles laid over it in order.
#[allow(clippy::too_many_arguments)]
pub fn generate_with_kick(
    style: &BassStyle,
    chords: &[Chord],
    bpm: f64,
    beats_per_bar: f64,
    bars: u32,
    o: &BassOptions,
    kick: Option<&Pattern>,
    seed: u64,
) -> Vec<BassNote> {
    if chords.is_empty() {
        return Vec::new();
    }
    let mut rng = Rng::new(seed ^ 0xBA55);
    let beat_ms = 60_000.0 / bpm;
    let mut out: Vec<BassNote> = Vec::new();
    let mut prev = (o.low as i32 + o.high as i32) / 2 - 4;
    let mut drift = 0.0;
    let mut walk_dir = 1;
    let mut jump = false;
    // The template, tiled or cut to the bar length.
    let mut template: Vec<Event> = Vec::new();
    let mut t0 = 0.0;
    while t0 < beats_per_bar - 1e-9 {
        for e in &style.events {
            let at = e.at + t0;
            if at < beats_per_bar - 1e-9 {
                template.push(Event { at, ..e.clone() });
            }
        }
        t0 += style.beats_per_bar;
    }
    template.retain(|e| match e.keep {
        1 => !o.simpler,
        2 => o.busier,
        _ => true,
    });
    template.sort_by(|a, b| a.at.partial_cmp(&b.at).unwrap());
    for bar in 0..bars {
        let ch = &chords[bar as usize % chords.len()];
        let next = &chords[(bar as usize + 1) % chords.len()];
        let bar_start = bar as f64 * beats_per_bar;
        // Rhythm for this bar: template positions, or the kick.
        let mut slots: Vec<(f64, f64, f64, &Event)> = Vec::new(); // (beat, len, human offset beats, event)
        let kicks: Vec<f64> = match (o.follow_kick, kick) {
            (true, Some(k)) => {
                let early = 0.5 / k.grid as f64;
                let mut v: Vec<f64> = k
                    .hits
                    .iter()
                    .filter(|h| Inst::of(h.key) == Some(Inst::Kick))
                    .map(|h| h.beat.rem_euclid(k.beats))
                    .collect();
                v.sort_by(|a, b| a.partial_cmp(b).unwrap());
                // Kicks of the matching bar of the groove (the groove loops).
                let kb = k.bars().max(1);
                let gb = (bar % kb) as f64 * k.beats_per_bar();
                // A downbeat kick played a hair early sits at the very end of the
                // groove: it still belongs to the first bar.
                let (lo, hi) = (gb - early, gb + k.beats_per_bar() - early);
                let mut bar_kicks: Vec<f64> = v
                    .into_iter()
                    .filter_map(|b| {
                        if b >= lo && b < hi {
                            Some(b - gb)
                        } else if b - k.beats >= lo && b - k.beats < hi {
                            Some(b - k.beats - gb)
                        } else {
                            None
                        }
                    })
                    .collect();
                bar_kicks.sort_by(|a, b| a.partial_cmp(b).unwrap());
                bar_kicks
            }
            _ => Vec::new(),
        };
        if !kicks.is_empty() {
            for (i, &kb) in kicks.iter().enumerate() {
                let grid = (kb * 4.0).round() / 4.0;
                let end = kicks.get(i + 1).map(|n| (n * 4.0).round() / 4.0).unwrap_or(beats_per_bar);
                let ev = template.iter().min_by(|a, b| (a.at - grid).abs().partial_cmp(&(b.at - grid).abs()).unwrap()).unwrap_or(&style.events[0]);
                let ev = if i == 0 { template.first().unwrap_or(ev) } else { ev };
                slots.push((grid, ((end - grid) * 0.9).max(0.2), kb - grid, ev));
            }
        } else {
            for e in &template {
                let mut at = e.at;
                let x = at * 2.0;
                if style.swing > 0.0 && (x - x.round()).abs() < 1e-6 && (x.round() as i64) % 2 == 1 {
                    at += style.swing / 6.0;
                }
                slots.push((at, e.len, 0.0, e));
            }
        }
        let mut chord_i = 0;
        for (si, (at, len, kick_off, e)) in slots.iter().enumerate() {
            let role = e.note.as_str();
            let rootk = place(ch.bass, prev, o.low, o.high.saturating_sub(5));
            let key = match role {
                "root" => rootk,
                "fifth" => {
                    let up = place(ch.root, rootk, o.low, o.high) + ch.fifth as i32;
                    if up <= o.high as i32 { up } else { up - 12 }
                }
                "third" => place((ch.root + ch.third) % 12, rootk + 3, o.low, o.high),
                "seventh" => place((ch.root + ch.seventh) % 12, rootk - 2, o.low, o.high),
                "octave" => {
                    if rootk + 12 <= o.high as i32 + 3 { rootk + 12 } else { rootk }
                }
                "chord" => {
                    // Walk through the chord tones towards the next root.
                    let tones = [ch.root, (ch.root + ch.third) % 12, (ch.root + ch.fifth) % 12, (ch.root + ch.seventh) % 12];
                    chord_i += 1;
                    let target = place(next.bass, prev, o.low, o.high);
                    if target < prev {
                        walk_dir = -1;
                    } else if target > prev + 2 {
                        walk_dir = 1;
                    }
                    let idx = if walk_dir > 0 { chord_i.min(3) } else { (4 - chord_i).clamp(1, 3) };
                    let k = place(tones[idx], prev + walk_dir * 3, o.low, o.high);
                    if k == prev { place(tones[(idx % 3) + 1], prev + walk_dir * 4, o.low, o.high) } else { k }
                }
                "approach" => {
                    let target = place(next.bass, prev, o.low, o.high);
                    // Chromatic from below or above (whichever is closer to
                    // where the line is), sometimes the fifth of the target.
                    let r = rng.f64();
                    if r < 0.2 && target + 7 <= o.high as i32 {
                        target + 7
                    } else if prev < target || (prev == target && r < 0.6) {
                        target - 1
                    } else {
                        target + 1
                    }
                }
                _ => rootk,
            };
            let mut key = key.clamp(o.low as i32, o.high as i32 + 3);
            if o.octave_jumps && *at - at.floor() > 0.3 && role != "approach" {
                jump = !jump;
                if jump && key + 12 <= o.high as i32 + 7 {
                    key += 12;
                }
            }
            // Human feel: drifting lean (neighbouring notes related), small jitter,
            // loudness alive but not random.
            drift = 0.7 * drift + 0.3 * rng.gauss() * o.spread_ms;
            let ms = o.lean_ms + drift + 0.5 * rng.gauss() * o.spread_ms;
            // Nothing sounds before the part begins.
            let beat = (bar_start + at + kick_off + if kick_off.abs() > 0.0 { 0.0 } else { ms / beat_ms }).max(0.0);
            let v = e.vel as f64 * (1.0 + 0.06 * rng.gauss()) + if si == 0 { 4.0 } else { 0.0 };
            out.push(BassNote { beat, len: *len, key: key as u8, vel: v.round().clamp(20.0, 127.0) as u8 });
            if role != "octave" {
                prev = key;
            }
        }
    }
    out
}

/// What the band heard, for style suggestions.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct FeelHint {
    /// 0 straight .. 1 swung.
    pub swing: f64,
    /// Guitar onsets per beat (0 if unknown).
    pub density: f64,
    pub beats_per_bar: f64,
    /// Style words from the drummer's groove or the user ("funk", "jazz/swing").
    pub genre: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Suggestion {
    pub name: String,
    pub label: String,
    pub score: f64,
    pub why: String,
}

/// The three best-fitting styles for a tempo and feel, best first.
pub fn suggest(styles: &[BassStyle], bpm: f64, hint: &FeelHint) -> Vec<Suggestion> {
    let mut v: Vec<Suggestion> = styles
        .iter()
        .map(|s| {
            let bpb = if hint.beats_per_bar > 0.0 { hint.beats_per_bar } else { 4.0 };
            let meter = if (s.beats_per_bar - bpb).abs() < 1e-6 { 1.0 } else if bpb % s.beats_per_bar == 0.0 { 0.5 } else { 0.05 };
            let tempo = if bpm >= s.tempo[0] && bpm <= s.tempo[1] {
                1.0
            } else {
                let d = if bpm < s.tempo[0] { (s.tempo[0] / bpm).ln() } else { (bpm / s.tempo[1]).ln() };
                (-(d * d) / (2.0 * 0.12 * 0.12)).exp()
            };
            let swing = 1.0 - (s.swing - hint.swing.clamp(0.0, 1.0)).abs();
            let per_beat = s.events.iter().filter(|e| e.keep < 2).count() as f64 / s.beats_per_bar;
            let density = if hint.density > 0.0 {
                let r = (per_beat / (hint.density * 0.6).max(0.3)).ln();
                0.4 + 0.6 * (-(r * r) / 2.0).exp()
            } else {
                1.0
            };
            let genre = match &hint.genre {
                Some(g) => {
                    let g = g.to_lowercase();
                    if s.genres.iter().any(|x| g.split(['/', '-', ' ']).any(|w| w == x)) { 1.6 } else { 0.8 }
                }
                None => 1.0,
            };
            let score = meter * tempo * (0.5 + 0.5 * swing) * density * genre;
            Suggestion {
                name: s.name.clone(),
                label: s.label.clone(),
                score,
                why: format!("tempo fit {tempo:.2}, swing fit {swing:.2}, density fit {density:.2}, genre x{genre:.1}"),
            }
        })
        .collect();
    v.sort_by(|a, b| b.score.partial_cmp(&a.score).unwrap());
    v.truncate(3);
    v
}
