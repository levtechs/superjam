//! The picture the agent gets after a change: spectrograms before and after,
//! what changed, the average spectrum, and the shape of one hit.

use crate::canvas::{Canvas, Rgb, diverge, heat};
use crate::measure::{db, mid, onsets, pdb, spectrum, steps};
use kit::Stem;
use rustfft::{FftPlanner, num_complex::Complex32};

const FMIN: f32 = 30.0;
const FMAX: f32 = 18000.0;
const WHITE: Rgb = [235, 235, 235];
const DIM: Rgb = [120, 120, 128];
const GRID: Rgb = [58, 58, 66];
const BEFORE: Rgb = [165, 165, 172];
const AFTER: Rgb = [255, 150, 50];

/// Power per (column, row) in dB. Row 0 is the highest frequency.
fn spectrogram(x: &[f32], rate: u32, cols: usize, rows: usize) -> Vec<f32> {
    let n = 2048usize;
    let win: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n as f32).cos()).collect();
    let wsum: f32 = win.iter().map(|w| w * w).sum();
    let fft = FftPlanner::<f32>::new().plan_fft_forward(n);
    let bin = rate as f32 / n as f32;
    let ratio = (FMAX / FMIN).powf(1.0 / rows as f32);
    let mut out = vec![-200.0f32; cols * rows];
    let mut buf = vec![Complex32::new(0.0, 0.0); n];
    let mut pw = vec![0.0f32; n / 2 + 1];
    for c in 0..cols {
        let centre = ((c as f64 + 0.5) * x.len() as f64 / cols as f64) as i64;
        for i in 0..n {
            let idx = centre - (n as i64 / 2) + i as i64;
            let v = if idx >= 0 && (idx as usize) < x.len() { x[idx as usize] } else { 0.0 };
            buf[i] = Complex32::new(v * win[i], 0.0);
        }
        fft.process(&mut buf);
        for k in 0..pw.len() {
            pw[k] = buf[k].norm_sqr() / wsum;
        }
        for r in 0..rows {
            let lo = FMIN * ratio.powf((rows - 1 - r) as f32);
            let hi = lo * ratio;
            let k0 = ((lo / bin) - 0.5).floor().max(0.0) as usize;
            let k1 = (((hi / bin) + 0.5).ceil() as usize).min(pw.len() - 1);
            let mut sum = 0.0f32;
            for k in k0..=k1 {
                let a = (k as f32 - 0.5) * bin;
                let b = (k as f32 + 0.5) * bin;
                sum += pw[k] * ((b.min(hi) - a.max(lo)).max(0.0) / bin);
            }
            out[c * rows + r] = pdb(sum);
        }
    }
    out
}

fn freq_y(f: f32, y: i32, h: i32) -> i32 {
    let t = (f / FMIN).ln() / (FMAX / FMIN).ln();
    y + h - 1 - (t * (h - 1) as f32) as i32
}

fn freq_label(f: f32) -> String {
    if f >= 1000.0 { format!("{}k", (f / 1000.0) as i32) } else { format!("{}", f as i32) }
}

/// Renders the comparison as a PNG.
pub fn compare_png(before: &Stem, after: &Stem, rate: u32, bpm: f64, title: &str, before_name: &str, after_name: &str) -> Vec<u8> {
    let (w, h) = (1240usize, 700usize);
    let mut cv = Canvas::new(w, h, [18, 18, 22]);
    cv.text(12, 8, title, WHITE, 2);
    let (px, pw_, ph) = (52i32, 760i32, 176i32);
    let ys = [48i32, 262, 476];
    let mb = mid(before);
    let ma = mid(after);
    let sb = spectrogram(&mb, rate, pw_ as usize, ph as usize);
    let sa = spectrogram(&ma, rate, pw_ as usize, ph as usize);
    let top = sb.iter().chain(sa.iter()).fold(f32::MIN, |m, v| m.max(*v));
    let floor = top - 70.0;
    let names = [format!("{before_name} (spectrogram, 30 Hz to 18 kHz, 70 dB range)"), format!("{after_name} (same scale, matched loudness)"), "change: orange = more, blue = less (full colour at 12 dB)".to_string()];
    for (p, y) in ys.iter().enumerate() {
        cv.text(px, y - 12, &names[p], DIM, 1);
        for c in 0..pw_ as usize {
            for r in 0..ph as usize {
                let (b, a) = (sb[c * ph as usize + r], sa[c * ph as usize + r]);
                let col = match p {
                    0 => heat((b - floor) / 70.0),
                    1 => heat((a - floor) / 70.0),
                    _ => {
                        if b.max(a) > floor + 12.0 { diverge((a - b) / 12.0) } else { [26, 26, 30] }
                    }
                };
                cv.set(px + c as i32, y + r as i32, col);
            }
        }
        for f in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
            let fy = freq_y(f, *y, ph);
            cv.rect(px - 4, fy, 4, 1, DIM);
            let lab = freq_label(f);
            cv.text(px - 6 - 8 * lab.len() as i32, fy - 3, &lab, DIM, 1);
        }
        // Beat marks along the bottom edge.
        if bpm > 0.0 {
            let secs = mb.len() as f64 / rate as f64;
            let beats = (secs * bpm / 60.0).round() as usize;
            for b in 0..beats {
                let x = px + (b as f64 * 60.0 / bpm / secs * pw_ as f64) as i32;
                let bar = b % 4 == 0;
                cv.rect(x, y + ph, 1, if bar { 7 } else { 3 }, if bar { WHITE } else { DIM });
                if bar && p == 2 {
                    cv.text(x + 2, y + ph + 8, &format!("bar {}", b / 4 + 1), DIM, 1);
                }
            }
        }
        cv.frame(px - 1, y - 1, pw_ + 2, ph + 2, GRID);
    }

    // Average spectrum, third-octave bands.
    let (rx, rw) = (880i32, 340i32);
    let (ay, ah) = (48i32, 270i32);
    cv.text(rx, ay - 12, "average spectrum (1/3 octave)", DIM, 1);
    cv.frame(rx - 1, ay - 1, rw + 2, ah + 2, GRID);
    let tb = spectrum(&mb, rate).thirds();
    let ta = spectrum(&ma, rate).thirds();
    let stop = tb.iter().chain(ta.iter()).fold(f32::MIN, |m, v| m.max(pdb(v.1))) + 3.0;
    let fx = |f: f32| rx + ((f / 25.0).ln() / (20000.0f32 / 25.0).ln() * (rw - 1) as f32) as i32;
    let sy = |d: f32| ay + (((stop - d) / 60.0).clamp(0.0, 1.0) * (ah - 1) as f32) as i32;
    for f in [50.0, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
        cv.rect(fx(f), ay, 1, ah, GRID);
        cv.text(fx(f) - 8, ay + ah + 4, &freq_label(f), DIM, 1);
    }
    for k in 1..6 {
        let d = stop - 10.0 * k as f32;
        cv.rect(rx, sy(d), rw, 1, GRID);
        cv.text(rx + 3, sy(d) + 2, &format!("-{}", 10 * k), GRID, 1);
    }
    for (series, col) in [(&tb, BEFORE), (&ta, AFTER)] {
        for pair in series.windows(2) {
            cv.line(fx(pair[0].0), sy(pdb(pair[0].1)), fx(pair[1].0), sy(pdb(pair[1].1)), col);
        }
    }
    cv.text(rx + rw - 8 * (before_name.len() as i32 + 1), ay + 6, before_name, BEFORE, 1);
    cv.text(rx + rw - 8 * (after_name.len() as i32 + 1), ay + 18, after_name, AFTER, 1);

    // One hit, level over time.
    let (hy, hh) = (376i32, 276i32);
    cv.frame(rx - 1, hy - 1, rw + 2, hh + 2, GRID);
    let stb = steps(&mb, rate);
    let sta = steps(&ma, rate);
    let ons = onsets(&stb);
    let loudest = ons.iter().copied().max_by(|a, b| {
        let pa = stb.pk[*a..(*a + 25).min(stb.pk.len())].iter().fold(0f32, |m, v| m.max(*v));
        let pb = stb.pk[*b..(*b + 25).min(stb.pk.len())].iter().fold(0f32, |m, v| m.max(*v));
        pa.partial_cmp(&pb).unwrap()
    });
    match loudest {
        None => cv.text(rx, hy - 12, "no clear hits found for the hit view", DIM, 1),
        Some(t) => {
            let secs = t as f32 / 1000.0;
            cv.text(rx, hy - 12, &format!("loudest hit, level over 400 ms (at {secs:.2} s)"), DIM, 1);
            let start = t as i32 - 20;
            let span = 400i32;
            // Highest level over the last 12 ms, so the curve shows the shape of
            // the hit and not each swing of the waveform.
            let lv = |st: &crate::measure::Steps, i: i32| -> f32 {
                let mut m = 0.0f32;
                for j in (i - 12).max(0)..=i {
                    if (j as usize) < st.pk.len() {
                        m = m.max(st.pk[j as usize]);
                    }
                }
                if m > 0.0 { db(m) } else { -120.0 }
            };
            let mut ptop = f32::MIN;
            for i in 0..span {
                ptop = ptop.max(lv(&stb, start + i)).max(lv(&sta, start + i));
            }
            let ptop = ptop + 2.0;
            let yy = |d: f32| hy + (((ptop - d) / 54.0).clamp(0.0, 1.0) * (hh - 1) as f32) as i32;
            let xx = |i: i32| rx + (i as f32 / span as f32 * (rw - 1) as f32) as i32;
            for ms in [0, 100, 200, 300] {
                cv.rect(xx(ms + 20), hy, 1, hh, GRID);
                cv.text(xx(ms + 20) + 2, hy + hh + 4, &format!("{ms} ms"), DIM, 1);
            }
            for k in 1..6 {
                let d = ptop - 9.0 * k as f32;
                cv.rect(rx, yy(d), rw, 1, GRID);
                cv.text(rx + 3, yy(d) + 2, &format!("-{}", 9 * k), GRID, 1);
            }
            for (st, col) in [(&stb, BEFORE), (&sta, AFTER)] {
                for i in 1..span {
                    cv.line(xx(i - 1), yy(lv(st, start + i - 1)), xx(i), yy(lv(st, start + i)), col);
                }
            }
        }
    }
    cv.png()
}
