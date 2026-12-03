//! Sampled drum kits: a small SFZ reader, a player that keeps every microphone
//! of one hit together, and a reader for recorded drummer performances.

pub mod groove;
pub mod player;
pub mod sfz;
pub mod sound_file;

pub use groove::{Groove, load_gmd};
pub use player::{Hit, Kit, Stem, TimedHit, hermite, resample_loop};
pub use sfz::{Region, Sfz};
