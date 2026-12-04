//! Dumps the re-ranking features of every tempo reading in the candidate pool, as CSV, for tuning
//! `tempo::rerank` (see docs/test-b-results.md, "Tempo reading, second pass").
//!
//! cargo run --release -p analyze --example tempo_dump > pool.csv

use analyze::*;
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
    let mut items = load(60)?;
    // held-out simulated set (other seed) and a swung set, rendered in memory only
    for (name, score, timing) in sim::dataset(2, 60) {
        let (x, t) = sim::render(&score, &timing, 48000, 0.5);
        items.push(Item { set: "sim-h", name, bpm: t.played_bpm, x, sr: 48000 });
    }
    for (name, score, timing) in sim::dataset(3, 48) {
        if !(score.style == "StrumEighths" || score.style == "PowerRiff" || score.style == "Arpeggio" || score.style == "SingleLine") {
            continue;
        }
        let (x, t) = sim::render(&sim::swing(score), &timing, 48000, 0.5);
        items.push(Item { set: "swing", name, bpm: t.played_bpm, x, sr: 48000 });
    }
    let p = tempo::TempoParams::default();
    println!("set,name,truth,bpm,acf,on,half,quarter,third,cover,prior,rel,t1,t2,bar");
    for it in &items {
        let nov = onset::novelty(&it.x, it.sr, &onset::OnsetParams::guitar());
        for f in tempo::pool(&nov, &p) {
            println!("{},{},{},{:.3},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.4},{:.3},{:.4},{:.4},{:.4}", it.set, it.name.replace(',', "_"), it.bpm, f.bpm, f.acf, f.on, f.half, f.quarter, f.third, f.cover, tempo::prior(f.bpm, &p), f.bar4, f.third1, f.third2, f.bar);
        }
    }
    Ok(())
}
