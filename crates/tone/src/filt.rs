//! Second-order filters, written so that the same coefficients can be evaluated here (for fitting)
//! and printed into Faust as `fi.tf2(b0, b1, b2, a1, a2)` (so the block does exactly what was fitted).

use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Biquad {
    pub b0: f64,
    pub b1: f64,
    pub b2: f64,
    pub a1: f64,
    pub a2: f64,
}

impl Biquad {
    pub const IDENTITY: Biquad = Biquad { b0: 1.0, b1: 0.0, b2: 0.0, a1: 0.0, a2: 0.0 };

    fn norm(b0: f64, b1: f64, b2: f64, a0: f64, a1: f64, a2: f64) -> Biquad {
        Biquad { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0 }
    }

    /// RBJ peaking equaliser.
    pub fn peak(rate: f64, f: f64, q: f64, gain_db: f64) -> Biquad {
        if gain_db.abs() < 1e-6 {
            return Biquad::IDENTITY;
        }
        let a = 10f64.powf(gain_db / 40.0);
        let w = 2.0 * PI * f / rate;
        let al = w.sin() / (2.0 * q);
        let c = w.cos();
        Biquad::norm(1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a)
    }

    pub fn lowpass(rate: f64, f: f64, q: f64) -> Biquad {
        let w = 2.0 * PI * f.min(rate * 0.45) / rate;
        let al = w.sin() / (2.0 * q);
        let c = w.cos();
        Biquad::norm((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }

    pub fn highpass(rate: f64, f: f64, q: f64) -> Biquad {
        let w = 2.0 * PI * f / rate;
        let al = w.sin() / (2.0 * q);
        let c = w.cos();
        Biquad::norm((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }

    /// RBJ high shelf (shelf slope 1).
    pub fn high_shelf(rate: f64, f: f64, gain_db: f64) -> Biquad {
        if gain_db.abs() < 1e-6 {
            return Biquad::IDENTITY;
        }
        let a = 10f64.powf(gain_db / 40.0);
        let w = 2.0 * PI * f / rate;
        let c = w.cos();
        let al = w.sin() / 2.0 * 2f64.sqrt();
        let sa = 2.0 * a.sqrt() * al;
        Biquad::norm(
            a * ((a + 1.0) + (a - 1.0) * c + sa),
            -2.0 * a * ((a - 1.0) + (a + 1.0) * c),
            a * ((a + 1.0) + (a - 1.0) * c - sa),
            (a + 1.0) - (a - 1.0) * c + sa,
            2.0 * ((a - 1.0) - (a + 1.0) * c),
            (a + 1.0) - (a - 1.0) * c - sa,
        )
    }

    /// |H|^2 at frequency f.
    pub fn power(&self, rate: f64, f: f64) -> f64 {
        let w = 2.0 * PI * f / rate;
        let (c1, s1) = (w.cos(), -w.sin());
        let (c2, s2) = ((2.0 * w).cos(), -(2.0 * w).sin());
        let nr = self.b0 + self.b1 * c1 + self.b2 * c2;
        let ni = self.b1 * s1 + self.b2 * s2;
        let dr = 1.0 + self.a1 * c1 + self.a2 * c2;
        let di = self.a1 * s1 + self.a2 * s2;
        (nr * nr + ni * ni) / (dr * dr + di * di).max(1e-300)
    }

    pub fn db(&self, rate: f64, f: f64) -> f64 {
        10.0 * self.power(rate, f).max(1e-30).log10()
    }

    pub fn is_identity(&self) -> bool {
        *self == Biquad::IDENTITY
    }

    pub fn faust(&self) -> String {
        format!("fi.tf2({:.10e}, {:.10e}, {:.10e}, {:.10e}, {:.10e})", self.b0, self.b1, self.b2, self.a1, self.a2)
    }

    /// Run over a signal (transposed direct form II, f64 state).
    pub fn run(&self, x: &mut [f32]) {
        let (mut z1, mut z2) = (0f64, 0f64);
        for s in x.iter_mut() {
            let i = *s as f64;
            let y = self.b0 * i + z1;
            z1 = self.b1 * i - self.a1 * y + z2;
            z2 = self.b2 * i - self.a2 * y;
            *s = y as f32;
        }
    }
}

/// A chain of biquads.
#[derive(Clone, Debug, Default)]
pub struct Chain(pub Vec<Biquad>);

impl Chain {
    pub fn power(&self, rate: f64, f: f64) -> f64 {
        self.0.iter().map(|b| b.power(rate, f)).product()
    }
    pub fn db(&self, rate: f64, f: f64) -> f64 {
        10.0 * self.power(rate, f).max(1e-30).log10()
    }
    pub fn run(&self, x: &mut [f32]) {
        for b in &self.0 {
            b.run(x);
        }
    }
    /// Faust expression; `_` when empty.
    pub fn faust(&self) -> String {
        let parts: Vec<String> = self.0.iter().filter(|b| !b.is_identity()).map(|b| b.faust()).collect();
        if parts.is_empty() { "_".into() } else { parts.join(" : ") }
    }
}

/// Butterworth Q values for an order-`n` (even) low or high cut made of biquads.
pub fn butter_qs(n: usize) -> Vec<f64> {
    (0..n / 2)
        .map(|k| {
            let theta = PI * (2 * k + 1) as f64 / (2 * n) as f64;
            1.0 / (2.0 * theta.sin())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn peak_gain_at_centre() {
        let b = Biquad::peak(48000.0, 1000.0, 1.4, 6.0);
        assert!((b.db(48000.0, 1000.0) - 6.0).abs() < 1e-6);
        assert!(b.db(48000.0, 50.0).abs() < 0.2);
    }

    #[test]
    fn run_matches_response() {
        let rate = 48000.0;
        let b = Biquad::lowpass(rate, 2000.0, 0.707);
        let n = 48000;
        let f = 4000.0;
        let mut x: Vec<f32> = (0..n).map(|i| (2.0 * PI * f * i as f64 / rate).sin() as f32).collect();
        b.run(&mut x);
        let tail = &x[n / 2..];
        let r = (tail.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / tail.len() as f64 * 2.0).sqrt();
        let want = b.power(rate, f).sqrt();
        assert!((r - want).abs() < 0.01, "{r} vs {want}");
    }

    #[test]
    fn butterworth_qs() {
        let q = butter_qs(4);
        assert!((q[0] - 1.3066).abs() < 1e-3 && (q[1] - 0.5412).abs() < 1e-3);
    }
}
