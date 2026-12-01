//! The description of a block that sits beside its Faust program.

use crate::faust::FaustInfo;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(rename_all = "lowercase")]
pub enum Scale {
    /// Interpolate values directly. Use for dB, percent and mix amounts.
    #[default]
    Lin,
    /// Interpolate the logarithm. Use for Hz, seconds and ratios.
    Log,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SliderSpec {
    #[serde(default = "d_strength")]
    pub label: String,
    /// Bipolar sliders run -100 % to +100 %; unipolar ones 0 to 100 %.
    #[serde(default)]
    pub bipolar: bool,
    /// What the negative end means, for example "softer".
    #[serde(default)]
    pub neg_label: String,
    /// What the positive end means, for example "punchier".
    #[serde(default)]
    pub pos_label: String,
    /// Where the slider sits when the block is first added, -1 to 1.
    #[serde(default = "d_half")]
    pub default: f32,
}

fn d_strength() -> String {
    "Strength".into()
}
fn d_half() -> f32 {
    0.5
}
fn d_true() -> bool {
    true
}

impl Default for SliderSpec {
    fn default() -> Self {
        Self { label: d_strength(), bipolar: false, neg_label: String::new(), pos_label: String::new(), default: 0.5 }
    }
}

/// How one parameter of the Faust program follows the slider.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ParamCurve {
    /// Name of the Faust control (its label, short name or full address).
    pub param: String,
    #[serde(default)]
    pub scale: Scale,
    /// `[slider, value]` pairs, slider from -1 to 1, in rising slider order.
    pub points: Vec<[f32; 2]>,
}

impl ParamCurve {
    pub fn value_at(&self, s: f32) -> f32 {
        interp(&self.points, s, self.scale)
    }
}

/// Piecewise interpolation through `[x, y]` points; clamps outside the ends.
pub fn interp(points: &[[f32; 2]], x: f32, scale: Scale) -> f32 {
    let Some(first) = points.first() else { return 0.0 };
    if x <= first[0] {
        return first[1];
    }
    for w in points.windows(2) {
        let (a, b) = (w[0], w[1]);
        if x <= b[0] {
            let span = b[0] - a[0];
            let t = if span > 0.0 { (x - a[0]) / span } else { 1.0 };
            return match scale {
                Scale::Lin => a[1] + (b[1] - a[1]) * t,
                Scale::Log => {
                    if a[1] > 0.0 && b[1] > 0.0 {
                        (a[1].ln() + (b[1].ln() - a[1].ln()) * t).exp()
                    } else {
                        a[1] + (b[1] - a[1]) * t
                    }
                }
            };
        }
    }
    points[points.len() - 1][1]
}

/// A small extra control beside the slider: a knob or a list of choices.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct OptionSpec {
    pub id: String,
    pub label: String,
    /// Faust control this option sets directly.
    pub param: String,
    /// When not empty this is a choice; the Faust control receives 0, 1, 2...
    #[serde(default)]
    pub choices: Vec<String>,
    #[serde(default)]
    pub min: Option<f32>,
    #[serde(default)]
    pub max: Option<f32>,
    #[serde(default)]
    pub default: Option<f32>,
    #[serde(default)]
    pub unit: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    Up,
    Down,
}

/// What moving the slider up is meant to do to one measurement.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Intent {
    pub metric: String,
    pub direction: Direction,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub description: String,
    /// The kind of sound this was designed for: kick, snare, drums, guitar...
    #[serde(default)]
    pub target: String,
    #[serde(default)]
    pub slider: SliderSpec,
    pub params: Vec<ParamCurve>,
    #[serde(default)]
    pub options: Vec<OptionSpec>,
    #[serde(default)]
    pub intent: Option<Intent>,
    /// Keep loudness equal across the slider so that "louder" cannot pass for "better".
    #[serde(default = "d_true")]
    pub match_loudness: bool,
    /// Measured by the host, never written by hand: `[slider, gain in dB]`.
    #[serde(default)]
    pub comp_db: Vec<[f32; 2]>,
}

impl Manifest {
    pub fn slider_min(&self) -> f32 {
        if self.slider.bipolar { -1.0 } else { 0.0 }
    }

    /// Slider positions used for measuring and for loudness compensation.
    pub fn grid(&self) -> Vec<f32> {
        if self.slider.bipolar {
            vec![-1.0, -0.75, -0.5, -0.25, 0.0, 0.25, 0.5, 0.75, 1.0]
        } else {
            vec![0.0, 0.25, 0.5, 0.75, 1.0]
        }
    }

    /// Checks the manifest against the compiled program. Returns warnings, or
    /// the reasons it cannot be used.
    pub fn validate(&self, info: &FaustInfo) -> Result<Vec<String>, Vec<String>> {
        let mut errs = Vec::new();
        let mut warns = Vec::new();
        if self.name.trim().is_empty() {
            errs.push("name is empty".to_string());
        }
        let io = (info.inputs, info.outputs);
        if io != (1, 1) && io != (2, 2) {
            errs.push(format!(
                "process has {} inputs and {} outputs; a block must be 1 in 1 out (mono) or 2 in 2 out (stereo)",
                info.inputs, info.outputs
            ));
        }
        if self.params.is_empty() {
            errs.push("params is empty: the slider would do nothing".to_string());
        }
        // Some Faust library functions are under licences that would bind a
        // program built from them. Fine for personal use; say so, so that the
        // block can be rewritten before it is ever shipped.
        let mut bound: Vec<String> = Vec::new();
        for (what, lic) in &info.licences {
            let l = lic.to_ascii_uppercase();
            let exception = l.contains("EXCEPTION");
            if l.contains("GPL") && !exception {
                let func = what.rsplit('/').next().unwrap_or(what).split(':').next().unwrap_or(what);
                let from = what.split('/').next().unwrap_or("");
                let item = format!("{from}/{func} ({lic})");
                if !bound.contains(&item) {
                    bound.push(item);
                }
            }
        }
        if !bound.is_empty() {
            warns.push(format!(
                "uses library code under a share-alike licence: {}. Fine for your own music; a block that ships with SuperJam should use other functions",
                bound.join(", ")
            ));
        }
        let mut used: Vec<i32> = Vec::new();
        for c in &self.params {
            let Some(p) = info.find(&c.param) else {
                errs.push(format!(
                    "param '{}' is not a control of the Faust program (controls: {})",
                    c.param,
                    info.names().join(", ")
                ));
                continue;
            };
            if used.contains(&p.index) {
                errs.push(format!("param '{}' is driven twice", c.param));
            }
            used.push(p.index);
            if c.points.len() < 2 {
                errs.push(format!("param '{}' needs at least two points", c.param));
                continue;
            }
            if c.points.windows(2).any(|w| w[1][0] <= w[0][0]) {
                errs.push(format!("param '{}': slider positions must rise", c.param));
            }
            let lo = c.points[0][0];
            let hi = c.points[c.points.len() - 1][0];
            let want_lo = self.slider_min();
            if (lo - want_lo).abs() > 1e-6 || (hi - 1.0).abs() > 1e-6 {
                errs.push(format!(
                    "param '{}': points must run from slider {} to 1 (got {} to {})",
                    c.param, want_lo, lo, hi
                ));
            }
            if self.slider.bipolar && !c.points.iter().any(|p| p[0].abs() < 1e-6) {
                errs.push(format!("param '{}': a bipolar slider needs a point at slider 0", c.param));
            }
            for pt in &c.points {
                if !pt[1].is_finite() {
                    errs.push(format!("param '{}': value is not a number", c.param));
                } else if pt[1] < p.min - 1e-4 || pt[1] > p.max + 1e-4 {
                    warns.push(format!(
                        "param '{}': value {} is outside the Faust control's range {}..{} and will be clamped",
                        c.param, pt[1], p.min, p.max
                    ));
                }
                if c.scale == Scale::Log && pt[1] <= 0.0 {
                    errs.push(format!("param '{}': log scale needs values above 0", c.param));
                }
            }
        }
        if self.options.len() > 3 {
            errs.push("at most three options are allowed beside the slider".to_string());
        }
        for o in &self.options {
            match info.find(&o.param) {
                None => errs.push(format!("option '{}': param '{}' is not a control of the Faust program", o.id, o.param)),
                Some(p) => {
                    if used.contains(&p.index) {
                        errs.push(format!("option '{}': param '{}' is already driven by the slider", o.id, o.param));
                    }
                    used.push(p.index);
                }
            }
        }
        if !(-1.0..=1.0).contains(&self.slider.default) || (!self.slider.bipolar && self.slider.default < 0.0) {
            errs.push("slider.default is outside the slider's range".to_string());
        }
        if errs.is_empty() { Ok(warns) } else { Err(errs) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interp_lin_and_log() {
        let pts = [[-1.0, 100.0], [0.0, 1000.0], [1.0, 10000.0]];
        assert!((interp(&pts, 0.5, Scale::Log) - 3162.2776).abs() < 0.5);
        assert!((interp(&pts, 0.5, Scale::Lin) - 5500.0).abs() < 0.5);
        assert_eq!(interp(&pts, -2.0, Scale::Lin), 100.0);
        assert_eq!(interp(&pts, 2.0, Scale::Lin), 10000.0);
    }
}
