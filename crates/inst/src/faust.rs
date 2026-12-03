//! Instruments written as Faust programs, kept per project.
//!
//! A program takes no input and has the usual instrument controls: `freq` (Hz),
//! `gain` (0..1) and `gate` (1 while the key is down). Every sounding note gets
//! its own instance of the program (a voice) from a pool of up to `MAX_VOICES`;
//! past that the oldest voice is taken over. After the gate drops a voice keeps
//! sounding until its output stays under -80 dB for 50 ms, at most 4 s.
//!
//! On disk: `<project>/instruments/<id>/v<N>/` with `instrument.dsp`,
//! `instrument.wasm`, `instrument.json` and `manifest.json`. The highest version
//! present is the one that plays; a discarded draft version is deleted.

use crate::util::Rng;
use crate::{Control, Instrument, Move, Note, midi_hz};
use anyhow::{Context, Result, anyhow, bail};
use pedal::host::{Dsp, DspModule, MAX_FRAMES};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock, RwLock};

/// Most notes sounding at once; one more takes over the oldest.
pub const MAX_VOICES: usize = 16;
/// A released voice is stopped once it stays under this (-80 dB of full scale) ...
pub const QUIET: f32 = 1e-4;
/// The control every instrument has for bending its notes, in semitones either way.
pub const PITCH: &str = "pitch";
const PITCH_RANGE: f32 = 48.0;
/// ... for this long.
pub const QUIET_S: f64 = 0.05;
/// A released voice is stopped this long after its gate dropped, whatever it does.
pub const TAIL_CAP_S: f64 = 4.0;
/// The file names inside a version folder (`<FILE>.dsp`, `.wasm`, `.json`).
pub const FILE: &str = "instrument";
/// How a song names a project instrument: `custom:<id>`.
pub const PREFIX: &str = "custom:";

/// `manifest.json` of one version.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// Lowest and highest MIDI key it is meant to play.
    pub range: [u8; 2],
    /// Who made this version: "human" or an agent's name.
    #[serde(default)]
    pub by: String,
    /// True once the person kept this version.
    #[serde(default)]
    pub accepted: bool,
}

// ------------------------------------------------------------------ the project

fn project_slot() -> &'static RwLock<Option<PathBuf>> {
    static P: OnceLock<RwLock<Option<PathBuf>>> = OnceLock::new();
    P.get_or_init(|| RwLock::new(None))
}

/// Names the project whose instruments `load("custom:<id>")` finds. Call it when
/// a project is opened; `None` forgets it.
pub fn set_project(dir: Option<PathBuf>) {
    *project_slot().write().unwrap_or_else(|e| e.into_inner()) = dir;
}

/// The project set by `set_project`.
pub fn project() -> Option<PathBuf> {
    project_slot().read().unwrap_or_else(|e| e.into_inner()).clone()
}

/// `<project>/instruments`.
pub fn root(project: &Path) -> PathBuf {
    project.join("instruments")
}

/// `<project>/instruments/<id>`.
pub fn dir(project: &Path, id: &str) -> PathBuf {
    root(project).join(id)
}

/// `<project>/instruments/<id>/v<N>`.
pub fn version_dir(project: &Path, id: &str, version: u32) -> PathBuf {
    dir(project, id).join(format!("v{version}"))
}

/// The versions on disk, lowest first.
pub fn versions(project: &Path, id: &str) -> Vec<u32> {
    let mut v: Vec<u32> = std::fs::read_dir(dir(project, id))
        .map(|rd| {
            rd.flatten()
                .filter(|e| e.path().join("manifest.json").is_file())
                .filter_map(|e| e.file_name().to_str().and_then(|n| n.strip_prefix('v')).and_then(|n| n.parse().ok()))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// The version that plays: the highest one.
pub fn current(project: &Path, id: &str) -> Option<u32> {
    versions(project, id).last().copied()
}

pub fn read_manifest(version_dir: &Path) -> Result<Manifest> {
    let p = version_dir.join("manifest.json");
    let t = std::fs::read_to_string(&p).with_context(|| format!("cannot read {}", p.display()))?;
    serde_json::from_str(&t).with_context(|| format!("{} is damaged", p.display()))
}

pub fn write_manifest(version_dir: &Path, m: &Manifest) -> Result<()> {
    let p = version_dir.join("manifest.json");
    let tmp = version_dir.join("manifest.json.tmp");
    std::fs::write(&tmp, serde_json::to_string_pretty(m)?)?;
    std::fs::rename(&tmp, &p)?;
    Ok(())
}

/// One project instrument as it stands.
#[derive(Clone, Debug)]
pub struct Entry {
    /// The manifest of the version that plays.
    pub manifest: Manifest,
    /// The version that plays.
    pub version: u32,
    /// The highest version the person kept, if any.
    pub kept: Option<u32>,
}

impl Entry {
    pub fn draft(&self) -> bool {
        !self.manifest.accepted
    }
    /// The manifest of the kept version (name and description to show in a picker).
    pub fn kept_manifest(&self, project: &Path) -> Option<Manifest> {
        self.kept.and_then(|v| read_manifest(&version_dir(project, &self.manifest.id, v)).ok())
    }
}

/// One project instrument by id.
pub fn entry(project: &Path, id: &str) -> Option<Entry> {
    let vs = versions(project, id);
    let version = *vs.last()?;
    let manifest = read_manifest(&version_dir(project, id, version)).ok()?;
    let kept = vs.iter().rev().copied().find(|v| read_manifest(&version_dir(project, id, *v)).is_ok_and(|m| m.accepted));
    Some(Entry { manifest, version, kept })
}

/// Every project instrument, drafts included, by id.
pub fn entries(project: &Path) -> Vec<Entry> {
    let mut ids: Vec<String> = std::fs::read_dir(root(project))
        .map(|rd| rd.flatten().filter(|e| e.path().is_dir()).filter_map(|e| e.file_name().to_str().map(String::from)).collect())
        .unwrap_or_default();
    ids.sort();
    ids.iter().filter_map(|id| entry(project, id)).collect()
}

/// A key that changes whenever what `custom:<id>` plays changes (another
/// project, another version, a rebuilt version). For caches keyed by name.
pub fn cache_key(name: &str) -> String {
    let Some(id) = name.trim().to_lowercase().strip_prefix(PREFIX).map(String::from) else { return name.to_string() };
    let Some(p) = project() else { return name.to_string() };
    let Some(v) = current(&p, &id) else { return name.to_string() };
    let wasm = version_dir(&p, &id, v).join(format!("{FILE}.wasm"));
    let stamp = std::fs::metadata(&wasm).ok().map(|m| (m.len(), m.modified().ok())).map(|(l, t)| format!("{l}-{t:?}")).unwrap_or_default();
    format!("{PREFIX}{id}@{}/v{v}/{stamp}", p.display())
}

// ------------------------------------------------------------------ loading

/// Compiled programs, by version folder, so a song render does not compile again.
fn module_cache() -> &'static Mutex<HashMap<PathBuf, (String, Arc<DspModule>)>> {
    static C: OnceLock<Mutex<HashMap<PathBuf, (String, Arc<DspModule>)>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// `custom:<id>` from the project set by `set_project`.
pub fn load_named(id: &str) -> Result<Custom> {
    let p = project().ok_or_else(|| anyhow!("no project is open, so there is no instrument '{PREFIX}{id}'"))?;
    load_from(&p, id)
}

/// The version of `id` that plays, from `project`.
pub fn load_from(project: &Path, id: &str) -> Result<Custom> {
    let v = current(project, id).ok_or_else(|| {
        let have: Vec<String> = entries(project).iter().map(|e| format!("{PREFIX}{}", e.manifest.id)).collect();
        anyhow!("no instrument '{PREFIX}{id}' in this project{}", if have.is_empty() { String::new() } else { format!(". Project instruments: {}", have.join(", ")) })
    })?;
    Custom::load_dir(&version_dir(project, id, v))
}

/// A compiled program as it is on disk, through the cache.
fn module_at(dir: &Path) -> Result<Arc<DspModule>> {
    let wasm_p = dir.join(format!("{FILE}.wasm"));
    let json_p = dir.join(format!("{FILE}.json"));
    let stamp = std::fs::metadata(&wasm_p).ok().map(|m| format!("{}-{:?}", m.len(), m.modified().ok())).unwrap_or_default();
    if let Some((s, m)) = module_cache().lock().unwrap_or_else(|e| e.into_inner()).get(dir) {
        if *s == stamp {
            return Ok(m.clone());
        }
    }
    let wasm = std::fs::read(&wasm_p).with_context(|| format!("cannot read {}", wasm_p.display()))?;
    let json = std::fs::read_to_string(&json_p).with_context(|| format!("cannot read {}", json_p.display()))?;
    let m = DspModule::load(&wasm, &json)?;
    module_cache().lock().unwrap_or_else(|e| e.into_inner()).insert(dir.to_path_buf(), (stamp, m.clone()));
    Ok(m)
}

// ------------------------------------------------------------------ the instrument

/// A Faust instrument ready to render.
pub struct Custom {
    name: String,
    range: (u8, u8),
    module: Arc<DspModule>,
    freq: i32,
    gain: Option<i32>,
    gate: i32,
    /// One voice only: a note that starts while another is held slides to it (`legato` goes to 1 for the
    /// program, which glides) instead of starting again.
    pub mono: bool,
    legato: Option<i32>,
    /// Adds the small human spread of timing and loudness (on by default).
    pub human: bool,
}

/// What happened during one render, for the checks.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Stats {
    /// Output samples that were NaN or infinite (written as 0).
    pub non_finite: usize,
    /// The program crashed in some voice (that voice fell silent).
    pub trapped: bool,
    /// Longest time from a gate drop to its voice stopping, in seconds.
    pub longest_release_s: f64,
    /// Voices stopped by the 4 s cap rather than by falling quiet.
    pub cut_releases: usize,
    /// Most voices sounding at once.
    pub most_voices: usize,
    /// Notes that took over a sounding voice because all were busy.
    pub stolen: usize,
}

impl Custom {
    /// From a version folder (`manifest.json` and the compiled program).
    pub fn load_dir(dir: &Path) -> Result<Self> {
        let m = read_manifest(dir)?;
        let module = module_at(dir)?;
        Self::new(module, &format!("{PREFIX}{}", m.id), (m.range[0], m.range[1]))
    }

    /// From a compiled program. Refuses one that takes input or lacks `freq` or `gate`.
    pub fn new(module: Arc<DspModule>, name: &str, range: (u8, u8)) -> Result<Self> {
        let info = &module.info;
        if info.inputs > 0 {
            bail!("an instrument takes no input, but this program has {} (its `process` must start from nothing, like `process = os.osc(freq) * env`)", info.inputs);
        }
        if info.outputs == 0 || info.outputs > 2 {
            bail!("an instrument gives one (mono) or two (stereo) outputs; this program gives {}", info.outputs);
        }
        let freq = info.find("freq").ok_or_else(|| anyhow!("the program has no `freq` control (write `freq = hslider(\"freq\", 440, 20, 20000, 0.01);` and use it: Faust leaves out a control the sound does not use)"))?.index;
        let gate = info.find("gate").ok_or_else(|| anyhow!("the program has no `gate` control (write `gate = button(\"gate\");` and use it: Faust leaves out a control the sound does not use)"))?.index;
        let gain = info.find("gain").map(|p| p.index);
        let legato = info.find("legato").map(|p| p.index);
        Ok(Self { name: name.to_string(), range, module, freq, gain, gate, mono: false, legato, human: true })
    }

    /// The controls other than `freq`, `gain`, `gate` and `legato`: what a curve can move. Every instrument also
    /// has `pitch` (semitones, -48 to 48), which bends the notes that sound (sirens, risers, dives), unless its
    /// program has a control of that name itself.
    pub fn control_list(&self) -> Vec<Control> {
        let mut v: Vec<Control> = self
            .module
            .info
            .params
            .iter()
            .filter(|p| p.kind != "button" && p.kind != "checkbox")
            .filter(|p| !matches!(p.shortname.as_str(), "freq" | "gain" | "gate" | "legato"))
            .map(|p| Control { name: p.shortname.clone(), min: p.min, max: p.max, init: p.init })
            .collect();
        if !v.iter().any(|c| c.name.eq_ignore_ascii_case(PITCH)) {
            v.push(Control { name: PITCH.into(), min: -PITCH_RANGE, max: PITCH_RANGE, init: 0.0 });
        }
        v
    }

    /// Whether `pitch` is the built-in bend (the program has no control of that name).
    fn bends(&self, name: &str) -> bool {
        name.eq_ignore_ascii_case(PITCH) && self.module.info.find(PITCH).is_none()
    }

    /// Finds each moved control: (param index, min, max, the move), and the pitch bend if one moves.
    fn resolve<'a>(&self, moves: &'a [Move]) -> Result<(Vec<(i32, f32, f32, &'a Move)>, Option<&'a Move>)> {
        let ok = self.control_list();
        let mut v = Vec::new();
        let mut bend = None;
        for m in moves {
            let name = m.control.trim();
            if self.bends(name) {
                if !m.points.is_empty() {
                    bend = Some(m);
                }
                continue;
            }
            let found = ok.iter().any(|c| c.name.eq_ignore_ascii_case(name));
            let p = self.module.info.find(name).filter(|_| found);
            let Some(p) = p else {
                let names: Vec<&str> = ok.iter().map(|c| c.name.as_str()).collect();
                if names.is_empty() {
                    bail!("{} has no controls a curve can move", self.name);
                }
                bail!("{} has no control called '{}'; its controls are {}", self.name, name, names.join(", "));
            };
            if !m.points.is_empty() {
                v.push((p.index, p.min, p.max, m));
            }
        }
        Ok((v, bend))
    }

    pub fn has_gain(&self) -> bool {
        self.gain.is_some()
    }

    pub fn outputs(&self) -> usize {
        self.module.info.outputs
    }

    /// Renders and says what happened. `human` adds the timing and loudness spread.
    pub fn render_with(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64, human: bool) -> (kit::Stem, Stats) {
        self.render_moves(notes, rate, total_s, seed, human, &[]).expect("no moves, nothing to refuse")
    }

    /// Renders with controls moving (set every 32 samples). Fails on a control the program does not have.
    pub fn render_moves(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64, human: bool, moves: &[Move]) -> Result<(kit::Stem, Stats)> {
        let (moves, bend_move) = self.resolve(moves)?;
        // The pitch bend in semitones now; it is read with the other moves, every 32 samples.
        let bend_at = |pos: usize| bend_move.and_then(|m| m.at(pos as f64 / rate as f64)).filter(|x| x.is_finite()).map(|x| x.clamp(-PITCH_RANGE, PITCH_RANGE) as f64).unwrap_or(0.0);
        let mut bend = bend_at(0);
        let frames = (total_s.max(0.0) * rate as f64).round() as usize;
        let mut out = kit::Stem { l: vec![0.0; frames], r: vec![0.0; frames] };
        let mut stats = Stats::default();
        if frames == 0 {
            return Ok((out, stats));
        }
        // Events: (sample, 0 = gate off / 1 = gate on, note index). Offs first at the same sample.
        let mut rng = Rng::new(seed ^ 0x6375_7374_6f6d);
        let mut gains = Vec::with_capacity(notes.len());
        let mut ev: Vec<(usize, u8, usize)> = Vec::with_capacity(notes.len() * 2);
        for (i, n) in notes.iter().enumerate() {
            let (dt, g) = if human { ((rng.gauss() * 0.002).clamp(-0.006, 0.006), (1.0 + rng.gauss() * 0.04).clamp(0.88, 1.12)) } else { (0.0, 1.0) };
            let on = ((n.start_s + dt).max(0.0) * rate as f64).round() as usize;
            let len = ((n.dur_s.max(0.0)) * rate as f64).round().max(1.0) as usize;
            gains.push(((n.vel.clamp(1, 127) as f64 / 127.0) * g).clamp(0.0, 1.0) as f32);
            ev.push((on, 1, i));
            ev.push((on + len, 0, i));
        }
        ev.sort();
        let quiet_n = (QUIET_S * rate as f64).round() as usize;
        let cap_n = (TAIL_CAP_S * rate as f64).round() as usize;
        let n_out = self.outputs();
        let mut bufs: Vec<Vec<f32>> = vec![vec![0.0; MAX_FRAMES]; n_out];
        let mut voices: Vec<Voice> = Vec::new();
        let mut age = 0u64;
        let (mut pos, mut ei) = (0usize, 0usize);
        while pos < frames {
            // A taken-over voice had its gate down for one sample; now it goes up again.
            for v in voices.iter_mut().filter(|v| v.pending) {
                v.pending = false;
                v.dsp.set_param(self.gate, 1.0);
            }
            let mut retrig = false;
            while ei < ev.len() && ev[ei].0 <= pos {
                let (_, kind, i) = ev[ei];
                ei += 1;
                if kind == 0 {
                    if let Some(v) = voices.iter_mut().find(|v| v.active && v.held && v.note == i) {
                        v.held = false;
                        v.pending = false;
                        v.off_at = pos;
                        v.quiet = 0;
                        v.dsp.set_param(self.gate, 0.0);
                    }
                    continue;
                }
                let key = notes[i].key;
                if self.mono {
                    if voices.is_empty() {
                        match Dsp::new(&self.module, rate) {
                            Ok(d) => voices.push(Voice::new(d)),
                            Err(_) => {
                                stats.trapped = true;
                                continue;
                            }
                        }
                    }
                    let v = &mut voices[0];
                    if v.dead {
                        continue;
                    }
                    let slide = v.active && v.held;
                    if let Some(l) = self.legato {
                        v.dsp.set_param(l, if slide { 1.0 } else { 0.0 });
                    }
                    v.dsp.set_param(self.freq, midi_hz(key as f64 + bend) as f32);
                    if let Some(g) = self.gain {
                        v.dsp.set_param(g, gains[i]);
                    }
                    if !slide {
                        if v.active {
                            v.dsp.set_param(self.gate, 0.0);
                            v.pending = true;
                            retrig = true;
                        } else {
                            v.dsp.set_param(self.gate, 1.0);
                        }
                    }
                    age += 1;
                    v.active = true;
                    v.held = true;
                    v.note = i;
                    v.key = key;
                    v.age = age;
                    v.quiet = 0;
                    continue;
                }
                // The same key still sounding is struck again; else a free voice; else a new one;
                // else the voice released longest ago, else the oldest held one.
                let pick = voices
                    .iter()
                    .position(|v| v.active && !v.dead && v.key == key)
                    .or_else(|| voices.iter().position(|v| !v.active && !v.dead))
                    .or_else(|| {
                        if voices.len() < MAX_VOICES {
                            match Dsp::new(&self.module, rate) {
                                Ok(d) => {
                                    voices.push(Voice::new(d));
                                    Some(voices.len() - 1)
                                }
                                Err(_) => {
                                    stats.trapped = true;
                                    None
                                }
                            }
                        } else {
                            None
                        }
                    })
                    .or_else(|| {
                        let r = voices.iter().enumerate().filter(|(_, v)| v.active && !v.dead && !v.held).min_by_key(|(_, v)| v.off_at).map(|(j, _)| j);
                        let r = r.or_else(|| voices.iter().enumerate().filter(|(_, v)| v.active && !v.dead).min_by_key(|(_, v)| v.age).map(|(j, _)| j));
                        if r.is_some() {
                            stats.stolen += 1;
                        }
                        r
                    });
                let Some(j) = pick else { continue };
                let v = &mut voices[j];
                let sounding = v.active;
                age += 1;
                v.dsp.set_param(self.freq, midi_hz(key as f64 + bend) as f32);
                if let Some(g) = self.gain {
                    v.dsp.set_param(g, gains[i]);
                }
                if sounding {
                    v.dsp.set_param(self.gate, 0.0);
                    v.pending = true;
                    retrig = true;
                } else {
                    v.dsp.set_param(self.gate, 1.0);
                }
                v.active = true;
                v.held = true;
                v.note = i;
                v.key = key;
                v.age = age;
                v.quiet = 0;
            }
            let mut next = ev.get(ei).map(|e| e.0).unwrap_or(frames).min(frames).min(pos + MAX_FRAMES);
            if retrig {
                next = next.min(pos + 1);
            }
            if !moves.is_empty() || bend_move.is_some() {
                next = next.min(pos + 32);
                let t = pos as f64 / rate as f64;
                if bend_move.is_some() {
                    bend = bend_at(pos);
                    for v in voices.iter_mut().filter(|v| v.active && !v.dead) {
                        v.dsp.set_param(self.freq, midi_hz(v.key as f64 + bend) as f32);
                    }
                }
                for (idx, lo, hi, m) in &moves {
                    if let Some(x) = m.at(t) {
                        let x = if x.is_finite() { x.clamp(*lo, *hi) } else { *lo };
                        for v in voices.iter_mut().filter(|v| v.active && !v.dead) {
                            v.dsp.set_param(*idx, x);
                        }
                    }
                }
            }
            let n = next.saturating_sub(pos).max(1).min(frames - pos);
            let mut sounding = 0;
            for v in voices.iter_mut().filter(|v| v.active && !v.dead) {
                sounding += 1;
                let ok = {
                    let mut outs: Vec<&mut [f32]> = bufs.iter_mut().map(|b| &mut b[..n]).collect();
                    v.dsp.process(&[], &mut outs)
                };
                if !ok {
                    stats.trapped = true;
                    v.dead = true;
                    v.active = false;
                    continue;
                }
                let (bl, br) = (&bufs[0], if n_out > 1 { &bufs[1] } else { &bufs[0] });
                for k in 0..n {
                    let (mut a, mut b) = (bl[k], br[k]);
                    if !a.is_finite() || !b.is_finite() {
                        stats.non_finite += 1;
                        a = if a.is_finite() { a } else { 0.0 };
                        b = if b.is_finite() { b } else { 0.0 };
                    }
                    out.l[pos + k] += a;
                    out.r[pos + k] += b;
                    if !v.held {
                        if a.abs() < QUIET && b.abs() < QUIET {
                            v.quiet += 1;
                        } else {
                            v.quiet = 0;
                        }
                    }
                }
                if !v.held {
                    let since = pos + n - v.off_at;
                    let stop = if v.quiet >= quiet_n {
                        Some((since - v.quiet.min(since)) as f64 / rate as f64)
                    } else if since >= cap_n {
                        stats.cut_releases += 1;
                        Some(since as f64 / rate as f64)
                    } else {
                        None
                    };
                    if let Some(t) = stop {
                        stats.longest_release_s = stats.longest_release_s.max(t);
                        v.active = false;
                        v.dsp.set_param(self.gate, 0.0);
                        v.dsp.clear();
                    }
                }
            }
            stats.most_voices = stats.most_voices.max(sounding);
            pos += n;
        }
        // Voices still releasing at the end: count how long they had rung.
        for v in voices.iter().filter(|v| v.active && !v.held) {
            stats.longest_release_s = stats.longest_release_s.max((frames - v.off_at) as f64 / rate as f64);
        }
        Ok((out, stats))
    }
}

struct Voice {
    dsp: Dsp,
    active: bool,
    held: bool,
    dead: bool,
    /// Gate goes up at the next sample (the voice was taken over).
    pending: bool,
    note: usize,
    key: u8,
    age: u64,
    off_at: usize,
    quiet: usize,
}

impl Voice {
    fn new(dsp: Dsp) -> Self {
        Self { dsp, active: false, held: false, dead: false, pending: false, note: usize::MAX, key: 0, age: 0, off_at: 0, quiet: 0 }
    }
}

impl Instrument for Custom {
    fn name(&self) -> &str {
        &self.name
    }
    fn range(&self) -> (u8, u8) {
        self.range
    }
    fn render(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64) -> kit::Stem {
        self.render_with(notes, rate, total_s, seed, self.human).0
    }
    fn controls(&self) -> Vec<Control> {
        self.control_list()
    }
    fn render_moving(&self, notes: &[Note], rate: u32, total_s: f64, seed: u64, moves: &[Move]) -> Result<kit::Stem> {
        Ok(self.render_moves(notes, rate, total_s, seed, self.human, moves)?.0)
    }
}

// ------------------------------------------------------------------ measuring

/// The fundamental of a steady stretch of sound in Hz, looked for between
/// `expect / 2.2` and `expect * 2.2` (YIN difference function, first dip under
/// 0.15, else the deepest; refined by a parabola). None when nothing is periodic.
pub fn fundamental(x: &[f32], rate: u32, expect: f64) -> Option<f64> {
    let min_lag = ((rate as f64 / (expect * 2.2)).floor() as usize).max(2);
    let max_lag = (rate as f64 / (expect / 2.2)).ceil() as usize;
    let w = 4096usize.max(max_lag * 2);
    if x.len() < w + max_lag + 2 {
        return None;
    }
    let mut d = vec![0.0f64; max_lag + 2];
    for (tau, dv) in d.iter_mut().enumerate().skip(1) {
        let mut s = 0.0f64;
        for i in 0..w {
            let e = x[i] as f64 - x[i + tau] as f64;
            s += e * e;
        }
        *dv = s;
    }
    // Cumulative mean normalised difference.
    let mut c = vec![1.0f64; d.len()];
    let mut run = 0.0;
    for tau in 1..d.len() {
        run += d[tau];
        c[tau] = if run > 0.0 { d[tau] * tau as f64 / run } else { 1.0 };
    }
    let mut best = None;
    let mut tau = min_lag;
    while tau <= max_lag {
        if c[tau] < 0.15 {
            while tau < max_lag && c[tau + 1] < c[tau] {
                tau += 1;
            }
            best = Some(tau);
            break;
        }
        tau += 1;
    }
    let tau = match best {
        Some(t) => t,
        None => {
            let t = (min_lag..=max_lag).min_by(|a, b| c[*a].partial_cmp(&c[*b]).unwrap_or(std::cmp::Ordering::Equal))?;
            if c[t] > 0.5 {
                return None;
            }
            t
        }
    };
    let (a, b, cc) = (c[tau - 1], c[tau], c[(tau + 1).min(c.len() - 1)]);
    let den = a - 2.0 * b + cc;
    let shift = if den.abs() > 1e-12 { (0.5 * (a - cc) / den).clamp(-1.0, 1.0) } else { 0.0 };
    Some(rate as f64 / (tau as f64 + shift))
}

/// Cents from `want` to `got`.
pub fn cents(got: f64, want: f64) -> f64 {
    1200.0 * (got / want).log2()
}
