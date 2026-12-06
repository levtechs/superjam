//! Recorded takes: WAV files placed into a lane of a section, played at the
//! section's tempo, mixed into the lane's stem with short edge fades. A take
//! played at another tempo is time-stretched from the original file to fit
//! (pitch kept, `stretch`); at its own tempo the file plays sample for sample.

use crate::model::{Section, Take};
use anyhow::{Context, Result, bail};
use kit::Stem;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// A take placed on the song's timeline.
#[derive(Clone, Debug)]
pub struct PlacedTake {
    pub id: String,
    pub lane: String,
    pub section: String,
    /// Which time the section plays (0 = its first time in the order).
    pub nth: usize,
    pub name: String,
    pub path: PathBuf,
    pub start_s: f64,
    pub dur_s: f64,
    pub src_start_s: f64,
    /// Loop length in seconds when looped (a whole number of bars).
    pub loop_s: Option<f64>,
    pub gain: f32,
    /// Seconds played for each second of the file (1 = as recorded; 1.04 = 4% slower).
    /// `src_start_s` and `loop_s` are in the stretched file's seconds.
    pub stretch: f64,
    /// Semitones the take is moved from how it was played (0 = as played).
    pub semitones: f32,
}

/// Seconds a take plays for each second of its file in this section: its played tempo
/// over the section's (1 when it was played at the section's tempo).
pub fn stretch_of(t: &Take, sec: &Section) -> f64 {
    match t.played_bpm {
        Some(p) if p != sec.tempo => p / sec.tempo,
        _ => 1.0,
    }
}

/// Fade at the take's edges and crossfade at loop joins, seconds.
const EDGE_S: f64 = 0.005;
const JOIN_S: f64 = 0.012;

pub fn resolve(dir: Option<&Path>, file: &str) -> PathBuf {
    // The same lookup as every other sound: `store:` names, FLAC copies and adopted files are found too.
    crate::tracks::resolve_file(dir, file)
}

/// Length of a WAV in seconds (reads the header only).
pub fn wav_seconds(path: &Path) -> Result<f64> {
    let i = kit::sound_file::info(path).with_context(|| format!("the take file {} cannot be opened as a sound", path.display()))?;
    Ok(i.frames as f64 / i.rate as f64)
}

/// Checks a take against its section and the session folder.
pub fn check(t: &Take, dir: Option<&Path>) -> Result<f64> {
    if !crate::model::TAKE_LANES.contains(&t.lane.as_str()) {
        bail!("take '{}': lane is guitar, lead, bass, keys or voice", t.id);
    }
    if t.at_bar < 0.0 || t.src_start_s < 0.0 || t.len_bars.is_some_and(|l| l <= 0.0) || t.loop_bars.is_some_and(|l| l <= 0.0) {
        bail!("take '{}': at_bar, src_start_s, len_bars and loop_bars must be positive", t.id);
    }
    let len = wav_seconds(&resolve(dir, &t.file))?;
    if t.src_start_s >= len {
        bail!("take '{}': src_start_s {:.2} is past the end of the file ({len:.2} s)", t.id, t.src_start_s);
    }
    Ok(len)
}

/// Places a section's takes, the section starting at `t0` seconds.
pub fn place(sec: &Section, nth: usize, t0: f64, dir: Option<&Path>) -> Result<Vec<PlacedTake>> {
    let bar_s = sec.bar_ticks() as f64 * sec.tick_s();
    let mut out = Vec::new();
    for t in &sec.takes {
        let file_len = check(t, dir)?;
        let k = stretch_of(t, sec);
        let src_start_s = t.src_start_s * k;
        let avail = (file_len - t.src_start_s) * k;
        let start = t.at_bar * bar_s;
        let loop_s = t.looped.then(|| match t.loop_bars {
            Some(b) if b > 0.0 => b * bar_s,
            _ => (avail / bar_s).round().max(1.0) * bar_s,
        });
        let dur = match (t.len_bars, loop_s) {
            (Some(l), _) => l * bar_s,
            (None, Some(_)) => (sec.seconds() - start).max(0.0),
            (None, None) => avail,
        };
        if dur <= 0.0 {
            continue;
        }
        out.push(PlacedTake {
            id: t.id.clone(),
            lane: t.lane.clone(),
            section: sec.id.clone(),
            nth,
            name: t.name.clone(),
            path: resolve(dir, &t.file),
            start_s: t0 + start,
            dur_s: dur,
            src_start_s,
            loop_s,
            gain: 10f32.powf(t.gain_db / 20.0),
            stretch: k,
            semitones: t.semitones,
        });
    }
    Ok(out)
}

struct Audio {
    rate: f64,
    ch: std::sync::Arc<Vec<Vec<f32>>>,
}

fn read(path: &Path) -> Result<Audio> {
    let s = kit::sound_file::read(path)?;
    let ch = if s.channels >= 2 { vec![s.channel(0), s.channel(1)] } else { vec![s.samples] };
    Ok(Audio { rate: s.rate as f64, ch: std::sync::Arc::new(ch) })
}

/// Mixes the takes into their lanes' stems (created when missing).
/// The file's audio played at `k` seconds per second: the file itself at 1, otherwise
/// stretched from the untouched original (kept in memory, so a tempo change is quick).
pub fn audio_at(path: &Path, k: f64) -> Result<std::sync::Arc<Vec<Vec<f32>>>> {
    crate::stretch::cached(path, k, || {
        let a = read(path)?;
        Ok(if k == 1.0 { std::sync::Arc::try_unwrap(a.ch).unwrap_or_else(|c| (*c).clone()) } else { crate::stretch::stretch(&a.ch, k, a.rate) })
    })
}

/// The file's audio played at `k` seconds per second and moved by `semis` semitones, made from
/// the untouched original in one pass (`stretch::shift`) and kept in memory like `audio_at`.
pub fn audio_moved(path: &Path, k: f64, semis: f32) -> Result<std::sync::Arc<Vec<Vec<f32>>>> {
    if semis == 0.0 {
        return audio_at(path, k);
    }
    crate::stretch::cached_moved(path, k, semis as f64, || {
        let a = read(path)?;
        Ok(crate::stretch::shift(&a.ch, k, semis as f64, a.rate))
    })
}

/// Sample rate of a WAV (header only).
pub fn wav_rate(path: &Path) -> Result<f64> {
    Ok(kit::sound_file::info(path)?.rate as f64)
}

pub fn render_into(tracks: &mut BTreeMap<String, Stem>, takes: &[PlacedTake], rate: u32, frames: usize) -> Result<()> {
    let mut files: BTreeMap<(PathBuf, u64, u32), Audio> = BTreeMap::new();
    let r = rate as f64;
    for t in takes {
        let key = (t.path.clone(), t.stretch.to_bits(), t.semitones.to_bits());
        if !files.contains_key(&key) {
            let a = if t.stretch == 1.0 && t.semitones == 0.0 { read(&t.path)? } else { Audio { rate: wav_rate(&t.path)?, ch: audio_moved(&t.path, t.stretch, t.semitones)? } };
            files.insert(key.clone(), a);
        }
        let a = &files[&key];
        let st = tracks.entry(t.lane.clone()).or_default();
        st.l.resize(st.l.len().max(frames), 0.0);
        st.r.resize(st.r.len().max(frames), 0.0);
        let s0 = (t.start_s * r).round() as usize;
        let n = ((t.dur_s * r).round() as usize).min(frames.saturating_sub(s0));
        let at = |c: usize, src_s: f64| kit::hermite(&a.ch[c.min(a.ch.len() - 1)], src_s * a.rate);
        for i in 0..n {
            let u = i as f64 / r;
            let edge = ((u / EDGE_S).min((t.dur_s - u) / EDGE_S)).clamp(0.0, 1.0) as f32;
            let mut v = [0f32; 2];
            for (c, out) in v.iter_mut().enumerate() {
                *out = match t.loop_s {
                    Some(l) => {
                        let p = u % l;
                        let x = at(c, t.src_start_s + p);
                        if u >= l && p < JOIN_S {
                            // Crossfade: the material after the loop's end fades out as the start fades in.
                            let g = (p / JOIN_S) as f32;
                            g * x + (1.0 - g) * at(c, t.src_start_s + l + p)
                        } else {
                            x
                        }
                    }
                    None => at(c, t.src_start_s + u),
                };
            }
            let g = t.gain * edge;
            st.l[s0 + i] += v[0] * g;
            st.r[s0 + i] += v[1] * g;
        }
    }
    Ok(())
}

#[cfg(test)]
mod loop_bars_tests {
    use super::*;
    use crate::model::{Section, Take};

    fn wav(path: &Path, seconds: f64) {
        let spec = hound::WavSpec { channels: 1, sample_rate: 48_000, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for i in 0..(seconds * 48_000.0) as usize {
            w.write_sample(((i as f32 * 0.05).sin() * 8000.0) as i16).unwrap();
        }
        w.finalize().unwrap();
    }

    #[test]
    fn a_looped_take_loops_every_loop_bars_when_it_is_set() {
        let dir = std::env::temp_dir().join(format!("sj-loop-bars-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        // 120 bpm, 4/4: one bar is 2 s. A 3.1 s file rounds to 2 bars when nothing is set.
        wav(&dir.join("riff.wav"), 3.1);
        let mut sec = Section::new("a");
        let mut t = Take { id: "t".into(), lane: "guitar".into(), file: "riff.wav".into(), looped: true, ..Default::default() };
        sec.takes = vec![t.clone()];
        let p = place(&sec, 0, 0.0, Some(&dir)).unwrap();
        assert!((p[0].loop_s.unwrap() - 4.0).abs() < 1e-9, "rounded to 2 bars: {:?}", p[0].loop_s);
        // One bar and three beats.
        t.loop_bars = Some(1.75);
        sec.takes = vec![t.clone()];
        let p = place(&sec, 0, 0.0, Some(&dir)).unwrap();
        assert!((p[0].loop_s.unwrap() - 3.5).abs() < 1e-9, "1.75 bars: {:?}", p[0].loop_s);
        assert!((p[0].dur_s - 16.0).abs() < 1e-9, "still fills the part");
        // Zero or less is refused.
        t.loop_bars = Some(0.0);
        assert!(check(&t, Some(&dir)).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
