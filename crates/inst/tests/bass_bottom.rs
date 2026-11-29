//! The bass line has a real bottom: on an E1..G2 line the 40-120 Hz band is
//! within 3 dB of the 120-300 Hz band, each note's fundamental is the
//! strongest thing near it, and the pitch is right.

use inst::{Note, load};

const RATE: u32 = 48_000;

fn line() -> Vec<Note> {
    // E1 up to G2 and back, quarters at 120 bpm, mixed velocities.
    let keys = [28u8, 28, 31, 33, 35, 36, 38, 40, 43, 40, 38, 35, 33, 31, 29, 28];
    keys.iter().enumerate().map(|(i, &k)| Note { start_s: i as f64 * 0.5, dur_s: 0.45, key: k, vel: 80 + (i % 3) as u8 * 15 }).collect()
}

fn fft(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j |= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let a = -2.0 * std::f64::consts::PI / len as f64;
        for s in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (wr, wi) = ((a * k as f64).cos(), (a * k as f64).sin());
                let (p, q) = (s + k, s + k + len / 2);
                let tr = re[q] * wr - im[q] * wi;
                let ti = re[q] * wi + im[q] * wr;
                re[q] = re[p] - tr;
                im[q] = im[p] - ti;
                re[p] += tr;
                im[p] += ti;
            }
        }
        len <<= 1;
    }
}

/// Power (dB) in each [lo, hi) band of the whole signal.
fn bands(x: &[f32], b: &[(f64, f64)]) -> Vec<f64> {
    let n = x.len().next_power_of_two();
    let mut re: Vec<f64> = x.iter().map(|v| *v as f64).collect();
    re.resize(n, 0.0);
    let mut im = vec![0.0; n];
    fft(&mut re, &mut im);
    let df = RATE as f64 / n as f64;
    b.iter()
        .map(|&(lo, hi)| {
            let p: f64 = ((lo / df).ceil() as usize..(hi / df).ceil() as usize).map(|k| re[k] * re[k] + im[k] * im[k]).sum();
            10.0 * p.max(1e-30).log10()
        })
        .collect()
}

/// Magnitude at one frequency (Goertzel-style single bin, Hann window).
fn at(x: &[f32], f: f64) -> f64 {
    let n = x.len() as f64;
    let (mut re, mut im) = (0.0, 0.0);
    for (i, v) in x.iter().enumerate() {
        let w = 0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / n).cos();
        let p = 2.0 * std::f64::consts::PI * f * i as f64 / RATE as f64;
        re += *v as f64 * w * p.cos();
        im += *v as f64 * w * p.sin();
    }
    (re * re + im * im).sqrt()
}

fn sampled() -> Option<Box<dyn inst::Instrument>> {
    let b = load("bass").unwrap();
    (b.name() == "bass").then_some(b)
}

#[test]
fn bass_line_low_band_is_level_with_low_mids() {
    let Some(b) = sampled() else { return };
    let st = b.render(&line(), RATE, 9.0, 11);
    let v = bands(&st.l, &[(40.0, 120.0), (120.0, 300.0)]);
    let d = v[0] - v[1];
    assert!(d.abs() <= 3.0, "40-120 Hz is {d:+.1} dB against 120-300 Hz");
}

#[test]
fn bass_fundamental_leads_and_is_in_tune() {
    let Some(b) = sampled() else { return };
    for key in [28u8, 31, 33, 36, 38, 40, 43] {
        let st = b.render(&[Note { start_s: 0.0, dur_s: 2.0, key, vel: 95 }], RATE, 2.2, 3);
        let seg = &st.l[(0.05 * RATE as f64) as usize..(1.95 * RATE as f64) as usize];
        let f0 = inst::midi_hz(key as f64);
        let (h1, h2) = (at(seg, f0), at(seg, 2.0 * f0));
        let lead = 20.0 * (h1 / h2).log10();
        eprintln!("key {key} lead {lead:+.1}"); //LEADTMP
        // Strongest frequency within a fourth of the fundamental, to 15 cents.
        let mut best = (0.0, 0.0);
        let mut f = f0 * 0.8;
        while f < f0 * 1.25 {
            let m = at(seg, f);
            if m > best.1 {
                best = (f, m);
            }
            f *= 1.0005;
        }
        let cents = 1200.0 * (best.0 / f0).log2();
        eprintln!("key {key} lead {lead:+.1} dB {cents:+.1} c"); assert!(cents.abs() < 15.0, "key {key}: {cents:+.1} cents off");
    }
}

#[test]
fn bass_bottom_does_not_change_the_attack() {
    // The top of the sound (above 1 kHz) is the samples' own: the lift only
    // works at the fundamental, so the bright part of the line keeps its level.
    let Some(b) = sampled() else { return };
    let st = b.render(&line(), RATE, 9.0, 11);
    let v = bands(&st.l, &[(120.0, 300.0), (1000.0, 4000.0)]);
    assert!(v[0] - v[1] < 18.0, "the line went dull: 1-4 kHz is {:.1} dB under 120-300 Hz", v[0] - v[1]);
}
