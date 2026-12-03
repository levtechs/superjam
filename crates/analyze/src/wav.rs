//! WAV in/out (mono mixdown on read).

use anyhow::{Result, bail};
use std::path::Path;

pub fn read_mono(path: &Path) -> Result<(Vec<f32>, u32)> {
    let s = kit::sound_file::read(path)?;
    if s.samples.is_empty() {
        bail!("empty sound file {}", path.display());
    }
    Ok((s.mono(), s.rate))
}

/// Writes 32-bit float mono.
pub fn write_mono(path: &Path, x: &[f32], sr: u32) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let spec = hound::WavSpec { channels: 1, sample_rate: sr, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(path, spec)?;
    for &s in x {
        w.write_sample(s)?;
    }
    w.finalize()?;
    Ok(())
}
