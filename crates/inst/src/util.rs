//! Small shared pieces: a seeded random source, the human spread and filters.

use crate::Note;

/// xorshift64*, deterministic for a seed.
#[derive(Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        let mut r = Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03 | 1);
        for _ in 0..4 {
            r.u64();
        }
        r
    }
    pub fn u64(&mut self) -> u64 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        self.0.wrapping_mul(0x2545_F491_4F6C_DD1D)
    }
    /// Uniform in 0..1.
    pub fn f(&mut self) -> f64 {
        (self.u64() >> 11) as f64 / (1u64 << 53) as f64
    }
    /// Uniform in -1..1.
    pub fn s(&mut self) -> f32 {
        (self.f() * 2.0 - 1.0) as f32
    }
    /// Normal with mean 0 and deviation 1.
    pub fn gauss(&mut self) -> f64 {
        let u = self.f().max(1e-12);
        let v = self.f();
        (-2.0 * u.ln()).sqrt() * (2.0 * std::f64::consts::PI * v).cos()
    }
}

/// Adds a player's spread: timing with deviation `time_sd_s` (clamped to 3
/// deviations) and loudness with deviation `vel_sd`. Notes that start
/// together (a chord) move together so the chord stays one gesture.
pub fn humanize(notes: &[Note], time_sd_s: f64, vel_sd: f64, rng: &mut Rng) -> Vec<Note> {
    let mut v: Vec<Note> = notes.iter().copied().filter(|n| n.dur_s > 0.0 && n.start_s.is_finite()).collect();
    v.sort_by(|a, b| a.start_s.partial_cmp(&b.start_s).unwrap().then(a.key.cmp(&b.key)));
    let mut last_start = f64::NEG_INFINITY;
    let mut shift = 0.0;
    let mut gesture_vel = 0.0;
    for n in v.iter_mut() {
        if (n.start_s - last_start).abs() > 0.03 {
            last_start = n.start_s;
            shift = (rng.gauss() * time_sd_s).clamp(-3.0 * time_sd_s, 3.0 * time_sd_s);
            gesture_vel = rng.gauss() * vel_sd;
        }
        let own = rng.gauss() * vel_sd * 0.35;
        n.start_s = (n.start_s + shift).max(0.0);
        n.vel = (n.vel as f64 + gesture_vel + own).round().clamp(1.0, 127.0) as u8;
    }
    v
}

pub fn stem(len: usize) -> kit::Stem {
    kit::Stem { l: vec![0.0; len], r: vec![0.0; len] }
}

/// Adds a mono signal into a stem at `start` with a constant-power pan (-1..1).
pub fn add_mono(st: &mut kit::Stem, start: usize, x: &[f32], gain: f32, pan: f32) {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    let (gl, gr) = (a.cos() * gain * std::f32::consts::SQRT_2, a.sin() * gain * std::f32::consts::SQRT_2);
    let n = st.l.len();
    for (i, v) in x.iter().enumerate() {
        let o = start + i;
        if o >= n {
            break;
        }
        st.l[o] += v * gl;
        st.r[o] += v * gr;
    }
}

/// A state-variable (Chamberlin, two times oversampled) low-pass filter.
#[derive(Default, Clone, Copy)]
pub struct Svf {
    low: f32,
    band: f32,
}

impl Svf {
    #[inline]
    pub fn lowpass(&mut self, x: f32, fc: f32, q: f32, rate: f32) -> f32 {
        let f = 2.0 * (std::f32::consts::PI * (fc / (2.0 * rate)).min(0.24)).sin();
        let damp = 1.0 / q.max(0.5);
        for _ in 0..2 {
            self.low += f * self.band;
            let high = x - self.low - damp * self.band;
            self.band += f * high;
        }
        self.low
    }
}

/// A plain RBJ biquad.
#[derive(Clone, Copy)]
pub struct Biquad {
    b: [f32; 3],
    a: [f32; 2],
    z: [f32; 2],
}

impl Biquad {
    pub fn lowpass(rate: f32, fc: f32, q: f32) -> Self {
        let w0 = 2.0 * std::f32::consts::PI * fc / rate;
        let alpha = w0.sin() / (2.0 * q);
        let cw = w0.cos();
        let a0 = 1.0 + alpha;
        Biquad { b: [(1.0 - cw) / 2.0 / a0, (1.0 - cw) / a0, (1.0 - cw) / 2.0 / a0], a: [-2.0 * cw / a0, (1.0 - alpha) / a0], z: [0.0; 2] }
    }
    pub fn highpass(rate: f32, fc: f32, q: f32) -> Self {
        let w0 = 2.0 * std::f32::consts::PI * fc / rate;
        let alpha = w0.sin() / (2.0 * q);
        let cw = w0.cos();
        let a0 = 1.0 + alpha;
        Biquad { b: [(1.0 + cw) / 2.0 / a0, -(1.0 + cw) / a0, (1.0 + cw) / 2.0 / a0], a: [-2.0 * cw / a0, (1.0 - alpha) / a0], z: [0.0; 2] }
    }
    /// Band-pass with 0 dB at the centre.
    pub fn bandpass(rate: f32, fc: f32, q: f32) -> Self {
        let w0 = 2.0 * std::f32::consts::PI * fc.min(rate * 0.45) / rate;
        let alpha = w0.sin() / (2.0 * q);
        let cw = w0.cos();
        let a0 = 1.0 + alpha;
        Biquad { b: [alpha / a0, 0.0, -alpha / a0], a: [-2.0 * cw / a0, (1.0 - alpha) / a0], z: [0.0; 2] }
    }
    /// Peaking EQ.
    pub fn peak(rate: f32, fc: f32, q: f32, db: f32) -> Self {
        let a = 10f32.powf(db / 40.0);
        let w0 = 2.0 * std::f32::consts::PI * fc / rate;
        let alpha = w0.sin() / (2.0 * q);
        let cw = w0.cos();
        let a0 = 1.0 + alpha / a;
        Biquad { b: [(1.0 + alpha * a) / a0, -2.0 * cw / a0, (1.0 - alpha * a) / a0], a: [-2.0 * cw / a0, (1.0 - alpha / a) / a0], z: [0.0; 2] }
    }
    /// Keeps the filter's memory when its coefficients change.
    pub fn copy_state(&mut self, other: &Biquad) {
        self.z = other.z;
    }
    #[inline]
    pub fn run(&mut self, x: f32) -> f32 {
        // Transposed direct form II.
        let y = self.b[0] * x + self.z[0];
        self.z[0] = self.b[1] * x - self.a[0] * y + self.z[1];
        self.z[1] = self.b[2] * x - self.a[1] * y;
        y
    }
    pub fn process(&mut self, x: &mut [f32]) {
        for v in x.iter_mut() {
            *v = self.run(*v);
        }
    }
}

/// Gives each note its end: notes of one voice (monophonic) stop when the next
/// begins, with `overlap_s` of overlap for legato.
pub fn mono_ends(notes: &mut [Note], overlap_s: f64) {
    for i in 0..notes.len() {
        if i + 1 < notes.len() {
            let next = notes[i + 1].start_s;
            let end = notes[i].start_s + notes[i].dur_s;
            if end > next + overlap_s {
                notes[i].dur_s = (next + overlap_s - notes[i].start_s).max(0.01);
            }
        }
    }
}
