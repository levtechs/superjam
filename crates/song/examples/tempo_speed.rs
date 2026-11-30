//! How long a tempo change takes before it can be heard: the song is rendered once (warm cache,
//! as in the window), then one section's tempo is changed in memory and the song rendered again,
//! then changed back. Reads the project folder only.
//!
//!   cargo run -p song --example tempo_speed -- "<project folder>" [section] [bpm]
//!
//! `SJ_TIMES=1` prints the render's own split.

use song::perform::perform;
use song::render::{StemCache, stems_cached};
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let dir = std::path::PathBuf::from(&a[0]);
    let mut song = song::store::load(&dir)?.ok_or_else(|| anyhow::anyhow!("no song in {}", dir.display()))?;
    song.fill_played_bpm();
    let sec = a.get(1).cloned().unwrap_or_else(|| song.sections.iter().find(|s| !s.takes.is_empty()).unwrap_or(&song.sections[0]).id.clone());
    let old = song.section(&sec).unwrap().tempo;
    let bpm: f64 = a.get(2).and_then(|x| x.parse().ok()).unwrap_or(old + 5.0);
    let rate = render::RATE;
    let mut cache = StemCache::default();
    let mut step = |song: &song::Song, what: &str| -> anyhow::Result<Vec<kit::Stem>> {
        let t = Instant::now();
        let perf = perform(song)?;
        let tp = t.elapsed().as_secs_f64();
        let st = stems_cached(song, &perf, rate, &mut cache)?;
        println!("{what}: perform {tp:.3} s, stems {:.3} s, total {:.3} s ({} pieces rendered)", t.elapsed().as_secs_f64() - tp, t.elapsed().as_secs_f64(), cache.renders);
        Ok(st)
    };
    // The stretch alone, on the first take's file (not cached: an odd ratio).
    if let Some(t) = song.sections.iter().flat_map(|s| &s.takes).next() {
        let p = dir.join(&t.file);
        let a = song::takes::audio_at(&p, 1.0)?;
        let r = song::takes::wav_rate(&p)?;
        let t0 = Instant::now();
        let out = song::stretch::stretch(&a, 1.0431, r);
        println!("stretching {} ({:.1} s of sound) alone: {:.3} s", t.file, a[0].len() as f64 / r, t0.elapsed().as_secs_f64());
        drop(out);
    }
    let first = step(&song, "first render")?;
    let takes = song.section(&sec).map(|s| s.takes.len()).unwrap_or(0);
    println!("section '{sec}' ({takes} takes): {old} -> {bpm} bpm");
    song.set_tempo(bpm, Some(&sec))?;
    step(&song, "after the change")?;
    song.set_tempo(old, Some(&sec))?;
    let back = step(&song, "changed back")?;
    let same = first.iter().zip(&back).all(|(x, y)| x.l == y.l && x.r == y.r);
    println!("back is bit-identical to the first render: {same}");
    Ok(())
}
