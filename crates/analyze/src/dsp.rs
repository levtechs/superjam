//! Small DSP helpers shared by the analysers: windows, STFT magnitudes, filters.

use rustfft::{FftPlanner, num_complex::Complex32};

pub fn hann(n: usize) -> Vec<f32> {
    (0..n)
        .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n as f32).cos())
        .collect()
}

/// Magnitude spectrogram. Frame `i` covers samples `[i*hop - n/2, i*hop + n/2)` (centred, zero padded),
/// so its time is `i * hop / sr`.
pub struct Spectrogram {
    pub n_fft: usize,
    pub hop: usize,
    pub sr: f32,
    pub frames: Vec<Vec<f32>>, // [frame][bin], bins 0..=n_fft/2
}

impl Spectrogram {
    pub fn new(x: &[f32], sr: u32, n_fft: usize, hop: usize) -> Self {
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(n_fft);
        let win = hann(n_fft);
        let n_frames = x.len() / hop + 1;
        let half = n_fft / 2;
        let mut buf = vec![Complex32::new(0.0, 0.0); n_fft];
        let mut scratch = vec![Complex32::new(0.0, 0.0); fft.get_inplace_scratch_len()];
        let mut frames = Vec::with_capacity(n_frames);
        for f in 0..n_frames {
            let start = (f * hop) as isize - half as isize;
            for (i, b) in buf.iter_mut().enumerate() {
                let idx = start + i as isize;
                let s = if idx >= 0 && (idx as usize) < x.len() { x[idx as usize] } else { 0.0 };
                *b = Complex32::new(s * win[i], 0.0);
            }
            fft.process_with_scratch(&mut buf, &mut scratch);
            frames.push(buf[..=half].iter().map(|c| c.norm()).collect());
        }
        Spectrogram { n_fft, hop, sr: sr as f32, frames }
    }
    pub fn bin_hz(&self, k: usize) -> f32 {
        k as f32 * self.sr / self.n_fft as f32
    }
    pub fn frame_time(&self, f: usize) -> f64 {
        (f * self.hop) as f64 / self.sr as f64
    }
}

/// Next power of two at or above `sr * seconds`.
pub fn fft_size(sr: u32, seconds: f32) -> usize {
    ((sr as f32 * seconds) as usize).next_power_of_two()
}

pub fn rms(x: &[f32]) -> f32 {
    if x.is_empty() {
        return 0.0;
    }
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

pub fn db(v: f32) -> f32 {
    20.0 * v.max(1e-9).log10()
}

pub fn moving_average(x: &[f32], half: usize) -> Vec<f32> {
    let n = x.len();
    let mut pre = vec![0.0f64; n + 1];
    for i in 0..n {
        pre[i + 1] = pre[i] + x[i] as f64;
    }
    (0..n)
        .map(|i| {
            let a = i.saturating_sub(half);
            let b = (i + half + 1).min(n);
            ((pre[b] - pre[a]) / (b - a) as f64) as f32
        })
        .collect()
}

pub fn median(v: &mut [f32]) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let m = v.len() / 2;
    if v.len() % 2 == 0 { 0.5 * (v[m - 1] + v[m]) } else { v[m] }
}

pub fn percentile(v: &[f32], p: f32) -> f32 {
    if v.is_empty() {
        return 0.0;
    }
    let mut s = v.to_vec();
    s.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let i = ((s.len() - 1) as f32 * p.clamp(0.0, 1.0)).round() as usize;
    s[i]
}

/// Parabolic peak interpolation; returns fractional offset in [-0.5, 0.5].
pub fn parabolic(a: f32, b: f32, c: f32) -> f32 {
    let d = a - 2.0 * b + c;
    if d.abs() < 1e-12 { 0.0 } else { (0.5 * (a - c) / d).clamp(-0.5, 0.5) }
}

pub fn midi_to_hz(m: f32) -> f32 {
    440.0 * 2f32.powf((m - 69.0) / 12.0)
}

pub fn hz_to_midi(f: f32) -> f32 {
    69.0 + 12.0 * (f / 440.0).log2()
}

pub const NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];

pub fn note_name(midi: i32) -> String {
    format!("{}{}", NOTE_NAMES[midi.rem_euclid(12) as usize], midi.div_euclid(12) - 1)
}

/// Simple one-pole/biquad helpers for analysis-side filtering.
#[derive(Clone, Copy, Default)]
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
    pub fn highpass(sr: f32, f: f32, q: f32) -> Self {
        let w = 2.0 * std::f32::consts::PI * f / sr;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        Self::from((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn lowpass(sr: f32, f: f32, q: f32) -> Self {
        let w = 2.0 * std::f32::consts::PI * f / sr;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        Self::from((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn peak(sr: f32, f: f32, q: f32, gain_db: f32) -> Self {
        let a = 10f32.powf(gain_db / 40.0);
        let w = 2.0 * std::f32::consts::PI * f / sr;
        let (s, c) = w.sin_cos();
        let al = s / (2.0 * q);
        Self::from(1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a)
    }
    #[inline]
    pub fn tick(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}
