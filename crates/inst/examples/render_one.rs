//! Renders one instrument alone to a WAV for measuring, without any playback.
//!
//! cargo run -p inst --example render_one -- <instrument> <line|chords|melody> <out.wav>

use inst::{Note, load};

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let name = a.get(1).map(String::as_str).unwrap_or("bass");
    let what = a.get(2).map(String::as_str).unwrap_or("line");
    let out = a.get(3).map(String::as_str).unwrap_or("out.wav");
    let rate = 48_000u32;
    let notes = pattern(what);
    let total = notes.iter().map(|n| n.start_s + n.dur_s).fold(0.0, f64::max) + 1.5;
    let i = load(name)?;
    let st = i.render(&notes, rate, total, 7);
    let spec = hound::WavSpec { channels: 2, sample_rate: rate, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(out, spec)?;
    for (l, r) in st.l.iter().zip(&st.r) {
        w.write_sample(*l)?;
        w.write_sample(*r)?;
    }
    w.finalize()?;
    eprintln!("{} ({}) {} notes -> {out}", i.name(), what, notes.len());
    Ok(())
}

fn pattern(what: &str) -> Vec<Note> {
    let q = 0.5; // 120 bpm quarter
    match what {
        // E1 to G2, quarters and eighths, the way a rock bass line moves.
        "line" => {
            let keys = [28u8, 28, 31, 33, 35, 36, 38, 40, 43, 40, 38, 35, 33, 31, 29, 28];
            keys.iter().enumerate().map(|(i, &k)| Note { start_s: i as f64 * q, dur_s: q * 0.9, key: k, vel: 90 + (i % 3) as u8 * 10 }).collect()
        }
        // Em7 Cmaj7 G D, two hits a bar, mid register.
        "chords" => {
            let ch: [&[u8]; 4] = [&[52, 55, 59, 62], &[48, 52, 55, 59], &[43, 55, 59, 62], &[50, 54, 57, 62]];
            let mut v = vec![];
            for b in 0..8 {
                for (beat, len) in [(0.0, 1.5), (2.0, 1.5)] {
                    for &k in ch[b % 4] {
                        v.push(Note { start_s: (b as f64 * 4.0 + beat) * q, dur_s: len * q, key: k, vel: 95 });
                    }
                }
            }
            v
        }
        // Single notes, each alone for 2 s then 0.6 s of silence, for measuring:
        // "notes" for a guitar (E2 to E5), "bassnotes" for a bass (E1 to G2).
        // A ":soft" suffix plays them at velocity 60 instead of 105.
        w if w.starts_with("notes") || w.starts_with("bassnotes") => {
            let keys: &[u8] = if w.starts_with("bass") { &[28, 33, 38, 43] } else { &[40, 45, 52, 57, 64, 69, 76] };
            let vel = if w.ends_with(":soft") { 60 } else { 105 };
            keys.iter().enumerate().map(|(i, &k)| Note { start_s: 0.1 + i as f64 * 2.6, dur_s: 2.0, key: k, vel }).collect()
        }
        // A melody around E4-E5.
        _ => {
            let keys = [64u8, 67, 69, 71, 74, 71, 69, 67, 64, 62, 64, 67, 71, 76, 74, 71];
            keys.iter().enumerate().map(|(i, &k)| Note { start_s: i as f64 * q, dur_s: q * 0.95, key: k, vel: 100 }).collect()
        }
    }
}
