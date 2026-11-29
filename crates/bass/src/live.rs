//! Way 1: the live block. The Faust program and manifest live in `recipes/`; this module runs
//! them offline through the app's own block host, so what is measured is what the app plays.

use anyhow::{Context, Result};
use pedal::{BlockDef, BlockRt, Manifest};
use std::path::PathBuf;

pub const DSP: &str = include_str!("../recipes/bass-octave.dsp");
pub const MANIFEST: &str = include_str!("../recipes/bass-octave.json");

pub fn manifest() -> Result<Manifest> {
    serde_json::from_str(MANIFEST).context("bass-octave.json")
}

/// Compiles the block (needs node and `tools/faust`, as the app does).
pub fn compile_block(code: &str) -> Result<BlockDef> {
    let dir: PathBuf = std::env::temp_dir().join(format!("superjam-bass-{}", std::process::id()));
    let c = pedal::compile(code, "bass_octave", &dir).map_err(|e| anyhow::anyhow!("{}", e.message))?;
    BlockDef::from_parts(manifest()?, &c)
}

/// Runs a mono signal through the block at `slider`, with option values.
pub fn run(def: &BlockDef, x: &[f32], rate: u32, slider: f32, options: &[(&str, f32)]) -> Result<Vec<f32>> {
    let mut rt = BlockRt::new(def, rate, true)?;
    for (id, v) in options {
        rt.set_option(id, *v);
    }
    rt.set_slider(slider);
    rt.snap();
    let mut l = x.to_vec();
    let mut r = x.to_vec();
    for (a, b) in l.chunks_mut(256).zip(r.chunks_mut(256)) {
        rt.process(a, b);
    }
    if let Some(f) = rt.fault {
        anyhow::bail!("block fault: {}", f.text());
    }
    Ok(l)
}
