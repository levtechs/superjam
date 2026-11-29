//! Small filters (RBJ biquads) used by the offline ways and the measurements.

use std::f32::consts::PI;

#[derive(Clone, Copy, Default, Debug)]
pub struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn from(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Self {
        Biquad { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }
    pub fn lowpass(sr: f32, f: f32, q: f32) -> Self {
        let (s, c) = (2.0 * PI * f / sr).sin_cos();
        let al = s / (2.0 * q);
        Self::from((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn highpass(sr: f32, f: f32, q: f32) -> Self {
        let (s, c) = (2.0 * PI * f / sr).sin_cos();
        let al = s / (2.0 * q);
        Self::from((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn bandpass(sr: f32, f: f32, q: f32) -> Self {
        let (s, c) = (2.0 * PI * f / sr).sin_cos();
        let al = s / (2.0 * q);
        Self::from(al, 0.0, -al, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn peak(sr: f32, f: f32, q: f32, gain_db: f32) -> Self {
        let a = 10f32.powf(gain_db / 40.0);
        let (s, c) = (2.0 * PI * f / sr).sin_cos();
        let al = s / (2.0 * q);
        Self::from(1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a)
    }
    pub fn low_shelf(sr: f32, f: f32, gain_db: f32) -> Self {
        let a = 10f32.powf(gain_db / 40.0);
        let (sw, cw) = (2.0 * PI * f / sr).sin_cos();
        let sa = 2.0 * a.sqrt() * (sw / 2.0 * 2f32.sqrt());
        Self::from(
            a * ((a + 1.0) - (a - 1.0) * cw + sa),
            2.0 * a * ((a - 1.0) - (a + 1.0) * cw),
            a * ((a + 1.0) - (a - 1.0) * cw - sa),
            (a + 1.0) + (a - 1.0) * cw + sa,
            -2.0 * ((a - 1.0) + (a + 1.0) * cw),
            (a + 1.0) + (a - 1.0) * cw - sa,
        )
    }
    /// Takes another filter's coefficients and keeps this one's state.
    pub fn retune(&mut self, o: Biquad) {
        self.b0 = o.b0;
        self.b1 = o.b1;
        self.b2 = o.b2;
        self.a1 = o.a1;
        self.a2 = o.a2;
    }
    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
    pub fn run(mut self, x: &[f32]) -> Vec<f32> {
        x.iter().map(|&v| self.tick(v)).collect()
    }
}

pub fn rms(x: &[f32]) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

pub fn db(x: f32) -> f32 {
    20.0 * x.max(1e-9).log10()
}

pub fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0f32, |m, v| m.max(v.abs()))
}

pub fn mono(s: &kit::Stem) -> Vec<f32> {
    s.l.iter().zip(&s.r).map(|(a, b)| 0.5 * (a + b)).collect()
}

pub fn stereo(x: Vec<f32>) -> kit::Stem {
    kit::Stem { r: x.clone(), l: x }
}
