//! Renders one section of a song (played once, alone) to WAV files for listening and
//! measuring: the whole band summed, and the bass and guitar stems on their own.
//! Never plays sound.
//!
//!   cargo run --release -p song --example section_wav -- "<folder with song.json>" <section> <out dir>

use song::perform::perform;
use song::render::stems;

fn write(path: &std::path::Path, l: &[f32], r: &[f32]) -> anyhow::Result<()> {
    let spec = hound::WavSpec { channels: 2, sample_rate: render::RATE, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec)?;
    for (a, b) in l.iter().zip(r) {
        w.write_sample((a.clamp(-1.0, 1.0) * 32767.0) as i16)?;
        w.write_sample((b.clamp(-1.0, 1.0) * 32767.0) as i16)?;
    }
    w.finalize()?;
    Ok(())
}

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let dir = std::path::PathBuf::from(&a[1]);
    let sec = a.get(2).cloned().unwrap_or_else(|| "head".into());
    let out = std::path::PathBuf::from(a.get(3).cloned().unwrap_or_else(|| ".".into()));
    std::fs::create_dir_all(&out)?;
    let mut song = song::store::load(&dir)?.ok_or_else(|| anyhow::anyhow!("no song in {}", dir.display()))?;
    song.order = vec![sec.clone()];
    song.ending = "ring".into();
    let perf = perform(&song)?;
    let t = std::time::Instant::now();
    let st = stems(&song, &perf, render::RATE)?;
    eprintln!("'{sec}': {:.1} s rendered in {:.2} s", perf.total_s, t.elapsed().as_secs_f64());
    let n = st[0].l.len();
    let (mut l, mut r) = (vec![0.0f32; n], vec![0.0f32; n]);
    for s in &st {
        for i in 0..n {
            l[i] += s.l[i];
            r[i] += s.r[i];
        }
    }
    // A fixed gain, the same before and after, so the files compare.
    let g = 0.5;
    l.iter_mut().chain(r.iter_mut()).for_each(|v| *v *= g);
    write(&out.join(format!("{sec}-band.wav")), &l, &r)?;
    for (i, name) in render::sources::SOURCES.iter().enumerate() {
        if matches!(*name, "bass" | "guitar") && st[i].l.iter().any(|v| *v != 0.0) {
            let s = &st[i];
            let ll: Vec<f32> = s.l.iter().map(|v| v * 2.0 * g).collect();
            let rr: Vec<f32> = s.r.iter().map(|v| v * 2.0 * g).collect();
            write(&out.join(format!("{sec}-{name}.wav")), &ll, &rr)?;
        }
    }
    Ok(())
}
