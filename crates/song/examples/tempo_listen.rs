//! Listening files for the tempo change: a real take and synthetic plucks, each as recorded and
//! stretched to other tempos (pitch kept). Writes short 16-bit WAVs to the folder given.
//!
//!   cargo run -p song --example tempo_listen -- <take.wav> <played bpm> <out folder>

use std::path::Path;

fn write(p: &Path, ch: &[Vec<f32>], rate: u32, secs: f64) -> anyhow::Result<()> {
    let n = ((secs * rate as f64) as usize).min(ch[0].len());
    let spec = hound::WavSpec { channels: 2, sample_rate: rate, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(p, spec)?;
    for i in 0..n {
        for c in 0..2 {
            let v = ch[c.min(ch.len() - 1)][i];
            w.write_sample((v.clamp(-1.0, 1.0) * 32767.0).round() as i16)?;
        }
    }
    w.finalize()?;
    println!("wrote {}", p.display());
    Ok(())
}

fn plucks(bpm: f64, beats: usize, rate: f64) -> Vec<Vec<f32>> {
    let beat = 60.0 / bpm;
    let n = ((beats as f64 + 1.0) * beat * rate) as usize;
    let notes = [196.0, 246.94, 293.66, 392.0];
    let mut l = vec![0f32; n];
    for b in 0..beats {
        let f = notes[b % 4];
        let at = (b as f64 * beat * rate) as usize;
        for i in 0..((1.5 * rate) as usize).min(n - at) {
            let t = i as f64 / rate;
            let env = (-t * 4.0).exp() * (1.0 - (-t * 2000.0).exp());
            let v: f64 = (1..6).map(|h| (std::f64::consts::TAU * f * h as f64 * t).sin() / (h * h) as f64).sum();
            l[at + i] += (0.3 * env * v) as f32;
        }
    }
    vec![l.clone(), l]
}

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let (take, played, out) = (Path::new(&a[0]), a[1].parse::<f64>()?, Path::new(&a[2]));
    std::fs::create_dir_all(out)?;
    let rate = song::takes::wav_rate(take)?;
    let orig = song::takes::audio_at(take, 1.0)?;
    let secs = 10.0;
    write(&out.join(format!("take-{played:.0}bpm-as-recorded.wav")), &orig, rate as u32, secs)?;
    for bpm in [played - 16.0, played + 5.0, played + 20.0] {
        let s = song::stretch::stretch(&orig, played / bpm, rate);
        write(&out.join(format!("take-{bpm:.0}bpm-stretched.wav")), &s, rate as u32, secs * played / bpm)?;
    }
    let r = 44100.0;
    let p = plucks(120.0, 16, r);
    write(&out.join("plucks-120bpm-as-made.wav"), &p, 44100, 9.0)?;
    for bpm in [90.0, 140.0] {
        write(&out.join(format!("plucks-{bpm:.0}bpm-stretched.wav")), &song::stretch::stretch(&p, 120.0 / bpm, r), 44100, 9.0 * 120.0 / bpm)?;
        write(&out.join(format!("plucks-{bpm:.0}bpm-made-at-that-tempo.wav")), &plucks(bpm, 16, r), 44100, 9.0 * 120.0 / bpm)?;
    }
    Ok(())
}
