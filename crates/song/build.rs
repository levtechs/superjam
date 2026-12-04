//! Hashes the source of everything that decides how a track sounds, so that render pieces kept on disk stay valid
//! across rebuilds and installs that do not change the sound (see `track_render::disk::build`).

use std::path::{Path, PathBuf};

const ROOTS: [&str; 9] = ["src", "../kit/src", "../band/src", "../inst/src", "../inst/synths", "../render/src", "../pedal/src", "../sj/recipes", "../../Cargo.lock"];

fn files(p: &Path, out: &mut Vec<PathBuf>) {
    if p.is_file() {
        out.push(p.to_path_buf());
    } else if let Ok(rd) = std::fs::read_dir(p) {
        for e in rd.flatten() {
            files(&e.path(), out);
        }
    }
}

fn main() {
    let here = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    let mut all = Vec::new();
    for r in ROOTS {
        let p = here.join(r);
        println!("cargo:rerun-if-changed={}", p.display());
        files(&p, &mut all);
    }
    all.sort();
    // FNV-1a over each file's path (relative) and bytes: no dependencies, stable across machines and runs.
    let mut h: u64 = 0xcbf29ce484222325;
    let mut eat = |b: &[u8]| {
        for x in b {
            h ^= *x as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    };
    for f in &all {
        eat(f.strip_prefix(&here).unwrap_or(f).to_string_lossy().as_bytes());
        eat(&std::fs::read(f).unwrap_or_default());
    }
    println!("cargo:rustc-env=SJ_SOUND_SOURCE={h:016x}");
}
