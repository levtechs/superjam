//! The human-feel check: real grooves from the held-out test split are
//! flattened, then re-humanized (and, as a baseline, given naive random
//! jitter), and every version is compared with the original by numbers.
//! With `--render N`, also renders N trios (original, flat, re-humanized) to WAV
//! for a blind listening test, with the answer key kept in a separate folder.
use band::dataset::{default_cache_dir, default_groove_dir, default_kit_root, default_testdata_dir};
use band::feel::{Controls, FeelModel};
use band::index::Index;
use band::pattern::{Pattern, flatten};
use band::rng::{Rng, mix};
use band::stats::{Errors, compare, groove_stats};
use std::collections::BTreeMap;

fn seed_of(s: &str) -> u64 {
    s.bytes().fold(0xC0FFEE, |h, b| mix(h, b as u64))
}

#[derive(Default, Clone, serde::Serialize)]
struct Sum {
    n: f64,
    e: Errors,
}

impl Sum {
    fn add(&mut self, e: &Errors) {
        self.n += 1.0;
        self.e.sd_ms += e.sd_ms;
        self.e.lean_ms += e.lean_ms;
        self.e.r1 += e.r1;
        self.e.bar_drift_ms += e.bar_drift_ms;
        self.e.cross += e.cross;
        self.e.vel_profile += e.vel_profile;
        self.e.vel_sd += e.vel_sd;
        self.e.off_profile_ms += e.off_profile_ms;
    }
    fn mean(&self) -> Errors {
        let n = self.n.max(1.0);
        let e = &self.e;
        Errors {
            sd_ms: e.sd_ms / n,
            lean_ms: e.lean_ms / n,
            r1: e.r1 / n,
            bar_drift_ms: e.bar_drift_ms / n,
            cross: e.cross / n,
            vel_profile: e.vel_profile / n,
            vel_sd: e.vel_sd / n,
            off_profile_ms: e.off_profile_ms / n,
        }
    }
}

fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let render: usize = args.iter().position(|a| a == "--render").and_then(|i| args.get(i + 1)?.parse().ok()).unwrap_or(0);
    let split = args.iter().position(|a| a == "--split").and_then(|i| args.get(i + 1).cloned()).unwrap_or("test".into());
    let (ix, _) = Index::load_or_build(&default_groove_dir(), &default_cache_dir())?;
    let model = FeelModel::builtin();
    println!("model: {}", model.fitted_on);
    let c = Controls::default();
    let mut sums: BTreeMap<&str, Sum> = BTreeMap::new();
    let mut raw: BTreeMap<&str, BTreeMap<String, (f64, f64)>> = BTreeMap::new();
    let mut per_style: BTreeMap<String, (Sum, Sum, Sum)> = BTreeMap::new();
    let mut used = Vec::new();
    for f in ix.files.iter().filter(|f| f.entry.split == split && !f.entry.fill && f.bars.len() >= 8) {
        let orig = ix.load_pattern(f)?;
        let seed = seed_of(&f.entry.id);
        let flat = flatten(&orig);
        let hum = model.humanize(&flat, &f.entry.full_style, &c, seed);
        let jit = model.jitter(&flat, &f.entry.full_style, seed);
        let g = flat.grid;
        let so = groove_stats(&orig, g);
        let versions = [("flat", &flat), ("jitter", &jit), ("humanized", &hum)];
        let mut errs = Vec::new();
        for (name, p) in versions {
            let s = groove_stats(p, g);
            let e = compare(&so, &s);
            sums.entry(name).or_default().add(&e);
            errs.push(e);
            let r = raw.entry(name).or_default();
            for (inst, st) in &s.insts {
                if st.n >= 16 {
                    let v = r.entry(format!("{inst} r1")).or_default();
                    v.0 += st.r1;
                    v.1 += 1.0;
                    let v = r.entry(format!("{inst} sd_ms")).or_default();
                    v.0 += st.sd_ms;
                    v.1 += 1.0;
                }
            }
            if let Some((cv, _)) = s.cross.get("kick-hat") {
                let v = r.entry("kick-hat cross".into()).or_default();
                v.0 += cv;
                v.1 += 1.0;
            }
        }
        let r = raw.entry("original").or_default();
        for (inst, st) in &so.insts {
            if st.n >= 16 {
                let v = r.entry(format!("{inst} r1")).or_default();
                v.0 += st.r1;
                v.1 += 1.0;
                let v = r.entry(format!("{inst} sd_ms")).or_default();
                v.0 += st.sd_ms;
                v.1 += 1.0;
            }
        }
        if let Some((cv, _)) = so.cross.get("kick-hat") {
            let v = r.entry("kick-hat cross".into()).or_default();
            v.0 += cv;
            v.1 += 1.0;
        }
        let ps = per_style.entry(f.entry.style.clone()).or_default();
        ps.0.add(&errs[0]);
        ps.1.add(&errs[1]);
        ps.2.add(&errs[2]);
        used.push(f);
    }
    println!("\n{} held-out beat grooves ({} split, >= 8 bars)\n", used.len(), split);
    println!("| mean abs error vs original | flat | jitter | humanized | humanized vs flat |");
    println!("|---|---|---|---|---|");
    let m: BTreeMap<&str, Errors> = sums.iter().map(|(k, v)| (*k, v.mean())).collect();
    let rows: [(&str, fn(&Errors) -> f64); 8] = [
        ("offset spread per instrument (ms)", |e| e.sd_ms),
        ("offset by position in bar (ms)", |e| e.off_profile_ms),
        ("lean per instrument (ms)", |e| e.lean_ms),
        ("drift: lag-1 residual correlation", |e| e.r1),
        ("drift: bar-to-bar wander (ms)", |e| e.bar_drift_ms),
        ("cross-limb residual correlation", |e| e.cross),
        ("loudness by position (velocity)", |e| e.vel_profile),
        ("loudness spread per instrument (velocity)", |e| e.vel_sd),
    ];
    for (name, f) in rows {
        let (a, b, h) = (f(&m["flat"]), f(&m["jitter"]), f(&m["humanized"]));
        let better = if a > 0.0 { format!("{:.0}% lower", 100.0 * (1.0 - h / a)) } else { "-".into() };
        println!("| {name} | {a:.3} | {b:.3} | {h:.3} | {better} |");
    }
    println!("\n| mean statistic | original | flat | jitter | humanized |\n|---|---|---|---|---|");
    let keys: Vec<String> = raw["original"].keys().cloned().collect();
    for k in keys {
        let get = |v: &str| raw.get(v).and_then(|r| r.get(&k)).map(|(s, n)| s / n).unwrap_or(0.0);
        println!("| {k} | {:.3} | {:.3} | {:.3} | {:.3} |", get("original"), get("flat"), get("jitter"), get("humanized"));
    }
    println!("\n| style | n | timing-spread err flat / hum | position-offset err flat / hum | loudness-profile err flat / hum | drift r1 err flat / hum |\n|---|---|---|---|---|---|");
    for (s, (a, _b, h)) in &per_style {
        let (a, h) = (a.mean(), h.mean());
        println!(
            "| {s} | {} | {:.1} / {:.1} | {:.1} / {:.1} | {:.1} / {:.1} | {:.2} / {:.2} |",
            per_style[s].0.n, a.sd_ms, h.sd_ms, a.off_profile_ms, h.off_profile_ms, a.vel_profile, h.vel_profile, a.r1, h.r1
        );
    }

    if render > 0 {
        render_trios(&ix, &model, &used, render)?;
    }
    Ok(())
}

fn render_trios(ix: &Index, model: &FeelModel, used: &[&band::FileInfo], count: usize) -> anyhow::Result<()> {
    let kit = kit::Kit::naked_drums(&default_kit_root())?;
    let out = default_testdata_dir();
    let listen = out.join("listen");
    let answers = out.join("answers");
    let _ = std::fs::remove_dir_all(&listen);
    std::fs::create_dir_all(&listen)?;
    std::fs::create_dir_all(&answers)?;
    // One groove per style first, so the set is varied.
    let mut picks: Vec<&band::FileInfo> = Vec::new();
    let mut styles = std::collections::HashSet::new();
    for f in used {
        if f.meter == (4, 4) && styles.insert(f.entry.style.clone()) {
            picks.push(f);
        }
    }
    for f in used {
        if picks.len() >= count {
            break;
        }
        if !picks.iter().any(|p| p.entry.id == f.entry.id) && f.meter == (4, 4) {
            picks.push(f);
        }
    }
    picks.truncate(count);
    let mut rng = Rng::new(20261129);
    let mut key = Vec::new();
    for (n, f) in picks.iter().enumerate() {
        let full = ix.load_pattern(f)?;
        let start = (f.loop_start + 2).min(full.bars().saturating_sub(4));
        let orig = full.slice_bars(start, 4);
        let flat = flatten(&orig);
        let hum = model.humanize(&flat, &f.entry.full_style, &Controls::default(), seed_of(&f.entry.id));
        let mut versions: Vec<(&str, &Pattern)> = vec![("original", &orig), ("flat", &flat), ("humanized", &hum)];
        for i in (1..versions.len()).rev() {
            versions.swap(i, rng.below(i + 1));
        }
        let mixes: Vec<(Vec<f32>, Vec<f32>)> = versions
            .iter()
            .map(|(_, p)| {
                let stems = kit.render_loop(&p.to_kit_hits(), p.bpm, p.beats, 7).unwrap();
                let len = stems.values().next().map(|s| s.l.len()).unwrap_or(0);
                let (mut l, mut r) = (vec![0f32; len], vec![0f32; len]);
                for s in stems.values() {
                    for i in 0..len {
                        l[i] += s.l[i];
                        r[i] += s.r[i];
                    }
                }
                (l, r)
            })
            .collect();
        // Same gain for the three so loudness does not give the answer away.
        let peak = mixes.iter().flat_map(|(l, r)| l.iter().chain(r.iter())).fold(0f32, |m, x| m.max(x.abs()));
        let gain = if peak > 0.0 { 0.9 / peak } else { 1.0 };
        let dir = listen.join(format!("trio{:02}", n + 1));
        std::fs::create_dir_all(&dir)?;
        let mut entry = serde_json::Map::new();
        entry.insert("trio".into(), format!("trio{:02}", n + 1).into());
        entry.insert("groove".into(), f.entry.id.clone().into());
        entry.insert("style".into(), f.entry.full_style.clone().into());
        entry.insert("bpm".into(), f.bpm.round().into());
        entry.insert("bars".into(), format!("{}..{}", start, start + 4).into());
        for (k, ((label, _), (l, r))) in versions.iter().zip(&mixes).enumerate() {
            let letter = ["A", "B", "C"][k];
            let spec = hound::WavSpec { channels: 2, sample_rate: 44100, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
            let mut w = hound::WavWriter::create(dir.join(format!("{letter}.wav")), spec)?;
            for i in 0..l.len() {
                w.write_sample(((l[i] * gain).clamp(-1.0, 1.0) * 8388607.0) as i32)?;
                w.write_sample(((r[i] * gain).clamp(-1.0, 1.0) * 8388607.0) as i32)?;
            }
            w.finalize()?;
            entry.insert(letter.into(), (*label).into());
        }
        println!("rendered trio{:02}: {} {} bpm", n + 1, f.entry.full_style, f.bpm.round());
        key.push(serde_json::Value::Object(entry));
    }
    std::fs::write(answers.join("key.json"), serde_json::to_string_pretty(&key)?)?;
    std::fs::write(
        listen.join("README.txt"),
        "Each trio folder has A, B and C: the same 4 bars played by a real drummer, by a step sequencer, and re-humanized by code, in a shuffled order.\nFor each trio, write down which one you think is the sequencer and which is the real drummer. The answers are in ../answers/key.json (do not open it first).\n",
    )?;
    println!("wrote {} trios to {} (key in {})", picks.len(), listen.display(), answers.display());
    Ok(())
}
