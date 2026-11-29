//! Renders a groove through the kit and writes one WAV per bus plus the sum.
use kit::groove::load_gmd;
use kit::player::Kit;
use std::path::PathBuf;

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let home = std::env::var("HOME")?;
    let root = PathBuf::from(&home).join("Library/Application Support/superjam/kits/naked-drums/Wilkinson Audio/Naked Drums");
    let midi = PathBuf::from(&a[1]);
    let out = PathBuf::from(&a[2]);
    let start: u32 = a.get(3).map(|s| s.parse().unwrap()).unwrap_or(0);
    let bars: u32 = a.get(4).map(|s| s.parse().unwrap()).unwrap_or(4);
    std::fs::create_dir_all(&out)?;
    let t = std::time::Instant::now();
    let kit = Kit::naked_drums(&root)?;
    println!("kit loaded in {:.2}s, buses {:?}", t.elapsed().as_secs_f32(), kit.buses());
    let g = load_gmd(&midi, start, bars)?;
    println!("groove: {} hits, {} bpm, {} beats", g.hits.len(), g.bpm, g.beats);
    let t = std::time::Instant::now();
    let stems = kit.render_loop(&g.hits, g.bpm, g.beats, 1)?;
    println!("rendered in {:.2}s", t.elapsed().as_secs_f32());
    let spec = hound::WavSpec { channels: 2, sample_rate: 44100, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
    let mut sum: Option<(Vec<f32>, Vec<f32>)> = None;
    for (name, s) in &stems {
        let peak = s.l.iter().chain(s.r.iter()).fold(0f32, |m, x| m.max(x.abs()));
        println!("  {name}: {} frames, peak {:.3}", s.l.len(), peak);
        let mut w = hound::WavWriter::create(out.join(format!("{name}.wav")), spec)?;
        for i in 0..s.l.len() {
            w.write_sample((s.l[i].clamp(-1.0, 1.0) * 8388607.0) as i32)?;
            w.write_sample((s.r[i].clamp(-1.0, 1.0) * 8388607.0) as i32)?;
        }
        w.finalize()?;
        let e = sum.get_or_insert_with(|| (vec![0.0; s.l.len()], vec![0.0; s.l.len()]));
        for i in 0..s.l.len() {
            e.0[i] += s.l[i];
            e.1[i] += s.r[i];
        }
    }
    if let Some((l, r)) = sum {
        let peak = l.iter().chain(r.iter()).fold(0f32, |m, x| m.max(x.abs()));
        println!("  sum peak {:.3}", peak);
        let g = if peak > 0.95 { 0.95 / peak } else { 1.0 };
        let mut w = hound::WavWriter::create(out.join("drums.wav"), spec)?;
        for i in 0..l.len() {
            w.write_sample((l[i] * g * 8388607.0) as i32)?;
            w.write_sample((r[i] * g * 8388607.0) as i32)?;
        }
        w.finalize()?;
    }
    Ok(())
}
