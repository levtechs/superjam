//! Key-estimation variants on the simulated set (reads files written by eval_sim).
use analyze::*;
fn main() -> anyhow::Result<()> {
    let dir = std::path::PathBuf::from(std::env::var("HOME")?).join("Library/Application Support/superjam/testdata/sim");
    let mut files: Vec<_> = std::fs::read_dir(&dir)?.filter_map(|e| e.ok()).map(|e| e.path()).filter(|p| p.extension().map(|e| e == "wav").unwrap_or(false)).collect();
    files.sort();
    let variants = [(false, 0.0), (true, 0.0), (false, 0.35), (true, 0.35), (false, 1.0), (true, 1.0), (false, 2.0), (false, 5.0)];
    let mut ok = vec![0; variants.len()];
    let mut n = 0;
    for f in &files {
        let truth: sim::Truth = serde_json::from_str(&std::fs::read_to_string(f.with_extension("json"))?)?;
        let (x, sr) = wav::read_mono(f)?;
        let a = analyze(&x, sr, &AnalyzeOptions::default());
        let ch = chroma::chroma(&x, sr);
        n += 1;
        let mut line = format!("{:50} {:10}", f.file_stem().unwrap().to_string_lossy(), truth.key.name());
        for (i, &(h, w)) in variants.iter().enumerate() {
            let k = key::estimate_with(&ch.total(), &a.chords, &key::KeyParams { harmonics: h, chord_weight: w });
            if k.key == truth.key { ok[i] += 1; }
            line += &format!(" {:9}", k.key.name());
        }
        println!("{line}");
    }
    for (i, v) in variants.iter().enumerate() { println!("{v:?}: {}/{n}", ok[i]); }
    Ok(())
}
