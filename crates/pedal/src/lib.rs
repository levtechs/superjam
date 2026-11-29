//! A "block" is one named effect with one strength slider.
//!
//! The sound of a block is a small Faust program compiled to WebAssembly. This
//! crate hosts that program, and owns everything the program must not be
//! trusted with: the slider (exact bypass at zero, smoothing, the mapping from
//! slider position to the program's own parameters), loudness compensation,
//! and the guards that keep a bad program from hurting the output.

pub mod block;
pub mod chain;
pub mod faust;
pub mod host;
pub mod manifest;

pub use block::{BlockDef, BlockRt, Fault};
pub use chain::{Chain, ChainSlot, Limiter};
pub use faust::{CompileError, Compiled, FaustInfo, ParamInfo, compile};
pub use host::{Dsp, DspModule};
pub use manifest::{Direction, Intent, Manifest, OptionSpec, ParamCurve, Scale, SliderSpec};

pub fn db_to_lin(db: f32) -> f32 {
    10f32.powf(db / 20.0)
}

pub fn lin_to_db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}
