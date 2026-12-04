//! The shared sound library: kits, samplers, Faust instruments and one-shot sounds any song on this Mac can play,
//! as `lib:<name>` or `lib:<name>@<version>`.
//!
//! On disk (`root()`, `$SJ_LIBRARY` or `<data>/library`):
//! - `catalog.json`: format `superjam-library/1`, one entry per name and version.
//! - `store/<hash>.<ext>`: every file once, named by its content.
//! - `entries/<name>/v<N>/`: the definition (`kit.json`, `sampler.json`, `sound.json`, whose files are store names),
//!   or for an instrument its program files (`manifest.json`, `instrument.*`, clones of store files).
//! - `downloads/<source>/` with `SOURCE.md`: files as fetched, left as they are.
//!
//! An entry a song uses never changes: saving it again makes the next version, and a song stores the version it
//! was made with, so it keeps sounding the same. Songs point here; nothing is copied into a project except by
//! gather (sending a project to someone).

use crate::tracks::{KitDef, SamplerDef};
use anyhow::{Context, Result, anyhow, bail};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

pub const FORMAT: &str = "superjam-library/1";
pub const PREFIX: &str = "lib:";
pub const KINDS: [&str; 4] = ["kit", "sampler", "instrument", "sound"];

/// Where the library is.
pub fn root() -> PathBuf {
    if let Some(p) = std::env::var_os("SJ_LIBRARY") {
        return PathBuf::from(p);
    }
    if let Some(d) = std::env::var_os("SJ_DATA") {
        return PathBuf::from(d).join("library");
    }
    // A test program (cargo builds them into target/<profile>/deps) that named no library gets one of its own in
    // the temporary folder, so tests never add files to the person's library.
    if std::env::current_exe().ok().and_then(|e| e.parent().map(|p| p.ends_with("deps"))).unwrap_or(false) {
        return std::env::temp_dir().join(format!("sj-test-library-{}", std::process::id()));
    }
    PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Library/Application Support/superjam/library")
}

#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Entry {
    pub name: String,
    /// kit, sampler, instrument or sound.
    pub kind: String,
    pub version: u32,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub source: String,
    #[serde(default)]
    pub licence: String,
    /// Store file names (`<hash>.<ext>`) this version plays.
    #[serde(default)]
    pub files: Vec<String>,
    /// Song folders that play this version. Once one does, the version never changes.
    #[serde(default)]
    pub used_by: Vec<String>,
    /// When it was saved (seconds since 1970).
    #[serde(default)]
    pub saved: u64,
    /// For an instrument: its key range.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub range: Option<[u8; 2]>,
}

impl Entry {
    pub fn id(&self) -> String {
        format!("{PREFIX}{}@{}", self.name, self.version)
    }
    /// The folder holding this version's definition.
    pub fn dir(&self, root: &Path) -> PathBuf {
        root.join("entries").join(&self.name).join(format!("v{}", self.version))
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Catalog {
    pub format: String,
    #[serde(default)]
    pub entries: Vec<Entry>,
}

impl Catalog {
    pub fn path(root: &Path) -> PathBuf {
        root.join("catalog.json")
    }

    /// The catalog, empty when there is none yet. An older format is an error that says how to update it.
    pub fn load(root: &Path) -> Result<Catalog> {
        let p = Self::path(root);
        let Ok(bytes) = std::fs::read(&p) else { return Ok(Catalog { format: FORMAT.into(), entries: vec![] }) };
        let v: serde_json::Value = serde_json::from_slice(&bytes).with_context(|| format!("the library's catalog ({}) is damaged", p.display()))?;
        let f = v.get("format").and_then(|f| f.as_str()).unwrap_or_default();
        if f != FORMAT {
            bail!("the sound library is in an older format ({f}). `sj library migrate` updates it");
        }
        Ok(serde_json::from_value(v)?)
    }

    pub fn save(&self, root: &Path) -> Result<()> {
        std::fs::create_dir_all(root)?;
        let p = Self::path(root);
        let tmp = p.with_extension("json.tmp");
        std::fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        std::fs::rename(&tmp, &p)?;
        Ok(())
    }

    /// The newest version of `name`.
    pub fn latest(&self, name: &str) -> Option<&Entry> {
        self.entries.iter().filter(|e| e.name == name).max_by_key(|e| e.version)
    }

    pub fn get(&self, name: &str, version: Option<u32>) -> Option<&Entry> {
        match version {
            Some(v) => self.entries.iter().find(|e| e.name == name && e.version == v),
            None => self.latest(name),
        }
    }

    /// One line per name (its newest version), sorted.
    pub fn names(&self) -> Vec<&Entry> {
        let mut v: Vec<&Entry> = vec![];
        for e in &self.entries {
            if self.latest(&e.name).is_some_and(|l| std::ptr::eq(l, e)) {
                v.push(e);
            }
        }
        v.sort_by(|a, b| a.name.cmp(&b.name));
        v
    }
}

/// `lib:name` or `lib:name@3` -> ("name", Some(3)).
pub fn parse(sound: &str) -> Option<(String, Option<u32>)> {
    let s = sound.trim().strip_prefix(PREFIX)?;
    Some(match s.rsplit_once('@') {
        Some((n, v)) => (n.trim().to_string(), v.trim().trim_start_matches('v').parse().ok()),
        None => (s.trim().to_string(), None),
    })
}

pub fn is_lib(sound: &str) -> bool {
    sound.trim().starts_with(PREFIX)
}

/// What a library sound plays, with absolute file paths.
#[derive(Clone, Debug)]
pub enum Def {
    Kit(KitDef),
    Sampler(SamplerDef),
    /// A Faust instrument's version folder (`manifest.json` and the compiled program).
    Instrument(PathBuf),
}

fn store_path(root: &Path, f: &str) -> String {
    if f.is_empty() || Path::new(f).is_absolute() { f.to_string() } else { root.join("store").join(f).to_string_lossy().into_owned() }
}

fn absolute_kit(root: &Path, mut k: KitDef) -> KitDef {
    for r in k.rows.values_mut() {
        r.file = store_path(root, &r.file);
        for a in r.alt.iter_mut() {
            *a = store_path(root, a);
        }
    }
    k
}

fn absolute_sampler(root: &Path, mut s: SamplerDef) -> SamplerDef {
    for z in s.zones.iter_mut() {
        z.file = store_path(root, &z.file);
    }
    s
}

/// Reads an entry's definition.
pub fn definition(root: &Path, e: &Entry) -> Result<Def> {
    let d = e.dir(root);
    let read = |f: &str| -> Result<Vec<u8>> { std::fs::read(d.join(f)).with_context(|| format!("the library's {} has lost its {f}", e.id())) };
    Ok(match e.kind.as_str() {
        "kit" | "sound" => {
            let k: KitDef = serde_json::from_slice(&read(if e.kind == "kit" { "kit.json" } else { "sound.json" })?)?;
            Def::Kit(absolute_kit(root, k))
        }
        "sampler" => Def::Sampler(absolute_sampler(root, serde_json::from_slice(&read("sampler.json")?)?)),
        "instrument" => Def::Instrument(d),
        k => bail!("the library's {} has an unknown kind '{k}'", e.id()),
    })
}

/// A library instrument ready to play.
pub fn instrument(dir: &Path) -> Result<std::sync::Arc<dyn inst::Instrument>> {
    Ok(std::sync::Arc::new(inst::faust::Custom::load_dir(dir)?))
}

/// The controls a library sound has for curves (`sound:<control>`): empty for kits, samplers and sounds.
pub fn controls(sound: &str) -> Result<Vec<inst::Control>> {
    match resolve(sound)?.1 {
        Def::Instrument(d) => Ok(instrument(&d)?.controls()),
        _ => Ok(vec![]),
    }
}

type Cached = (Option<std::time::SystemTime>, PathBuf, Catalog);

fn cache() -> &'static Mutex<Option<Cached>> {
    static C: OnceLock<Mutex<Option<Cached>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(None))
}

/// The catalog, read again only when it changed on disk.
pub fn catalog() -> Result<Catalog> {
    let r = root();
    let m = std::fs::metadata(Catalog::path(&r)).and_then(|m| m.modified()).ok();
    let mut c = cache().lock().unwrap_or_else(|e| e.into_inner());
    if let Some((t, p, cat)) = c.as_ref()
        && *t == m
        && *p == r
        && m.is_some()
    {
        return Ok(cat.clone());
    }
    let cat = Catalog::load(&r)?;
    *c = Some((m, r, cat.clone()));
    Ok(cat)
}

/// The entry a sound name plays, and its definition. A clear error when there is none.
pub fn resolve(sound: &str) -> Result<(Entry, Def)> {
    let (name, version) = parse(sound).ok_or_else(|| anyhow!("'{sound}' is not a library sound"))?;
    let cat = catalog()?;
    let e = cat.get(&name, version).cloned().ok_or_else(|| match (cat.latest(&name), version) {
        (Some(l), Some(v)) => anyhow!("the sound library has no version {v} of '{name}' (it has up to {}); it plays nothing", l.version),
        _ => {
            let near = close_names(&name, &cat);
            anyhow!("the sound library has no '{name}', so it plays nothing.{} search_sounds finds what there is", if near.is_empty() { String::new() } else { format!(" Close: {}.", near.join(", ")) })
        }
    })?;
    let d = definition(&root(), &e)?;
    Ok((e, d))
}

fn close_names(name: &str, cat: &Catalog) -> Vec<String> {
    let n = name.to_lowercase();
    cat.names()
        .into_iter()
        .filter(|e| e.name.contains(&n) || n.contains(&e.name) || e.tags.iter().any(|t| n.contains(t.as_str())))
        .map(|e| format!("{PREFIX}{}", e.name))
        .take(5)
        .collect()
}

/// Something that changes when a library sound does (for render caches). A pinned version never changes.
pub fn stamp(sound: &str) -> String {
    match parse(sound) {
        Some((n, Some(v))) => format!("{PREFIX}{n}@{v}"),
        Some((n, None)) => catalog().ok().and_then(|c| c.latest(&n).map(|e| e.id())).unwrap_or_else(|| sound.to_string()),
        None => sound.to_string(),
    }
}

/// `lib:name` -> `lib:name@<newest>` (None when already pinned, not a library sound, or unknown).
pub fn pin(sound: &str) -> Option<String> {
    let (n, v) = parse(sound)?;
    if v.is_some() {
        return None;
    }
    catalog().ok()?.latest(&n).map(|e| e.id())
}

/// Notes that `song_dir` plays these library sounds (so they never change under it).
pub fn mark_used(sounds: &[String], song_dir: &Path) -> Result<()> {
    let r = root();
    let mut cat = Catalog::load(&r)?;
    let who = song_dir.to_string_lossy().into_owned();
    let mut changed = false;
    for s in sounds {
        let Some((n, v)) = parse(s) else { continue };
        let Some(v) = v.or_else(|| cat.latest(&n).map(|e| e.version)) else { continue };
        if let Some(e) = cat.entries.iter_mut().find(|e| e.name == n && e.version == v)
            && !e.used_by.contains(&who)
        {
            e.used_by.push(who.clone());
            changed = true;
        }
    }
    if changed {
        cat.save(&r)?;
    }
    Ok(())
}

// ---------------------------------------------------------------- search

/// The best entries for some words (name, tags, description, kind), best first.
pub fn search(cat: &Catalog, words: &str, kind: Option<&str>) -> Vec<Entry> {
    let ws: Vec<String> = words.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty()).map(|w| w.to_lowercase()).collect();
    let mut hits: Vec<(i32, Entry)> = vec![];
    for e in cat.names() {
        if kind.is_some_and(|k| k != e.kind) {
            continue;
        }
        let name = e.name.to_lowercase();
        let desc = e.description.to_lowercase();
        let mut score = 0;
        for w in &ws {
            let stem = w.trim_end_matches('s');
            let mut s = 0;
            if name == *w {
                s = 6;
            } else if name.split('-').any(|p| p == w || p.trim_end_matches('s') == stem) {
                s = 4;
            } else if name.contains(stem) {
                s = 3;
            }
            if e.tags.iter().any(|t| t.to_lowercase() == *w || t.to_lowercase().trim_end_matches('s') == stem) {
                s = s.max(4);
            }
            if s == 0 && (desc.contains(stem) || e.source.to_lowercase().contains(stem)) {
                s = 1;
            }
            if s == 0 && e.kind == *w {
                s = 2;
            }
            score += s;
        }
        if ws.is_empty() || score > 0 {
            hits.push((score, e.clone()));
        }
    }
    hits.sort_by(|a, b| b.0.cmp(&a.0).then(a.1.name.cmp(&b.1.name)));
    hits.into_iter().map(|h| h.1).collect()
}

// ---------------------------------------------------------------- adding

/// A short content name for a file: 20 hex digits of its SHA-256, and its extension.
pub fn hash_name(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut f = std::fs::File::open(path).with_context(|| format!("cannot read {}", path.display()))?;
    let mut h = Sha256::new();
    std::io::copy(&mut f, &mut h)?;
    let d = h.finalize();
    let hex: String = d.iter().take(10).map(|b| format!("{b:02x}")).collect();
    let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("bin").to_lowercase();
    Ok(format!("{hex}.{ext}"))
}

/// Puts a file into the store (an APFS clone, so no extra disk) and returns its store name.
pub fn store_file(root: &Path, src: &Path) -> Result<String> {
    let src = kit::sound_file::find(src);
    let name = hash_name(&src)?;
    let dst = root.join("store").join(&name);
    if !dst.exists() {
        std::fs::create_dir_all(dst.parent().unwrap())?;
        let tmp = dst.with_file_name(format!(".{name}.{}.part", std::process::id()));
        // std::fs::copy clones on APFS: the bytes are shared until one side changes.
        std::fs::copy(&src, &tmp).with_context(|| format!("cannot copy {} into the library", src.display()))?;
        std::fs::rename(&tmp, &dst)?;
    }
    Ok(name)
}

// ---------------------------------------------------------------- loose files: store:<hash>.<ext>

/// A file a song names by its content in the library's store: `store:<hash>.<ext>`.
pub const STORE: &str = "store:";

/// The store folder.
pub fn store_dir() -> PathBuf {
    root().join("store")
}

/// The path a `store:` name stands for (None for other names).
pub fn store_file_path(file: &str) -> Option<PathBuf> {
    file.strip_prefix(STORE).map(|n| store_dir().join(n.trim()))
}

/// What the store remembers about the files brought in: "path|size|mtime" of a source -> its store name (so a file
/// brought in again is not converted again), and store name -> the file name it came from (to show people).
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct StoreIndex {
    #[serde(default)]
    pub sources: BTreeMap<String, String>,
    #[serde(default)]
    pub names: BTreeMap<String, String>,
}

fn index_path(root: &Path) -> PathBuf {
    root.join("store-index.json")
}

impl StoreIndex {
    pub fn load(root: &Path) -> StoreIndex {
        std::fs::read(index_path(root)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
    }

    /// Adds these to what is on disk (another process may have added its own since).
    pub fn merge_save(&self, root: &Path) -> Result<()> {
        let mut now = StoreIndex::load(root);
        now.sources.extend(self.sources.clone());
        for (k, v) in &self.names {
            now.names.entry(k.clone()).or_insert_with(|| v.clone());
        }
        std::fs::create_dir_all(root)?;
        let p = index_path(root);
        let tmp = p.with_file_name(format!(".store-index.{}.part", std::process::id()));
        std::fs::write(&tmp, serde_json::to_vec_pretty(&now)?)?;
        std::fs::rename(tmp, p)?;
        Ok(())
    }
}

/// "path|size|mtime" for a source file: changes when the file does.
pub fn source_key(src: &Path) -> Option<String> {
    let m = std::fs::metadata(src).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?;
    Some(format!("{}|{}|{}.{:09}", src.display(), m.len(), t.as_secs(), t.subsec_nanos()))
}

/// The name a store file is shown by: the file it came from ("Kick 01.wav"), else its store name.
pub fn store_label(file: &str) -> String {
    let n = file.strip_prefix(STORE).unwrap_or(file);
    // The window asks for labels while drawing: read the index again only when it changed on disk.
    static CACHE: OnceLock<Mutex<(PathBuf, Option<std::time::SystemTime>, BTreeMap<String, String>)>> = OnceLock::new();
    let r = root();
    let p = index_path(&r);
    let stamp = std::fs::metadata(&p).and_then(|m| m.modified()).ok();
    let mut c = CACHE.get_or_init(|| Mutex::new((PathBuf::new(), None, BTreeMap::new()))).lock().unwrap_or_else(|e| e.into_inner());
    if c.0 != p || c.1 != stamp {
        *c = (p, stamp, StoreIndex::load(&r).names);
    }
    c.2.get(n).cloned().unwrap_or_else(|| n.to_string())
}

/// `<project>/adopted.json`: the project files `sj library adopt` moved into the store (the name a song version
/// used -> its store name), so older versions still play after the project's `sounds/` folder is gone.
pub fn adopted_path(project: &Path) -> PathBuf {
    project.join("adopted.json")
}

pub fn load_adopted(project: &Path) -> BTreeMap<String, String> {
    std::fs::read(adopted_path(project)).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default()
}

/// The store file an adopted project file went to, if the project has one (read again only when it changes).
pub fn adopted(project: &Path, file: &str) -> Option<PathBuf> {
    type Seen = Vec<(PathBuf, Option<std::time::SystemTime>, BTreeMap<String, String>)>;
    static SEEN: OnceLock<Mutex<Seen>> = OnceLock::new();
    let p = adopted_path(project);
    let m = std::fs::metadata(&p).and_then(|m| m.modified()).ok()?;
    let mut seen = SEEN.get_or_init(|| Mutex::new(vec![])).lock().unwrap_or_else(|e| e.into_inner());
    let at = match seen.iter().position(|(d, t, _)| d == project && *t == Some(m)) {
        Some(i) => i,
        None => {
            seen.retain(|(d, _, _)| d != project);
            seen.push((project.to_path_buf(), Some(m), load_adopted(project)));
            seen.len() - 1
        }
    };
    let map = &seen[at].2;
    let n = map.get(file).or_else(|| {
        // A song naming "sounds/x.wav" for what was kept as "sounds/x.flac".
        let f = Path::new(file);
        f.extension().is_some_and(|e| e.eq_ignore_ascii_case("wav")).then(|| map.get(&*f.with_extension("flac").to_string_lossy())).flatten()
    })?;
    Some(store_dir().join(n.strip_prefix(STORE).unwrap_or(n)))
}

/// What to save: a definition whose files are paths (absolute, or relative to `base`).
pub enum NewDef<'a> {
    Kit(&'a KitDef),
    Sampler(&'a SamplerDef),
    /// A Faust instrument's version folder.
    Instrument(&'a Path),
    /// One sound file, played as a kit with one row.
    Sound(&'a Path),
}

#[derive(Clone, Debug, Default)]
pub struct Meta {
    pub tags: Vec<String>,
    pub description: String,
    pub source: String,
    pub licence: String,
}

/// Adds or updates `name`. The same content as its newest version changes nothing; a newest version no song
/// uses is replaced; otherwise it becomes the next version. Returns the entry and whether it is new.
pub fn add(root: &Path, name: &str, kind_def: NewDef, base: Option<&Path>, meta: Meta) -> Result<(Entry, bool)> {
    check_name(name)?;
    let mut cat = Catalog::load(root)?;
    let at = |f: &str| crate::tracks::resolve_file(base, f);
    let mut files: Vec<String> = vec![];
    let put = |p: &Path, files: &mut Vec<String>| -> Result<String> {
        let n = store_file(root, p)?;
        if !files.contains(&n) {
            files.push(n.clone());
        }
        Ok(n)
    };
    let (kind, def_file, json, inst_dir, range): (&str, &str, Vec<u8>, Option<&Path>, Option<[u8; 2]>) = match kind_def {
        NewDef::Kit(k) => {
            let mut k = k.clone();
            k.id = name.to_string();
            for r in k.rows.values_mut() {
                r.file = put(&at(&r.file), &mut files)?;
                for a in r.alt.iter_mut() {
                    *a = put(&at(a), &mut files)?;
                }
            }
            ("kit", "kit.json", serde_json::to_vec_pretty(&k)?, None, None)
        }
        NewDef::Sampler(s) => {
            let mut s = s.clone();
            s.id = name.to_string();
            for z in s.zones.iter_mut() {
                z.file = put(&at(&z.file), &mut files)?;
            }
            let range = Some([s.zones.iter().map(|z| z.lo).min().unwrap_or(0), s.zones.iter().map(|z| z.hi).max().unwrap_or(127)]);
            ("sampler", "sampler.json", serde_json::to_vec_pretty(&s)?, None, range)
        }
        NewDef::Sound(p) => {
            let f = put(&at(&p.to_string_lossy()), &mut files)?;
            let mut rows = BTreeMap::new();
            rows.insert("hit".to_string(), crate::tracks::KitRow { file: f, ..Default::default() });
            let k = KitDef { id: name.to_string(), rows };
            ("sound", "sound.json", serde_json::to_vec_pretty(&k)?, None, None)
        }
        NewDef::Instrument(d) => {
            let m = inst::faust::read_manifest(d).with_context(|| format!("{} is not an instrument's folder", d.display()))?;
            for f in instrument_files(d) {
                put(&d.join(&f), &mut files)?;
            }
            ("instrument", "", vec![], Some(d), Some(m.range))
        }
    };
    let latest = cat.latest(name).cloned();
    if let Some(l) = &latest {
        if l.kind != kind {
            bail!("the library's '{name}' is a {}, not a {kind}. Give this one another name", l.kind);
        }
        let same_def = match inst_dir {
            Some(_) => true,
            None => std::fs::read(l.dir(root).join(def_file)).ok().as_deref() == Some(json.as_slice()),
        };
        let mut a = l.files.clone();
        let mut b = files.clone();
        a.sort();
        b.sort();
        if same_def && a == b {
            let mut e = l.clone();
            let mut changed = false;
            if !meta.description.is_empty() && meta.description != e.description { e.description = meta.description.clone(); changed = true; }
            if !meta.tags.is_empty() && meta.tags != e.tags { e.tags = meta.tags.clone(); changed = true; }
            if !meta.source.is_empty() && meta.source != e.source { e.source = meta.source.clone(); changed = true; }
            if !meta.licence.is_empty() && meta.licence != e.licence { e.licence = meta.licence.clone(); changed = true; }
            if changed {
                *cat.entries.iter_mut().find(|x| x.name == e.name && x.version == e.version).unwrap() = e.clone();
                cat.save(root)?;
            }
            return Ok((e, false));
        }
    }
    let (version, replace) = match &latest {
        Some(l) if l.used_by.is_empty() => (l.version, true),
        Some(l) => (l.version + 1, false),
        None => (1, false),
    };
    let keep = |new: &str, old: Option<&String>| if new.is_empty() { old.cloned().unwrap_or_default() } else { new.to_string() };
    let e = Entry {
        name: name.to_string(),
        kind: kind.to_string(),
        version,
        tags: if meta.tags.is_empty() { latest.as_ref().map(|l| l.tags.clone()).unwrap_or_default() } else { meta.tags },
        description: keep(&meta.description, latest.as_ref().map(|l| &l.description)),
        source: keep(&meta.source, latest.as_ref().map(|l| &l.source)),
        licence: keep(&meta.licence, latest.as_ref().map(|l| &l.licence)),
        files,
        used_by: vec![],
        saved: std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0),
        range,
    };
    let dir = e.dir(root);
    if dir.exists() {
        std::fs::remove_dir_all(&dir)?;
    }
    std::fs::create_dir_all(&dir)?;
    match inst_dir {
        Some(src) => {
            for f in instrument_files(src) {
                let n = hash_name(&src.join(&f))?;
                std::fs::copy(root.join("store").join(&n), dir.join(&f))?;
            }
            // The program names itself by its manifest id; the library's name is what songs use.
            let mut m = inst::faust::read_manifest(&dir)?;
            m.id = name.to_string();
            inst::faust::write_manifest(&dir, &m)?;
        }
        None => std::fs::write(dir.join(def_file), &json)?,
    }
    if replace {
        cat.entries.retain(|x| !(x.name == name && x.version == version));
    }
    cat.entries.push(e.clone());
    cat.save(root)?;
    Ok((e, true))
}

fn instrument_files(d: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(d)
        .map(|r| r.filter_map(|e| e.ok()).filter(|e| e.path().is_file()).map(|e| e.file_name().to_string_lossy().into_owned()).collect())
        .unwrap_or_default();
    v.retain(|f| f.starts_with("instrument.") || f == "manifest.json");
    v.sort();
    v
}

pub fn check_name(name: &str) -> Result<()> {
    if name.is_empty() || !name.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') || name.starts_with('-') {
        bail!("a library name is lowercase letters, digits and dashes, like 'violins-long' (got '{name}')");
    }
    Ok(())
}

// ---------------------------------------------------------------- the seeded library (format 0)

/// Moves a format-0 library (kits/, samplers/, instruments/ with files beside their json) to format 1. Files go
/// into the store as clones; the old folders are moved under `format-0/` (nothing is deleted). Returns what it did.
pub fn migrate(root: &Path) -> Result<Vec<String>> {
    let p = Catalog::path(root);
    let v: serde_json::Value = serde_json::from_slice(&std::fs::read(&p).with_context(|| format!("no catalog at {}", p.display()))?)?;
    let f = v.get("format").and_then(|f| f.as_str()).unwrap_or_default().to_string();
    if f == FORMAT {
        return Ok(vec!["The library is already in the current format.".into()]);
    }
    if f != "superjam-library/0" {
        bail!("unknown library format '{f}'");
    }
    let old: Vec<serde_json::Value> = v.get("entries").and_then(|e| e.as_array()).cloned().unwrap_or_default();
    // Start the new catalog beside the old one, then swap.
    let backup = root.join("format-0");
    std::fs::create_dir_all(&backup)?;
    std::fs::copy(&p, backup.join("catalog.json"))?;
    Catalog { format: FORMAT.into(), entries: vec![] }.save(root)?;
    let mut lines = vec![];
    let s = |e: &serde_json::Value, k: &str| e.get(k).and_then(|x| x.as_str()).unwrap_or_default().to_string();
    for e in &old {
        let kind = s(e, "kind");
        let name = s(e, "name");
        let rel = s(e, "path");
        let src = root.join(&rel);
        let meta = Meta {
            tags: e.get("tags").and_then(|t| t.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default(),
            description: s(e, "about"),
            source: s(e, "source"),
            licence: s(e, "licence"),
        };
        let r = match kind.as_str() {
            "kit" => {
                let k: KitDef = serde_json::from_slice(&std::fs::read(src.join("kit.json"))?)?;
                add(root, &name, NewDef::Kit(&k), Some(&src), meta)
            }
            "sampler" => {
                let sm: SamplerDef = serde_json::from_slice(&std::fs::read(src.join("sampler.json"))?)?;
                add(root, &name, NewDef::Sampler(&sm), Some(&src), meta)
            }
            "instrument" => {
                // Every version folder becomes a version, in order.
                let mut vs: Vec<u32> = std::fs::read_dir(&src)?
                    .filter_map(|d| d.ok()?.file_name().to_str()?.strip_prefix('v')?.parse().ok())
                    .collect();
                vs.sort();
                let mut last = None;
                for ver in vs {
                    let d = src.join(format!("v{ver}"));
                    if !d.join("manifest.json").is_file() {
                        continue;
                    }
                    // Each older version counts as used, so the next one becomes a new version.
                    let r = add(root, &name, NewDef::Instrument(&d), None, meta.clone())?;
                    let mut cat = Catalog::load(root)?;
                    if let Some(x) = cat.entries.iter_mut().find(|x| x.name == name && x.version == r.0.version) {
                        x.used_by.push("(seeded)".into());
                    }
                    cat.save(root)?;
                    last = Some(r);
                }
                let mut cat = Catalog::load(root)?;
                for x in cat.entries.iter_mut().filter(|x| x.name == name) {
                    x.used_by.retain(|u| u != "(seeded)");
                }
                cat.save(root)?;
                last.ok_or_else(|| anyhow!("{name} has no versions"))
            }
            _ => {
                lines.push(format!("left {name} ({kind}) where it is"));
                continue;
            }
        };
        let (en, _) = r.with_context(|| format!("moving {name}"))?;
        lines.push(format!("{} ({}, {} files)", en.id(), en.kind, en.files.len()));
    }
    for d in ["kits", "samplers", "instruments"] {
        let from = root.join(d);
        if from.is_dir() {
            std::fs::rename(&from, backup.join(d))?;
        }
    }
    if root.join("README.md").is_file() {
        std::fs::rename(root.join("README.md"), backup.join("README.md"))?;
    }
    std::fs::write(root.join("README.md"), README)?;
    Ok(lines)
}

pub const README: &str = "# SuperJam's shared sound library

Sounds any song on this Mac can play, so nothing is downloaded or made twice. Songs play them as `lib:<name>`
(stored as `lib:<name>@<version>`, so a song keeps sounding the same when an entry gets a new version).

- `catalog.json`: every entry and version: name, kind (kit, sampler, instrument, sound), tags, description, source,
  licence, its files and the songs that use it.
- `store/<hash>.<ext>`: every file once, named by its content.
- `entries/<name>/v<N>/`: what a version plays (`kit.json`, `sampler.json`, `sound.json` naming store files, or a
  Faust instrument's program).
- `downloads/<source>/`: files as fetched from the web, each folder with `SOURCE.md` (address, licence, date). Look
  here before downloading; put new downloads here, never in a work folder.

Use the tools, not the files: `search_sounds` finds entries, `save_sound` adds a kit, sampler, instrument or sound
file (and points the song at it), `gather_sounds` copies what a song uses into it before sending it to someone,
`sj library` lists or searches from the command line. Never put pieces of a copyrighted record here.
";
