//! The finished mix of a whole song, saved in the project's cache folder after each whole-song render, so that a
//! song opened again plays at once while its tracks are made.
//!
//! A saved mix is keyed by everything that changes the sound: the song's version, the files its tracks read
//! (`track_render::inputs_stamp`), and the mixer setup (levels, mutes, solos, pans, the blocks and their settings).
//! The window's mix and `render_song`'s mix are made in slightly different ways (the window keeps the band's
//! pieces between renders), so each has its own kind and they never claim the same key.
//!
//! Stored as 16-bit samples (`MIX1`, rate, frames, then left and right interleaved): a 5-minute song is about
//! 56 MB. Each kind keeps its newest few files per project; the cache cap (`cache::CAP`) covers the rest.

use anyhow::{Context, Result, bail};
use kit::Stem;
use render::mix::Setup;
use std::hash::{Hash, Hasher};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

/// Who made a saved mix.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// The window's whole-song sound.
    Window,
    /// `render_song` / `export_song_wav`.
    Song,
}

impl Kind {
    fn tag(self) -> &'static str {
        match self {
            Kind::Window => "w",
            Kind::Song => "s",
        }
    }
}

/// Saved mixes of one kind kept per project.
const KEEP: usize = 3;

/// The key of a song's mix: its version, the files it reads, the mixer setup, and `extra` (anything the setup
/// does not show, such as the block versions).
pub fn key(song: &crate::model::Song, setup: &Setup, extra: &str) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    song.rev.hash(&mut h);
    song.order.hash(&mut h);
    crate::track_render::inputs_stamp(song).hash(&mut h);
    setup_text(setup).hash(&mut h);
    extra.hash(&mut h);
    h.finish()
}

/// Everything in a setup that changes the sound, as text.
fn setup_text(s: &Setup) -> String {
    let mut t = String::new();
    for (target, slots) in &s.chains {
        t.push_str(target);
        for sl in slots {
            t.push_str(&format!("[{}|{}|{:?}]", serde_json::to_string(&sl.def.manifest).unwrap_or_default(), sl.slider.to_bits(), sl.options.iter().map(|(k, v)| (k, v.to_bits())).collect::<Vec<_>>()));
        }
        t.push(';');
    }
    for (k, v) in &s.gains_db {
        t.push_str(&format!("g{k}={};", v.to_bits()));
    }
    for k in &s.mute {
        t.push_str(&format!("m{k};"));
    }
    t.push_str(&format!("s{:?};", s.solo));
    for (k, v) in &s.pans {
        t.push_str(&format!("p{k}={};", v.to_bits()));
    }
    t
}

/// Where a project's saved mixes are.
pub fn dir(project: &Path) -> PathBuf {
    crate::cache::project_dir(project).join("mixes")
}

fn path(dir: &Path, kind: Kind, key: u64) -> PathBuf {
    dir.join(format!("{}-{key:016x}.mix", kind.tag()))
}

/// The samples as stored: what a saved mix plays back as, so a mix just made can be compared with one read back.
pub fn quantize(x: f32) -> i16 {
    (x.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

pub fn unquantize(v: i16) -> f32 {
    v as f32 / 32767.0
}

/// Saves a finished mix (written beside, then renamed, so a reader never sees half a file). Old ones of the same
/// kind go, the newest `KEEP` stay.
pub fn save(project: &Path, kind: Kind, key: u64, rate: u32, mix: &Stem) -> Result<()> {
    save_in(&dir(project), kind, key, rate, mix)
}

fn save_in(dir: &Path, kind: Kind, key: u64, rate: u32, mix: &Stem) -> Result<()> {
    let n = mix.l.len().min(mix.r.len());
    let mut at = 0;
    write_in(dir, kind, key, rate, n, |l, r| {
        l.copy_from_slice(&mix.l[at..at + l.len()]);
        r.copy_from_slice(&mix.r[at..at + r.len()]);
        at += l.len();
    })
}

/// Saves a mix `n` frames long made a block at a time by `fill` (it is handed the next block's left and right
/// to fill in), so the whole mix is never held at full precision: only the file's 16-bit samples are written.
pub fn save_made(project: &Path, kind: Kind, key: u64, rate: u32, n: usize, fill: impl FnMut(&mut [f32], &mut [f32])) -> Result<()> {
    write_in(&dir(project), kind, key, rate, n, fill)
}

fn write_in(dir: &Path, kind: Kind, key: u64, rate: u32, n: usize, mut fill: impl FnMut(&mut [f32], &mut [f32])) -> Result<()> {
    let p = path(dir, kind, key);
    std::fs::create_dir_all(dir)?;
    let tmp = p.with_extension(format!("tmp{}", std::process::id()));
    let mut w = std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&tmp)?);
    w.write_all(b"MIX1")?;
    w.write_all(&rate.to_le_bytes())?;
    w.write_all(&(n as u64).to_le_bytes())?;
    const BLOCK: usize = 8192;
    let (mut l, mut r) = (vec![0f32; BLOCK], vec![0f32; BLOCK]);
    let mut bytes = Vec::with_capacity(BLOCK * 4);
    let mut at = 0;
    while at < n {
        let len = (n - at).min(BLOCK);
        fill(&mut l[..len], &mut r[..len]);
        bytes.clear();
        for i in 0..len {
            bytes.extend_from_slice(&quantize(l[i]).to_le_bytes());
            bytes.extend_from_slice(&quantize(r[i]).to_le_bytes());
        }
        w.write_all(&bytes)?;
        at += len;
    }
    w.flush()?;
    drop(w);
    std::fs::rename(&tmp, &p)?;
    // Keep the newest few of this kind.
    let tag = format!("{}-", kind.tag());
    let mut old: Vec<(std::time::SystemTime, PathBuf)> = std::fs::read_dir(dir)?
        .filter_map(|e| e.ok())
        .filter(|e| e.file_name().to_string_lossy().starts_with(&tag) && e.file_name().to_string_lossy().ends_with(".mix"))
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    old.sort_by(|a, b| b.0.cmp(&a.0));
    for (_, f) in old.into_iter().skip(KEEP) {
        let _ = std::fs::remove_file(f);
    }
    Ok(())
}

/// A saved mix of that key, of the first kind in `kinds` that has one, with the kind found.
pub fn load(project: &Path, kinds: &[Kind], key: u64, rate: u32) -> Option<(Kind, Stem)> {
    load_in(&dir(project), kinds, key, rate)
}

/// Whether one is saved (without reading it).
pub fn exists(project: &Path, kinds: &[Kind], key: u64) -> bool {
    kinds.iter().any(|k| path(&dir(project), *k, key).is_file())
}

fn load_in(dir: &Path, kinds: &[Kind], key: u64, rate: u32) -> Option<(Kind, Stem)> {
    kinds.iter().find_map(|k| read(&path(dir, *k, key), rate).ok().map(|s| (*k, s)))
}

fn read(p: &Path, rate: u32) -> Result<Stem> {
    let mut f = std::fs::File::open(p)?;
    let mut head = [0u8; 16];
    f.read_exact(&mut head)?;
    if &head[..4] != b"MIX1" {
        bail!("not a saved mix");
    }
    let r = u32::from_le_bytes(head[4..8].try_into().unwrap());
    if r != rate {
        bail!("saved at another rate");
    }
    let n = u64::from_le_bytes(head[8..16].try_into().unwrap()) as usize;
    let mut raw = vec![0u8; n * 4];
    f.read_exact(&mut raw).context("a saved mix cut short")?;
    let (mut l, mut rr) = (Vec::with_capacity(n), Vec::with_capacity(n));
    for c in raw.chunks_exact(4) {
        l.push(unquantize(i16::from_le_bytes([c[0], c[1]])));
        rr.push(unquantize(i16::from_le_bytes([c[2], c[3]])));
    }
    // Used now: the cache keeps it longer than files nobody reads.
    let _ = std::fs::File::options().append(true).open(p).and_then(|f| f.set_modified(std::time::SystemTime::now()));
    Ok(Stem { l, r: rr })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_saved_mix_reads_back_and_its_key_follows_the_mixer() {
        let d = std::env::temp_dir().join(format!("sj-saved-mix-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let song = crate::model::Song { rev: 4, order: vec!["a".into()], ..Default::default() };
        let mut setup = Setup::default();
        let k0 = key(&song, &setup, "");
        assert_eq!(k0, key(&song, &setup, ""));
        // A fader moves: another key.
        setup.gains_db.insert("bass".into(), -3.0);
        let k1 = key(&song, &setup, "");
        assert_ne!(k0, k1);
        setup.mute.insert("keys".into());
        assert_ne!(k1, key(&song, &setup, ""));
        assert_ne!(k0, key(&crate::model::Song { rev: 5, ..song.clone() }, &Setup::default(), ""));
        assert_ne!(k0, key(&song, &Setup::default(), "|master:limit@2"));

        let mix = Stem { l: (0..1000).map(|i| (i as f32 * 0.01).sin() * 0.8).collect(), r: (0..1000).map(|i| (i as f32 * 0.013).cos() * 0.5).collect() };
        save_in(&d, Kind::Song, k0, 48_000, &mix).unwrap();
        assert!(load_in(&d, &[Kind::Window], k0, 48_000).is_none());
        let (kind, back) = load_in(&d, &[Kind::Window, Kind::Song], k0, 48_000).unwrap();
        assert_eq!(kind, Kind::Song);
        assert_eq!(back.l.len(), 1000);
        for i in 0..1000 {
            assert_eq!(back.l[i], unquantize(quantize(mix.l[i])));
            assert_eq!(back.r[i], unquantize(quantize(mix.r[i])));
        }
        assert!(load_in(&d, &[Kind::Song], k0, 44_100).is_none());
        // Only the newest few stay.
        for k in 10..20 {
            save_in(&d, Kind::Song, k, 48_000, &mix).unwrap();
        }
        let n = std::fs::read_dir(&d).unwrap().count();
        assert_eq!(n, KEEP);
        let _ = std::fs::remove_dir_all(&d);
    }
}
