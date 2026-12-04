//! Tempo evaluation (and parameter sweep) on three sets: the simulated set (written by eval_sim),
//! the owner's labelled takes and GuitarSet comp/solo excerpts (first 16 s).
//!
//! cargo run --release -p analyze --example eval_tempo -- [sweep] [--no-bt] [--gs N]

use analyze::*;
use analyze::tempo::TempoParams;
use std::path::PathBuf;

fn testdata() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap()).join("Library/Application Support/superjam/testdata")
}

/// Owner takes whose project tempo is known (see docs/test-b-results.md for how they were chosen).
pub const OWNER: &[(&str, f64)] = &[
    ("jam-3.media/track-1-take-1.wav", 140.0),
    ("jam-3.media/track-1-take-4.wav", 140.0),
    ("jam-3.media/track-1-take-5.wav", 140.0),
    ("jam-5.media/track-1-take-1.wav", 120.0),
    ("jam-5.media/track-2-take-1.wav", 120.0),
    ("jam-7.media/track-1-take-1.wav", 92.0),
    ("jam-7.media/track-1-take-2.wav", 92.0),
    ("jam-7.media/track-1-take-3.wav", 92.0),
    ("jam-7.media/track-2-take-1.wav", 92.0),
    ("rocky-groove.media/track-1-take-1.wav", 116.0),
    ("rocky-groove.media/track-2-take-1.wav", 116.0),
];

struct Item {
    set: &'static str,
    name: String,
    bpm: f64,
    x: Vec<f32>,
    sr: u32,
}

fn ok(e: f64, t: f64) -> bool {
    (e / t - 1.0).abs() <= 0.02
}

fn load(gs_count: usize) -> anyhow::Result<Vec<Item>> {
    let mut items = vec![];
    let sim = testdata().join("sim");
    let mut files: Vec<_> = std::fs::read_dir(&sim)?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "wav")).collect();
    files.sort();
    for f in files {
        let t: sim::Truth = serde_json::from_str(&std::fs::read_to_string(f.with_extension("json"))?)?;
        let (x, sr) = wav::read_mono(&f)?;
        items.push(Item { set: "sim", name: f.file_stem().unwrap().to_string_lossy().into(), bpm: t.played_bpm, x, sr });
    }
    for (p, bpm) in OWNER {
        let path = PathBuf::from("/Users/lev/Library/Application Support/superjam/recordings/lupe-takes").join(p);
        let (x, sr) = wav::read_mono(&path)?;
        items.push(Item { set: "owner", name: p.to_string(), bpm: *bpm, x, sr });
    }
    let gs = testdata().join("guitarset");
    if gs.join("truth").exists() && gs_count > 0 {
        let mut files: Vec<_> = std::fs::read_dir(gs.join("truth"))?.filter_map(|e| e.ok()).map(|e| e.path()).collect();
        files.sort();
        // spread over players and styles: every k-th file
        let comp: Vec<_> = files.iter().filter(|f| f.to_string_lossy().ends_with("comp.json")).cloned().collect();
        let solo: Vec<_> = files.iter().filter(|f| f.to_string_lossy().ends_with("solo.json")).cloned().collect();
        let step = (comp.len() * 2 / gs_count).max(1);
        let pick: Vec<_> = comp.iter().step_by(step).take(gs_count / 2).chain(solo.iter().step_by(step).take(gs_count / 2)).collect();
        for f in pick {
            let v: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(f)?)?;
            let name = v["name"].as_str().unwrap().to_string();
            let (x, sr) = wav::read_mono(&gs.join("audio").join(format!("{name}_mix.wav")))?;
            let x = x[..(16 * sr as usize).min(x.len())].to_vec();
            let set = if name.ends_with("comp") { "gs-comp" } else { "gs-solo" };
            items.push(Item { set, name, bpm: v["bpm"].as_f64().unwrap(), x, sr });
        }
    }
    Ok(items)
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let sweep = args.iter().any(|a| a == "sweep");
    let no_bt = args.iter().any(|a| a == "--no-bt");
    let verbose = args.iter().any(|a| a == "-v");
    let gs_count = args.iter().position(|a| a == "--gs").and_then(|i| args.get(i + 1)).and_then(|s| s.parse().ok()).unwrap_or(60);
    let items = load(gs_count)?;
    let sets = ["sim", "owner", "gs-comp", "gs-solo"];
    let novs: Vec<_> = items.iter().map(|it| onset::novelty(&it.x, it.sr, &onset::OnsetParams::guitar())).collect();

    let mut params = vec![("default".to_string(), TempoParams::default())];
    if sweep {
        for &pb in &[100.0, 110.0, 120.0] {
            for &po in &[0.5, 0.7, 1.0] {
                for &d in &[0.5, 1.0, 2.0] {
                    params.push((format!("prior {pb} oct {po} decay {d}"), TempoParams { prior_bpm: pb, prior_octaves: po, multiples_decay: d, ..Default::default() }));
                }
            }
        }
    }
    for (label, p) in &params {
        let mut line = format!("{label:32}");
        let mut total = 0usize;
        for set in sets {
            let (mut n, mut k, mut top3) = (0, 0, 0);
            for (it, nov) in items.iter().zip(&novs) {
                if it.set != set {
                    continue;
                }
                let (c, _) = tempo::estimate(nov, p);
                n += 1;
                let good = c.first().is_some_and(|c| ok(c.bpm, it.bpm));
                if good {
                    k += 1;
                }
                if c.iter().take(3).any(|c| ok(c.bpm, it.bpm)) {
                    top3 += 1;
                }
                if verbose && !sweep {
                    println!("{set:8} {:50} true {:6.1} got {}", it.name, it.bpm, c.iter().take(3).map(|c| format!("{:.1}({:.2})", c.bpm, c.score)).collect::<Vec<_>>().join(" "));
                }
            }
            if n > 0 {
                line += &format!(" | {set} {k}/{n} top3 {top3}");
                total += k;
            }
        }
        println!("{line} | total {total}");
    }

    #[cfg(feature = "beat-this")]
    if !no_bt {
        let mut bt = beatthis::BeatThisTracker::load_default()?;
        let mut line = "beat-this (median IBI fit)".to_string();
        let mut line2 = "auto (combine)".to_string();
        let p = TempoParams::default();
        for set in sets {
            let (mut n, mut k, mut hd, mut ka, mut top3a) = (0, 0, 0, 0, 0);
            for (it, nov) in items.iter().zip(&novs).filter(|(it, _)| it.set == set) {
                n += 1;
                let r = bt.track(&it.x, it.sr)?;
                let bpm = tempo::bpm_from_beats(&r.beats.iter().map(|&b| b as f64).collect::<Vec<_>>()).unwrap_or(0.0);
                if ok(bpm, it.bpm) {
                    k += 1;
                } else if ok(bpm * 2.0, it.bpm) || ok(bpm / 2.0, it.bpm) {
                    hd += 1;
                }
                let (c, _) = tempo::estimate(nov, &p);
                let comb = tempo::combine(&c, Some(bpm));
                if ok(comb[0].bpm, it.bpm) {
                    ka += 1;
                }
                if comb.iter().take(3).any(|c| ok(c.bpm, it.bpm)) {
                    top3a += 1;
                }
                if verbose {
                    println!("bt {set:8} {:50} true {:6.1} bt {bpm:.1} auto {:.1}", it.name, it.bpm, comb[0].bpm);
                }
            }
            if n > 0 {
                line += &format!(" | {set} {k}/{n} half/double {hd}");
                line2 += &format!(" | {set} {ka}/{n} top3 {top3a}");
            }
        }
        println!("{line}");
        println!("{line2}");
    }
    Ok(())
}
