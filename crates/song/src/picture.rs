//! The song picture: the mix's spectrogram over the whole song, section
//! borders with names, and a lane per part showing where it plays.

use crate::perform::Placed;
use kit::Stem;
use render::canvas::{Canvas, Rgb, heat};
use render::measure::{Measures, measures, mid, pdb};
use rustfft::{FftPlanner, num_complex::Complex32};

const FMIN: f32 = 30.0;
const FMAX: f32 = 16000.0;
const WHITE: Rgb = [235, 235, 235];
const DIM: Rgb = [120, 120, 128];
const GRID: Rgb = [58, 58, 66];
const BORDER: Rgb = [90, 200, 255];
const LANE: [Rgb; 5] = [[230, 120, 70], [120, 200, 110], [240, 200, 80], [170, 140, 240], [240, 110, 170]];

fn spectrogram(x: &[f32], rate: u32, cols: usize, rows: usize) -> Vec<f32> {
    let n = 4096usize;
    let win: Vec<f32> = (0..n).map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / n as f32).cos()).collect();
    let wsum: f32 = win.iter().map(|w| w * w).sum();
    let fft = FftPlanner::<f32>::new().plan_fft_forward(n);
    let bin = rate as f32 / n as f32;
    let ratio = (FMAX / FMIN).powf(1.0 / rows as f32);
    let mut out = vec![-200.0f32; cols * rows];
    let mut buf = vec![Complex32::new(0.0, 0.0); n];
    for c in 0..cols {
        // Average two frames per column so short hits are not missed.
        let mut pw = vec![0.0f32; n / 2 + 1];
        for sub in 0..2 {
            let centre = ((c as f64 + 0.25 + 0.5 * sub as f64) * x.len() as f64 / cols as f64) as i64;
            for i in 0..n {
                let idx = centre - (n as i64 / 2) + i as i64;
                let v = if idx >= 0 && (idx as usize) < x.len() { x[idx as usize] } else { 0.0 };
                buf[i] = Complex32::new(v * win[i], 0.0);
            }
            fft.process(&mut buf);
            for k in 0..pw.len() {
                pw[k] += 0.5 * buf[k].norm_sqr() / wsum;
            }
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

/// Measurements of each placed section of the mix.
pub fn section_measures(audio: &Stem, rate: u32, placed: &[Placed]) -> Vec<Measures> {
    placed
        .iter()
        .map(|p| {
            let a = ((p.start_s * rate as f64).round() as usize).min(audio.l.len());
            let b = (((p.start_s + p.len_s) * rate as f64).round() as usize).min(audio.l.len());
            measures(&Stem { l: audio.l[a..b].to_vec(), r: audio.r[a..b].to_vec() }, rate)
        })
        .collect()
}

pub fn song_png(audio: &Stem, rate: u32, placed: &[Placed], lanes: &[(String, Vec<(f64, f64)>)], loud: &[f32], title: &str) -> Vec<u8> {
    let (w, left, top) = (1600i32, 56i32, 30i32);
    let gw = w - left - 12;
    let sh = 300i32;
    let lane_h = 16i32;
    let lanes_top = top + sh + 26;
    let loud_top = lanes_top + lanes.len() as i32 * (lane_h + 4) + 8;
    let loud_h = 60;
    let h = loud_top + loud_h + 28;
    let mut c = Canvas::new(w as usize, h as usize, [18, 18, 22]);
    c.text(left, 8, title, WHITE, 2);
    let total_s = audio.l.len() as f64 / rate as f64;
    let xs = |s: f64| left + (s / total_s * gw as f64) as i32;
    let m = mid(audio);
    let sp = spectrogram(&m, rate, gw as usize, sh as usize);
    let top_db = sp.iter().cloned().fold(-200.0f32, f32::max);
    for col in 0..gw as usize {
        for r in 0..sh as usize {
            let t = (sp[col * sh as usize + r] - (top_db - 80.0)) / 80.0;
            c.set(left + col as i32, top + r as i32, heat(t));
        }
    }
    for f in [50.0f32, 100.0, 200.0, 500.0, 1000.0, 2000.0, 5000.0, 10000.0] {
        let t = (f / FMIN).ln() / (FMAX / FMIN).ln();
        let y = top + sh - 1 - (t * (sh - 1) as f32) as i32;
        c.text(4, y - 4, &if f >= 1000.0 { format!("{}k", f as i32 / 1000) } else { format!("{}", f as i32) }, DIM, 1);
        c.line(left - 4, y, left, y, DIM);
    }
    // Section borders and names.
    for p in placed {
        let x = xs(p.start_s);
        c.line(x, top - 4, x, loud_top + loud_h, BORDER);
        let room = ((xs(p.start_s + p.len_s) - x - 4).max(0) / 8) as usize;
        let lab = [repeat_label(&p.id, p.nth), p.id.clone()].into_iter().find(|l| l.chars().count() <= room).unwrap_or_else(|| p.id.chars().take(room).collect());
        c.text(x + 3, top + sh + 6, &lab, WHITE, 1);
    }
    if let Some(p) = placed.last() {
        let x = xs(p.start_s + p.len_s);
        c.line(x, top - 4, x, loud_top + loud_h, BORDER);
    }
    // Lanes.
    for (i, (name, spans)) in lanes.iter().enumerate() {
        let y = lanes_top + i as i32 * (lane_h + 4);
        c.text(4, y + 4, name, DIM, 1);
        c.rect(left, y, gw, lane_h, [28, 28, 34]);
        for (a, b) in spans {
            let (x0, x1) = (xs(*a), xs(b.min(total_s)));
            c.rect(x0, y, (x1 - x0).max(1), lane_h, LANE[i % LANE.len()]);
        }
    }
    // Loudness per section (LUFS) as bars, with the number.
    c.text(4, loud_top + 4, "LUFS", DIM, 1);
    c.rect(left, loud_top, gw, loud_h, [24, 24, 30]);
    for (p, l) in placed.iter().zip(loud) {
        let (x0, x1) = (xs(p.start_s), xs(p.start_s + p.len_s));
        let t = ((l + 40.0) / 34.0).clamp(0.02, 1.0);
        let bh = (t * (loud_h - 4) as f32) as i32;
        c.rect(x0 + 2, loud_top + loud_h - bh, (x1 - x0 - 4).max(1), bh, [200, 200, 210]);
        if x1 - x0 > 40 {
            c.text(x0 + 4, loud_top + 4, &format!("{l:.1}"), [255, 220, 120], 1);
        }
    }
    let mut s = 0.0;
    while s < total_s {
        let x = xs(s);
        c.line(x, h - 20, x, h - 16, GRID);
        c.text(x + 2, h - 14, &format!("{}:{:02}", s as i32 / 60, s as i32 % 60), DIM, 1);
        s += 15.0;
    }
    c.png()
}

/// "verse" the first time, "verse (2nd time)" after that.
pub fn repeat_label(id: &str, nth: usize) -> String {
    if nth == 0 {
        return id.to_string();
    }
    let n = nth + 1;
    let suffix = match (n % 100, n % 10) {
        (11..=13, _) => "th",
        (_, 1) => "st",
        (_, 2) => "nd",
        (_, 3) => "rd",
        _ => "th",
    };
    format!("{id} ({n}{suffix} time)")
}
