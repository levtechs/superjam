//! The band: a drummer and a bassist that follow a guitarist and sound like
//! people. See `docs/band-results.md` for what is here and how well it works.
//!
//! - `index`: the groove library index (cached on disk).
//! - `follow`: rank grooves against what was heard in a guitar phrase, or by words.
//! - `feel`: human timing and loudness measured from real drummers, `flatten` and `humanize`.
//! - `stats`: the numbers used to compare a groove with the real drummer's.
//! - `tab`: drum-tab text, both ways, keeping per-hit offsets and loudness.
//! - `edit`: one-step edits that keep the human offsets.
//! - `bass`: bass styles as data, note generation from chords, suggestions.

pub mod dataset;
pub mod index;
pub mod midi;
pub mod pattern;
pub mod rng;

pub use index::{FileInfo, Index};
pub use pattern::{DrumHit, Inst, Pattern, flatten};
pub mod feel;
pub mod stats;
pub mod bass;
pub mod edit;
pub mod follow;
pub mod tab;
pub mod hand;
