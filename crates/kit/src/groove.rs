//! Reads a recorded drummer performance (Groove MIDI Dataset files) and maps
//! its notes onto the kit.

use crate::player::Hit;
use anyhow::{Context, Result, bail};
use midly::{MetaMessage, MidiMessage, Smf, Timing, TrackEventKind};
use std::path::Path;

pub struct Groove {
    pub hits: Vec<Hit>,
    pub bpm: f64,
    /// Length of the excerpt in beats.
    pub beats: f64,
}

/// The dataset was played on a Roland TD-11; this maps its notes to the key
/// layout of the Naked Drums kit.
pub fn td11_to_naked(note: u8) -> Option<u8> {
    Some(match note {
        36 => 36,      // kick
        38 => 38,      // snare head
        40 => 40,      // snare rim shot
        37 => 37,      // side stick
        48 | 50 => 48, // high tom
        45 | 47 => 45, // mid tom
        43 | 58 => 43, // floor tom
        42 | 22 => 42, // hi-hat closed
        46 => 46,      // hi-hat open bow -> half open
        26 => 49,      // hi-hat open edge -> open
        44 => 44,      // hi-hat pedal
        49 | 55 => 55, // crash 1
        57 | 52 => 57, // crash 2
        51 | 59 => 51, // ride
        53 => 53,      // ride bell
        _ => return None,
    })
}

/// Takes `bars` bars of 4/4 starting at `start_bar` (counted from 0).
pub fn load_gmd(path: &Path, start_bar: u32, bars: u32) -> Result<Groove> {
    let data = std::fs::read(path).with_context(|| format!("cannot read {}", path.display()))?;
    let smf = Smf::parse(&data).context("not a MIDI file")?;
    let ppq = match smf.header.timing {
        Timing::Metrical(t) => t.as_int() as f64,
        _ => bail!("MIDI file uses timecode timing"),
    };
    let mut bpm = 120.0;
    let mut notes: Vec<(f64, u8, u8)> = Vec::new();
    for track in &smf.tracks {
        let mut tick: u64 = 0;
        for ev in track {
            tick += ev.delta.as_int() as u64;
            match ev.kind {
                TrackEventKind::Meta(MetaMessage::Tempo(t)) => {
                    if tick == 0 || notes.is_empty() {
                        bpm = 60_000_000.0 / t.as_int() as f64;
                    }
                }
                TrackEventKind::Midi { message: MidiMessage::NoteOn { key, vel }, .. } if vel.as_int() > 0 => {
                    notes.push((tick as f64 / ppq, key.as_int(), vel.as_int()));
                }
                _ => {}
            }
        }
    }
    let beats = bars as f64 * 4.0;
    let from = start_bar as f64 * 4.0;
    // A hit a little before the first beat belongs to this excerpt, not the last.
    let early = 0.12;
    let mut hits = Vec::new();
    for (b, key, vel) in notes {
        if b >= from - early && b < from + beats - early {
            if let Some(k) = td11_to_naked(key) {
                hits.push(Hit { beat: b - from, key: k, vel });
            }
        }
    }
    if hits.is_empty() {
        bail!("no drum hits in bars {}..{} of {}", start_bar, start_bar + bars, path.display());
    }
    Ok(Groove { hits, bpm, beats })
}
