//! How long each song takes to be ready after opening: the first render (nothing cached)
//! and again with a fresh in-memory cache; then with the pieces kept on disk (first open,
//! second open). Writes only `<project>/cache`, and deletes it afterwards.
//!
//!   cargo run --release -p song --example open_speed -- "<project folder>" ...
//!
//! `SJ_TIMES=1` prints every part's time.

use song::perform::perform;
use song::render::{StemCache, stems_cached, stems_cached_in};
use std::time::Instant;

fn main() -> anyhow::Result<()> {
    let rate = render::RATE;
    for arg in std::env::args().skip(1) {
        let dir = std::path::PathBuf::from(&arg);
        let song = song::store::load(&dir)?.ok_or_else(|| anyhow::anyhow!("no song in {}", dir.display()))?;
        let t = Instant::now();
        let perf = perform(&song)?;
        let t_perf = t.elapsed().as_secs_f64();
        let mut cache = StemCache::default();
        let t = Instant::now();
        let a = stems_cached(&song, &perf, rate, &mut cache)?;
        let first = t.elapsed().as_secs_f64();
        let mut cache2 = StemCache::default();
        let t = Instant::now();
        let p = perform(&song)?;
        let b = stems_cached(&song, &p, rate, &mut cache2)?;
        let second = t.elapsed().as_secs_f64();
        let mut diff: f32 = 0.0;
        for (x, y) in a.iter().zip(&b) {
            for (u, v) in x.l.iter().zip(&y.l).chain(x.r.iter().zip(&y.r)) {
                diff = diff.max((u - v).abs());
            }
        }
        println!(
            "'{}': {:.0} s long, perform {:.2} s, first render {:.2} s ({} pieces, {:.0} MB), again with a new cache {:.2} s ({} rendered), max diff {:.1e}",
            song.title,
            perf.total_s,
            t_perf,
            first,
            cache.renders,
            cache.bytes() as f64 / 1e6,
            second,
            cache2.renders,
            diff
        );
        // Kept on disk: opened the first time (renders and writes), then again (reads).
        let _ = std::fs::remove_dir_all(song::cache::project_dir(&dir).join("stems"));
        let mut c3 = StemCache::default();
        let t = Instant::now();
        let p = perform(&song)?;
        stems_cached_in(&song, &p, rate, &mut c3, Some(&dir))?;
        let open1 = t.elapsed().as_secs_f64();
        c3.flush();
        let write = t.elapsed().as_secs_f64() - open1;
        let disk_bytes: u64 = std::fs::read_dir(song::stem_disk::dir(&dir))?.flatten().filter_map(|e| e.metadata().ok()).map(|m| m.len()).sum();
        let mut c4 = StemCache::default();
        let t = Instant::now();
        let p = perform(&song)?;
        let d = stems_cached_in(&song, &p, rate, &mut c4, Some(&dir))?;
        let open2 = t.elapsed().as_secs_f64();
        let mut diff2: f32 = 0.0;
        for (x, y) in a.iter().zip(&d) {
            for (u, v) in x.l.iter().zip(&y.l).chain(x.r.iter().zip(&y.r)) {
                diff2 = diff2.max((u - v).abs());
            }
        }
        println!(
            "  on disk: first open {open1:.2} s (+{write:.2} s writing after), {:.0} MB on disk; second open {open2:.2} s ({} from disk, {} rendered), max diff {diff2:.1e}",
            disk_bytes as f64 / 1e6,
            c4.from_disk,
            c4.renders
        );
        let _ = std::fs::remove_dir_all(song::cache::project_dir(&dir).join("stems"));
        // One part's tempo changed (as from the part tab), with the cache warm.
        let mut changed = song.clone();
        let id = changed.order[changed.order.len() / 2].clone();
        let sec = changed.sections.iter_mut().find(|s| s.id == id).unwrap();
        sec.tempo += 6.0;
        let t = Instant::now();
        let p = perform(&changed)?;
        let t_p = t.elapsed().as_secs_f64();
        stems_cached(&changed, &p, rate, &mut cache2)?;
        let mut what: Vec<String> = cache2.last_rendered.iter().map(|(i, w)| format!("{i}:{w}")).collect();
        what.truncate(12);
        println!("  tempo of '{id}' +6: {:.2} s (perform {t_p:.2} s), {} pieces rendered: {}", t.elapsed().as_secs_f64(), cache2.last_rendered.len(), what.join(" "));
    }
    Ok(())
}
