//! Builds the groove index (forcing a rebuild with `--rebuild`), then loads it
//! from the cache, and prints timings and a summary.
use band::dataset::{default_cache_dir, default_groove_dir};
use band::index::Index;

fn main() -> anyhow::Result<()> {
    let dir = default_groove_dir();
    let cache = default_cache_dir();
    if std::env::args().any(|a| a == "--rebuild") {
        let _ = std::fs::remove_file(Index::cache_path(&cache));
    }
    let (ix, r) = Index::load_or_build(&dir, &cache)?;
    println!(
        "first load: from_cache={} {:.3}s files={} bars={} cache={} bytes skipped={}",
        r.from_cache, r.seconds, r.files, r.bars, r.cache_bytes, r.skipped.len()
    );
    for s in &r.skipped {
        println!("  skipped {s}");
    }
    let (_, r2) = Index::load_or_build(&dir, &cache)?;
    println!("second load: from_cache={} {:.3}s", r2.from_cache, r2.seconds);
    let mut by_style = std::collections::BTreeMap::new();
    for f in &ix.files {
        let e = by_style.entry(f.entry.style.clone()).or_insert((0, 0, 0usize, 0f32));
        if f.entry.fill { e.1 += 1 } else { e.0 += 1 }
        e.2 += f.bars.len();
        e.3 += f.swing;
    }
    println!("style beats fills bars mean_swing");
    for (s, (b, f, bars, sw)) in by_style {
        println!("{s} {b} {f} {bars} {:.2}", sw / (b + f) as f32);
    }
    let meters: std::collections::BTreeMap<String, usize> = ix.files.iter().fold(Default::default(), |mut m, f| {
        *m.entry(format!("{}/{} grid{}", f.meter.0, f.meter.1, f.grid)).or_default() += 1;
        m
    });
    println!("{meters:?}");
    Ok(())
}
