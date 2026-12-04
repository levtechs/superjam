//! Songs: sections with chords and parts, an order, and a render that plays
//! the band straight through it, tails ringing across the borders.
//!
//! - `model`: the song as JSON (ticks, 960 per quarter note).
//! - `theory`: chord names, guitar shapes and keyboard voicings.
//! - `perform`: what each player does, in seconds (drums from real drummers'
//!   recordings, bass from the band styles, comping over the chords).
//! - `render`: stems per source and the session's mixer.
//! - `picture`: the song spectrogram with section borders and part lanes.
//! - `store`: versions kept in the session folder, undo.
//! - `stretch`: time-stretch with the pitch kept, for takes at a new tempo.

pub mod balance;
pub mod cache;
pub mod draft;
pub mod edits;
pub mod guard;
pub mod library;
pub mod lineups;
pub mod model;
pub mod perform;
pub mod picture;
pub mod playtab;
pub mod render;
pub mod saved_mix;
pub mod store;
pub mod stem_disk;
pub mod stretch;
pub mod takes;
pub mod theory;
pub mod track_render;
pub mod tracks;

pub use model::{BassPart, DrumPart, NotePart, Section, Song, TPQ, Take, WNote};
pub use perform::{Performance, Placed, perform};
pub use render::{SongRender, render_song, section_loops};
