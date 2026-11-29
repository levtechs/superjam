//! The loops that play while a sound is being shaped: a real drummer's groove
//! through the multi-microphone kit, a dry guitar riff and a chord progression.

use anyhow::{Context, Result};
use kit::{Kit, Stem, load_gmd, resample_loop};
use std::path::{Path, PathBuf};

pub const DRUM_BUSES: [&str; 6] = ["kick", "snare", "hats", "toms", "overheads", "room"];
/// Sounds that come from a loop. Each has its own chain.
pub const SOURCES: [&str; 11] = ["kick", "snare", "hats", "toms", "overheads", "room", "bass", "guitar", "keys", "lead", "voice"];
/// Everything a block can sit on: the sources, the drum group and the master.
pub const TARGETS: [&str; 13] = ["kick", "snare", "hats", "toms", "overheads", "room", "bass", "guitar", "keys", "lead", "voice", "drums", "master"];

pub fn is_target(t: &str) -> bool {
    TARGETS.contains(&t)
}
pub fn source_index(t: &str) -> Option<usize> {
    SOURCES.iter().position(|s| *s == t)
}
pub fn is_drum_bus(t: &str) -> bool {
    DRUM_BUSES.contains(&t)
}
/// Whether the sound entering this target's chain is usually the same on
/// both sides. The sound itself decides (`same_both_sides`); this only says
/// which targets are worth looking at.
pub fn mono_target(t: &str) -> bool {
    matches!(t, "kick" | "snare" | "hats" | "toms" | "bass" | "guitar" | "keys" | "lead" | "voice")
}
/// True when left and right are the same signal, so one copy of a one-channel
/// block can do the work. A part with any width must get one copy per side,
/// or the block would fold it to the middle.
pub fn same_both_sides(s: &Stem) -> bool {
    s.l.len() == s.r.len() && s.l.iter().zip(&s.r).all(|(a, b)| a == b)
}
pub fn default_gain_db(source: &str) -> f32 {
    match source {
        "guitar" => -4.0,
        "keys" => -8.0,
        "voice" => -6.0,
        _ => -8.0,
    }
}

pub struct Loops {
    pub rate: u32,
    pub frames: usize,
    pub bpm: f64,
    pub beats: f64,
    /// One per entry of `SOURCES`, same order.
    pub tracks: Vec<Stem>,
    pub about: String,
}

#[derive(Clone, Debug)]
pub struct LoopSpec {
    pub kit_root: PathBuf,
    pub groove: PathBuf,
    pub start_bar: u32,
    pub bars: u32,
    /// A recording to use as the guitar loop instead of the built-in riff.
    pub guitar_wav: Option<PathBuf>,
    pub seed: u64,
    /// Tempo to play the groove at; `None` is the tempo it was recorded at.
    pub bpm: Option<f64>,
}

pub fn data_dir() -> PathBuf {
    if let Ok(p) = std::env::var("SJ_DATA") {
        return PathBuf::from(p);
    }
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Application Support/superjam")
}

/// Where the library of real drummers' grooves is: SuperJam's own copy, or the older app's copy when
/// SuperJam has none yet.
pub fn groove_dir() -> PathBuf {
    let own = data_dir().join("grooves/groove");
    if own.join("info.csv").exists() {
        return own;
    }
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Application Support/lupe/patterns/core-grooves/groove")
}

impl LoopSpec {
    pub fn standard() -> Self {
        Self {
            kit_root: data_dir().join("kits/naked-drums/Wilkinson Audio/Naked Drums"),
            groove: groove_dir().join("drummer8/session2/32_rock_117_beat_4-4.mid"),
            start_bar: 0,
            bars: 4,
            guitar_wav: None,
            seed: 1,
            bpm: None,
        }
    }
}

pub fn build(spec: &LoopSpec, rate: u32) -> Result<Loops> {
    let kit = Kit::naked_drums(&spec.kit_root).with_context(|| format!("drum kit not found at {}", spec.kit_root.display()))?;
    let g = load_gmd(&spec.groove, spec.start_bar, spec.bars).with_context(|| format!("cannot read groove {}", spec.groove.display()))?;
    let bpm = (spec.bpm.unwrap_or(g.bpm).clamp(40.0, 260.0) * 100.0).round() / 100.0;
    let beats = g.beats;
    let frames = (beats * 60.0 / bpm * rate as f64).round() as usize;
    let stems = kit.render_loop(&g.hits, bpm, beats, spec.seed)?;
    let mut tracks = Vec::new();
    for bus in DRUM_BUSES {
        let s = match stems.get(bus) {
            Some(s) => Stem { l: resample_loop(&s.l, frames), r: resample_loop(&s.r, frames) },
            None => Stem { l: vec![0.0; frames], r: vec![0.0; frames] },
        };
        tracks.push(s);
    }
    // Bass, lead and voice are silent in the test loop; a song fills them.
    tracks.push(Stem { l: vec![0.0; frames], r: vec![0.0; frames] });
    let guitar = match &spec.guitar_wav {
        Some(p) => load_wav_loop(p, rate, frames)?,
        None => guitar_riff(frames, rate as f32, bpm as f32, beats as f32),
    };
    tracks.push(Stem { l: guitar.clone(), r: guitar });
    let keys = keys_progression(frames, rate as f32, bpm as f32, beats as f32);
    tracks.push(Stem { l: keys.clone(), r: keys });
    tracks.push(Stem { l: vec![0.0; frames], r: vec![0.0; frames] });
    tracks.push(Stem { l: vec![0.0; frames], r: vec![0.0; frames] });
    let about = format!(
        "{} bars at {} bpm. Drums: a real drummer's groove ({} hits) played on the Naked Drums kit, one bus per microphone group. Guitar: {}. Keys: electric piano chords, Em7 Cmaj7 G D.",
        spec.bars,
        bpm,
        g.hits.len(),
        if spec.guitar_wav.is_some() { "a recording" } else { "a dry direct-input riff in E minor (power chords, muted notes, single notes), not yet through any amp" }
    );
    Ok(Loops { rate, frames, bpm, beats, tracks, about })
}

struct Rng(u64);
impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 40) as f32 / (1u64 << 24) as f32) * 2.0 - 1.0
    }
}

fn midi_hz(m: f32) -> f32 {
    440.0 * 2f32.powf((m - 69.0) / 12.0)
}

/// One plucked string (extended Karplus-Strong): a noise burst shaped by pick
/// position circulating in a damped delay line.
fn pluck(freq: f32, dur_s: f32, vel: f32, muted: bool, rate: f32, rng: &mut Rng) -> Vec<f32> {
    let a = if muted { 0.30 } else { 0.72 };
    let t60 = if muted { 0.22 } else { 3.5 * (110.0 / freq).powf(0.35) };
    let d = (rate / freq - (1.0 - a) / a).max(2.0);
    let len = d.ceil() as usize + 2;
    let mut buf = vec![0.0f32; len];
    let period = (rate / freq) as usize;
    let pick = ((period as f32) * 0.18).round().max(1.0) as usize;
    let mut exc = vec![0.0f32; period + pick];
    let c = 0.25 + 0.6 * vel;
    let mut lp = 0.0f32;
    let noise: Vec<f32> = (0..period).map(|_| rng.next()).collect();
    for (i, e) in exc.iter_mut().enumerate() {
        let x = if i < period { noise[i] } else { 0.0 };
        let y = if i >= pick && i - pick < period { noise[i - pick] } else { 0.0 };
        lp += c * ((x - y) - lp);
        *e = lp * vel;
    }
    let hold = (dur_s * rate) as usize;
    let total = hold + (0.12 * rate) as usize;
    let g_hold = 10f32.powf(-3.0 / (t60 * freq));
    let g_rel = 10f32.powf(-3.0 / (0.05 * freq));
    let mut out = vec![0.0f32; total];
    let mut w = 0usize;
    let mut loop_lp = 0.0f32;
    for (n, o) in out.iter_mut().enumerate() {
        let rp = (w as f32 - d + 2.0 * len as f32) % len as f32;
        let i0 = rp.floor() as usize % len;
        let frac = rp - rp.floor();
        let s = buf[i0] * (1.0 - frac) + buf[(i0 + 1) % len] * frac;
        loop_lp += a * (s - loop_lp);
        let g = if n < hold { g_hold } else { g_rel };
        let e = if n < exc.len() { exc[n] } else { 0.0 };
        buf[w] = e + loop_lp * g;
        *o = buf[w];
        w = (w + 1) % len;
    }
    out
}

fn biquad_lowpass_loop(x: &mut [f32], rate: f32, fc: f32, q: f32) {
    let w0 = 2.0 * std::f32::consts::PI * fc / rate;
    let alpha = w0.sin() / (2.0 * q);
    let cw = w0.cos();
    let a0 = 1.0 + alpha;
    let (b0, b1, b2) = ((1.0 - cw) / 2.0 / a0, (1.0 - cw) / a0, (1.0 - cw) / 2.0 / a0);
    let (a1, a2) = (-2.0 * cw / a0, (1.0 - alpha) / a0);
    let (mut x1, mut x2, mut y1, mut y2) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    // Two passes: the first settles the filter so the loop has no seam.
    for pass in 0..2 {
        for v in x.iter_mut() {
            let xin = *v;
            let y = b0 * xin + b1 * x1 + b2 * x2 - a1 * y1 - a2 * y2;
            x2 = x1;
            x1 = xin;
            y2 = y1;
            y1 = y;
            if pass == 1 {
                *v = y;
            }
        }
    }
}

fn normalise(x: &mut [f32], peak: f32) {
    let m = x.iter().fold(0f32, |m, v| m.max(v.abs()));
    if m > 0.0 {
        let g = peak / m;
        for v in x.iter_mut() {
            *v *= g;
        }
    }
}

/// A dry electric-guitar riff as it would come straight from the pickup.
pub fn guitar_riff(frames: usize, rate: f32, bpm: f32, beats: f32) -> Vec<f32> {
    // (beat, length in beats, notes, loudness, palm-muted)
    let bar: [&[(f32, f32, &[u8], f32, bool)]; 4] = [
        &[(0.0, 1.5, &[40, 47, 52], 0.9, false), (1.5, 0.5, &[40], 0.7, true), (2.0, 0.5, &[40], 0.75, true), (2.5, 0.5, &[43], 0.7, false), (3.0, 0.5, &[45], 0.7, false), (3.5, 0.5, &[47], 0.75, false)],
        &[(0.0, 1.5, &[48, 55, 60], 0.9, false), (1.5, 0.5, &[48], 0.7, true), (2.0, 0.5, &[48], 0.75, true), (2.5, 0.5, &[52], 0.7, false), (3.0, 0.5, &[55], 0.7, false), (3.5, 0.5, &[52], 0.75, false)],
        &[(0.0, 1.5, &[43, 50, 55], 0.9, false), (1.5, 0.5, &[43], 0.7, true), (2.0, 0.5, &[43], 0.75, true), (2.5, 0.5, &[47], 0.7, false), (3.0, 0.5, &[50], 0.7, false), (3.5, 0.5, &[47], 0.75, false)],
        &[(0.0, 1.5, &[50, 57, 62], 0.9, false), (1.5, 0.5, &[50], 0.7, true), (2.0, 0.5, &[50], 0.75, true), (2.5, 0.5, &[54], 0.7, false), (3.0, 1.0, &[57], 0.8, false)],
    ];
    let mut out = vec![0.0f32; frames];
    let mut rng = Rng(0x9E3779B97F4A7C15);
    let spb = 60.0 / bpm;
    let bars = (beats / 4.0).ceil() as usize;
    for b in 0..bars {
        for &(beat, len, notes, vel, muted) in bar[b % 4] {
            let at = b as f32 * 4.0 + beat;
            if at >= beats {
                continue;
            }
            for (k, &m) in notes.iter().enumerate() {
                let start = ((at * spb + k as f32 * 0.006) * rate) as usize;
                let s = pluck(midi_hz(m as f32), len * spb * 0.95, vel, muted, rate, &mut rng);
                for (i, v) in s.iter().enumerate() {
                    out[(start + i) % frames] += *v;
                }
            }
        }
    }
    // Pickup and cable: a resonant roll-off near 3.6 kHz.
    biquad_lowpass_loop(&mut out, rate, 3600.0, 1.8);
    normalise(&mut out, 0.30);
    out
}

/// Electric-piano chords from two-operator FM.
pub fn keys_progression(frames: usize, rate: f32, bpm: f32, beats: f32) -> Vec<f32> {
    let chords: [&[u8]; 4] = [&[52, 55, 59, 62], &[48, 52, 55, 59], &[43, 59, 62, 67], &[50, 54, 57, 62]];
    let hits: [(f32, f32, f32); 2] = [(0.0, 2.4, 0.8), (2.5, 1.4, 0.6)];
    let mut out = vec![0.0f32; frames];
    let spb = 60.0 / bpm;
    let bars = (beats / 4.0).ceil() as usize;
    let tau = 2.0 * std::f32::consts::PI;
    for b in 0..bars {
        for &(beat, len, vel) in &hits {
            let at = b as f32 * 4.0 + beat;
            if at >= beats {
                continue;
            }
            for (k, &m) in chords[b % 4].iter().enumerate() {
                let f = midi_hz(m as f32);
                let start = ((at * spb + k as f32 * 0.008) * rate) as usize;
                let hold = len * spb;
                let n = ((hold + 0.4) * rate) as usize;
                let decay = 1.6 * (220.0 / f).powf(0.4);
                for i in 0..n {
                    let t = i as f32 / rate;
                    let index = 1.8 * vel * (-t / 0.25).exp();
                    let tine = if 7.03 * f < rate * 0.45 { 0.08 * (tau * 7.03 * f * t).sin() * (-t / 0.06).exp() } else { 0.0 };
                    let mut env = (1.0 - (-t / 0.002).exp()) * (-t / decay).exp();
                    if t > hold {
                        env *= (-(t - hold) / 0.08).exp();
                    }
                    let v = ((tau * f * t + index * (tau * f * t).sin()).sin() + tine) * env * vel;
                    out[(start + i) % frames] += v;
                }
            }
        }
    }
    normalise(&mut out, 0.30);
    out
}

/// Reads a WAV file as mono at `rate`, without a length change.
pub fn load_wav_mono(path: &Path, rate: u32) -> Result<Vec<f32>> {
    let mut r = hound::WavReader::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    let spec = r.spec();
    let ch = spec.channels.max(1) as usize;
    let raw: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().filter_map(|s| s.ok()).collect(),
        hound::SampleFormat::Int => {
            let scale = 1.0 / (1u64 << (spec.bits_per_sample - 1)) as f32;
            r.samples::<i32>().filter_map(|s| s.ok()).map(|v| v as f32 * scale).collect()
        }
    };
    let mono: Vec<f32> = raw.chunks(ch).map(|c| c.iter().sum::<f32>() / ch as f32).collect();
    if spec.sample_rate == rate || mono.is_empty() {
        return Ok(mono);
    }
    let step = spec.sample_rate as f64 / rate as f64;
    let n = (mono.len() as f64 / step) as usize;
    Ok((0..n)
        .map(|i| {
            let p = i as f64 * step;
            let i0 = p.floor() as usize;
            let f = (p - i0 as f64) as f32;
            let a = mono[i0.min(mono.len() - 1)];
            let b = mono[(i0 + 1).min(mono.len() - 1)];
            a + (b - a) * f
        })
        .collect())
}

/// Reads any sound file the Mac can read (WAV, m4a voice memos, mp3, AIFF, FLAC, CAF) as mono at `rate`.
/// A WAV file is read directly; anything else goes through the Mac's own `afconvert` into a scratch WAV first.
pub fn load_sound_mono(path: &Path, rate: u32) -> Result<Vec<f32>> {
    let first = load_wav_mono(path, rate);
    if matches!(&first, Ok(a) if !a.is_empty()) {
        return first;
    }
    let convert = Path::new("/usr/bin/afconvert");
    if !convert.exists() || !path.is_file() {
        return first;
    }
    let tmp = std::env::temp_dir().join(format!("superjam-import-{}-{}.wav", std::process::id(), path.file_stem().and_then(|s| s.to_str()).unwrap_or("sound").chars().filter(|c| c.is_ascii_alphanumeric()).collect::<String>()));
    let done = std::process::Command::new(convert)
        .args(["-f", "WAVE", "-d", &format!("LEI16@{rate}"), "-c", "1"])
        .arg(path)
        .arg(&tmp)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
    let out = match done {
        Ok(st) if st.success() => load_wav_mono(&tmp, rate),
        _ => first,
    };
    let _ = std::fs::remove_file(&tmp);
    out
}

/// Reads a WAV file and fits it to the loop: cut or repeated, with short fades at the ends.
pub fn load_wav_loop(path: &Path, rate: u32, frames: usize) -> Result<Vec<f32>> {
    let x = load_wav_mono(path, rate)?;
    if x.is_empty() {
        anyhow::bail!("{} holds no audio", path.display());
    }
    let mut out: Vec<f32> = (0..frames).map(|i| x[i % x.len()]).collect();
    let fade = (rate as usize / 100).min(frames / 2);
    for i in 0..fade {
        let g = i as f32 / fade as f32;
        out[i] *= g;
        out[frames - 1 - i] *= g;
    }
    Ok(out)
}

pub fn write_wav(path: &Path, s: &Stem, rate: u32) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let spec = hound::WavSpec { channels: 2, sample_rate: rate, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec)?;
    for i in 0..s.l.len() {
        w.write_sample((s.l[i].clamp(-1.0, 1.0) * 8_388_607.0) as i32)?;
        w.write_sample((s.r[i].clamp(-1.0, 1.0) * 8_388_607.0) as i32)?;
    }
    w.finalize()?;
    Ok(())
}
