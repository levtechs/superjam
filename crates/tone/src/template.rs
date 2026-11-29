//! The block template: input high-pass and pre-emphasis, two drive stages (an asymmetric tanh with a
//! bias, then a symmetric softer clipper), then a linear post section (speaker low cut and steep high
//! cut, and a 12-band correcting equaliser) given as literal biquad coefficients so the block does
//! exactly what the fit computed. Everything is brought in by `mix`, so mix 0 is the dry signal.

use crate::filt::{Biquad, Chain, butter_qs};
use anyhow::{Context, Result, anyhow};
use pedal::faust::{Compiled, compile};
use pedal::host::{Dsp, DspModule, MAX_FRAMES};
use serde::Serialize;
use std::path::Path;
use std::sync::Arc;

/// The nonlinear part's parameters (what the search moves).
#[derive(Clone, Copy, Debug, Serialize, PartialEq)]
pub struct Core {
    /// Input high-pass, Hz (tightens the low end before the drive).
    pub hp_hz: f64,
    /// Mid pre-emphasis before the drive, dB (around 800 Hz).
    pub pre_db: f64,
    /// First stage drive, dB.
    pub drive1_db: f64,
    /// First stage bias (asymmetry: even harmonics).
    pub bias: f64,
    /// Second stage drive, dB.
    pub drive2_db: f64,
}

impl Core {
    pub const NAMES: [&'static str; 5] = ["hp_hz", "pre_db", "drive1_db", "bias", "drive2_db"];
    pub const LO: [f64; 5] = [30.0, -6.0, -12.0, 0.0, -12.0];
    pub const HI: [f64; 5] = [400.0, 15.0, 50.0, 0.6, 40.0];

    pub fn to_vec(&self) -> [f64; 5] {
        [self.hp_hz, self.pre_db, self.drive1_db, self.bias, self.drive2_db]
    }
    pub fn from_vec(v: &[f64]) -> Core {
        let c = |i: usize| v[i].clamp(Core::LO[i], Core::HI[i]);
        Core { hp_hz: c(0), pre_db: c(1), drive1_db: c(2), bias: c(3), drive2_db: c(4) }
    }
}

/// The linear part after the drive.
#[derive(Clone, Debug, Serialize)]
pub struct Post {
    pub low_cut_hz: f64,
    /// None: no steep high cut.
    pub high_cut_hz: Option<f64>,
    /// Order of the high cut (4 or 8).
    pub high_cut_order: usize,
    /// Tone-stack treble: a high shelf at 2.5 kHz, dB (-12..12).
    pub treble_db: f64,
    pub eq_db: Vec<f64>,
    /// Gain after everything so the wet signal is about as loud as the dry one, dB.
    pub out_db: f64,
}

pub const EQ_HZ: [f64; 12] = [70.0, 110.0, 175.0, 280.0, 450.0, 700.0, 1100.0, 1750.0, 2800.0, 4500.0, 7000.0, 10000.0];
pub const EQ_Q: f64 = 1.3;
pub const TREBLE_HZ: f64 = 2500.0;
pub const EQ_LIMIT: f64 = 12.0;

impl Post {
    pub fn cab(rate: f64, low_cut_hz: f64, high_cut_hz: Option<f64>, order: usize) -> Chain {
        let mut c = vec![Biquad::highpass(rate, low_cut_hz, 0.707)];
        if let Some(h) = high_cut_hz {
            for q in butter_qs(order) {
                c.push(Biquad::lowpass(rate, h, q));
            }
        }
        Chain(c)
    }
    pub fn eq(rate: f64, gains: &[f64]) -> Chain {
        Chain(EQ_HZ.iter().zip(gains).map(|(f, g)| Biquad::peak(rate, *f, EQ_Q, *g)).collect())
    }
    pub fn chain(&self, rate: f64) -> Chain {
        let mut c = Post::cab(rate, self.low_cut_hz, self.high_cut_hz, self.high_cut_order).0;
        c.push(Biquad::high_shelf(rate, TREBLE_HZ, self.treble_db));
        c.extend(Post::eq(rate, &self.eq_db).0);
        Chain(c)
    }
}

const CORE_DEFS: &str = r#"s1(x) = ma.tanh(x + bias) - ma.tanh(bias);
c2(x) = x / (1 + abs(x));
core = fi.highpass(2, hp) : fi.peak_eq(pre, 800, 1000) : *(ba.db2linear(drive1)) : s1 : fi.dcblocker
     : fi.lowpass(1, 6500) : *(ba.db2linear(drive2)) : c2 : fi.dcblocker;
"#;

/// The core alone with every parameter a slider: compiled once per fit.
pub fn fit_code() -> String {
    format!(
        "import(\"stdfaust.lib\");\nhp = hslider(\"hp\", 80, 20, 500, 0.01);\npre = hslider(\"pre\", 0, -12, 24, 0.01);\n\
         drive1 = hslider(\"drive1\", 0, -20, 60, 0.01);\nbias = hslider(\"bias\", 0, 0, 1, 0.001);\ndrive2 = hslider(\"drive2\", 0, -20, 60, 0.01);\n\
         {CORE_DEFS}process = core;\n"
    )
}

/// The block: the fitted core and post, a `drive_db` the slider moves (with the `gain` option added),
/// a `brightness` option (a high shelf after everything), all brought in by `mix`.
pub fn block_code(core: &Core, post: &Post, rate: f64, title: &str) -> String {
    let chain = post.chain(rate);
    format!(
        "// {title}: made by match_tone. A fitted amp: input high-pass {hp:.0} Hz, {pre:+.1} dB around 800 Hz,\n\
         // drive {d1:.1} dB into an asymmetric stage (bias {b:.2}), {d2:+.1} dB into a symmetric one, then a speaker\n\
         // ({lc:.0} Hz low cut, {hc} high cut), treble {tr:+.0} dB and a 12-band correcting equaliser.\n\
         import(\"stdfaust.lib\");\n\
         mix = hslider(\"mix\", 0, 0, 1, 0.001);\n\
         drive_db = hslider(\"drive_db\", {d1:.2}, -20, 60, 0.1);\n\
         gain = hslider(\"gain\", 0, -12, 12, 0.1);\n\
         brightness = hslider(\"brightness\", 0, -8, 8, 0.1);\n\
         hp = {hp:.3};\npre = {pre:.3};\ndrive1 = drive_db + gain;\nbias = {b:.4};\ndrive2 = {d2:.3};\n\
         {CORE_DEFS}\
         post = {chain} : fi.high_shelf(brightness, 2500);\n\
         amp = core : post : *(ba.db2linear({out:.3} - 0.45 * gain));\n\
         process = _ <: *(1 - mix), (amp : *(mix)) :> _;\n",
        hp = core.hp_hz,
        pre = core.pre_db,
        d1 = core.drive1_db,
        b = core.bias,
        d2 = core.drive2_db,
        lc = post.low_cut_hz,
        tr = post.treble_db,
        hc = post.high_cut_hz.map(|h| format!("{h:.0} Hz order-{}", post.high_cut_order)).unwrap_or("no".into()),
        chain = chain.faust(),
        out = post.out_db,
    )
}

/// A compiled Faust program run offline.
pub struct Runner {
    pub module: Arc<DspModule>,
    rate: u32,
}

impl Runner {
    pub fn compile(code: &str, name: &str, dir: &Path, rate: u32) -> Result<Runner> {
        let c: Compiled = compile(code, name, dir).map_err(|e| anyhow!("Faust: {}", e.message))?;
        Ok(Runner { module: DspModule::load(&c.wasm, &c.json)?, rate })
    }

    /// Runs mono input through the program with the given slider values (by name).
    pub fn run(&self, x: &[f32], params: &[(&str, f64)]) -> Result<Vec<f32>> {
        let mut dsp = Dsp::new(&self.module, self.rate)?;
        for (name, v) in params {
            let p = self.module.info.find(name).with_context(|| format!("no slider {name}"))?;
            dsp.set_param(p.index, *v as f32);
        }
        dsp.clear();
        let mut out = vec![0f32; x.len()];
        for (i, o) in x.chunks(MAX_FRAMES).zip(out.chunks_mut(MAX_FRAMES)) {
            if !dsp.process(&[i], &mut [o]) {
                return Err(anyhow!("the program trapped"));
            }
        }
        Ok(out)
    }
}

pub fn core_params(c: &Core) -> Vec<(&'static str, f64)> {
    vec![("hp", c.hp_hz), ("pre", c.pre_db), ("drive1", c.drive1_db), ("bias", c.bias), ("drive2", c.drive2_db)]
}
