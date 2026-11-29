//! The trumpet and the saxophone: pitch, dynamics, joins, determinism.
//! `cargo test -p inst --test horns -- --ignored --nocapture` also writes the
//! listening files and prints their measurements.

use inst::{Instrument, Note, load};

const RATE: u32 = 48000;
const HORNS: [&str; 4] = ["trumpet", "flugelhorn", "sax", "alto-sax"];

fn note(start_s: f64, dur_s: f64, key: u8, vel: u8) -> Note {
    Note { start_s, dur_s, key, vel }
}

/// Mean frequency of the power in a band of +-6% around `want` (DFT scan,
/// Hann window). Vibrato spreads a note into sidebands either side of its
/// pitch; their power-weighted mean is the pitch itself.
fn pitch_near(x: &[f32], rate: u32, want: f64) -> f64 {
    let n = x.len();
    let w: Vec<f64> = (0..n).map(|i| x[i] as f64 * (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos())).collect();
    let (mut sum, mut wsum) = (0.0f64, 0.0f64);
    let mut f = want * 0.94;
    while f < want * 1.06 {
        let d = std::f64::consts::TAU * f / rate as f64;
        let (dc, ds) = (d.cos(), d.sin());
        let (mut c, mut s) = (1.0f64, 0.0f64);
        let (mut re, mut im) = (0.0, 0.0);
        for v in &w {
            re += v * c;
            im += v * s;
            let c2 = c * dc - s * ds;
            s = s * dc + c * ds;
            c = c2;
        }
        let m = re * re + im * im;
        sum += m * f;
        wsum += m;
        f *= 1.0004;
    }
    sum / wsum.max(1e-300)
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
        let a = -std::f64::consts::TAU / len as f64;
        for i in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (wr, wi) = ((a * k as f64).cos(), (a * k as f64).sin());
                let (ur, ui) = (re[i + k], im[i + k]);
                let (xr, xi) = (re[i + k + len / 2], im[i + k + len / 2]);
                let (vr, vi) = (xr * wr - xi * wi, xr * wi + xi * wr);
                re[i + k] = ur + vr;
                im[i + k] = ui + vi;
                re[i + k + len / 2] = ur - vr;
                im[i + k + len / 2] = ui - vi;
            }
        }
        len <<= 1;
    }
}

/// Power spectrum of 8192 samples from `at` (Hann window); bin width rate/8192.
fn spectrum(x: &[f32], at: usize) -> Vec<f64> {
    let n = 8192;
    let mut re: Vec<f64> = (0..n).map(|i| x[at + i] as f64 * (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / n as f64).cos())).collect();
    let mut im = vec![0.0; n];
    fft(&mut re, &mut im);
    (0..n / 2).map(|i| re[i] * re[i] + im[i] * im[i]).collect()
}

/// Spectral centroid (Hz) of 8192 samples from `at`, up to 16 kHz.
fn centroid(x: &[f32], at: usize) -> f64 {
    let p = spectrum(x, at);
    let bin = RATE as f64 / 8192.0;
    let top = (16000.0 / bin) as usize;
    let (mut a, mut b) = (0.0, 0.0);
    for (i, v) in p.iter().enumerate().take(top).skip(1) {
        let m = v.sqrt();
        a += m * i as f64 * bin;
        b += m;
    }
    a / b.max(1e-30)
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

fn max_step(x: &[f32]) -> f32 {
    x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0, f32::max)
}

#[test]
fn horns_load_and_are_listed() {
    let names: Vec<String> = inst::list().into_iter().map(|x| x.0).collect();
    assert!(names.contains(&"trumpet".to_string()) && names.contains(&"sax".to_string()), "{names:?}");
    for (alias, name) in [("trumpet", "trumpet"), ("horn", "flugelhorn"), ("flugelhorn", "flugelhorn"), ("sax", "sax"), ("tenor-sax", "sax"), ("saxophone", "sax"), ("alto-sax", "alto-sax"), ("Trumpet", "trumpet")] {
        assert_eq!(load(alias).unwrap().name(), name, "{alias}");
    }
    assert_eq!(load("trumpet").unwrap().range(), (52, 86));
    assert_eq!(load("sax").unwrap().range(), (44, 76));
    assert_eq!(load("alto-sax").unwrap().range(), (49, 80));
}

#[test]
fn pitch_within_ten_cents_across_the_range() {
    for name in HORNS {
        let h = load(name).unwrap();
        let (lo, hi) = h.range();
        let mut keys = vec![lo, lo + 5, (lo + hi) / 2, hi - 4, hi];
        keys.dedup();
        for key in keys {
            // A long note: the window holds the full vibrato, which averages out.
            let st = h.render(&[note(0.05, 1.5, key, 90)], RATE, 1.7, 3);
            let seg = &st.l[(0.65 * RATE as f64) as usize..(1.35 * RATE as f64) as usize];
            let want = inst::midi_hz(key as f64);
            let got = pitch_near(seg, RATE, want);
            let cents = 1200.0 * (got / want).log2();
            assert!(cents.abs() < 10.0, "{name} key {key}: want {want:.2} Hz got {got:.2} Hz ({cents:.1} cents)");
        }
    }
}

#[test]
fn deterministic_for_a_seed_and_varied_across_seeds() {
    let phrase = phrase();
    for name in HORNS {
        let h = load(name).unwrap();
        let a = h.render(&phrase, RATE, 4.5, 11);
        let b = h.render(&phrase, RATE, 4.5, 11);
        let c = h.render(&phrase, RATE, 4.5, 12);
        assert_eq!(a.l, b.l, "{name}");
        assert_ne!(a.l, c.l, "{name}");
    }
}

#[test]
fn louder_is_brighter() {
    for name in HORNS {
        let h = load(name).unwrap();
        let (lo, hi) = h.range();
        for key in [lo + 7, (lo + hi) / 2, hi - 5] {
            let soft = h.render(&[note(0.0, 1.0, key, 35)], RATE, 1.1, 5);
            let loud = h.render(&[note(0.0, 1.0, key, 115)], RATE, 1.1, 5);
            let at = (0.3 * RATE as f64) as usize;
            let (cs, cl) = (centroid(&soft.l, at), centroid(&loud.l, at));
            println!("{name} key {key}: soft {cs:.0} Hz loud {cl:.0} Hz");
            assert!(cl > cs * 1.25, "{name} key {key}: soft centroid {cs:.0} Hz, loud {cl:.0} Hz");
            assert!(rms(&loud.l[at..at + 8192]) > 2.0 * rms(&soft.l[at..at + 8192]), "{name} key {key}: loud is not louder");
        }
    }
}

#[test]
fn no_nan_no_clipping_at_the_edges() {
    let mut notes = vec![];
    for (i, key) in [0u8, 20, 40, 44, 52, 70, 86, 90, 127].iter().enumerate() {
        notes.push(note(i as f64 * 0.21, 0.2, *key, [1u8, 127, 64][i % 3]));
    }
    notes.push(note(2.0, 0.004, 60, 127)); // very short
    notes.push(note(2.1, 0.5, 60, 127));
    notes.push(note(2.1, 0.5, 67, 127)); // a chord: the top note plays
    notes.push(note(-0.5, 0.3, 60, 90)); // before the start
    notes.push(note(2.9, 2.0, 62, 127)); // runs past the end
    for name in HORNS {
        let h = load(name).unwrap();
        for rate in [22050u32, 44100, 48000, 96000] {
            let st = h.render(&notes, rate, 3.2, 1);
            assert_eq!(st.l.len(), (3.2 * rate as f64).round() as usize);
            assert!(st.l.iter().chain(&st.r).all(|v| v.is_finite()), "{name} at {rate}: not finite");
            let p = st.l.iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(p < 1.0, "{name} at {rate}: peak {p}");
        }
    }
}

#[test]
fn chord_plays_its_top_note() {
    let h = load("trumpet").unwrap();
    let st = h.render(&[note(0.0, 1.2, 60, 90), note(0.0, 1.2, 67, 90), note(0.005, 1.2, 64, 90)], RATE, 1.3, 2);
    let seg = &st.l[(0.5 * RATE as f64) as usize..(1.0 * RATE as f64) as usize];
    let g = pitch_near(seg, RATE, inst::midi_hz(67.0));
    assert!((1200.0 * (g / inst::midi_hz(67.0)).log2()).abs() < 10.0, "top note not played: {g:.1} Hz");
}

/// Touching notes slur: around each join the largest sample step is near the
/// largest step inside the notes on either side (no restart click).
#[test]
fn no_clicks_at_note_joins() {
    for name in HORNS {
        let h = load(name).unwrap();
        let (lo, hi) = h.range();
        let m = (lo + hi) / 2;
        let keys = [m, m + 2, m + 2, m - 3, m + 9, m - 3, lo + 2, hi - 2, m];
        let d = 0.4;
        let notes: Vec<Note> = keys.iter().enumerate().map(|(i, k)| note(0.2 + i as f64 * d, d, *k, [70u8, 100, 85][i % 3])).collect();
        let st = h.render(&notes, RATE, 0.2 + keys.len() as f64 * d + 0.5, 9);
        let x = &st.l;
        let at = |s: f64| (s * RATE as f64) as usize;
        for i in 1..keys.len() {
            let join = 0.2 + i as f64 * d;
            let around = max_step(&x[at(join - 0.035)..at(join + 0.035)]);
            let before = max_step(&x[at(join - d + 0.12)..at(join - 0.04)]);
            let after = max_step(&x[at(join + 0.04)..at(join + d - 0.06)]);
            let own = before.max(after);
            assert!(around < 1.35 * own, "{name} join {i} ({} to {}): step {around:.4} vs the notes' own {own:.4}", keys[i - 1], keys[i]);
        }
        // A fresh attack after silence starts smoothly too.
        let first = max_step(&x[at(0.15)..at(0.25)]);
        let inside = max_step(&x[at(0.32)..at(0.55)]);
        assert!(first < 1.35 * inside.max(1e-6), "{name} attack step {first:.4} vs {inside:.4}");
    }
}

/// No energy folds back: a loud high note has almost nothing above its top
/// harmonic that the rate allows except breath noise.
#[test]
fn high_notes_do_not_alias() {
    for name in HORNS {
        let h = load(name).unwrap();
        let key = h.range().1;
        let st = h.render(&[note(0.0, 1.0, key, 127)], RATE, 1.1, 4);
        let p = spectrum(&st.l, (0.4 * RATE as f64) as usize);
        let bin = RATE as f64 / 8192.0;
        let f0 = inst::midi_hz(key as f64);
        // Energy between harmonics (more than a quarter of f0 away from any) against the total.
        let (mut off, mut all) = (0.0, 0.0);
        for (i, v) in p.iter().enumerate().skip(2) {
            let f = i as f64 * bin;
            let r = (f / f0).fract();
            if f > f0 * 0.75 && (0.25..0.75).contains(&r) {
                off += v;
            }
            all += v;
        }
        let db = 10.0 * (off / all).log10();
        assert!(db < -30.0, "{name}: {db:.1} dB between harmonics");
    }
}

/// A short jazz phrase, about four seconds: pickup, slurred eighths, a long note.
fn phrase() -> Vec<Note> {
    let e = 0.25; // eighth at 120
    let mut v = vec![];
    let mut t = 0.2;
    // (key offset from the instrument's middle, eighths, slurred into next, accent)
    let line: [(i8, f64, bool, bool); 14] = [
        (-5, 1.0, false, false),
        (-3, 1.0, true, false),
        (0, 1.0, true, true),
        (2, 1.0, true, false),
        (4, 1.0, true, false),
        (7, 2.0, false, true),
        (5, 1.0, true, false),
        (4, 1.0, true, false),
        (2, 1.0, false, false),
        (0, 0.5, false, false),
        (0, 0.5, false, true),
        (-1, 1.0, true, false),
        (0, 4.0, false, true),
        (-5, 1.0, false, false),
    ];
    for (off, len, slur, acc) in line {
        let dur = if slur { len * e } else { len * e * 0.8 };
        v.push(note(t, dur, (66i16 + off as i16) as u8, if acc { 100 } else { 82 }));
        t += len * e;
    }
    v
}

fn transpose(p: &[Note], by: i16, vel_scale: f32) -> Vec<Note> {
    p.iter().map(|n| Note { key: (n.key as i16 + by) as u8, vel: ((n.vel as f32 * vel_scale).round() as u8).clamp(1, 127), ..*n }).collect()
}

fn write_wav(path: &std::path::Path, st: &kit::Stem) {
    let spec = hound::WavSpec { channels: 2, sample_rate: RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for (l, r) in st.l.iter().zip(&st.r) {
        w.write_sample((l.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
        w.write_sample((r.clamp(-1.0, 1.0) * 32767.0) as i16).unwrap();
    }
    w.finalize().unwrap();
}

/// Writes the listening files; run with `--ignored`.
#[test]
#[ignore]
fn write_listening_files() {
    let home = std::env::var("HOME").unwrap();
    let dir = std::path::PathBuf::from(home).join("Library/Application Support/superjam/testdata/horns");
    std::fs::create_dir_all(&dir).unwrap();
    let p = phrase();
    // (file, instrument, transpose, velocity scale)
    let takes: [(&str, &str, i16, f32); 10] = [
        ("trumpet-soft", "trumpet", 0, 0.5),
        ("trumpet-loud", "trumpet", 0, 1.3),
        ("flugelhorn-soft", "flugelhorn", 0, 0.5),
        ("sax-soft", "sax", -12, 0.5),
        ("sax-loud", "sax", -12, 1.3),
        ("alto-sax-loud", "alto-sax", -5, 1.3),
        ("lead-soft", "lead", 0, 0.5),
        ("lead-loud", "lead", 0, 1.3),
        ("lead-low-soft", "lead", -12, 0.5),
        ("lead-low-loud", "lead", -12, 1.3),
    ];
    println!("file                 rms    peak   centroid");
    for (file, name, by, vs) in takes {
        let h: Box<dyn Instrument> = load(name).unwrap();
        let notes = transpose(&p, by, vs);
        let st = h.render(&notes, RATE, 4.8, 1);
        write_wav(&dir.join(format!("{file}.wav")), &st);
        let pk = st.l.iter().fold(0.0f32, |m, v| m.max(v.abs()));
        // Centroid over the long note (eighths 12..16).
        let c = centroid(&st.l, ((0.2 + 12.0 * 0.25 + 0.2) * RATE as f64) as usize);
        println!("{file:20} {:.4} {:.3}  {:.0} Hz", rms(&st.l), pk, c);
    }
}
