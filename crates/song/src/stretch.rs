//! Time-stretch with the pitch kept: WSOLA (overlap-add of 40 ms frames, each placed where it
//! lines up best with the sound that came before). All channels share the frame positions, so a
//! stereo image stays put. Used to fit a recorded take to a new section tempo; always run on the
//! untouched original file.

use rustfft::{FftPlanner, num_complex::Complex32};
use std::sync::{Arc, Mutex};

/// Frame length: a power of two near 40 ms (2048 samples at 44.1 and 48 kHz).
fn frame(rate: f64) -> usize {
    ((0.040 * rate) as usize).next_power_of_two().clamp(256, 8192)
}

/// Stretches `ch` (one vector per channel, equal lengths) so that `k` seconds of output
/// play for every second of input (k > 1 is slower). The output is `round(len * k)` long.
///
/// Attacks keep their timing: the sound is cut just before each attack, the first 15 ms of
/// every attack are copied as they are to the attack's new time (`round(at * k)`), and only
/// what lies between attacks is stretched. The joins are seamless: the stretched stretch begins
/// and ends on the original samples.
pub fn stretch(ch: &[Vec<f32>], k: f64, rate: f64) -> Vec<Vec<f32>> {
    let len = ch.first().map(|c| c.len()).unwrap_or(0);
    let out_len = (len as f64 * k).round() as usize;
    if k == 1.0 || len == 0 || ch.is_empty() {
        return ch.to_vec();
    }
    let head = (HEAD_S * rate) as usize;
    let mut cuts = vec![0usize];
    cuts.extend(onsets(ch, rate).into_iter().filter(|&c| c > 0 && c < len));
    cuts.push(len);
    let mut out: Vec<Vec<f32>> = vec![vec![0f32; out_len]; ch.len()];
    let map = |i: usize| ((i as f64 * k).round() as usize).min(out_len);
    // The stretches between attacks do not depend on each other, so they are made on several
    // threads; the result is the same whatever the number of threads.
    let pieces: Vec<(usize, usize, usize, usize)> = cuts.windows(2).map(|w| (w[0], w[1], map(w[0]), map(w[1]))).collect();
    let make = |&(s, e, os, oe): &(usize, usize, usize, usize)| -> Option<Vec<Vec<f32>>> {
        let h = head.min(e - s).min(oe - os);
        (s + h < e && os + h < oe).then(|| {
            let part: Vec<Vec<f32>> = ch.iter().map(|c| c[s + h..e].to_vec()).collect();
            wsola(&part, oe - os - h, rate)
        })
    };
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).clamp(1, 8);
    let per = pieces.len().div_ceil(threads).max(1);
    let done: Vec<Option<Vec<Vec<f32>>>> = if pieces.len() < 2 || threads == 1 {
        pieces.iter().map(make).collect()
    } else {
        std::thread::scope(|sc| {
            let hs: Vec<_> = pieces.chunks(per).map(|c| sc.spawn(move || c.iter().map(make).collect::<Vec<_>>())).collect();
            hs.into_iter().flat_map(|h| h.join().expect("stretch thread")).collect()
        })
    };
    for (&(s, e, os, oe), rest) in pieces.iter().zip(done) {
        // The attack, copied as it is.
        let h = head.min(e - s).min(oe - os);
        for (c, src) in ch.iter().enumerate() {
            out[c][os..os + h].copy_from_slice(&src[s..s + h]);
        }
        // The rest, stretched to end exactly where the next attack begins. Its first and last
        // frames are pinned to the original, so it joins the copied attacks without a seam.
        if let Some(rest) = rest {
            for (c, r) in rest.into_iter().enumerate() {
                out[c][os + h..oe].copy_from_slice(&r);
            }
        }
    }
    out
}

/// How much of each attack is copied unstretched.
const HEAD_S: f64 = 0.015;
/// Cuts sit this far before an attack.
const LEAD_S: f64 = 0.004;
/// Attacks closer together than this are taken as one.
const GAP_S: f64 = 0.06;

/// Where attacks start, as cut points a little before each: a 5 ms stretch of sound much louder
/// than the 30 ms before it.
fn onsets(ch: &[Vec<f32>], rate: f64) -> Vec<usize> {
    let len = ch[0].len();
    let hop = ((0.0025 * rate) as usize).max(1);
    let nh = len / hop;
    let mut e = vec![0f64; nh];
    for (i, x) in e.iter_mut().enumerate() {
        for c in ch {
            *x += c[i * hop..(i + 1) * hop].iter().map(|v| (*v as f64).powi(2)).sum::<f64>();
        }
    }
    let peak = e.iter().cloned().fold(0.0, f64::max);
    let floor = peak * 1e-4;
    let (back, gap, lead) = (12usize, (GAP_S * rate) as usize, (LEAD_S * rate) as usize);
    let mut out: Vec<usize> = vec![];
    for i in back..nh.saturating_sub(1) {
        let now = e[i] + e[i + 1];
        let before = e[i - back..i].iter().sum::<f64>() * 2.0 / back as f64;
        if now > floor && now > 6.0 * before + floor * 0.1 {
            let at = (i * hop).saturating_sub(lead);
            if out.last().is_none_or(|&l| at >= l + gap) && at > gap {
                out.push(at);
            }
        }
    }
    out
}

/// WSOLA proper: `ch` made `out_len` samples long, the frames placed where they line up best.
fn wsola(ch: &[Vec<f32>], out_len: usize, rate: f64) -> Vec<Vec<f32>> {
    let len = ch.first().map(|c| c.len()).unwrap_or(0);
    if len == 0 || out_len == 0 {
        return ch.iter().map(|_| vec![0f32; out_len]).collect();
    }
    if out_len == len {
        return ch.to_vec();
    }
    let k = out_len as f64 / len as f64;
    let n = frame(rate);
    let hs = n / 2;
    // The search reaches over one period of a low E on the bass (41 Hz, 24 ms) at most.
    let tol = ((0.012 * rate) as usize).min(n / 2);
    // Padded mono guide: n zeros before (frames start in silence), n + tol after.
    let pad = n + tol;
    let mut m = vec![0f32; len + 2 * pad];
    let g = 1.0 / ch.len() as f32;
    for c in ch {
        for (i, v) in c.iter().enumerate() {
            m[pad + i] += v * g;
        }
    }
    let mut e = vec![0f64; m.len() + 1];
    for i in 0..m.len() {
        e[i + 1] = e[i] + (m[i] as f64) * (m[i] as f64);
    }
    let energy = |p: usize| e[p + n] - e[p];
    let win: Vec<f32> = (0..n).map(|j| 0.5 - 0.5 * (std::f32::consts::TAU * j as f32 / n as f32).cos()).collect();
    let region = n + 2 * tol + 1;
    let nfft = (region + n).next_power_of_two();
    let mut planner = FftPlanner::<f32>::new();
    let fwd = planner.plan_fft_forward(nfft);
    let inv = planner.plan_fft_inverse(nfft);
    let mut ra = vec![Complex32::default(); nfft];
    let mut ta = vec![Complex32::default(); nfft];
    // Output in padded coordinates: real output sample j sits at n + j.
    let total = out_len + 2 * n + n;
    let mut out: Vec<Vec<f32>> = vec![vec![0f32; total]; ch.len()];
    let mut prev: Option<usize> = None;
    let mut o = 0usize;
    while o <= out_len + n {
        // Padded input position that output position o maps to.
        let nominal = pad as f64 + (o as f64 - n as f64) / k;
        let nominal = nominal.round().clamp(0.0, (m.len() - n) as f64) as usize;
        // Frames that reach the first or last half frame of the output are pinned: there the
        // output is the input sample for sample, so the piece joins its neighbours exactly.
        let pin_start = o < n + hs;
        let pin_end = o + hs > out_len;
        let p = match prev {
            _ if pin_start => pad + o - n,
            _ if pin_end => (pad + len + o).saturating_sub(out_len + n).min(m.len() - n),
            None => nominal,
            Some(q) => {
                let nat = q + hs;
                let te = if nat + n <= m.len() { energy(nat) } else { 0.0 };
                let lo = nominal.saturating_sub(tol);
                let hi = (nominal + tol).min(m.len() - n);
                if te < 1e-12 || hi <= lo || nat + n > m.len() {
                    nominal
                } else {
                    // Cross-correlation of the natural continuation with every candidate, by FFT.
                    let rl = (hi + n - lo).min(region + n);
                    for (i, z) in ra.iter_mut().enumerate() {
                        *z = Complex32::new(if i < rl { m[lo + i] } else { 0.0 }, 0.0);
                    }
                    for (i, z) in ta.iter_mut().enumerate() {
                        *z = Complex32::new(if i < n { m[nat + i] } else { 0.0 }, 0.0);
                    }
                    fwd.process(&mut ra);
                    fwd.process(&mut ta);
                    for (a, b) in ra.iter_mut().zip(&ta) {
                        *a *= b.conj();
                    }
                    inv.process(&mut ra);
                    let mut best = nominal;
                    let mut bs = f64::MIN;
                    for c in lo..=hi {
                        let num = ra[c - lo].re as f64;
                        let s = num / (energy(c).max(1e-12)).sqrt();
                        if s > bs {
                            bs = s;
                            best = c;
                        }
                    }
                    best
                }
            }
        };
        for (c, src) in ch.iter().enumerate() {
            let dst = &mut out[c];
            for j in 0..n {
                let i = p + j;
                if i >= pad && i - pad < len {
                    dst[o + j] += win[j] * src[i - pad];
                }
            }
        }
        prev = Some(p);
        o += hs;
    }
    out.into_iter().map(|v| v[n..n + out_len].to_vec()).collect()
}

/// Moves `ch` by `semis` semitones and plays it at `k` seconds per second, in one go: a stretch
/// by `k` times the pitch ratio (pitch kept, attacks in place), then read back faster or slower
/// by the pitch ratio, which moves the pitch and brings the length to `round(len * k)`.
/// At `semis` 0 this is `stretch` itself.
pub fn shift(ch: &[Vec<f32>], k: f64, semis: f64, rate: f64) -> Vec<Vec<f32>> {
    if semis == 0.0 {
        return stretch(ch, k, rate);
    }
    let len = ch.first().map(|c| c.len()).unwrap_or(0);
    let r = 2f64.powf(semis / 12.0);
    let long = stretch(ch, k * r, rate);
    resample(&long, r, (len as f64 * k).round() as usize)
}

/// Reads `ch` every `step` samples (step > 1 is faster, so higher), `out_len` samples, with a
/// windowed-sinc filter that keeps the result below the new half sample rate (no aliasing when
/// going up). Kernel taps come from a table, so this is quick.
pub fn resample(ch: &[Vec<f32>], step: f64, out_len: usize) -> Vec<Vec<f32>> {
    const ZC: f64 = 16.0; // zero crossings on each side
    const OS: usize = 256; // table steps per input sample
    let fc = (1.0 / step).min(1.0) * 0.95;
    let half = ZC / fc; // kernel half-width in input samples
    let n_tab = (half * OS as f64).ceil() as usize + 2;
    let tab: Vec<f32> = (0..n_tab)
        .map(|i| {
            let x = i as f64 / OS as f64;
            if x >= half {
                return 0.0;
            }
            let s = if x == 0.0 { 1.0 } else { (std::f64::consts::PI * fc * x).sin() / (std::f64::consts::PI * fc * x) };
            // Blackman window over -half..half.
            let w = 0.42 + 0.5 * (std::f64::consts::PI * x / half).cos() + 0.08 * (2.0 * std::f64::consts::PI * x / half).cos();
            (fc * s * w) as f32
        })
        .collect();
    let kern = |d: f64| -> f32 {
        let p = d.abs() * OS as f64;
        let i = p as usize;
        if i + 1 >= n_tab {
            return 0.0;
        }
        let f = (p - i as f64) as f32;
        tab[i] + (tab[i + 1] - tab[i]) * f
    };
    let len = ch.first().map(|c| c.len()).unwrap_or(0) as i64;
    let reach = half.ceil() as i64;
    let mut out: Vec<Vec<f32>> = vec![vec![0f32; out_len]; ch.len()];
    let mut w: Vec<f32> = Vec::with_capacity(2 * reach as usize + 2);
    for o in 0..out_len {
        let pos = o as f64 * step;
        let c0 = pos.floor() as i64;
        let lo = (c0 - reach + 1).max(0);
        let hi = (c0 + reach).min(len - 1);
        if hi < lo {
            continue;
        }
        w.clear();
        w.extend((lo..=hi).map(|j| kern(pos - j as f64)));
        for (c, src) in ch.iter().enumerate() {
            let s = &src[lo as usize..=hi as usize];
            out[c][o] = s.iter().zip(&w).map(|(a, b)| a * b).sum();
        }
    }
    out
}

/// A stretched file kept in memory, by file, its size and time, the factor and the semitones.
type Key = (std::path::PathBuf, u64, Option<std::time::SystemTime>, u64, u64);

static CACHE: Mutex<Vec<(Key, Arc<Vec<Vec<f32>>>)>> = Mutex::new(Vec::new());
const KEEP: usize = 12;

/// The stretched audio for a file, from the cache or made now (`make` reads and stretches).
pub fn cached(path: &std::path::Path, k: f64, make: impl FnOnce() -> anyhow::Result<Vec<Vec<f32>>>) -> anyhow::Result<Arc<Vec<Vec<f32>>>> {
    cached_moved(path, k, 0.0, make)
}

/// Like `cached`, for audio stretched by `k` and moved by `semis` semitones.
pub fn cached_moved(path: &std::path::Path, k: f64, semis: f64, make: impl FnOnce() -> anyhow::Result<Vec<Vec<f32>>>) -> anyhow::Result<Arc<Vec<Vec<f32>>>> {
    let meta = std::fs::metadata(path).ok();
    let key: Key = (path.to_path_buf(), meta.as_ref().map(|m| m.len()).unwrap_or(0), meta.and_then(|m| m.modified().ok()), k.to_bits(), semis.to_bits());
    if let Some((_, a)) = CACHE.lock().unwrap().iter().find(|(x, _)| *x == key) {
        return Ok(a.clone());
    }
    let a = Arc::new(make()?);
    let mut c = CACHE.lock().unwrap();
    c.retain(|(x, _)| *x != key);
    c.push((key, a.clone()));
    if c.len() > KEEP {
        c.remove(0);
    }
    Ok(a)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(f: f64, secs: f64, rate: f64) -> Vec<f32> {
        (0..(secs * rate) as usize).map(|i| (std::f64::consts::TAU * f * i as f64 / rate).sin() as f32 * 0.5).collect()
    }

    #[test]
    fn length_and_identity() {
        let x = vec![sine(220.0, 1.0, 48000.0)];
        assert_eq!(stretch(&x, 1.0, 48000.0), x);
        for k in [120.0 / 125.0, 125.0 / 120.0, 0.8, 1.25] {
            let y = stretch(&x, k, 48000.0);
            assert_eq!(y[0].len(), (48000.0 * k).round() as usize);
        }
    }
}
