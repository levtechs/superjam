//! Measures the pass marks other than the feel check (see check.rs):
//! follow-me candidates on synthetic phrases, search time, tab round trip.
use band::dataset::{default_cache_dir, default_groove_dir};
use band::follow::{Phrase, distance, follow, search_words};
use band::index::Index;
use band::tab::{from_tab, to_tab};
use std::time::Instant;

struct Case {
    name: &'static str,
    bpm: f64,
    bpb: f64,
    /// One bar of onsets (beat, strength); repeated for 4 bars, optional swing.
    bar: Vec<(f64, f32)>,
    swing: f64,
    ok_styles: &'static [&'static str],
}

fn eighths(acc: &[f32]) -> Vec<(f64, f32)> {
    acc.iter().enumerate().map(|(i, &s)| (i as f64 * 0.5, s)).filter(|x| x.1 > 0.0).collect()
}
fn sixteenths(acc: &[f32]) -> Vec<(f64, f32)> {
    acc.iter().enumerate().map(|(i, &s)| (i as f64 * 0.25, s)).filter(|x| x.1 > 0.0).collect()
}

fn phrase(c: &Case, hint: bool) -> Phrase {
    let mut on = Vec::new();
    for b in 0..4 {
        for &(t, s) in &c.bar {
            let frac = t - t.floor();
            let t = if (frac - 0.5).abs() < 1e-9 { t + c.swing / 6.0 } else { t };
            // A guitarist is not a sequencer either: a few ms of spread.
            let wob = (((b * 31 + (t * 8.0) as i32 * 7) % 9) as f64 - 4.0) * 0.004;
            on.push((b as f64 * c.bpb + t + wob, s));
        }
    }
    Phrase { bpm: c.bpm, beats_per_bar: c.bpb, onsets: on, genre: if hint { Some(c.name.split(' ').next().unwrap().to_string()) } else { None } }
}

fn main() -> anyhow::Result<()> {
    let (ix, rep) = Index::load_or_build(&default_groove_dir(), &default_cache_dir())?;
    println!(
        "index: {} files, {} bars, from cache {}, {:.3}s, cache {:.2} MB",
        rep.files,
        rep.bars,
        rep.from_cache,
        rep.seconds,
        rep.cache_bytes as f64 / 1e6
    );
    let cases = vec![
        Case { name: "rock eighths 120", bpm: 120.0, bpb: 4.0, bar: eighths(&[1.0, 0.5, 0.8, 0.5, 1.0, 0.5, 0.8, 0.5]), swing: 0.0, ok_styles: &["rock", "pop", "punk", "country", "soul"] },
        Case { name: "punk eighths 180", bpm: 180.0, bpb: 4.0, bar: eighths(&[1.0, 0.8, 1.0, 0.8, 1.0, 0.8, 1.0, 0.8]), swing: 0.0, ok_styles: &["punk", "rock", "country"] },
        Case {
            name: "funk 16ths 100",
            bpm: 100.0,
            bpb: 4.0,
            bar: sixteenths(&[1.0, 0.3, 0.3, 0.7, 0.3, 0.8, 0.3, 0.3, 0.9, 0.3, 0.6, 0.3, 0.3, 0.8, 0.3, 0.3]),
            swing: 0.0,
            ok_styles: &["funk", "soul", "hiphop", "pop", "afrobeat", "dance"],
        },
        Case { name: "jazz comping 150 swung", bpm: 150.0, bpb: 4.0, bar: vec![(0.0, 0.9), (1.5, 0.8), (2.5, 0.5), (3.0, 0.4)], swing: 0.8, ok_styles: &["jazz", "blues", "neworleans", "funk", "soul"] },
        Case { name: "blues shuffle 90", bpm: 90.0, bpb: 4.0, bar: eighths(&[1.0, 0.6, 0.9, 0.6, 1.0, 0.6, 0.9, 0.6]), swing: 1.0, ok_styles: &["blues", "jazz", "funk", "soul", "rock", "neworleans", "hiphop"] },
        Case { name: "reggae skank 75", bpm: 75.0, bpb: 4.0, bar: vec![(0.5, 0.9), (1.5, 0.9), (2.5, 0.9), (3.5, 0.9)], swing: 0.2, ok_styles: &["reggae", "hiphop", "soul", "funk", "afrobeat"] },
        Case {
            name: "bossa comping 130",
            bpm: 130.0,
            bpb: 4.0,
            bar: vec![(0.0, 0.9), (1.5, 0.8), (3.0, 0.8), (4.5 - 4.0 + 1.0 * 0.0, 0.0)].into_iter().filter(|x| x.1 > 0.0).chain([(2.5, 0.6), (3.5, 0.5)]).collect(),
            swing: 0.0,
            ok_styles: &["latin", "afrocuban", "jazz", "neworleans", "pop", "soul"],
        },
        Case {
            name: "hiphop sparse 88",
            bpm: 88.0,
            bpb: 4.0,
            bar: vec![(0.0, 1.0), (0.75, 0.6), (1.5, 0.5), (2.25, 0.7), (3.0, 0.5)],
            swing: 0.2,
            ok_styles: &["hiphop", "soul", "funk", "pop", "reggae", "rock"],
        },
        Case { name: "ballad quarters 70", bpm: 70.0, bpb: 4.0, bar: vec![(0.0, 1.0), (1.0, 0.6), (2.0, 0.8), (3.0, 0.6)], swing: 0.0, ok_styles: &["soul", "pop", "rock", "gospel", "country", "jazz", "reggae", "hiphop", "funk"] },
        Case { name: "waltz 3/4 120", bpm: 120.0, bpb: 3.0, bar: vec![(0.0, 1.0), (1.0, 0.5), (2.0, 0.5)], swing: 0.0, ok_styles: &["jazz", "rock", "country", "pop", "soul", "latin", "afrocuban", "gospel", "blues", "punk", "funk", "neworleans", "reggae", "hiphop", "afrobeat", "dance", "highlife", "middleeastern"] },
        Case { name: "country train 160", bpm: 160.0, bpb: 4.0, bar: eighths(&[1.0, 0.4, 0.9, 0.4, 1.0, 0.4, 0.9, 0.4]), swing: 0.0, ok_styles: &["country", "rock", "punk", "pop", "neworleans"] },
        Case { name: "half-time feel 140", bpm: 140.0, bpb: 4.0, bar: vec![(0.0, 1.0), (2.0, 0.9)], swing: 0.0, ok_styles: &["rock", "pop", "hiphop", "soul", "gospel", "funk", "reggae"] },
    ];
    let mut times = Vec::new();
    for hint in [false, true] {
    println!("\n| phrase | #1 | #2 | #3 | min pair distance (no diversity) | styles ok | tempo ok |\n|---|---|---|---|---|---|---|");
        let mut ok_all = 0;
        let mut dsum = 0f32;
        let mut dsum_plain = 0f32;
        let mut nd = 0usize;
        for c in &cases {
            let ph = phrase(c, hint);
            let t = Instant::now();
            let top = follow(&ix, &ph, 3);
            times.push(t.elapsed().as_secs_f64() * 1000.0);
            // Same score without diversity, for comparison.
            let ps = band::follow::shape(&ph);
            let priors = band::follow::style_priors(&ix);
            let mut plain: Vec<(usize, f32)> = ix.files.iter().enumerate().filter_map(|(i, f)| Some((i, band::follow::score(f, &ps, &ph, priors.get(&f.entry.style).copied().unwrap_or(1.0))?.0))).collect();
            plain.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
            let minpair = |v: &[usize]| {
                let mut m = f32::MAX;
                for i in 0..v.len() {
                    for j in i + 1..v.len() {
                        m = m.min(distance(&ix.files[v[i]], &ix.files[v[j]]));
                    }
                }
                m
            };
            let d = minpair(&top.iter().map(|c| c.file).collect::<Vec<_>>());
            let dp = minpair(&plain.iter().take(3).map(|x| x.0).collect::<Vec<_>>());
            if top.len() >= 3 {
                dsum += d;
                dsum_plain += dp;
                nd += 1;
            }
            let style_ok = top.iter().filter(|x| c.ok_styles.iter().any(|s| x.style.split('/').next() == Some(*s))).count();
            let tempo_ok = top
                .iter()
                .filter(|x| [1.0, 2.0, 0.5].iter().any(|m| ((x.bpm * m) / c.bpm - 1.0).abs() <= 0.2))
                .count();
            if style_ok == 3 && tempo_ok == 3 {
                ok_all += 1;
            }
            let cell = |i: usize| top.get(i).map(|x| format!("{} {:.0}", x.style, x.bpm)).unwrap_or("-".into());
            println!("| {} | {} | {} | {} | {} ({:.2}) | {}/3 | {}/3 |", c.name, cell(0), cell(1), cell(2), if top.len() >= 2 { format!("{:.2}", d) } else { "-".into() }, dp, style_ok, tempo_ok);
        }
        println!(
            "\n{}: {} of {} phrases have all three candidates in a sensible style and tempo; mean min pair distance {:.2} diversified vs {:.2} plain top 3 (over phrases with 3 results)",
            if hint { "with genre hint (first word of the name)" } else { "no hint" },
            ok_all,
            cases.len(),
            dsum / nd as f32,
            dsum_plain / nd as f32
        );
    }
    // Search time, warm.
    let ph = phrase(&cases[2], false);
    let t = Instant::now();
    let n = 50;
    for _ in 0..n {
        std::hint::black_box(follow(&ix, &ph, 10));
    }
    let follow_ms = t.elapsed().as_secs_f64() * 1000.0 / n as f64;
    let queries = ["funk ghost", "half time rock 80", "fill", "busy jazz ride", "bossa", "slow soul", "waltz", "swing shuffle", "punk fast", "sparse hiphop 90"];
    let t = Instant::now();
    let mut word_rows = Vec::new();
    for q in &queries {
        let (r, unk) = search_words(&ix, q, 3);
        word_rows.push(format!(
            "| {q} | {} |{}",
            r.iter().map(|c| c.why.clone()).collect::<Vec<_>>().join("; "),
            if unk.is_empty() { String::new() } else { format!(" ignored: {unk:?}") }
        ));
    }
    let words_ms = t.elapsed().as_secs_f64() * 1000.0 / queries.len() as f64;
    println!(
        "\nfollow(): first-call times {:?} ms; warm mean {:.2} ms (top 10). search_words(): mean {:.2} ms",
        times.iter().map(|t| (t * 100.0).round() / 100.0).collect::<Vec<_>>(),
        follow_ms,
        words_ms
    );
    println!("\n| words | top 3 |\n|---|---|");
    for r in word_rows {
        println!("{r}");
    }

    // Tab round trip on every file of the library.
    let t = Instant::now();
    let (mut files, mut hits, mut lost, mut worst_ms, mut worst_vel) = (0, 0usize, 0isize, 0f64, 0i32);
    let mut chars = 0usize;
    let mut grids = std::collections::BTreeMap::new();
    let (mut plain_ms, mut plain_vel, mut plain_n) = (0f64, 0f64, 0usize);
    for f in &ix.files {
        let p = ix.load_pattern(f)?;
        let text = to_tab(&p, true);
        chars += text.len();
        let back = from_tab(&text)?;
        *grids.entry(text.lines().next().unwrap().split_whitespace().nth(5).unwrap_or("?").to_string()).or_insert(0) += 1;
        files += 1;
        hits += p.hits.len();
        lost += p.hits.len() as isize - back.hits.len() as isize;
        let ms = p.beat_ms();
        let mut a = p.hits.clone();
        let mut b = back.hits.clone();
        let key = |h: &band::DrumHit| (h.key, (h.beat * 1e3).round() as i64, h.vel);
        a.sort_by_key(key);
        b.sort_by_key(key);
        for (x, y) in a.iter().zip(&b) {
            worst_ms = worst_ms.max((x.beat - y.beat).abs() * ms);
            worst_vel = worst_vel.max((x.vel as i32 - y.vel as i32).abs());
        }
        // Without feel lines: what a plain tab keeps.
        let plain = from_tab(&to_tab(&p, false))?;
        let mut c = plain.hits.clone();
        c.sort_by_key(key);
        if c.len() == a.len() {
            for (x, y) in a.iter().zip(&c) {
                plain_ms += (x.beat - y.beat).abs() * ms;
                plain_vel += (x.vel as f64 - y.vel as f64).abs();
                plain_n += 1;
            }
        }
    }
    println!(
        "\ntab round trip with feel: {files} files, {hits} hits, {lost} lost, worst timing error {worst_ms:.3} ms, worst velocity error {worst_vel}; {:.1} s total; mean {:.0} chars per file ({:.0} per bar); grids used {:?}",
        t.elapsed().as_secs_f64(),
        chars as f64 / files as f64,
        chars as f64 / ix.files.iter().map(|f| f.bars.len()).sum::<usize>() as f64,
        grids
    );
    println!(
        "tab without feel lines: mean timing error {:.1} ms, mean velocity error {:.1} (over {} hits in files with no lost hits)",
        plain_ms / plain_n.max(1) as f64,
        plain_vel / plain_n.max(1) as f64,
        plain_n
    );
    Ok(())
}
