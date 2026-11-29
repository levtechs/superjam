#[test]
#[ignore]
fn straight_rock() {
    let ix = song::perform::index().unwrap();
    let mut v = vec![];
    for f in &ix.files {
        if f.meter != (4, 4) || f.grid != 4 || f.kick_p.len() < 16 || f.bars.len() < 16 || !(100.0..150.0).contains(&f.bpm) || f.swing.abs() > 0.15 {
            continue;
        }
        let back = f.snare_p[4] + f.snare_p[12];
        let other: f32 = (0..16).filter(|i| *i != 4 && *i != 12).map(|i| f.snare_p[i]).sum();
        let hats8: f32 = (0..16).step_by(2).map(|i| f.hat_p[i]).sum::<f32>() / 8.0;
        let hats16: f32 = (1..16).step_by(2).map(|i| f.hat_p[i]).sum::<f32>() / 8.0;
        let score = back - 0.3 * other + hats8 - hats16 + f.kick_p[0];
        v.push((score, f.entry.id.clone(), f.entry.full_style.clone(), f.bpm, f.bars.len(), back, hats8, hats16));
    }
    v.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap());
    for x in v.iter().take(20) {
        eprintln!("{:.2} {} {} {:.0}bpm {} bars back {:.2} h8 {:.2} h16 {:.2}", x.0, x.1, x.2, x.3, x.4, x.5, x.6, x.7);
    }
}

#[test]
#[ignore]
fn stem_widths() {
    let s: song::Song = serde_json::from_str(&std::fs::read_to_string(std::env::var("SONG").unwrap()).unwrap()).unwrap();
    let perf = song::perform::perform(&s).unwrap();
    let st = song::render::stems(&s, &perf, 48000).unwrap();
    for (name, t) in render::sources::SOURCES.iter().zip(&st) {
        let (mut m, mut sd) = (0f64, 0f64);
        for (l, r) in t.l.iter().zip(&t.r) {
            m += ((l + r) as f64 / 2.0).powi(2);
            sd += ((l - r) as f64 / 2.0).powi(2);
        }
        eprintln!("{name:10} mid {:.1} dB side/mid {:.3}", 10.0 * (m / t.l.len() as f64).log10(), (sd / m.max(1e-20)).sqrt());
    }
}
