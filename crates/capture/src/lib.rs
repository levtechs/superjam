//! Capture: the always-on tape, phrases, rough selection, best pass, tighten, retakes and the
//! loop-ready result. See docs/plan.md sections 4 and 6.
//!
//! Real-time rule: only [`tape::TapeWriter::write`] runs on the audio thread. Everything else is
//! offline, on another thread, working on copies read from the tape.

pub mod artefacts;
pub mod bestpass;
pub mod clock;
pub mod keep;
pub mod loopclip;
pub mod phrase;
pub mod repeats;
pub mod select;
pub mod take;
pub mod tape;
pub mod tighten;

pub use keep::{Kept, KeepOptions, keep};
pub use phrase::{Phrase, PhraseParams, phrases};
pub use select::{Selection, snap};
pub use take::{Pass, PhraseTakes};
pub use tape::{Stamp, Tape, TapeWriter, tape};
pub use tighten::{Marker, StretchMethod, TightenParams, TightenPlan};
