//! Reads a whole Groove MIDI Dataset file (every bar, its tempo and meter) into
//! a `Pattern` on the kit's keys.

use crate::pattern::{DrumHit, Pattern};
use anyhow::{Context, Result, bail};
use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use std::path::Path;

pub fn read_gmd(path: &Path) -> Result<Pattern> {
    let data = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    parse_gmd(&data)
}

pub fn parse_gmd(data: &[u8]) -> Result<Pattern> {
    let smf = Smf::parse(data).context("not a MIDI file")?;
    let ppq = match smf.header.timing {
        Timing::Metrical(t) => t.as_int() as f64,
        _ => bail!("MIDI file uses timecode timing"),
    };
    let mut bpm: Option<f64> = None;
    let mut meter: Option<(u8, u8)> = None;
    let mut hits = Vec::new();
    for track in &smf.tracks {
        let mut tick: u64 = 0;
        for ev in track {
            tick += ev.delta.as_int() as u64;
            match ev.kind {
                TrackEventKind::Meta(MetaMessage::Tempo(t)) => {
                    if bpm.is_none() {
                        bpm = Some(60_000_000.0 / t.as_int() as f64);
                    }
                }
                TrackEventKind::Meta(MetaMessage::TimeSignature(n, d, _, _)) => {
                    if meter.is_none() {
                        meter = Some((n, 1u8 << d.min(5)));
                    }
                }
                TrackEventKind::Midi { message: MidiMessage::NoteOn { key, vel }, .. } if vel.as_int() > 0 => {
                    if let Some(k) = kit::groove::td11_to_naked(key.as_int()) {
                        hits.push(DrumHit { beat: tick as f64 / ppq, key: k, vel: vel.as_int() });
                    }
                }
                _ => {}
            }
        }
    }
    if hits.is_empty() {
        bail!("no drum hits");
    }
    let bpm = bpm.unwrap_or(120.0);
    let meter = meter.unwrap_or((4, 4));
    let mut p = Pattern { bpm, meter, beats: 0.0, grid: 4, hits };
    p.sort();
    let bpb = p.beats_per_bar();
    let last = p.hits.last().unwrap().beat;
    // A final hit just before a bar line stays in the last bar (as a late hit)
    // rather than opening a bar that never comes.
    let bars = (last / bpb).floor().max(0.0) as u32 + 1;
    p.beats = bars as f64 * bpb;
    p.grid = crate::pattern::best_grid(&p.hits);
    Ok(p)
}
