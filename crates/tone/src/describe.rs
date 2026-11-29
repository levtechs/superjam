//! Describing a guitar tone by long-term statistics: the dry guitar and a reference play different
//! notes, so nothing here compares waveforms.

use rustfft::{FftPlanner, num_complex::Complex};
use serde::Serialize;

pub const N_FFT: usize = 4096;
pub const HOP: usize = 1024;
pub const BINS: usize = N_FFT / 2 + 1;

/// Third-octave band centres used everywhere (50 Hz .. 12.5 kHz).
pub fn centres() -> Vec<f64> {
    (0..25).map(|k| 50.0 * 2f64.powf(k as f64 / 3.0)).collect()
}

/// Bands that count in the spectrum distance (63 Hz .. 10 kHz).
pub fn scored(fc: f64) -> bool {
    (60.0..=10500.0).contains(&fc)
}

/// Power spectra of overlapping frames of a mono signal.
#[derive(Clone)]
pub struct Frames {
    pub rate: f64,
    /// One power spectrum (BINS values) per frame.
    pub power: Vec<Vec<f32>>,
}

impl Frames {
    pub fn new(x: &[f32], rate: u32) -> Frames {
        let mut planner = FftPlanner::<f32>::new();
        let fft = planner.plan_fft_forward(N_FFT);
        let win: Vec<f32> = (0..N_FFT)
            .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / N_FFT as f32).cos())
            .collect();
        let wsum: f32 = win.iter().map(|w| w * w).sum();
        let mut power = vec![];
        let mut buf = vec![Complex::new(0.0f32, 0.0); N_FFT];
        let mut start = 0;
        while start + N_FFT <= x.len() {
            for i in 0..N_FFT {
                buf[i] = Complex::new(x[start + i] * win[i], 0.0);
            }
            fft.process(&mut buf);
            // Scaled so that the bins of a frame sum to its mean square (both sides counted once).
            let p: Vec<f32> = (0..BINS)
                .map(|k| {
                    let m = buf[k].norm_sqr() / (wsum * N_FFT as f32);
                    if k == 0 || k == N_FFT / 2 { m } else { 2.0 * m }
                })
                .collect();
            power.push(p);
            start += HOP;
        }
        Frames { rate: rate as f64, power }
    }

    pub fn bin_hz(&self, k: usize) -> f64 {
        k as f64 * self.rate / N_FFT as f64
    }
}

/// Bin ranges of the third-octave bands.
pub fn band_bins(rate: f64) -> Vec<(usize, usize)> {
    let df = rate / N_FFT as f64;
    centres()
        .iter()
        .map(|fc| {
            let lo = (fc * 2f64.powf(-1.0 / 6.0) / df).round() as usize;
            let hi = ((fc * 2f64.powf(1.0 / 6.0) / df).round() as usize).max(lo + 1);
            (lo, hi.min(BINS))
        })
        .collect()
}

#[derive(Clone, Debug, Serialize)]
pub struct Tone {
    /// Long-term level per third-octave band, dB, shifted so the scored bands average 0.
    pub bands_db: Vec<f64>,
    /// Median spectral flatness of the playing frames between 200 Hz and 5 kHz (0..1): how much the
    /// gaps between the partials are filled in. Clean guitar is low, heavy distortion high.
    pub flatness: f64,
    /// Loud frames minus typical frames (95th minus 50th percentile of frame level), dB: small means
    /// squashed (compressed), large means spiky picking dynamics.
    pub dyn_db: f64,
    /// Median fall in level over the 250 ms after each attack, dB: small means long sustain.
    pub decay_db: f64,
    /// Spectral centroid of the long-term spectrum, Hz.
    pub centroid_hz: f64,
    /// Lows (63-125 Hz) against low mids (250-500 Hz), dB: very negative is a tight low end.
    pub low_db: f64,
    /// Presence (2-5 kHz) against the mids (500 Hz-1 kHz), dB.
    pub presence_db: f64,
    /// Above 6 kHz against 1-4 kHz, dB: fizz or air; very negative is a steep speaker roll-off.
    pub top_db: f64,
    pub playing_s: f64,
    /// Median over playing blocks (43 ms) of peak against RMS, dB: clipping caps the peaks, so
    /// distortion lowers it. Filled in by `describe` (needs the waveform); 0 from frames alone.
    pub frame_crest_db: f64,
    /// Kurtosis of the playing samples (3 for noise-like, lower when the waveform is flattened).
    pub kurtosis: f64,
}

fn pct(v: &mut [f64], p: f64) -> f64 {
    if v.is_empty() {
        return 0.0;
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let i = ((v.len() - 1) as f64 * p).round() as usize;
    v[i]
}

/// The description from frame spectra, optionally through a linear filter given as power gain per bin.
pub fn describe_frames(fr: &Frames, h: Option<&[f32]>) -> Tone {
    let rate = fr.rate;
    let hz = |k: usize| k as f64 * rate / N_FFT as f64;
    let k200 = (200.0 / (rate / N_FFT as f64)) as usize;
    let k5k = (5000.0 / (rate / N_FFT as f64)) as usize;
    let levels: Vec<f64> = fr
        .power
        .iter()
        .map(|p| {
            let s: f64 = match h {
                Some(h) => p.iter().zip(h).map(|(a, b)| (*a * *b) as f64).sum(),
                None => p.iter().map(|a| *a as f64).sum(),
            };
            10.0 * s.max(1e-20).log10()
        })
        .collect();
    let top = levels.iter().cloned().fold(-200.0, f64::max);
    let gate = (top - 35.0).max(-90.0);
    let active: Vec<usize> = (0..levels.len()).filter(|&i| levels[i] > gate).collect();
    let mut mean = vec![0f64; BINS];
    let mut flats = vec![];
    for &i in &active {
        let p = &fr.power[i];
        for k in 0..BINS {
            let v = p[k] as f64 * h.map(|h| h[k] as f64).unwrap_or(1.0);
            mean[k] += v;
        }
        let vals: Vec<f64> = (k200..k5k).map(|k| p[k] as f64 * h.map(|h| h[k] as f64).unwrap_or(1.0)).collect();
        let n = vals.len() as f64;
        let ar = vals.iter().sum::<f64>() / n;
        // The floor is relative (60 dB under the mean), so the measure does not depend on level.
        let lg = vals.iter().map(|v| (v + ar * 1e-6).ln()).sum::<f64>() / n;
        flats.push(lg.exp() / ar.max(1e-30));
    }
    let na = active.len().max(1) as f64;
    for m in mean.iter_mut() {
        *m /= na;
    }
    let mut bands: Vec<f64> = band_bins(rate)
        .iter()
        .map(|&(lo, hi)| 10.0 * mean[lo..hi].iter().sum::<f64>().max(1e-20).log10())
        .collect();
    let cs = centres();
    let floor = bands.iter().cloned().fold(-300.0, f64::max) - 80.0;
    for b in bands.iter_mut() {
        *b = b.max(floor);
    }
    let sc: Vec<f64> = bands.iter().zip(&cs).filter(|(_, f)| scored(**f)).map(|(b, _)| *b).collect();
    let off = sc.iter().sum::<f64>() / sc.len() as f64;
    for b in bands.iter_mut() {
        *b -= off;
    }
    let mut lv: Vec<f64> = active.iter().map(|&i| levels[i]).collect();
    let dyn_db = pct(&mut lv.clone(), 0.95) - pct(&mut lv, 0.5);
    // Attacks: a rise of 6 dB within 3 frames, then the fall over the next 250 ms.
    let look = (0.25 * rate / HOP as f64).round() as usize;
    let mut drops = vec![];
    let mut i = 3;
    while i + look < levels.len() {
        if levels[i] > gate + 6.0 && levels[i] - levels[i - 3] > 6.0 && levels[i] >= levels[i + 1] {
            drops.push(levels[i] - levels[i + look]);
            i += look;
        } else {
            i += 1;
        }
    }
    let decay_db = pct(&mut drops, 0.5);
    let (mut num, mut den) = (0f64, 0f64);
    for (k, m) in mean.iter().enumerate().skip(1) {
        num += hz(k) * m;
        den += m;
    }
    let band_sum = |lo: f64, hi: f64| {
        let p: f64 = bands.iter().zip(&cs).filter(|(_, f)| **f >= lo && **f <= hi).map(|(b, _)| 10f64.powf(b / 10.0)).sum();
        10.0 * p.max(1e-20).log10()
    };
    Tone {
        flatness: pct(&mut flats, 0.5),
        dyn_db,
        decay_db,
        centroid_hz: num / den.max(1e-20),
        low_db: band_sum(60.0, 130.0) - band_sum(240.0, 520.0),
        presence_db: band_sum(1900.0, 5200.0) - band_sum(480.0, 1050.0),
        top_db: band_sum(6000.0, 13000.0) - band_sum(950.0, 4100.0),
        playing_s: active.len() as f64 * HOP as f64 / rate,
        bands_db: bands,
        frame_crest_db: 0.0,
        kurtosis: 0.0,
    }
}

pub fn describe(x: &[f32], rate: u32) -> Tone {
    let mut t = describe_frames(&Frames::new(x, rate), None);
    let (c, k) = wave_stats(x);
    t.frame_crest_db = c;
    t.kurtosis = k;
    t
}

/// Frame crest (median, dB) and kurtosis over the playing blocks of a waveform.
pub fn wave_stats(x: &[f32]) -> (f64, f64) {
    let blocks: Vec<&[f32]> = x.chunks(2048).filter(|b| b.len() == 2048).collect();
    let ms: Vec<f64> = blocks.iter().map(|b| b.iter().map(|v| (*v as f64).powi(2)).sum::<f64>() / 2048.0).collect();
    let top = ms.iter().cloned().fold(0.0, f64::max);
    let mut crest = vec![];
    let (mut m2, mut m4, mut n) = (0f64, 0f64, 0f64);
    for (b, e) in blocks.iter().zip(&ms) {
        if *e > top * 10f64.powf(-3.5) && *e > 1e-12 {
            let pk = b.iter().fold(0f64, |a, v| a.max((*v as f64).abs()));
            crest.push(20.0 * (pk / e.sqrt()).log10());
            // Normalised per block, so the kurtosis is about the waveform's shape, not the envelope.
            for v in b.iter() {
                let u = (*v as f64).powi(2) / e;
                m2 += u;
                m4 += u * u;
                n += 1.0;
            }
        }
    }
    let k = if n > 0.0 { (m4 / n) / (m2 / n).powi(2) } else { 0.0 };
    (pct(&mut crest, 0.5), k)
}

/// Spectrum distance: RMS over the scored bands of the band difference, with the overall level
/// difference removed (matched loudness), dB.
pub fn spec_dist(a: &[f64], b: &[f64]) -> f64 {
    let cs = centres();
    let d: Vec<f64> = a.iter().zip(b).zip(&cs).filter(|(_, f)| scored(**f)).map(|((x, y), _)| x - y).collect();
    let m = d.iter().sum::<f64>() / d.len() as f64;
    (d.iter().map(|v| (v - m).powi(2)).sum::<f64>() / d.len() as f64).sqrt()
}

/// Relative difference of the distortion measure, as a fraction (0.25 = 25 % off).
pub fn flat_err(a: f64, reference: f64) -> f64 {
    (a - reference).abs() / reference.max(1e-6)
}

impl Tone {
    /// How distorted, in words.
    pub fn character(&self) -> &'static str {
        match self.flatness {
            f if f < 0.012 => "clean",
            f if f < 0.03 => "lightly driven (edge of breakup)",
            f if f < 0.07 => "crunchy (medium drive)",
            f if f < 0.14 => "distorted (high gain)",
            _ => "very heavily distorted (fuzz or saturated high gain)",
        }
    }

    pub fn words(&self) -> String {
        let mut s = format!(
            "{}: distortion measure {:.3} (spectral flatness between partials, 200 Hz-5 kHz); dynamics {:.1} dB (loud minus typical frames{}); \
             decay {:.1} dB over 250 ms after an attack ({}); centroid {:.0} Hz; lows vs low mids {:+.1} dB ({}); presence vs mids {:+.1} dB; above 6 kHz vs 1-4 kHz {:+.1} dB ({}).",
            self.character(),
            self.flatness,
            self.dyn_db,
            if self.dyn_db < 5.0 { ", squashed" } else if self.dyn_db > 10.0 { ", spiky picking" } else { "" },
            self.decay_db,
            if self.decay_db < 4.0 { "long sustain" } else if self.decay_db > 10.0 { "notes die fast" } else { "medium sustain" },
            self.centroid_hz,
            self.low_db,
            if self.low_db < -8.0 { "tight, thin low end" } else if self.low_db > 0.0 { "big, loose low end" } else { "moderate low end" },
            self.presence_db,
            self.top_db,
            if self.top_db < -30.0 { "steep speaker-like roll-off" } else if self.top_db > -15.0 { "bright or fizzy top" } else { "rolled-off top" },
        );
        s.push_str(&format!(" Playing time measured: {:.1} s.", self.playing_s));
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tone(f: f32, clip: f32) -> Vec<f32> {
        (0..48000 * 2)
            .map(|i| {
                let t = i as f32 / 48000.0;
                let env = (-((t % 0.5) * 4.0)).exp();
                let x: f32 = (1..6).map(|h| (2.0 * std::f32::consts::PI * f * h as f32 * t).sin() / h as f32).sum::<f32>() * env;
                (x * clip).tanh() / clip.tanh()
            })
            .collect()
    }

    #[test]
    fn distortion_raises_flatness_and_squashes() {
        let clean = describe(&tone(110.0, 0.1), 48000);
        let dirty = describe(&tone(110.0, 30.0), 48000);
        assert!(dirty.flatness > clean.flatness, "{} {}", dirty.flatness, clean.flatness);
        assert!(dirty.decay_db < clean.decay_db, "{} {}", dirty.decay_db, clean.decay_db);
        assert!(spec_dist(&clean.bands_db, &clean.bands_db) < 1e-9);
        assert!(spec_dist(&clean.bands_db, &dirty.bands_db) > 1.0);
    }

    #[test]
    fn level_does_not_matter() {
        let a = tone(147.0, 3.0);
        let b: Vec<f32> = a.iter().map(|v| v * 0.1).collect();
        let (ta, tb) = (describe(&a, 48000), describe(&b, 48000));
        assert!(spec_dist(&ta.bands_db, &tb.bands_db) < 1e-3);
        assert!((ta.flatness - tb.flatness).abs() < 1e-4);
    }
}
