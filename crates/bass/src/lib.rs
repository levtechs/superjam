//! `bass`: a bass derived from a guitar, three ways.
//!
//! 1. Live ([`live`]): a Faust block (`recipes/bass-octave.dsp` + `.json`) that follows each
//!    string cycle and plays it an octave down, shaped like a bass string. No grains, no delay
//!    line; see `docs/bass-results.md` for its delay and tracking numbers.
//! 2. Recorded, shifted ([`shift`] + [`shape`]): the take an octave lower, offline and
//!    pitch-synchronous, then bass shaping.
//! 3. Recorded, replayed ([`read`] + [`replay`]): the notes read from the take with the player's
//!    timing, loudness, lengths, slides and dead notes, played on the sampled bass.
//!
//! [`from_take`] does 2 and 3 in one call.

pub mod dsp;
pub mod live;
pub mod measure;
pub mod read;
pub mod replay;
pub mod shape;
pub mod shift;
pub mod testline;

use anyhow::Result;
use kit::Stem;
pub use read::{Grid, ReadNote};

#[derive(Clone, Debug)]
pub struct Options {
    /// Tighten note starts toward a grid (way 3 only).
    pub grid: Option<Grid>,
    /// Shaping for way 2.
    pub shape: shape::Shape,
    /// Instrument for way 3 (`inst::load` name).
    pub instrument: String,
    pub seed: u64,
    /// Skip way 3 (no instrument rendering).
    pub skip_replay: bool,
}

impl Default for Options {
    fn default() -> Self {
        Options { grid: None, shape: shape::Shape::default(), instrument: "bass".into(), seed: 1, skip_replay: false }
    }
}

pub struct Take {
    /// Notes at guitar pitch, as played (before any grid).
    pub notes: Vec<ReadNote>,
    /// The notes played on the bass (bass pitch, after the grid).
    pub bass_notes: Vec<inst::Note>,
    /// Way 2: the take an octave down, shaped. Same length as the input.
    pub shifted: Stem,
    /// Way 3: the notes on the sampled bass. Empty when skipped.
    pub replayed: Stem,
    /// Name of the instrument that played way 3 ("synth-bass" when the samples are missing).
    pub replay_instrument: String,
}

/// Ways 2 and 3 for a recorded single-note guitar take (mono).
pub fn from_take(samples: &[f32], rate: u32, opt: &Options) -> Result<Take> {
    let tr = shift::track(samples, rate);
    let notes = read::read(samples, rate, &tr);
    let down = shift::octave_down_with(samples, rate, &tr);
    let onsets: Vec<f64> = notes.iter().filter(|n| !n.slid).map(|n| n.start_s).collect();
    let shaped = shape::shape(&down, rate, &onsets, Some(&tr), &opt.shape);
    let mut timed = notes.clone();
    if let Some(g) = &opt.grid {
        read::tighten(&mut timed, g);
    }
    let total_s = samples.len() as f64 / rate as f64;
    let (replayed, replay_instrument, bass_notes) = if opt.skip_replay {
        (Stem::default(), String::new(), vec![])
    } else {
        let ins = inst::load(&opt.instrument)?;
        let range = ins.range();
        let bn = timed.iter().map(|n| inst::Note { start_s: n.start_s, dur_s: n.dur_s, key: replay::bass_key(n.midi, range), vel: n.vel }).collect();
        (replay::render(ins.as_ref(), &timed, rate, total_s, opt.seed), ins.name().to_string(), bn)
    };
    Ok(Take { notes, bass_notes, shifted: dsp::stereo(shaped), replayed, replay_instrument })
}
