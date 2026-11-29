//! Plain-text summary of an [`Analysis`] for an AI agent that cannot hear.
//!
//! Example:
//! ```text
//! length 9.60 s, 48000 Hz
//! tempo 100.2 bpm (alternatives: 50.1 bpm 0.21, 200.4 bpm 0.08), 4/4, bar 1 at 0.48 s, 4 bars [in-house]
//! key A minor (confidence 0.71; next C major)
//! chords per beat, | = bar line, . = same chord:
//!   1 | Am . . . | F . . . | C . . . | G . . . |
//! onsets 32 (3.3 per s), first 0.48 s, last 9.12 s
//! notes (bar.beat note string:fret length-in-beats):
//!   1.1 A3 3:2 0.5 | 1.2 C4 2:1 0.5 | ...
//! ```

use crate::Analysis;
use crate::dsp::note_name;
use crate::notes::guitar_position;
use std::fmt::Write;

pub fn summary(a: &Analysis) -> String {
    let mut s = String::new();
    let _ = writeln!(s, "length {:.2} s, {} Hz", a.duration, a.sample_rate);
    match &a.grid {
        Some(g) => {
            let alts: Vec<String> =
                g.candidates.iter().skip(1).map(|c| format!("{:.1} bpm {:.2}", c.bpm, c.score)).collect();
            let first = g.beats.first().copied().unwrap_or(0.0);
            let last = g.beats.last().copied().unwrap_or(0.0);
            let bars = ((last - g.bar_one()) / g.bar_seconds()).ceil().max(1.0) as usize;
            let _ = writeln!(
                s,
                "tempo {:.1} bpm (alternatives: {}), {}/4, bar 1 at {:.2} s, {} bars, beats {:.2}..{:.2} s [{}]",
                g.bpm,
                if alts.is_empty() { "none".into() } else { alts.join(", ") },
                g.beats_per_bar,
                g.bar_one(),
                bars,
                first,
                last,
                g.method
            );
        }
        None => {
            let _ = writeln!(s, "tempo unknown (too few onsets)");
        }
    }
    let _ = writeln!(
        s,
        "key {} (confidence {:.2}; next {})",
        a.key.key.name(),
        a.key.confidence,
        a.key.alternatives.first().map(|k| k.0.name()).unwrap_or_default()
    );
    if let (Some(g), false) = (&a.grid, a.chords.is_empty()) {
        let _ = writeln!(s, "chords per {}, | = bar line, . = same chord:", if a.chords.len() >= g.beats.len() { "beat" } else { "half bar" });
        s.push_str(&chord_chart(a));
    }
    if let (Some(f), Some(l)) = (a.onsets.first(), a.onsets.last()) {
        let _ = writeln!(
            s,
            "onsets {} ({:.1} per s), first {:.2} s, last {:.2} s",
            a.onsets.len(),
            a.onsets.len() as f64 / a.duration.max(1e-3),
            f.time,
            l.time
        );
    } else {
        let _ = writeln!(s, "onsets 0");
    }
    if a.single_line && !a.notes.is_empty() {
        let _ = writeln!(s, "notes (bar.beat note string:fret length-in-beats):");
        let mut line = String::from("  ");
        for (i, n) in a.notes.iter().enumerate() {
            let pos = match &a.grid {
                Some(g) => {
                    let b = g.beat_of(n.start);
                    let bar = (b / g.beats_per_bar as f64).floor();
                    let beat = b - bar * g.beats_per_bar as f64;
                    format!("{}.{:.2}", bar as i64 + 1, beat + 1.0)
                }
                None => format!("{:.2}s", n.start),
            };
            let len = match &a.grid {
                Some(g) => format!("{:.2}", n.length / g.period),
                None => format!("{:.2}s", n.length),
            };
            let tab = guitar_position(n.midi).map(|(st, fr)| format!("{st}:{fr}")).unwrap_or("-".into());
            let _ = write!(line, "{} {} {} {}", pos, note_name(n.midi as i32), tab, len);
            if i + 1 < a.notes.len() {
                line.push_str(" | ");
            }
            if line.len() > 100 {
                s.push_str(line.trim_end_matches(" | "));
                s.push('\n');
                line = String::from("  ");
            }
        }
        if line.trim().len() > 0 {
            s.push_str(&line);
            s.push('\n');
        }
    } else {
        let _ = writeln!(s, "notes: not a single line (chords or several voices)");
    }
    s
}

/// One row per 4 bars; each chord cell is a beat (or half bar).
pub fn chord_chart(a: &Analysis) -> String {
    let Some(g) = &a.grid else { return String::new() };
    let bpb = g.beats_per_bar as f64;
    let mut out = String::new();
    let mut prev = String::new();
    let mut cur_bar: Option<i64> = None;
    let mut bars_on_line = 0;
    let mut line = String::new();
    for c in &a.chords {
        let b = g.beat_of(c.start + 1e-3);
        let bar = (b / bpb).floor() as i64;
        if cur_bar != Some(bar) {
            if bars_on_line == 4 {
                out.push_str(&line);
                out.push_str(" |\n");
                line.clear();
                bars_on_line = 0;
            }
            if line.is_empty() {
                let _ = write!(line, "  {:>2} |", bar + 1);
            } else {
                line.push_str(" |");
            }
            cur_bar = Some(bar);
            bars_on_line += 1;
        }
        let cell = if c.label == prev { ".".to_string() } else { c.label.clone() };
        let _ = write!(line, " {cell}");
        prev = c.label.clone();
    }
    if !line.is_empty() {
        out.push_str(&line);
        out.push_str(" |\n");
    }
    out
}
