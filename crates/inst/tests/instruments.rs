use inst::{Note, load};

fn notes() -> Vec<Note> {
    let mut v = Vec::new();
    // A bass line: E A D G, then the same E four times to catch repeats.
    for (i, k) in [28u8, 33, 38, 43, 28, 28, 28, 28].iter().enumerate() {
        v.push(Note { start_s: 0.25 + i as f64 * 0.4, dur_s: 0.35, key: *k, vel: 70 + (i as u8 % 3) * 15 });
    }
    v
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt()
}

fn peak(x: &[f32]) -> f32 {
    x.iter().fold(0.0f32, |m, v| m.max(v.abs()))
}

/// Strongest frequency between lo and hi Hz by a plain DFT scan.
fn pitch(x: &[f32], rate: u32, lo: f64, hi: f64) -> f64 {
    let mut best = (0.0, 0.0);
    let mut f = lo;
    while f < hi {
        let (mut re, mut im) = (0.0f64, 0.0f64);
        for (i, v) in x.iter().enumerate() {
            let p = 2.0 * std::f64::consts::PI * f * i as f64 / rate as f64;
            re += *v as f64 * p.cos();
            im += *v as f64 * p.sin();
        }
        let m = re * re + im * im;
        if m > best.1 {
            best = (f, m);
        }
        f *= 1.003;
    }
    best.0
}

#[test]
fn every_instrument_sounds_and_is_deterministic() {
    for (name, _) in inst::list() {
        let i = load(&name).unwrap();
        let n: Vec<Note> = notes().into_iter().map(|mut n| {
            let (lo, hi) = i.range();
            while n.key < lo { n.key += 12; }
            while n.key > hi { n.key -= 12; }
            n
        }).collect();
        let a = i.render(&n, 48000, 4.0, 7);
        let b = i.render(&n, 48000, 4.0, 7);
        let c = i.render(&n, 48000, 4.0, 8);
        assert_eq!(a.l.len(), 192000, "{name}");
        assert_eq!(a.l, b.l, "{name} not deterministic");
        assert_ne!(a.l, c.l, "{name} same for different seeds");
        let r = rms(&a.l);
        let p = peak(&a.l).max(peak(&a.r));
        assert!(r > 0.003, "{name} too quiet: rms {r}");
        assert!(p < 1.0, "{name} clips: peak {p}");
        assert!(a.l.iter().all(|v| v.is_finite()), "{name} not finite");
    }
}

#[test]
fn bass_plays_the_right_pitch() {
    let b = load("bass").unwrap();
    if inst::instruments_dir().join("growlybass").exists() {
        assert_eq!(b.name(), "bass", "samples are there but the synth fallback was used");
    }
    for key in [28u8, 33, 40, 45] {
        let st = b.render(&[Note { start_s: 0.0, dur_s: 1.5, key, vel: 90 }], 48000, 1.6, 1);
        let seg = &st.l[9600..9600 + 16384];
        let want = inst::midi_hz(key as f64);
        // Fundamental or one of its first harmonics must win in a band around it.
        let got = pitch(seg, 48000, want * 0.8, want * 1.25);
        let cents = 1200.0 * (got / want).log2();
        assert!(cents.abs() < 25.0, "{} key {key}: want {want:.1} Hz got {got:.1} Hz", b.name());
    }
}

#[test]
fn bass_repeats_are_not_identical() {
    let b = load("bass").unwrap();
    let n: Vec<Note> = (0..4).map(|i| Note { start_s: i as f64 * 0.5, dur_s: 0.4, key: 33, vel: 90 }).collect();
    let st = b.render(&n, 48000, 2.2, 3);
    let w = 4000;
    let seg = |i: usize| -> Vec<f32> { let s = i * 24000 + 600; st.l[s..s + w].to_vec() };
    for i in 1..4 {
        let (a, c) = (seg(i - 1), seg(i));
        let diff: f32 = a.iter().zip(&c).map(|(x, y)| (x - y).abs()).sum();
        assert!(diff > 1.0, "notes {} and {} sound identical", i - 1, i);
    }
}

#[test]
fn strummed_chord_is_staggered() {
    let g = load("guitar").unwrap();
    let chord: Vec<Note> = [40u8, 47, 52, 56, 59, 64].iter().map(|k| Note { start_s: 0.1, dur_s: 1.0, key: *k, vel: 90 }).collect();
    let st = g.render(&chord, 48000, 1.5, 2);
    // The first string sounds before the last one: energy rises over more than 8 ms.
    let first = st.l.iter().position(|v| v.abs() > 1e-4).unwrap();
    let env: Vec<f32> = st.l.chunks(48).map(|c| c.iter().fold(0.0f32, |m, v| m.max(v.abs()))).collect();
    let top = env.iter().cloned().fold(0.0f32, f32::max);
    let reach = env.iter().position(|v| *v > 0.8 * top).unwrap() * 48;
    assert!(reach > first + 8 * 48, "strum not staggered: first {first} reach {reach}");
}
