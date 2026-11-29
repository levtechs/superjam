//! Wrapper around the `beat-this` crate (MIT): a small pretrained beat/downbeat tracker run with the
//! pure-Rust `rten` runtime. The model files are loaded from disk at run time.

use anyhow::{Context, Result};
use beat_this::{BeatThis, RtenRuntime, Runtime};
use std::path::{Path, PathBuf};

type RtenModel = <RtenRuntime as Runtime>::Model;

pub struct BeatThisTracker {
    inner: BeatThis<RtenModel>,
}

pub struct BeatThisResult {
    pub beats: Vec<f64>,
    pub downbeats: Vec<f64>,
}

/// Default model folder: `$SUPERJAM_MODELS/beat-this`, else
/// `~/Library/Application Support/superjam/testdata/models/beat-this`.
pub fn default_model_dir() -> PathBuf {
    if let Ok(d) = std::env::var("SUPERJAM_MODELS") {
        return PathBuf::from(d).join("beat-this");
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
    PathBuf::from(home).join("Library/Application Support/superjam/testdata/models/beat-this")
}

impl BeatThisTracker {
    /// Loads `mel_spectrogram.onnx` and `beat_this_small.onnx` (or `beat_this.onnx` if present) from `dir`.
    pub fn load(dir: &Path) -> Result<Self> {
        let mel = dir.join("mel_spectrogram.onnx");
        let full = dir.join("beat_this.onnx");
        let beat = if full.exists() { full } else { dir.join("beat_this_small.onnx") };
        let inner = BeatThis::new(&RtenRuntime, &mel, &beat)
            .with_context(|| format!("loading beat-this models from {}", dir.display()))?;
        Ok(BeatThisTracker { inner })
    }

    pub fn load_default() -> Result<Self> {
        Self::load(&default_model_dir())
    }

    pub fn track(&mut self, x: &[f32], sr: u32) -> Result<BeatThisResult> {
        let a = self.inner.analyze_audio(x, sr)?;
        Ok(BeatThisResult {
            beats: a.beats.iter().map(|&b| b as f64).collect(),
            downbeats: a.downbeats.iter().map(|&b| b as f64).collect(),
        })
    }
}
