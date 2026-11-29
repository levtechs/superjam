use analyze::*;
fn main() -> anyhow::Result<()> {
    let p = std::env::args().nth(1).unwrap();
    let (x, sr) = wav::read_mono(std::path::Path::new(&p))?;
    let ch = chroma::chroma(&x, sr);
    let t = ch.total();
    let m = t.iter().cloned().fold(0.0f32, f32::max);
    for k in 0..12 { println!("{:3} {:5.2} {}", dsp::NOTE_NAMES[k], t[k] / m, "#".repeat((40.0 * t[k] / m) as usize)); }
    let a = analyze(&x, sr, &AnalyzeOptions::default());
    for c in a.chords.iter() { print!("{}@{:.2} ", c.label, c.start); }
    println!();
    Ok(())
}
