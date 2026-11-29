//! Fits the feel model on the dataset's train split and writes it to
//! `crates/band/data/feel-model.json` (the built-in model) and the cache dir.
use band::dataset::{default_cache_dir, default_groove_dir};
use band::feel::FeelModel;
use band::index::Index;
use band::pattern::INSTS;

fn main() -> anyhow::Result<()> {
    let (ix, _) = Index::load_or_build(&default_groove_dir(), &default_cache_dir())?;
    let t = std::time::Instant::now();
    let mut takes = Vec::new();
    for f in ix.files.iter().filter(|f| f.entry.split == "train") {
        takes.push((f.entry.full_style.clone(), ix.load_pattern(f)?));
    }
    let model = FeelModel::fit(takes.iter().map(|(s, p)| (s.as_str(), p)), 3000, "Groove MIDI Dataset train split (897 files)");
    println!("fitted {} takes in {:.2}s, {} styles", takes.len(), t.elapsed().as_secs_f64(), model.styles.len());
    let json = serde_json::to_string(&model)?;
    let here = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("data/feel-model.json");
    std::fs::write(&here, &json)?;
    std::fs::write(default_cache_dir().join("feel-model.json"), &json)?;
    println!("wrote {} ({} bytes)", here.display(), json.len());
    for (name, s) in &model.styles {
        println!("\n== {name}: {} takes {} hits phi/beat {:.3} vel_phi {:.3} fill_slope {:.2}", s.grooves, s.hits, s.phi, s.vel_phi, s.fill_slope);
        if !(name == "all" || name == "rock" || name == "jazz" || name == "funk") {
            continue;
        }
        for i in INSTS {
            let f = &s.insts[i.idx()];
            if f.n < 500 {
                continue;
            }
            println!(
                "  {:6} n {:6} lean {:+5.1}ms (sd {:4.1}) resid sd {:4.1}ms  a {:.2} b {:.2} k {:.2} g {:.2}  vel {:5.1} sd {:4.1} smooth {:.2}",
                i.name(), f.n, f.lean_ms, f.lean_sd_ms, f.sd_ms, f.alpha, f.beta, f.kappa, f.gamma, f.vel_mean, f.vel_sd, f.vel_smooth
            );
            let rho: Vec<String> = f.rho.iter().map(|(d, r)| format!("{d:.2}b:{r:.2}")).collect();
            println!("         rho {}", rho.join(" "));
            let cross: Vec<String> = INSTS.iter().filter(|j| **j != i).map(|j| format!("{}:{:.2}", j.name(), f.cross[j.idx()])).collect();
            println!("         cross {}", cross.join(" "));
            let devs: Vec<String> = f.g4.bar.iter().map(|c| format!("{:+.0}", c.dev * 1000.0)).collect();
            let vels: Vec<String> = f.g4.bar.iter().map(|c| format!("{:.0}", c.vel)).collect();
            println!("         dev(mbeat) {}\n         vel {}", devs.join(" "), vels.join(" "));
        }
    }
    Ok(())
}
