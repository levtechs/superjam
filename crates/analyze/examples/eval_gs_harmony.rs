//! Key and chord accuracy on GuitarSet (CC BY 4.0), mono pickup mix.
//! usage: eval_gs_harmony [max_files] [--bt]
//! Chords: per annotated beat, the detected chord at the beat midpoint against the instructed
//! chord annotation. Scores: root, root + major/minor (7 -> major, hdim7/min7 -> minor), exact
//! (maj, min, 7 only; hdim7 has no template and is counted as wrong for "exact").
//! Key: exact, or relative major/minor.
use analyze::chords::Quality;
use analyze::key::{Key, Mode};
use analyze::wav;
use std::path::PathBuf;

fn pc(s: &str) -> Option<u8> {
    let b = s.as_bytes();
    let base: i32 = match b.first()? {
        b'C' => 0,
        b'D' => 2,
        b'E' => 4,
        b'F' => 5,
        b'G' => 7,
        b'A' => 9,
        b'B' => 11,
        _ => return None,
    };
    let acc: i32 = s[1..].chars().map(|c| if c == '#' { 1 } else if c == 'b' { -1 } else { 0 }).sum();
    Some(((base + acc).rem_euclid(12)) as u8)
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let max: usize = args.get(1).and_then(|s| s.parse().ok()).unwrap_or(1000);
    let use_bt = args.iter().any(|a| a == "--bt");
    let home = std::env::var("HOME")?;
    let gs = PathBuf::from(home).join("Library/Application Support/superjam/testdata/guitarset");
    let mut files: Vec<_> = std::fs::read_dir(gs.join("truth"))?.filter_map(|e| e.ok()).map(|e| e.path()).collect();
    files.sort();
    #[cfg(feature = "beat-this")]
    let mut tr = if use_bt { analyze::beatthis::BeatThisTracker::load_default().ok() } else { None };
    #[cfg(not(feature = "beat-this"))]
    let mut tr: Option<analyze::Tracker> = None;
    let _ = use_bt;
    // [comp, solo]: (files, key exact, key relative)
    let mut key = [(0usize, 0usize, 0usize); 2];
    let (mut beats, mut root, mut majmin, mut exact) = (0usize, 0usize, 0usize, 0usize);
    let mut by_q: std::collections::BTreeMap<String, (usize, usize)> = Default::default();
    let mut n = 0;
    let t0 = std::time::Instant::now();
    for f in files.iter().take(max) {
        let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(f)?)?;
        let name = v["name"].as_str().unwrap().to_string();
        let set = if name.ends_with("comp") { 0 } else { 1 };
        let (x, sr) = wav::read_mono(&gs.join("audio").join(format!("{name}_mix.wav")))?;
        let a = analyze::analyze_full(&x, sr, &Default::default(), tr.as_mut());
        n += 1;
        // key
        let ks = v["key"].as_str().unwrap();
        let (t, m) = ks.split_once(':').unwrap();
        let tk = Key { tonic: pc(t).unwrap(), mode: if m.starts_with("min") { Mode::Minor } else { Mode::Major } };
        key[set].0 += 1;
        if a.key.key == tk {
            key[set].1 += 1;
        } else if a.key.key == tk.relative() {
            key[set].2 += 1;
        }
        if set != 0 {
            continue;
        }
        // chords per annotated beat
        let bt: Vec<f64> = v["beats"].as_array().unwrap().iter().map(|b| b.as_f64().unwrap()).collect();
        let ch: Vec<(f64, f64, String)> = v["chords"]
            .as_array()
            .unwrap()
            .iter()
            .map(|c| (c[0].as_f64().unwrap(), c[1].as_f64().unwrap(), c[2].as_str().unwrap().to_string()))
            .collect();
        for w in bt.windows(2) {
            let mid = 0.5 * (w[0] + w[1]);
            let Some(lab) = ch.iter().find(|c| mid >= c.0 && mid < c.1).map(|c| c.2.clone()) else { continue };
            let Some((r, q)) = lab.split_once(':') else { continue };
            let Some(tr_root) = pc(r) else { continue };
            let minorish = q.starts_with("min") || q.starts_with("hdim") || q.starts_with("dim");
            let tq = match q {
                "maj" => Some(Quality::Major),
                "min" => Some(Quality::Minor),
                "7" => Some(Quality::Dominant7),
                "maj7" => Some(Quality::Major7),
                "min7" => Some(Quality::Minor7),
                _ => None,
            };
            let det = a.chords.iter().find(|s| mid >= s.start && mid < s.end).and_then(|s| s.chord);
            beats += 1;
            let e = by_q.entry(q.to_string()).or_default();
            e.0 += 1;
            if let Some((dr, dq)) = det {
                if dr == tr_root {
                    root += 1;
                    let dminor = matches!(dq, Quality::Minor | Quality::Minor7);
                    if dminor == minorish || matches!(dq, Quality::Power) && false {
                        majmin += 1;
                    }
                    if Some(dq) == tq {
                        exact += 1;
                        e.1 += 1;
                    }
                }
            }
        }
    }
    let pct = |a: usize, b: usize| 100.0 * a as f64 / b.max(1) as f64;
    println!("GuitarSet harmony, {n} files, tracker {}, {:.1} s", tr.is_some(), t0.elapsed().as_secs_f64());
    println!("| set | files | key exact | exact or relative |");
    println!("|---|---|---|---|");
    for (i, s) in ["comp", "solo"].iter().enumerate() {
        let (c, e, r) = key[i];
        println!("| {s} | {c} | {:.1}% | {:.1}% |", pct(e, c), pct(e + r, c));
    }
    println!("chords (comp, {beats} beats): root {:.1}%, root+maj/min {:.1}%, exact {:.1}%", pct(root, beats), pct(majmin, beats), pct(exact, beats));
    for (q, (c, e)) in &by_q {
        println!("  {q}: {c} beats, exact {:.1}%", pct(*e, *c));
    }
    Ok(())
}
