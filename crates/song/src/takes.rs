//! Recorded takes: WAV files placed into a lane of a section, played at the
//! section's tempo, mixed into the lane's stem with short edge fades.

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
}

/// Fade at the take's edges and crossfade at loop joins, seconds.
const EDGE_S: f64 = 0.005;
const JOIN_S: f64 = 0.012;

pub fn resolve(dir: Option<&Path>, file: &str) -> PathBuf {
    let p = PathBuf::from(file);
    match dir {
        Some(d) if p.is_relative() => d.join(p),
        _ => p,
    }
}

/// Length of a WAV in seconds (reads the header only).
pub fn wav_seconds(path: &Path) -> Result<f64> {
    let r = hound::WavReader::open(path).with_context(|| format!("the take file {} cannot be opened as a WAV", path.display()))?;
    let s = r.spec();
    Ok(r.duration() as f64 / s.sample_rate as f64)
}

/// Checks a take against its section and the session folder.
pub fn check(t: &Take, dir: Option<&Path>) -> Result<f64> {
    if !crate::model::TAKE_LANES.contains(&t.lane.as_str()) {
        bail!("take '{}': lane is guitar, lead, bass, keys or voice", t.id);
    }
    if t.at_bar < 0.0 || t.src_start_s < 0.0 || t.len_bars.is_some_and(|l| l <= 0.0) {
        bail!("take '{}': at_bar, src_start_s and len_bars must be positive", t.id);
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
        let avail = file_len - t.src_start_s;
        let start = t.at_bar * bar_s;
        let loop_s = t.looped.then(|| (avail / bar_s).round().max(1.0) * bar_s);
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
            src_start_s: t.src_start_s,
            loop_s,
            gain: 10f32.powf(t.gain_db / 20.0),
        });
    }
    Ok(out)
}

struct Audio {
    rate: f64,
    ch: Vec<Vec<f32>>,
}

fn read(path: &Path) -> Result<Audio> {
    let mut r = hound::WavReader::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    let s = r.spec();
    let n = s.channels.max(1) as usize;
    let v: Vec<f32> = match s.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().collect::<std::result::Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let k = 1.0 / (1u64 << (s.bits_per_sample - 1)) as f32;
            r.samples::<i32>().map(|x| x.map(|x| x as f32 * k)).collect::<std::result::Result<_, _>>()?
        }
    };
    let mut ch = vec![Vec::with_capacity(v.len() / n); n.min(2)];
    for f in v.chunks(n) {
        ch[0].push(f[0]);
        if n >= 2 {
            ch[1].push(f[1]);
        }
    }
    Ok(Audio { rate: s.sample_rate as f64, ch })
}

/// Mixes the takes into their lanes' stems (created when missing).
pub fn render_into(tracks: &mut BTreeMap<String, Stem>, takes: &[PlacedTake], rate: u32, frames: usize) -> Result<()> {
    let mut files: BTreeMap<PathBuf, Audio> = BTreeMap::new();
    let r = rate as f64;
    for t in takes {
        if !files.contains_key(&t.path) {
            files.insert(t.path.clone(), read(&t.path)?);
        }
        let a = &files[&t.path];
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
