//! Offline rendering and everything that turns sound into facts: the loops
//! that play, the mixer (the same one the player runs live), measurements,
//! test signals, pictures and the checks a new block has to pass.

pub mod canvas;
pub mod check;
pub mod measure;
pub mod mix;
pub mod picture;
pub mod probe;
pub mod sources;

pub use kit::Stem;

/// Everything runs at this rate.
pub const RATE: u32 = 48_000;
