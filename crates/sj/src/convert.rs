//! Sounds that are not WAV or FLAC files: turned into 24-bit sounds in the project's `sounds` folder (with
//! macOS `afconvert`) when a change, a clip, a kit or a sampler names them. The project keeps its sounds as
//! FLAC, each checked against the WAV it came from (`sounds_to_flac` converts an older project's). Also: kits and samplers made from a folder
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
        if let Some(flac) = self.as_flac(&rel) {
            *f = flac;
            return Ok(());
        }
        let out = self.dir.join(&rel);
        if !out.is_file() {
            std::fs::create_dir_all(self.dir.join("sounds")).context("cannot make the project's sounds folder")?;
            let tmp = out.with_extension("part");
            std::fs::copy(src, &tmp).map_err(|e| anyhow!("could not copy {} into the project ({e})", src.display()))?;
            std::fs::rename(&tmp, &out).context("cannot put the copied sound in place")?;
            self.copied += 1;
        }
        *f = self.store_flac(rel);
        Ok(())
    }

    /// The FLAC a WAV named `rel` was stored as, if there is one.
    fn as_flac(&self, rel: &str) -> Option<String> {
        let flac = Path::new(rel).with_extension("flac");
        (ext(Path::new(rel)) == "wav" && self.dir.join(&flac).is_file()).then(|| flac.to_string_lossy().into_owned())
    }

    /// Stores the project WAV `rel` as FLAC when it converts exactly; returns the name to use.
    fn store_flac(&self, rel: String) -> String {
        let wav = self.dir.join(&rel);
        if ext(&wav) != "wav" || std::env::var_os("SJ_KEEP_WAV").is_some() {
            return rel;
        }
        let flac = wav.with_extension("flac");
        if wav_to_flac(&wav, &flac).is_ok() {
            let _ = std::fs::remove_file(&wav);
            return Path::new(&rel).with_extension("flac").to_string_lossy().into_owned();
        }
        rel
    }

    /// Points `f` at a sound the project keeps: unchanged for a missing file (the checks say so), else a copy
    /// in "sounds/" ("<name>-<key>.flac", or .wav when it would not convert exactly).
    pub fn file(&mut self, f: &mut String) -> Result<()> {
        let src = resolve_file(Some(&self.dir), f);
        if !src.is_file() {
            return Ok(());
        }
        // WAV and FLAC are read as they are (FLAC is how a project keeps its sounds).
        if !OTHER.contains(&ext(&src).as_str()) || ext(&src) == "flac" {
            return self.copy_in(&src, f);
        }
        let mtime = std::fs::metadata(&src).and_then(|m| m.modified()).ok();
        let mut h = std::collections::hash_map::DefaultHasher::new();
        src.hash(&mut h);
        mtime.hash(&mut h);
        let rel = format!("sounds/{}-{:08x}.wav", safe_stem(&src), h.finish() as u32);
        if let Some(flac) = self.as_flac(&rel) {
            *f = flac;
            return Ok(());
        }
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
            self.done.push(format!("converted {name} ({})", rel.replace(".wav", ".flac")));
        }
        *f = self.store_flac(rel);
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

/// Writes `wav` as the FLAC `flac` (afconvert; 24-bit, or the WAV's depth when less) and keeps it only when
/// it decodes to the same samples (within 24-bit rounding). The WAV stays; the caller removes it.
pub fn wav_to_flac(wav: &Path, flac: &Path) -> Result<()> {
    let part = |ext: &str| flac.with_file_name(format!(".{}.part{}.{ext}", flac.file_stem().and_then(|s| s.to_str()).unwrap_or("sound"), std::process::id()));
    let tmp = part("flac");
    let checked = (|| -> Result<()> {
        // A float WAV louder than full scale would clip in FLAC: it is stored scaled down, with the gain
        // that brings it back in a tag the reader applies.
        let info = kit::sound_file::info(wav)?;
        let mut src = wav.to_path_buf();
        let mut gain = 1.0f32;
        let scaled = part("wav");
        if info.float {
            let snd = kit::sound_file::read(wav)?;
            let peak = snd.samples.iter().fold(0f32, |m, x| m.max(x.abs()));
            if !peak.is_finite() {
                bail!("the sound has broken samples");
            }
            if peak > 8_388_607.0 / 8_388_608.0 {
                gain = peak / (8_388_607.0 / 8_388_608.0);
                let spec = hound::WavSpec { channels: snd.channels as u16, sample_rate: snd.rate, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
                let mut w = hound::WavWriter::create(&scaled, spec)?;
                for x in &snd.samples {
                    w.write_sample(((x / gain) as f64 * 8_388_608.0).round().clamp(-8_388_608.0, 8_388_607.0) as i32)?;
                }
                w.finalize()?;
                src = scaled.clone();
            }
        }
        let res = std::process::Command::new("/usr/bin/afconvert").arg("-f").arg("flac").arg("-d").arg("flac").arg(&src).arg(&tmp).output();
        let _ = std::fs::remove_file(&scaled);
        let o = res.map_err(|e| anyhow!("afconvert did not run ({e})"))?;
        if !o.status.success() {
            bail!("afconvert failed: {}", String::from_utf8_lossy(&o.stderr).trim());
        }
        if gain != 1.0 {
            set_flac_tag(&tmp, kit::sound_file::GAIN_TAG, &format!("{gain}"))?;
        }
        same_sound(wav, &tmp)
    })();
    match checked {
        Ok(()) => std::fs::rename(&tmp, flac).context("cannot put the FLAC in place"),
        Err(e) => {
            let _ = std::fs::remove_file(&tmp);
            Err(e)
        }
    }
}

/// Puts `key=value` in a FLAC file's comment block (replacing the block afconvert wrote, if any). The
/// audio is not touched.
fn set_flac_tag(f: &Path, key: &str, value: &str) -> Result<()> {
    let b = std::fs::read(f)?;
    if b.get(..4) != Some(b"fLaC") {
        bail!("not a FLAC file");
    }
    let mut blocks: Vec<(u8, &[u8])> = vec![];
    let mut at = 4;
    loop {
        let h = b.get(at..at + 4).context("the FLAC header is cut short")?;
        let (last, kind, len) = (h[0] & 0x80 != 0, h[0] & 0x7f, u32::from_be_bytes([0, h[1], h[2], h[3]]) as usize);
        let body = b.get(at + 4..at + 4 + len).context("the FLAC header is cut short")?;
        if kind != 4 {
            blocks.push((kind, body));
        }
        at += 4 + len;
        if last {
            break;
        }
    }
    let mut c = vec![];
    let vendor = b"superjam";
    c.extend((vendor.len() as u32).to_le_bytes());
    c.extend(vendor);
    c.extend(1u32.to_le_bytes());
    let kv = format!("{key}={value}");
    c.extend((kv.len() as u32).to_le_bytes());
    c.extend(kv.as_bytes());
    blocks.insert(1.min(blocks.len()), (4, &c));
    let mut out = b"fLaC".to_vec();
    for (i, (kind, body)) in blocks.iter().enumerate() {
        out.push(kind | if i + 1 == blocks.len() { 0x80 } else { 0 });
        out.extend(&(body.len() as u32).to_be_bytes()[1..]);
        out.extend(*body);
    }
    out.extend(&b[at..]);
    std::fs::write(f, out)?;
    Ok(())
}

/// Fails unless `b` holds the samples of `a`, to within 24-bit rounding. (afconvert writes an empty FLAC
/// for very short sounds and clips float sounds louder than full scale; both are caught here.)
pub fn same_sound(a: &Path, b: &Path) -> Result<()> {
    let x = kit::sound_file::read(a)?;
    let y = kit::sound_file::read(b).context("the FLAC cannot be read back")?;
    if (x.rate, x.channels, x.samples.len()) != (y.rate, y.channels, y.samples.len()) {
        bail!("the FLAC has {} Hz, {} channels, {} samples; the WAV {} Hz, {} channels, {} samples", y.rate, y.channels, y.samples.len(), x.rate, x.channels, x.samples.len());
    }
    let worst = x.samples.iter().zip(&y.samples).fold(0f32, |m, (p, q)| m.max((p - q).abs()));
    if !(worst <= 1.5 / 8_388_608.0) {
        bail!("the FLAC differs from the WAV by up to {worst}");
    }
    Ok(())
}

/// Where sounds that would not convert are listed, so they are not tried at every opening.
fn kept_as_wav(project: &Path) -> PathBuf {
    song::cache::project_dir(project).join("kept-as-wav.txt")
}

/// Stores the WAVs in the project's `sounds` folder as FLAC (about half the size of 24-bit, a third of
/// float), each checked against its WAV before the WAV goes. A song naming `sounds/x.wav` finds
/// `sounds/x.flac` (`song::tracks::resolve_file`), so no song version changes. Returns how many were
/// converted and the bytes saved.
pub fn sounds_to_flac(project: &Path) -> (usize, u64) {
    let sounds = project.join("sounds");
    let Ok(rd) = std::fs::read_dir(&sounds) else { return (0, 0) };
    // One process at a time (the window and several `sj` may open the project together). A lock left by a
    // process that was stopped is taken over after ten minutes.
    let lock = song::cache::project_dir(project).join("converting.lock");
    let _ = std::fs::create_dir_all(lock.parent().unwrap_or(project));
    let old = |p: &Path, secs: u64| std::fs::metadata(p).and_then(|m| m.modified()).ok().and_then(|t| t.elapsed().ok()).is_some_and(|a| a.as_secs() > secs);
    if old(&lock, 600) {
        let _ = std::fs::remove_file(&lock);
    }
    if std::fs::OpenOptions::new().write(true).create_new(true).open(&lock).is_err() {
        return (0, 0);
    }
    struct Unlock(PathBuf);
    impl Drop for Unlock {
        fn drop(&mut self) {
            let _ = std::fs::remove_file(&self.0);
        }
    }
    let _unlock = Unlock(lock);
    let list = kept_as_wav(project);
    let skip = std::fs::read_to_string(&list).unwrap_or_default();
    let (mut n, mut saved) = (0, 0u64);
    let all: Vec<PathBuf> = rd.flatten().map(|e| e.path()).collect();
    let hidden = |p: &Path| p.file_name().and_then(|n| n.to_str()).unwrap_or(".").starts_with('.');
    // A process that ended mid-conversion leaves its part file behind (old ones only: another process may
    // be converting now).
    for p in all.iter().filter(|p| hidden(p) && ext(p) == "flac" && p.to_string_lossy().contains(".part") && old(p, 600)) {
        let _ = std::fs::remove_file(p);
    }
    let mut wavs: Vec<PathBuf> = all.into_iter().filter(|p| ext(p) == "wav" && !hidden(p)).collect();
    wavs.sort();
    for wav in wavs {
        let Ok(m) = std::fs::metadata(&wav) else { continue };
        let key = format!("{}|{}|{:?}", wav.file_name().and_then(|n| n.to_str()).unwrap_or(""), m.len(), m.modified().ok());
        if skip.lines().any(|l| l == key) {
            continue;
        }
        let flac = wav.with_extension("flac");
        let ok = if flac.is_file() { same_sound(&wav, &flac).is_ok() } else { wav_to_flac(&wav, &flac).is_ok() };
        if ok {
            let new = std::fs::metadata(&flac).map(|m| m.len()).unwrap_or(0);
            if std::fs::remove_file(&wav).is_ok() {
                n += 1;
                saved += m.len().saturating_sub(new);
            }
        } else if wav.is_file() {
            if flac.is_file() && !wav_to_flac(&wav, &flac).is_ok() {
                let _ = std::fs::remove_file(&flac);
            }
            if !flac.is_file() {
                let _ = std::fs::create_dir_all(list.parent().unwrap_or(project));
                let _ = std::fs::OpenOptions::new().create(true).append(true).open(&list).and_then(|mut f| std::io::Write::write_all(&mut f, format!("{key}\n").as_bytes()));
            }
        }
    }
    (n, saved)
}

static RUNNING: std::sync::Mutex<Vec<std::thread::JoinHandle<()>>> = std::sync::Mutex::new(vec![]);

/// Waits for the conversions [`sounds_to_flac_in_background`] started (a short `sj call` would otherwise
/// end in the middle of one, and the next would start it again).
pub fn wait_for_background() {
    let all = std::mem::take(&mut *RUNNING.lock().unwrap_or_else(|e| e.into_inner()));
    for h in all {
        let _ = h.join();
    }
}

/// Converts an opened project's sounds to FLAC on a thread of its own, once per process and project.
pub fn sounds_to_flac_in_background(project: &Path) {
    static STARTED: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(vec![]);
    if std::env::var_os("SJ_KEEP_WAV").is_some() || !Path::new("/usr/bin/afconvert").is_file() {
        return;
    }
    {
        let mut s = STARTED.lock().unwrap_or_else(|e| e.into_inner());
        if s.iter().any(|p| p == project) {
            return;
        }
        s.push(project.to_path_buf());
    }
    // Quick look first: nothing to do in most projects, and no thread then.
    let any = std::fs::read_dir(project.join("sounds")).map(|rd| rd.flatten().any(|e| ext(&e.path()) == "wav")).unwrap_or(false);
    if any {
        let p = project.to_path_buf();
        if let Ok(h) = std::thread::Builder::new().name("sounds-to-flac".into()).spawn(move || {
            sounds_to_flac(&p);
        }) {
            RUNNING.lock().unwrap_or_else(|e| e.into_inner()).push(h);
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

    fn write_wav(p: &Path, frames: usize, float: bool) {
        let spec = hound::WavSpec { channels: 2, sample_rate: 48_000, bits_per_sample: if float { 32 } else { 24 }, sample_format: if float { hound::SampleFormat::Float } else { hound::SampleFormat::Int } };
        let mut w = hound::WavWriter::create(p, spec).unwrap();
        for i in 0..frames * 2 {
            let v = (i as f32 * 0.013).sin() * 0.7;
            if float {
                // On the 24-bit grid, as a float WAV bounced from a 24-bit source is.
                w.write_sample((v * 8_388_607.0).round() / 8_388_608.0).unwrap();
            } else {
                w.write_sample((v * 8_388_607.0).round() as i32).unwrap();
            }
        }
        w.finalize().unwrap();
    }

    fn loud_wav(p: &Path, frames: usize) {
        let spec = hound::WavSpec { channels: 2, sample_rate: 48_000, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
        let mut w = hound::WavWriter::create(p, spec).unwrap();
        for i in 0..frames * 2 {
            w.write_sample((i as f32 * 0.011).sin() * 1.03).unwrap();
        }
        w.finalize().unwrap();
    }

    #[test]
    fn sounds_become_flac_with_the_same_samples() {
        if !Path::new("/usr/bin/afconvert").is_file() {
            return;
        }
        let p = std::env::temp_dir().join(format!("sj-flac-{}.sj", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        let s = p.join("sounds");
        std::fs::create_dir_all(&s).unwrap();
        write_wav(&s.join("long.wav"), 48_000, false);
        write_wav(&s.join("float.wav"), 20_000, true);
        loud_wav(&s.join("loud.wav"), 20_000);
        let loud = kit::sound_file::read(&s.join("loud.wav")).unwrap();
        write_wav(&s.join("short.wav"), 1_000, false);
        let before = kit::sound_file::read(&s.join("long.wav")).unwrap();
        let (n, saved) = sounds_to_flac(&p);
        assert_eq!(n, 3);
        // Louder than full scale: stored scaled down with its gain, and read back the same.
        let back = kit::sound_file::read(&s.join("loud.wav")).unwrap();
        assert!(s.join("loud.flac").is_file() && !s.join("loud.wav").exists());
        let worst = loud.samples.iter().zip(&back.samples).fold(0f32, |m, (a, b)| m.max((a - b).abs()));
        assert!(worst < 1.5 / 8_388_608.0, "{worst}");
        assert!(back.samples.iter().any(|x| x.abs() > 1.0));
        assert!(saved > 0);
        assert!(!s.join("long.wav").exists() && s.join("long.flac").is_file());
        assert!(s.join("float.flac").is_file());
        // afconvert cannot write a sound this short; it stays a WAV, and is not tried again.
        assert!(s.join("short.wav").is_file() && !s.join("short.flac").exists());
        assert!(std::fs::read_to_string(kept_as_wav(&p)).unwrap().contains("short.wav|"));
        // A song naming the WAV still reads the same samples.
        let after = kit::sound_file::read(&s.join("long.wav")).unwrap();
        assert_eq!(before.samples, after.samples);
        assert_eq!(sounds_to_flac(&p), (0, 0));
        let _ = std::fs::remove_dir_all(song::cache::project_dir(&p));
        let _ = std::fs::remove_dir_all(&p);
    }
}
