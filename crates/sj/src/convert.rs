//! Sounds that are not WAV files: turned into 24-bit WAVs in the project's `sounds` folder (with macOS
//! `afconvert`) when a change, a clip, a kit or a sampler names them. Also: kits and samplers made from a folder
//! of files or an SFZ file someone downloaded. Every sound file from outside the project is copied into `sounds`
//! (a clone on APFS), so the project stands on its own when an agent deletes its work folder or the person moves it.

use anyhow::{Context, Result, anyhow, bail};
use song::tracks::{Clip, KitDef, KitRow, Library, SamplerDef, Zone, resolve_file};
use song::Song;
use std::collections::BTreeMap;
use std::hash::{Hash, Hasher};
use std::path::{Path, PathBuf};

/// Kinds of audio file `afconvert` turns into WAV.
pub const OTHER: &[&str] = &["mp3", "m4a", "aac", "aif", "aiff", "aifc", "flac", "caf", "mp4", "m4r"];

fn ext(p: &Path) -> String {
    p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase()
}

/// True for a file a kit or sampler can use as it is or after converting.
pub fn is_audio(p: &Path) -> bool {
    let e = ext(p);
    e == "wav" || OTHER.contains(&e.as_str())
}

/// Turns the non-WAV files it is shown into WAVs, once per source file and change of it.
pub struct Conv {
    dir: PathBuf,
    /// "converted x.mp3 to WAV", one per file converted now.
    pub done: Vec<String>,
    /// How many files from outside the project were copied in now.
    pub copied: usize,
}

impl Conv {
    pub fn new(dir: &Path) -> Self {
        Conv { dir: dir.to_path_buf(), done: vec![], copied: 0 }
    }

    /// What to tell: the conversions, then one line for the copies.
    pub fn lines(&self) -> Vec<String> {
        let mut l = self.done.clone();
        match self.copied {
            0 => {}
            1 => l.push("copied 1 sound file into the project".into()),
            n => l.push(format!("copied {n} sound files into the project")),
        }
        l
    }

    /// A WAV from outside the project: copied to "sounds/<name>-<key>.wav", the key from its path, size and time,
    /// so an unchanged file is copied once and a changed one gets a copy of its own.
    fn copy_in(&mut self, src: &Path, f: &mut String) -> Result<()> {
        // Already in the project: kept where it is, named from the project folder.
        if let (Ok(s), Ok(d)) = (src.canonicalize(), self.dir.canonicalize()) {
            if let Ok(rel) = s.strip_prefix(&d) {
                *f = rel.to_string_lossy().into_owned();
                return Ok(());
            }
        }
        let meta = std::fs::metadata(src).context("cannot read the sound file")?;
        let mut h = std::collections::hash_map::DefaultHasher::new();
        src.hash(&mut h);
        meta.len().hash(&mut h);
        meta.modified().ok().hash(&mut h);
        let rel = format!("sounds/{}-{:08x}.{}", safe_stem(src), h.finish() as u32, ext(src));
        let out = self.dir.join(&rel);
        if !out.is_file() {
            std::fs::create_dir_all(self.dir.join("sounds")).context("cannot make the project's sounds folder")?;
            let tmp = out.with_extension("part");
            std::fs::copy(src, &tmp).map_err(|e| anyhow!("could not copy {} into the project ({e})", src.display()))?;
            std::fs::rename(&tmp, &out).context("cannot put the copied sound in place")?;
            self.copied += 1;
        }
        *f = rel;
        Ok(())
    }

    /// Points `f` at a WAV: unchanged for a WAV or a missing file (the checks say so), else the converted copy
    /// ("sounds/<name>-<key>.wav", from the project folder).
    pub fn file(&mut self, f: &mut String) -> Result<()> {
        let src = resolve_file(Some(&self.dir), f);
        if !src.is_file() {
            return Ok(());
        }
        if !OTHER.contains(&ext(&src).as_str()) {
            return self.copy_in(&src, f);
        }
        let mtime = std::fs::metadata(&src).and_then(|m| m.modified()).ok();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        src.hash(&mut h);
        mtime.hash(&mut h);
        let rel = format!("sounds/{}-{:08x}.wav", safe_stem(&src), h.finish() as u32);
        let out = self.dir.join(&rel);
        let name = src.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
        if !out.is_file() {
            std::fs::create_dir_all(self.dir.join("sounds")).context("cannot make the project's sounds folder")?;
            let tmp = out.with_extension("part.wav");
            let res = std::process::Command::new("/usr/bin/afconvert").arg("-f").arg("WAVE").arg("-d").arg("LEI24").arg(&src).arg(&tmp).output();
            let ok = match &res {
                Ok(o) if o.status.success() && tmp.is_file() => true,
                _ => false,
            };
            if !ok {
                let _ = std::fs::remove_file(&tmp);
                let why = match res {
                    Ok(o) => String::from_utf8_lossy(&o.stderr).trim().lines().last().unwrap_or("").to_string(),
                    Err(e) => e.to_string(),
                };
                bail!("could not turn {name} into a WAV{}. Convert it yourself (afconvert -f WAVE -d LEI24 IN OUT.wav) or give a WAV", if why.is_empty() { String::new() } else { format!(" ({why})") });
            }
            std::fs::rename(&tmp, &out).context("cannot put the converted WAV in place")?;
            self.done.push(format!("converted {name} to WAV ({rel})"));
        }
        *f = rel;
        Ok(())
    }

    pub fn kit(&mut self, k: &mut KitDef) -> Result<()> {
        for (row, r) in k.rows.iter_mut() {
            for f in std::iter::once(&mut r.file).chain(r.alt.iter_mut()) {
                self.file(f).map_err(|e| anyhow!("kit {}, row {row}: {e}", k.id))?;
            }
        }
        Ok(())
    }

    pub fn sampler(&mut self, s: &mut SamplerDef) -> Result<()> {
        for (i, z) in s.zones.iter_mut().enumerate() {
            self.file(&mut z.file).map_err(|e| anyhow!("sampler {}, zone {}: {e}", s.id, i + 1))?;
        }
        Ok(())
    }

    pub fn clip(&mut self, c: &mut Clip) -> Result<()> {
        if let Clip::Audio(a) = c {
            self.file(&mut a.file).map_err(|e| anyhow!("clip {}: {e}", a.id))?;
        }
        Ok(())
    }

    /// Every audio clip of the song; problems come back one per clip.
    pub fn song(&mut self, song: &mut Song, errs: &mut Vec<String>) {
        for t in song.tracks.iter_mut() {
            for (sid, list) in t.parts.iter_mut() {
                for c in list.iter_mut() {
                    if let Err(e) = self.clip(c) {
                        errs.push(format!("track {}, section {sid}, {e}", t.name));
                    }
                }
            }
        }
    }

    pub fn library(&mut self, lib: &mut Library, errs: &mut Vec<String>) {
        for k in lib.kits.values_mut() {
            if let Err(e) = self.kit(k) {
                errs.push(e.to_string());
            }
        }
        for s in lib.samplers.values_mut() {
            if let Err(e) = self.sampler(s) {
                errs.push(e.to_string());
            }
        }
    }
}

fn safe_stem(p: &Path) -> String {
    p.file_stem().and_then(|s| s.to_str()).unwrap_or("sound").chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '-' }).collect()
}

/// A note in a file name: "C4", "A#3", "Db2", "c-1" (as a word of its own), else a MIDI number word (0-127).
pub fn note_in_name(stem: &str) -> Option<u8> {
    let words: Vec<&str> = stem.split(|c: char| !(c.is_alphanumeric() || c == '#' || c == '-')).filter(|w| !w.is_empty()).collect();
    let words: Vec<&str> = words.iter().flat_map(|w| w.split('_')).filter(|w| !w.is_empty()).collect();
    for w in &words {
        if let Some(n) = note_word(w) {
            return Some(n);
        }
    }
    // A MIDI number: the whole name ("60"), or a word of two or three digits without a leading zero ("Pad 60").
    let num = |w: &str| w.parse::<u8>().ok().filter(|n| *n <= 127 && !(w.len() > 1 && w.starts_with('0')));
    if words.len() == 1 {
        return num(words[0]);
    }
    words.iter().rev().find_map(|w| num(w).filter(|n| *n >= 12))
}

fn note_word(w: &str) -> Option<u8> {
    let mut cs = w.chars();
    let l = cs.next()?.to_ascii_uppercase();
    let base = match l {
        'C' => 0,
        'D' => 2,
        'E' => 4,
        'F' => 5,
        'G' => 7,
        'A' => 9,
        'B' => 11,
        _ => return None,
    };
    let rest: String = cs.collect();
    let (acc, oct) = if let Some(r) = rest.strip_prefix('#').or_else(|| rest.strip_prefix('s')) {
        (1, r)
    } else if let Some(r) = rest.strip_prefix('b') {
        (-1, r)
    } else {
        (0, rest.as_str())
    };
    if oct.is_empty() || !oct.trim_start_matches('-').chars().all(|c| c.is_ascii_digit()) || oct.len() > 2 {
        return None;
    }
    let o: i32 = oct.parse().ok()?;
    if !(-1..=9).contains(&o) {
        return None;
    }
    let n = (o + 1) * 12 + base + acc;
    (0..=127).contains(&n).then_some(n as u8)
}

/// A velocity layer in a file name: "v80", "vel100" (as a word of its own).
fn vel_in_name(stem: &str) -> Option<u8> {
    stem.split(|c: char| !c.is_alphanumeric()).find_map(|w| {
        let l = w.to_ascii_lowercase();
        let d = l.strip_prefix("vel").or_else(|| l.strip_prefix('v'))?;
        d.parse::<u8>().ok().filter(|v| (1..=127).contains(v))
    })
}

fn audio_files(folder: &Path) -> Result<Vec<PathBuf>> {
    if !folder.is_dir() {
        bail!("{} is not a folder", folder.display());
    }
    let mut files: Vec<PathBuf> = std::fs::read_dir(folder)
        .with_context(|| format!("cannot read {}", folder.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file() && is_audio(p) && !p.file_name().and_then(|n| n.to_str()).unwrap_or("").starts_with('.'))
        .collect();
    files.sort();
    if files.is_empty() {
        bail!("{} has no sound files (WAV, AIFF, MP3, M4A, FLAC, CAF)", folder.display());
    }
    Ok(files)
}

/// A kit with one row per sound file in `folder`, named from the file name ("Kick 01.wav" -> "kick-01").
pub fn kit_from_folder(id: &str, folder: &Path) -> Result<KitDef> {
    let mut rows = BTreeMap::new();
    for p in audio_files(folder)? {
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("row");
        let mut name: String = stem.trim().to_lowercase().chars().map(|c| if c.is_alphanumeric() { c } else { '-' }).collect();
        while name.contains("--") {
            name = name.replace("--", "-");
        }
        let base = name.trim_matches('-').to_string();
        let base = if base.is_empty() { "row".to_string() } else { base };
        let mut name = base.clone();
        let mut n = 2;
        while rows.contains_key(&name) {
            name = format!("{base}-{n}");
            n += 1;
        }
        rows.insert(name, KitRow { file: p.to_string_lossy().into_owned(), vel_amount: 1.0, ..Default::default() });
    }
    Ok(KitDef { id: id.to_string(), rows })
}

/// A sampler from sound files named by their note ("C4.wav", "Piano A#3 v80.wav", "60.wav"). Each file covers
/// the keys halfway to its neighbours; "v80" words make velocity layers.
pub fn sampler_from_folder(id: &str, folder: &Path) -> Result<SamplerDef> {
    let mut found: Vec<(u8, u8, PathBuf)> = vec![];
    let mut nameless = vec![];
    for p in audio_files(folder)? {
        let stem = p.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();
        match note_in_name(&stem) {
            Some(k) => found.push((vel_in_name(&stem).unwrap_or(127), k, p)),
            None => nameless.push(stem),
        }
    }
    if found.is_empty() {
        bail!("no file in {} names its note. Name them like C4.wav, \"Piano A#3.wav\" or 60.wav", folder.display());
    }
    let mut vels: Vec<u8> = found.iter().map(|f| f.0).collect();
    vels.sort();
    vels.dedup();
    let mut zones = vec![];
    for (vi, v) in vels.iter().enumerate() {
        let vel_lo = if vi == 0 { 1 } else { vels[vi - 1] + 1 };
        let vel_hi = if vi + 1 == vels.len() { 127 } else { *v };
        let mut layer: Vec<&(u8, u8, PathBuf)> = found.iter().filter(|f| f.0 == *v).collect();
        layer.sort_by_key(|f| f.1);
        layer.dedup_by_key(|f| f.1);
        for (i, f) in layer.iter().enumerate() {
            let lo = if i == 0 { 0 } else { (layer[i - 1].1 as u16 + f.1 as u16) as u8 / 2 + 1 };
            let hi = if i + 1 == layer.len() { 127 } else { ((f.1 as u16 + layer[i + 1].1 as u16) / 2) as u8 };
            zones.push(Zone { file: f.2.to_string_lossy().into_owned(), root: f.1, lo, hi, vel_lo, vel_hi, gain_db: 0.0, start_s: 0.0, len_s: None });
        }
    }
    let _ = nameless;
    Ok(SamplerDef { id: id.to_string(), zones, release_s: 0.3, attack_s: 0.0, oneshot: false })
}

/// A sampler from an SFZ file: one zone per region that plays a sample (round robins after the first are left
/// out). The second value says what was left out.
pub fn sampler_from_sfz(id: &str, path: &Path) -> Result<(SamplerDef, Vec<String>)> {
    let sfz = kit::sfz::Sfz::load(path).with_context(|| format!("cannot read the SFZ file {}", path.display()))?;
    let mut zones = vec![];
    let (mut rr, mut silent, mut tuned) = (0, 0, 0);
    let mut release = 0.0f32;
    for r in &sfz.regions {
        let Some(sample) = &r.sample else {
            silent += 1;
            continue;
        };
        if r.seq_position > 1 || r.lorand > 0.0 {
            rr += 1;
            continue;
        }
        if r.tune_cents.abs() > 1.0 {
            tuned += 1;
        }
        release = release.max(r.ampeg_release);
        zones.push(Zone {
            file: sample.to_string_lossy().into_owned(),
            root: r.pitch_keycenter.unwrap_or(r.lokey),
            lo: r.lokey,
            hi: r.hikey,
            vel_lo: r.lovel.max(1),
            vel_hi: r.hivel.max(1),
            gain_db: r.volume_db,
            start_s: 0.0,
            len_s: None,
        });
    }
    if zones.is_empty() {
        bail!("{} has no regions that play a sample", path.display());
    }
    let mut left = vec![];
    if rr > 0 {
        left.push(format!("{rr} round-robin samples (one per key is used)"));
    }
    if tuned > 0 {
        left.push(format!("fine tuning on {tuned} zones"));
    }
    if !sfz.release.is_empty() {
        left.push(format!("{} release samples", sfz.release.len()));
    }
    let _ = silent;
    Ok((SamplerDef { id: id.to_string(), zones, release_s: if release > 0.0 { release.min(5.0) } else { 0.3 }, attack_s: 0.0, oneshot: false }, left))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notes_in_file_names() {
        assert_eq!(note_in_name("C4"), Some(60));
        assert_eq!(note_in_name("Piano A#3 v80"), Some(58));
        assert_eq!(note_in_name("Strings_Db2_mf"), Some(37));
        assert_eq!(note_in_name("60"), Some(60));
        assert_eq!(note_in_name("Kick"), None);
        assert_eq!(note_in_name("Kick 01"), None);
        assert_eq!(note_in_name("Pad 72"), Some(72));
        assert_eq!(vel_in_name("Piano A#3 v80"), Some(80));
        assert_eq!(vel_in_name("Piano A#3"), None);
    }

    #[test]
    fn folder_sampler_splits_keys_and_layers() {
        let d = std::env::temp_dir().join(format!("sj-conv-{}", std::process::id()));
        std::fs::create_dir_all(&d).unwrap();
        for f in ["Piano C4 v60.wav", "Piano C4 v127.wav", "Piano E4 v60.wav", "Piano E4 v127.wav", "notes.txt"] {
            std::fs::write(d.join(f), b"x").unwrap();
        }
        let s = sampler_from_folder("p", &d).unwrap();
        assert_eq!(s.zones.len(), 4);
        let c_soft = s.zones.iter().find(|z| z.root == 60 && z.vel_hi == 60).unwrap();
        assert_eq!((c_soft.lo, c_soft.hi, c_soft.vel_lo), (0, 62, 1));
        let e_loud = s.zones.iter().find(|z| z.root == 64 && z.vel_hi == 127).unwrap();
        assert_eq!((e_loud.lo, e_loud.hi, e_loud.vel_lo), (63, 127, 61));
        let k = kit_from_folder("k", &d).unwrap();
        assert!(k.rows.contains_key("piano-c4-v60"), "{:?}", k.rows.keys());
        let _ = std::fs::remove_dir_all(&d);
    }
}
