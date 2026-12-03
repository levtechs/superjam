//! The one reader of sound files: WAV (8/16/24/32-bit integer, 32-bit float) and FLAC.
//!
//! Projects keep their sounds as FLAC. A song saved before that names `sounds/x.wav`; once the
//! project's sounds are converted only `sounds/x.flac` is left, and [`find`] gives that one. Every
//! piece of code that reads a project sound goes through [`read`] or [`info`], so both forms work
//! everywhere.

use anyhow::{Context, Result, bail};
use std::path::{Path, PathBuf};

/// A decoded sound: samples interleaved, -1..1.
#[derive(Clone, Debug, PartialEq)]
pub struct Sound {
    pub rate: u32,
    pub channels: usize,
    pub samples: Vec<f32>,
}

impl Sound {
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1)
    }

    /// One channel (a channel past the last gives the last).
    pub fn channel(&self, c: usize) -> Vec<f32> {
        let n = self.channels.max(1);
        let c = c.min(n - 1);
        self.samples.iter().skip(c).step_by(n).copied().collect()
    }

    /// The channels averaged into one.
    pub fn mono(&self) -> Vec<f32> {
        let n = self.channels.max(1);
        if n == 1 {
            return self.samples.clone();
        }
        let k = 1.0 / n as f32;
        self.samples.chunks(n).map(|f| f.iter().sum::<f32>() * k).collect()
    }

    /// Left and right (a mono sound gives the same samples twice; channels after the second are left out).
    pub fn stereo(&self) -> (Vec<f32>, Vec<f32>) {
        let l = self.channel(0);
        let r = if self.channels >= 2 { self.channel(1) } else { l.clone() };
        (l, r)
    }
}

/// What a sound file holds, without decoding it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Info {
    pub rate: u32,
    pub channels: usize,
    pub frames: u64,
    pub bits: u16,
    pub float: bool,
}

fn is_flac(p: &Path) -> bool {
    p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("flac"))
}

/// The file to read for `p`: `p` when it exists, else the FLAC that replaced a converted WAV (`x.wav` ->
/// `x.flac`), else `p` (opening it then says it is missing).
pub fn find(p: &Path) -> PathBuf {
    if p.is_file() {
        return p.to_path_buf();
    }
    if p.extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("wav")) {
        let f = p.with_extension("flac");
        if f.is_file() {
            return f;
        }
    }
    p.to_path_buf()
}

/// True when `p` or the FLAC that replaced it is there.
pub fn exists(p: &Path) -> bool {
    find(p).is_file()
}

/// Reads a WAV or FLAC file (found with [`find`]).
pub fn read(p: &Path) -> Result<Sound> {
    found(p, |f| if is_flac(f) { flac(f, None) } else { wav(f, None) })
}

/// Reads at most `max_frames` frames from the start.
pub fn read_start(p: &Path, max_frames: usize) -> Result<Sound> {
    found(p, |f| if is_flac(f) { flac(f, Some(max_frames)) } else { wav(f, Some(max_frames)) })
}

/// Runs `go` on the file found for `p`. The WAV can be converted between `find` and opening it: then
/// the FLAC is there, and `go` runs again on it.
fn found<T>(p: &Path, go: impl Fn(&Path) -> Result<T>) -> Result<T> {
    let f = find(p);
    match go(&f) {
        Err(_) if !f.is_file() && f != find(p) => go(&find(p)),
        r => r,
    }
}

/// Rate, channels, length and depth of a WAV or FLAC file.
pub fn info(p: &Path) -> Result<Info> {
    found(p, info_exact)
}

fn info_exact(f: &Path) -> Result<Info> {
    if is_flac(&f) {
        let r = claxon::FlacReader::open(&f).with_context(|| format!("cannot open {}", f.display()))?;
        let s = r.streaminfo();
        Ok(Info { rate: s.sample_rate, channels: s.channels as usize, frames: s.samples.unwrap_or(0), bits: s.bits_per_sample as u16, float: false })
    } else {
        let r = hound::WavReader::open(&f).with_context(|| format!("cannot open {}", f.display()))?;
        let s = r.spec();
        Ok(Info { rate: s.sample_rate, channels: s.channels as usize, frames: r.duration() as u64, bits: s.bits_per_sample, float: s.sample_format == hound::SampleFormat::Float })
    }
}

fn wav(f: &Path, max: Option<usize>) -> Result<Sound> {
    let mut r = hound::WavReader::open(f).with_context(|| format!("cannot open {}", f.display()))?;
    let s = r.spec();
    let n = s.channels.max(1) as usize;
    let keep = max.map(|m| m.saturating_mul(n)).unwrap_or(usize::MAX);
    let samples: Vec<f32> = match s.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().take(keep).collect::<std::result::Result<_, _>>(),
        hound::SampleFormat::Int => {
            if s.bits_per_sample == 0 || s.bits_per_sample > 32 {
                bail!("{} has {} bits per sample", f.display(), s.bits_per_sample);
            }
            let k = 1.0 / (1u64 << (s.bits_per_sample - 1)) as f32;
            r.samples::<i32>().take(keep).map(|x| x.map(|x| x as f32 * k)).collect::<std::result::Result<_, _>>()
        }
    }
    .with_context(|| format!("cannot read {}", f.display()))?;
    Ok(Sound { rate: s.sample_rate, channels: n, samples })
}

/// The FLAC tag holding the gain a sound louder than full scale was stored with (`SUPERJAM_GAIN=1.0346`):
/// the samples read are multiplied by it.
pub const GAIN_TAG: &str = "SUPERJAM_GAIN";

fn flac(f: &Path, max: Option<usize>) -> Result<Sound> {
    let mut r = claxon::FlacReader::open(f).with_context(|| format!("cannot open {}", f.display()))?;
    let s = r.streaminfo();
    let n = (s.channels as usize).max(1);
    // A sound louder than full scale is stored scaled down, with the gain that brings it back.
    let gain = r.get_tag(GAIN_TAG).next().and_then(|g| g.trim().parse::<f32>().ok()).filter(|g| g.is_finite() && *g > 0.0).unwrap_or(1.0);
    let k = gain / (1u64 << (s.bits_per_sample - 1)) as f32;
    let total = s.samples.unwrap_or(0) as usize;
    let cap = max.map(|m| m.min(total)).unwrap_or(total);
    let mut samples = Vec::with_capacity(cap.saturating_mul(n));
    let mut blocks = r.blocks();
    let mut buf = Vec::new();
    let mut got = 0usize;
    // Block by block (much faster than sample by sample); the same values.
    while let Some(b) = blocks.read_next_or_eof(buf).with_context(|| format!("cannot decode {}", f.display()))? {
        let len = (b.duration() as usize).min(max.map(|m| m - got).unwrap_or(usize::MAX));
        let chans: Vec<&[i32]> = (0..n).map(|c| b.channel(c as u32)).collect();
        for i in 0..len {
            for c in &chans {
                samples.push(c[i] as f32 * k);
            }
        }
        got += len;
        buf = b.into_buffer();
        if max.is_some_and(|m| got >= m) {
            break;
        }
    }
    Ok(Sound { rate: s.sample_rate, channels: n, samples })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("kit-sound-file-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    fn write_wav24(p: &Path, ch: u16, v: &[i32]) {
        let spec = hound::WavSpec { channels: ch, sample_rate: 44100, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(p, spec).unwrap();
        v.iter().for_each(|x| w.write_sample(*x).unwrap());
        w.finalize().unwrap();
    }

    fn signal(n: usize) -> Vec<i32> {
        (0..n).map(|i| ((i as f64 * 0.013).sin() * 6_000_000.0 + (i as f64 * 0.31).sin() * 900_000.0) as i32).collect()
    }

    #[test]
    fn flac_and_wav_give_the_same_samples() {
        let d = dir("same");
        let wav = d.join("x.wav");
        write_wav24(&wav, 2, &signal(20_000));
        let flac = d.join("y.flac");
        let ok = std::process::Command::new("/usr/bin/afconvert").args(["-f", "flac", "-d", "flac"]).arg(&wav).arg(&flac).status().map(|s| s.success()).unwrap_or(false);
        if !ok {
            eprintln!("afconvert is not here: FLAC not compared");
            return;
        }
        let a = read(&wav).unwrap();
        let b = read(&flac).unwrap();
        assert_eq!((a.rate, a.channels, a.frames()), (b.rate, b.channels, b.frames()));
        assert_eq!(a.samples, b.samples, "the FLAC is lossless");
        let (ia, ib) = (info(&wav).unwrap(), info(&flac).unwrap());
        assert_eq!((ia.rate, ia.channels, ia.frames, ia.bits), (ib.rate, ib.channels, ib.frames, ib.bits));
        let s = read_start(&flac, 5000).unwrap();
        assert_eq!(s.frames(), 5000);
        assert_eq!(&s.samples[..], &a.samples[..10_000]);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn a_converted_wav_is_found_as_flac() {
        let d = dir("find");
        let wav = d.join("x.wav");
        // afconvert writes a broken FLAC for a file shorter than one of its blocks (4608 frames).
        write_wav24(&wav, 1, &signal(10_000));
        let before = read(&wav).unwrap();
        let flac = d.join("x.flac");
        let ok = std::process::Command::new("/usr/bin/afconvert").args(["-f", "flac", "-d", "flac"]).arg(&wav).arg(&flac).status().map(|s| s.success()).unwrap_or(false);
        if !ok {
            return;
        }
        std::fs::remove_file(&wav).unwrap();
        assert_eq!(find(&wav), flac);
        assert!(exists(&wav));
        assert_eq!(read(&wav).unwrap(), before);
        assert!(read(&d.join("none.wav")).is_err());
        let _ = std::fs::remove_dir_all(&d);
    }
}
