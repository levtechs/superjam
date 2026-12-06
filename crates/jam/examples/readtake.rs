//! Keep a recording the way the window does and print what was read.
//! `cargo run -q -p jam --example readtake -- FILE [known_bpm|-] [--no-tighten] [--hint BPM,BPM]`
fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let file = &args[0];
    let known = args.get(1).and_then(|s| s.parse::<f64>().ok());
    let tighten = !args.iter().any(|a| a == "--no-tighten");
    let s = kit::sound_file::read(std::path::Path::new(file))?;
    let rate = s.rate;
    let mono: Vec<f32> = if s.channels == 1 { s.samples.clone() } else { s.samples.chunks(s.channels as usize).map(|c| c.iter().sum::<f32>() / c.len() as f32).collect() };
    let dir = std::env::temp_dir().join(format!("readtake-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("takes"))?;
    let hint_bpm: Vec<f64> = args.iter().position(|a| a == "--hint").and_then(|i| args.get(i + 1)).map(|v| v.split(',').filter_map(|x| x.parse().ok()).collect()).unwrap_or_default();
    let opts = jam::Options { known_bpm: known, tighten, hint_bpm, ..Default::default() };
    let t = jam::keep(&mono, rate, (0.0, mono.len() as f64 / rate as f64), &opts, &dir)?;
    println!("bpm {:.1}  bars {}  key {} ({:.0}%)  single_line {}", t.bpm, t.bars, t.key, t.key_sure * 100.0, t.single_line);
    println!("chords {}  (sure {:.2})", t.chords, t.chords_sure);
    let _ = std::fs::remove_dir_all(&dir);
    Ok(())
}
