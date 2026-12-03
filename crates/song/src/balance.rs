//! How a mix sits: octave bands against pink noise, the kick against the bass
//! below 120 Hz, and loudness per section.

use kit::Stem;
use render::measure::{lufs, mid, pdb, spectrum};

/// Lower edges of the octave bands (Hz); each band is one octave.
pub const OCTAVES: [f32; 9] = [31.5, 63.0, 125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0];

/// Names for the bands, by lower edge.
pub fn band_name(lo: f32) -> String {
    if lo >= 1000.0 { format!("{}k", (lo / 1000.0) as u32) } else { format!("{}", lo.round() as u32) }
}

/// Octave balance against pink noise: each band's level (dB) minus the mean of
/// the bands from 63 Hz to 4 kHz. Pink noise reads 0 in every band; a mix
/// tilted like most finished records reads within a few dB of 0.
pub fn pink(s: &Stem, rate: u32) -> [f32; 9] {
    let sp = spectrum(&mid(s), rate);
    let lv: Vec<f32> = OCTAVES.iter().map(|lo| pdb(sp.band(*lo, (lo * 2.0).min(rate as f32 * 0.49)).max(1e-20))).collect();
    let refv = lv[1..8].iter().sum::<f32>() / 7.0;
    let mut out = [0.0; 9];
    for (o, v) in out.iter_mut().zip(&lv) {
        *o = v - refv;
    }
    out
}

/// Plain words for any band more than `limit` dB off pink.
pub fn pink_words(dev: &[f32; 9], limit: f32) -> Vec<String> {
    let mut v = Vec::new();
    for (i, (lo, d)) in OCTAVES.iter().zip(dev).enumerate() {
        let what = match i {
            0 => if *d < 0.0 { "short of deep bass" } else { "heavy in deep bass" },
            1 => if *d < 0.0 { "short of deep bass" } else { "boomy" },
            2 | 3 => if *d < 0.0 { "thin" } else { "muddy" },
            4 | 5 => if *d < 0.0 { "hollow" } else { "boxy" },
            6 => if *d < 0.0 { "dull" } else { "hard" },
            _ => if *d < 0.0 { "dull" } else { "harsh" },
        };
        // The top band is allowed to sit lower: real mixes fall off up there.
        let lim = if i == 8 { limit + 2.0 } else { limit };
        if d.abs() > lim && (i != 0 || *d > 0.0) {
            v.push(format!("{what} (the {} band is {:+.0} dB against pink)", band_name(*lo), d));
        }
    }
    v
}

/// Level (dB, RMS of the mid signal) between 40 and 120 Hz, through a
/// 4th-order band-pass.
pub fn low_db(s: &Stem, rate: u32) -> f32 {
    let x = mid(s);
    if x.is_empty() {
        return -120.0;
    }
    let y = bandpass(&x, rate as f32, 40.0, 120.0);
    let p = y.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / y.len() as f64;
    pdb(p as f32).max(-120.0)
}

/// How far the bass sits under the kick below 120 Hz (dB, positive = bass is
/// lower). Only the times when either plays count, so rests do not pull it.
pub fn bass_under_kick(kick: &Stem, bass: &Stem, rate: u32) -> Option<f32> {
    let (k, b) = (low_db(kick, rate), low_db(bass, rate));
    if k < -90.0 || b < -90.0 {
        return None;
    }
    Some(k - b)
}

fn bandpass(x: &[f32], rate: f32, lo: f32, hi: f32) -> Vec<f32> {
    // Two highpass and two lowpass Butterworth sections (Q 0.54 and 1.31).
    let mut y = x.to_vec();
    for q in [0.5412, 1.3066] {
        biquad(&mut y, rate, lo, q, true);
        biquad(&mut y, rate, hi, q, false);
    }
    y
}

fn biquad(x: &mut [f32], rate: f32, fc: f32, q: f32, high: bool) {
    let w0 = 2.0 * std::f32::consts::PI * fc / rate;
    let (s, c) = w0.sin_cos();
    let alpha = s / (2.0 * q);
    let a0 = 1.0 + alpha;
    let (b0, b1, b2) = if high { ((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0) } else { ((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0) };
    let (b0, b1, b2, a1, a2) = (b0 / a0, b1 / a0, b2 / a0, -2.0 * c / a0, (1.0 - alpha) / a0);
    let (mut z1, mut z2) = (0.0f32, 0.0f32);
    for v in x.iter_mut() {
        let y = b0 * *v + z1;
        z1 = b1 * *v - a1 * y + z2;
        z2 = b2 * *v - a2 * y;
        *v = y;
    }
}

/// Integrated loudness (LUFS) of a stretch of a stem, by sample index.
pub fn lufs_of(s: &Stem, rate: u32, a: usize, b: usize) -> f32 {
    let b = b.min(s.l.len());
    let a = a.min(b);
    lufs(&Stem { l: s.l[a..b].to_vec(), r: s.r[a..b].to_vec() }, rate)
}

/// The gain (dB) that brings a mix to `target` LUFS with its sample peak at or
/// under `ceiling` dBFS, whichever is lower, and what limited it.
pub fn loudness_gain(s: &Stem, rate: u32, target: f32, ceiling: f32) -> (f32, f32, bool) {
    let now = lufs(s, rate);
    let peak = s.l.iter().chain(&s.r).fold(0.0f32, |m, v| m.max(v.abs()));
    let want = target - now;
    let room = ceiling - 20.0 * peak.max(1e-9).log10();
    if want > room { (room, now, true) } else { (want, now, false) }
}

const TP_TAPS: usize = 8;

/// The interpolation kernels for the points a quarter, a half and three quarters of the way to the next sample:
/// a Blackman-windowed sinc over 8 samples each side, normalised to sum to 1.
fn tp_kernels() -> [[f32; 2 * TP_TAPS]; 3] {
    let mut k = [[0f32; 2 * TP_TAPS]; 3];
    for (p, row) in k.iter_mut().enumerate() {
        let frac = (p + 1) as f64 / 4.0;
        let mut sum = 0.0;
        for (j, v) in row.iter_mut().enumerate() {
            // Sample i + m with m = j - (TAPS - 1), seen from the point i + frac.
            let t = (j as f64 - (TP_TAPS as f64 - 1.0)) - frac;
            let sinc = if t.abs() < 1e-12 { 1.0 } else { (std::f64::consts::PI * t).sin() / (std::f64::consts::PI * t) };
            let x = (t / TP_TAPS as f64 + 1.0) / 2.0; // 0..1 across the window
            let w = 0.42 - 0.5 * (2.0 * std::f64::consts::PI * x).cos() + 0.08 * (4.0 * std::f64::consts::PI * x).cos();
            let h = sinc * w.max(0.0);
            *v = h as f32;
            sum += h;
        }
        for v in row.iter_mut() {
            *v /= sum as f32;
        }
    }
    k
}

/// Each sample's true peak: the larger of the sample and the three points between it and the next (4x
/// oversampling, the way ITU-R BS.1770 measures true peak).
pub fn true_peaks(x: &[f32]) -> Vec<f32> {
    let k = tp_kernels();
    let n = x.len();
    let at = |i: isize| if i < 0 || i as usize >= n { 0.0 } else { x[i as usize] };
    (0..n)
        .map(|i| {
            let mut m = x[i].abs();
            let base = i as isize - (TP_TAPS as isize - 1);
            let inside = base >= 0 && (base as usize + 2 * TP_TAPS) <= n;
            for row in &k {
                let mut y = 0f32;
                if inside {
                    let w = &x[base as usize..base as usize + 2 * TP_TAPS];
                    for (a, b) in w.iter().zip(row.iter()) {
                        y += a * b;
                    }
                } else {
                    for (j, b) in row.iter().enumerate() {
                        y += at(base + j as isize) * b;
                    }
                }
                m = m.max(y.abs());
            }
            m
        })
        .collect()
}

/// The true peak of a stereo mix in dBTP.
pub fn true_peak_db(s: &Stem) -> f32 {
    let (l, r) = std::thread::scope(|sc| {
        let l = sc.spawn(|| true_peaks(&s.l).into_iter().fold(0f32, f32::max));
        let r = true_peaks(&s.r).into_iter().fold(0f32, f32::max);
        (l.join().unwrap_or(0.0), r)
    });
    20.0 * l.max(r).max(1e-9).log10()
}

/// A look-ahead peak limiter: the stem never passes `ceiling` dBTP (true peak, measured with 4x oversampling).
/// The gain falls smoothly over 2 ms before each peak and comes back over about
/// 80 ms. Returns the deepest gain reduction in dB (0 when nothing was touched).
pub fn limit(s: &mut Stem, rate: u32, ceiling: f32) -> f32 {
    let n = s.l.len().min(s.r.len());
    if n == 0 {
        return 0.0;
    }
    let c = 10f32.powf(ceiling / 20.0);
    // The true peak (between the samples too), so the file stays under the ceiling after a D/A converter or an
    // MP3 encoder rebuilds the wave.
    let (tl, tr) = std::thread::scope(|sc| {
        let l = sc.spawn(|| true_peaks(&s.l[..n]));
        let r = true_peaks(&s.r[..n]);
        (l.join().unwrap_or_default(), r)
    });
    let need: Vec<f32> = (0..n).map(|i| (c / tl.get(i).copied().unwrap_or(0.0).max(tr[i]).max(1e-9)).min(1.0)).collect();
    if need.iter().all(|g| *g >= 1.0) {
        return 0.0;
    }
    let h = ((0.002 * rate as f64) as usize).max(1);
    // Minimum over [i-h, i+h] (a sliding window with a deque).
    let mut a = vec![1.0f32; n];
    let mut q: std::collections::VecDeque<usize> = std::collections::VecDeque::new();
    let mut next = 0usize;
    for i in 0..n {
        while next < n && next <= i + h {
            while q.back().map(|&b| need[b] >= need[next]).unwrap_or(false) {
                q.pop_back();
            }
            q.push_back(next);
            next += 1;
        }
        while q.front().map(|&f| f + h < i).unwrap_or(false) {
            q.pop_front();
        }
        a[i] = need[*q.front().unwrap()];
    }
    // Mean over [i-h, i+h]: at a peak every value in its window is at or under what the peak needs.
    let mut g = vec![1.0f32; n];
    let mut sum = 0f64;
    let w = (2 * h + 1) as f64;
    // Before the start and past the end count as 1.
    for j in 0..=h {
        sum += if j < n { a[j] as f64 } else { 1.0 };
    }
    sum += h as f64;
    for i in 0..n {
        g[i] = (sum / w) as f32;
        let add = if i + h + 1 < n { a[i + h + 1] as f64 } else { 1.0 };
        let drop = if i >= h { a[i - h] as f64 } else { 1.0 };
        sum += add - drop;
    }
    // Slow release: the gain may fall at once but rises back only gradually.
    let k = 1.0 - (-1.0 / (0.08 * rate as f32)).exp();
    let mut r = 1.0f32;
    let mut deepest = 1.0f32;
    for i in 0..n {
        r = (r + (1.0 - r) * k).min(g[i]).min(need[i]);
        deepest = deepest.min(r);
        s.l[i] *= r;
        s.r[i] *= r;
    }
    -20.0 * deepest.log10()
}

/// Brings a mix to `target` LUFS (taken over the whole stem) with the peak held at
/// `ceiling` dBFS by the limiter. Returns (gain_db, lufs_before, lufs_after, deepest
/// limiting in dB). A couple of passes make up for what the limiter takes off.
pub fn to_loudness(s: &Stem, rate: u32, target: f32, ceiling: f32) -> (Stem, f32, f32, f32, f32) {
    let before = lufs(s, rate);
    let mut gain = target - before;
    let mut best = (s.clone(), 0.0, before, 0.0);
    for _ in 0..3 {
        let k = 10f32.powf(gain / 20.0);
        let mut x = Stem { l: s.l.iter().map(|v| v * k).collect(), r: s.r.iter().map(|v| v * k).collect() };
        let red = limit(&mut x, rate, ceiling);
        let after = lufs(&x, rate);
        best = (x, gain, after, red);
        if (after - target).abs() < 0.1 {
            break;
        }
        gain += target - after;
    }
    (best.0, best.1, before, best.2, best.3)
}
