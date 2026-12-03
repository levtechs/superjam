//! One block as it runs: the program plus everything the host owns around it.

use crate::faust::{Compiled, FaustInfo};
use crate::host::{Dsp, DspModule, MAX_FRAMES};
use crate::manifest::{Manifest, Scale, interp};
use anyhow::{Context, Result, bail};
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

/// Parameters are updated once per this many frames.
const STEP: usize = 64;
/// Time for the slider to settle after a move, in seconds.
const SLIDER_SMOOTH_S: f32 = 0.03;
/// Length of the fade between bypassed and active, in seconds.
const BYPASS_FADE_S: f32 = 0.01;

/// A block as stored: manifest plus compiled program.
#[derive(Clone)]
pub struct BlockDef {
    pub manifest: Manifest,
    pub module: Arc<DspModule>,
}

impl BlockDef {
    pub fn from_parts(manifest: Manifest, compiled: &Compiled) -> Result<Self> {
        let module = DspModule::load(&compiled.wasm, &compiled.json)?;
        Ok(Self { manifest, module })
    }

    /// Reads `manifest.json`, `block.wasm` and `block.json` from a version folder.
    pub fn load_dir(dir: &Path) -> Result<Self> {
        let manifest: Manifest = serde_json::from_str(
            &std::fs::read_to_string(dir.join("manifest.json")).with_context(|| format!("no manifest in {}", dir.display()))?,
        )?;
        let wasm = std::fs::read(dir.join("block.wasm"))?;
        let json = std::fs::read_to_string(dir.join("block.json"))?;
        let module = DspModule::load(&wasm, &json)?;
        Ok(Self { manifest, module })
    }

    pub fn info(&self) -> &FaustInfo {
        &self.module.info
    }

    pub fn is_stereo(&self) -> bool {
        self.module.info.inputs == 2
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fault {
    /// The program produced a value that is not a number.
    NotANumber,
    /// The program crashed.
    Trap,
    /// The program kept taking longer than its share of the audio deadline.
    TooSlow,
}

impl Fault {
    pub fn text(&self) -> &'static str {
        match self {
            Fault::NotANumber => "produced values that are not numbers",
            Fault::Trap => "crashed",
            Fault::TooSlow => "was too slow for live use",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mode {
    /// Mono program on a mono signal: one instance, result copied to both sides.
    Mono,
    /// Mono program on a stereo signal: one instance per side.
    DualMono,
    /// Stereo program.
    Stereo,
}

struct Curve {
    index: i32,
    scale: Scale,
    points: Vec<[f32; 2]>,
    min: f32,
    max: f32,
}

struct Opt {
    id: String,
    index: i32,
    value: f32,
    min: f32,
    max: f32,
    dirty: bool,
}

#[derive(Default, Clone, Copy)]
struct DcBlock {
    x1: f32,
    y1: f32,
}

pub struct BlockRt {
    pub id: String,
    dsps: Vec<Dsp>,
    mode: Mode,
    curves: Vec<Curve>,
    opts: Vec<Opt>,
    comp: Vec<[f32; 2]>,
    comp_on: bool,
    slider_target: f32,
    slider_cur: f32,
    slider_coef: f32,
    gain_cur: f32,
    mix_cur: f32,
    mix_step: f32,
    /// Run the program even at slider 0 (used to test that 0 really is neutral).
    force_active: bool,
    dc: [DcBlock; 2],
    dc_r: f32,
    wet_l: Vec<f32>,
    wet_r: Vec<f32>,
    pub fault: Option<Fault>,
    /// Share of the audio deadline one block may use before it is switched off.
    pub budget: f32,
    /// True after the block has stood in full bypass; its history is cleared on the way back.
    was_bypassed: bool,
    slow_runs: u32,
    rate: f32,
    /// Worst share of real time used so far.
    pub peak_load: f32,
    /// Seconds spent processing, and frames processed, while active.
    pub busy_s: f64,
    pub busy_frames: u64,
}

impl BlockRt {
    /// `mono_signal` says whether both sides of the incoming signal are the same.
    pub fn new(def: &BlockDef, rate: u32, mono_signal: bool) -> Result<Self> {
        let info = def.info();
        let mode = match (info.inputs, info.outputs) {
            (1, 1) if mono_signal => Mode::Mono,
            (1, 1) => Mode::DualMono,
            (2, 2) => Mode::Stereo,
            (i, o) => bail!("a block must be 1 in 1 out or 2 in 2 out, not {i} in {o} out"),
        };
        let n = if mode == Mode::DualMono { 2 } else { 1 };
        let mut dsps = Vec::new();
        for _ in 0..n {
            dsps.push(Dsp::new(&def.module, rate)?);
        }
        let mut curves = Vec::new();
        for c in &def.manifest.params {
            let p = info.find(&c.param).with_context(|| format!("param '{}' not found", c.param))?;
            curves.push(Curve { index: p.index, scale: c.scale, points: c.points.clone(), min: p.min, max: p.max });
        }
        let mut opts = Vec::new();
        for o in &def.manifest.options {
            let p = info.find(&o.param).with_context(|| format!("option param '{}' not found", o.param))?;
            let (min, max) = if o.choices.is_empty() {
                (o.min.unwrap_or(p.min), o.max.unwrap_or(p.max))
            } else {
                (0.0, (o.choices.len() - 1) as f32)
            };
            let value = o.default.unwrap_or(p.init).clamp(min, max);
            opts.push(Opt { id: o.id.clone(), index: p.index, value, min, max, dirty: true });
        }
        let r = rate as f32;
        let mut b = Self {
            id: def.manifest.id.clone(),
            dsps,
            mode,
            curves,
            opts,
            comp: def.manifest.comp_db.clone(),
            comp_on: def.manifest.match_loudness,
            slider_target: 0.0,
            slider_cur: 0.0,
            slider_coef: 1.0 - (-(STEP as f32) / (SLIDER_SMOOTH_S * r)).exp(),
            gain_cur: 1.0,
            mix_cur: 0.0,
            mix_step: 1.0 / (BYPASS_FADE_S * r),
            force_active: false,
            dc: [DcBlock::default(); 2],
            dc_r: 1.0 - (2.0 * std::f32::consts::PI * 5.0 / r),
            wet_l: vec![0.0; STEP],
            wet_r: vec![0.0; STEP],
            fault: None,
            budget: 0.5,
            was_bypassed: false,
            slow_runs: 0,
            rate: r,
            peak_load: 0.0,
            busy_s: 0.0,
            busy_frames: 0,
        };
        b.push_params();
        Ok(b)
    }

    pub fn is_stereo_program(&self) -> bool {
        self.mode == Mode::Stereo
    }

    pub fn slider(&self) -> f32 {
        self.slider_target
    }

    pub fn set_slider(&mut self, v: f32) {
        self.slider_target = v.clamp(-1.0, 1.0);
    }

    /// Jumps to the slider target without smoothing. For offline rendering.
    pub fn snap(&mut self) {
        self.slider_cur = self.slider_target;
        let active = self.force_active || self.slider_target != 0.0;
        self.mix_cur = if active { 1.0 } else { 0.0 };
        self.gain_cur = self.comp_gain(self.slider_cur);
        self.push_params();
    }

    /// Every option's id and current value.
    pub fn option_values(&self) -> Vec<(String, f32)> {
        self.opts.iter().map(|o| (o.id.clone(), o.value)).collect()
    }

    pub fn set_option(&mut self, id: &str, v: f32) -> bool {
        for o in &mut self.opts {
            if o.id == id {
                o.value = v.clamp(o.min, o.max);
                o.dirty = true;
                return true;
            }
        }
        false
    }

    /// Sets an option by its place in the manifest. Safe on the audio thread.
    pub fn set_option_at(&mut self, i: usize, v: f32) -> bool {
        match self.opts.get_mut(i) {
            Some(o) => {
                o.value = v.clamp(o.min, o.max);
                o.dirty = true;
                true
            }
            None => false,
        }
    }

    pub fn set_comp(&mut self, table: Vec<[f32; 2]>, on: bool) {
        self.comp = table;
        self.comp_on = on;
    }

    pub fn set_force_active(&mut self, on: bool) {
        self.force_active = on;
    }

    /// Average share of real time used while active.
    pub fn mean_load(&self) -> f32 {
        if self.busy_frames == 0 {
            return 0.0;
        }
        (self.busy_s / (self.busy_frames as f64 / self.rate as f64)) as f32
    }

    pub fn clear(&mut self) {
        for d in &mut self.dsps {
            d.clear();
        }
        self.dc = [DcBlock::default(); 2];
    }

    fn comp_gain(&self, s: f32) -> f32 {
        if !self.comp_on || self.comp.is_empty() {
            return 1.0;
        }
        crate::db_to_lin(interp(&self.comp, s, Scale::Lin))
    }

    /// Returns false when the program crashed while a control was set.
    fn push_params(&mut self) -> bool {
        let s = self.slider_cur;
        let mut ok = true;
        for c in &self.curves {
            let v = interp(&c.points, s, c.scale).clamp(c.min, c.max);
            for d in &mut self.dsps {
                ok &= d.set_param(c.index, v);
            }
        }
        for o in &mut self.opts {
            if o.dirty {
                for d in &mut self.dsps {
                    ok &= d.set_param(o.index, o.value);
                }
                o.dirty = false;
            }
        }
        ok
    }

    /// In front of a sound card a call into the program gets a short deadline,
    /// so a program that never returns costs one gap and is then switched off.
    pub fn set_realtime(&mut self, on: bool) {
        let ticks = if on { crate::host::LIVE_TICKS } else { crate::host::OFFLINE_TICKS };
        for d in &mut self.dsps {
            d.set_ticks(ticks);
        }
    }

    /// Processes in place. On a mono signal only `l` is read, and `r` receives a copy.
    pub fn process(&mut self, l: &mut [f32], r: &mut [f32]) {
        let n = l.len().min(r.len());
        if self.fault.is_some() {
            return;
        }
        let t0 = Instant::now();
        let mut ran = false;
        let mut pos = 0;
        while pos < n {
            let len = (n - pos).min(STEP).min(MAX_FRAMES);
            let (ls, rs) = (&mut l[pos..pos + len], &mut r[pos..pos + len]);
            pos += len;

            let active = self.force_active || self.slider_target != 0.0;
            // Exact bypass: at slider 0, once the fade has finished, nothing touches the signal.
            if !active && self.mix_cur <= 0.0 {
                self.slider_cur = 0.0;
                self.was_bypassed = true;
                continue;
            }
            // Coming back from a full bypass: forget echoes and filter history
            // from before, or they would sound again now.
            if self.mix_cur <= 0.0 && self.was_bypassed {
                self.clear();
            }
            self.was_bypassed = false;
            self.slider_cur += (self.slider_target - self.slider_cur) * self.slider_coef;
            if (self.slider_target - self.slider_cur).abs() < 1e-5 {
                self.slider_cur = self.slider_target;
            }
            if !self.push_params() {
                self.fault = Some(Fault::Trap);
                return;
            }
            ran = true;

            let gain_to = self.comp_gain(self.slider_cur);
            let (wl, wr) = (&mut self.wet_l[..len], &mut self.wet_r[..len]);
            let ok = match self.mode {
                Mode::Mono => {
                    let ok = self.dsps[0].process(&[&*ls], &mut [&mut *wl]);
                    wr.copy_from_slice(wl);
                    ok
                }
                Mode::DualMono => {
                    let a = self.dsps[0].process(&[&*ls], &mut [&mut *wl]);
                    let b = self.dsps[1].process(&[&*rs], &mut [&mut *wr]);
                    a && b
                }
                Mode::Stereo => self.dsps[0].process(&[&*ls, &*rs], &mut [&mut *wl, &mut *wr]),
            };
            if !ok {
                self.fault = Some(Fault::Trap);
                return;
            }

            let gain_step = (gain_to - self.gain_cur) / len as f32;
            let mix_to = if active { 1.0 } else { 0.0 };
            let mut bad = false;
            for i in 0..len {
                self.gain_cur += gain_step;
                if self.mix_cur < mix_to {
                    self.mix_cur = (self.mix_cur + self.mix_step).min(1.0);
                } else if self.mix_cur > mix_to {
                    self.mix_cur = (self.mix_cur - self.mix_step).max(0.0);
                }
                let m = self.mix_cur;
                for (ch, (dry, wet)) in [(&mut ls[i], wl[i]), (&mut rs[i], wr[i])].into_iter().enumerate() {
                    // Remove any constant offset the program adds.
                    let d = &mut self.dc[ch];
                    let y = wet - d.x1 + self.dc_r * d.y1;
                    d.x1 = wet;
                    d.y1 = y;
                    let w = y * self.gain_cur;
                    if !w.is_finite() {
                        bad = true;
                    }
                    *dry += (w - *dry) * m;
                }
            }
            if bad {
                self.fault = Some(Fault::NotANumber);
                // Leave silence where the bad values were, not noise.
                for x in ls.iter_mut().chain(rs.iter_mut()) {
                    if !x.is_finite() {
                        *x = 0.0;
                    }
                }
                return;
            }
        }
        if ran && n > 0 {
            let dt = t0.elapsed().as_secs_f64();
            self.busy_s += dt;
            self.busy_frames += n as u64;
            let load = dt as f32 / (n as f32 / self.rate);
            if load > self.peak_load {
                self.peak_load = load;
            }
            if load > self.budget {
                self.slow_runs += 1;
                if self.slow_runs >= 8 {
                    self.fault = Some(Fault::TooSlow);
                }
            } else {
                self.slow_runs = 0;
            }
        }
    }
}
