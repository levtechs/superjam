//! The session folder. The player and the tool server are separate programs;
//! this folder is what they share.

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::fs::File;
use std::io::Write;
use std::path::PathBuf;

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq)]
pub struct LoopCfg {
    /// A recording to use as the guitar loop instead of the built-in riff.
    #[serde(default)]
    pub guitar_wav: Option<String>,
    /// A groove file to use instead of the standard one.
    #[serde(default)]
    pub groove: Option<String>,
    #[serde(default)]
    pub start_bar: u32,
    #[serde(default = "four")]
    pub bars: u32,
    /// A section of the session's song to use as the loop instead.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    /// Tempo for the practice loop; without it the groove plays as recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bpm: Option<f64>,
    /// The style the practice drummer was asked for ("funk"), for display.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub style: Option<String>,
}
fn four() -> u32 {
    4
}

impl Default for LoopCfg {
    fn default() -> Self {
        Self { guitar_wav: None, groove: None, start_bar: 0, bars: 4, section: None, bpm: None, style: None }
    }
}

/// One block sitting in a chain.
#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Slot {
    pub block: String,
    pub version: u32,
    /// The version the human last accepted. A slot whose `version` differs is a draft.
    #[serde(default)]
    pub accepted: Option<u32>,
    /// -1 to 1.
    pub slider: f32,
    #[serde(default)]
    pub options: BTreeMap<String, f32>,
    /// Who made it.
    #[serde(default)]
    pub by: String,
}

impl Slot {
    pub fn is_draft(&self) -> bool {
        self.accepted != Some(self.version)
    }
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct BlockEntry {
    pub name: String,
    pub target: String,
    pub versions: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct State {
    /// Goes up by one with every change.
    #[serde(default)]
    pub rev: u64,
    #[serde(default, rename = "loop")]
    pub loop_cfg: LoopCfg,
    #[serde(default)]
    pub gains_db: BTreeMap<String, f32>,
    #[serde(default)]
    pub mute: BTreeSet<String>,
    #[serde(default)]
    pub solo: Option<String>,
    /// Pan per target (-1 left .. 1 right), set with set_mix pan.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub pans: BTreeMap<String, f32>,
    #[serde(default)]
    pub chains: BTreeMap<String, Vec<Slot>>,
    #[serde(default)]
    pub blocks: BTreeMap<String, BlockEntry>,
}

impl State {
    pub fn find(&self, block: &str) -> Option<(String, usize)> {
        for (t, slots) in &self.chains {
            if let Some(i) = slots.iter().position(|s| s.block == block) {
                return Some((t.clone(), i));
            }
        }
        None
    }

    pub fn slot_mut(&mut self, block: &str) -> Option<&mut Slot> {
        let (t, i) = self.find(block)?;
        self.chains.get_mut(&t)?.get_mut(i)
    }
}

#[derive(Clone)]
pub struct Session {
    pub dir: PathBuf,
    /// True when no folder was named: the session is whichever project the
    /// window has open, and follows it when the person opens another.
    pub followed: bool,
}

/// A project: a folder named `<name>.sj` holding everything about one jam or song.
#[derive(Clone, Debug)]
pub struct Project {
    pub name: String,
    pub dir: PathBuf,
    pub changed: std::time::SystemTime,
}

/// Where projects and the note of which one is open live (`SJ_PROJECTS`, else the data folder).
pub fn home() -> PathBuf {
    // Always a full path: the note of which project is open must mean the same from any folder.
    let dir = std::env::var("SJ_PROJECTS").ok().map(PathBuf::from).unwrap_or_else(render::sources::data_dir);
    std::path::absolute(&dir).unwrap_or(dir)
}

pub fn projects_dir() -> PathBuf {
    home().join("projects")
}

/// The project the window has open, when there is one and it still exists.
pub fn current() -> Option<PathBuf> {
    let text = std::fs::read_to_string(home().join("current")).ok()?;
    if text.trim().is_empty() {
        return None;
    }
    let dir = PathBuf::from(text.trim());
    if dir.is_absolute() && dir.is_dir() {
        return Some(dir);
    }
    // A note from before the projects folder was moved or named differently: look for the same project here.
    let here = projects_dir().join(dir.file_name()?);
    here.is_dir().then_some(here)
}

/// Notes which project is open, so `sj` with no folder named works on it.
pub fn set_current(dir: &std::path::Path) -> Result<()> {
    std::fs::create_dir_all(home())?;
    let tmp = home().join("current.tmp");
    let dir = std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf());
    std::fs::write(&tmp, dir.to_string_lossy().as_bytes())?;
    std::fs::rename(&tmp, home().join("current"))?;
    Ok(())
}

/// The folder used when none is named: the open project, else the standard session.
pub fn standard_dir() -> PathBuf {
    current().unwrap_or_else(|| render::sources::data_dir().join("session"))
}

pub fn project_name(dir: &std::path::Path) -> String {
    let stem = if dir.extension().is_some_and(|e| e == "sj") { dir.file_stem() } else { dir.file_name() };
    stem.map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "project".into())
}

/// Every project in the projects folder, the most recently changed first.
pub fn projects() -> Vec<Project> {
    let mut out = Vec::new();
    let Ok(rd) = std::fs::read_dir(projects_dir()) else { return out };
    for e in rd.flatten() {
        let dir = e.path();
        if !dir.is_dir() || dir.extension().is_none_or(|x| x != "sj") {
            continue;
        }
        let changed = ["state.json", "song.json", "ideas.json"]
            .iter()
            .filter_map(|f| std::fs::metadata(dir.join(f)).and_then(|m| m.modified()).ok())
            .max()
            .or_else(|| e.metadata().and_then(|m| m.modified()).ok())
            .unwrap_or(std::time::UNIX_EPOCH);
        out.push(Project { name: project_name(&dir), dir, changed });
    }
    out.sort_by(|a, b| b.changed.cmp(&a.changed));
    out
}

/// Makes a new, empty project folder and returns it. The name is cleaned for
/// use as a folder name and numbered when it is taken.
pub fn new_project(name: &str) -> Result<PathBuf> {
    let clean: String = name.chars().map(|c| if c.is_alphanumeric() || " -_'".contains(c) { c } else { ' ' }).collect();
    let clean = clean.split_whitespace().collect::<Vec<_>>().join(" ");
    let base = if clean.is_empty() { "Jam".to_string() } else { clean.chars().take(60).collect() };
    let root = projects_dir();
    std::fs::create_dir_all(&root).with_context(|| format!("cannot create {}", root.display()))?;
    let mut n = 1;
    loop {
        let name = if n == 1 { base.clone() } else { format!("{base} {n}") };
        let dir = root.join(format!("{name}.sj"));
        if !dir.exists() {
            std::fs::create_dir_all(dir.join("blocks"))?;
            return Ok(dir);
        }
        n += 1;
    }
}

/// Renames a project's folder to `<name>.sj` beside it. Fails when that name is taken.
/// Do not rename the project a window has open: its threads keep writing to the old folder.
pub fn rename_project(dir: &std::path::Path, name: &str) -> Result<PathBuf> {
    let clean: String = name.chars().map(|c| if c.is_alphanumeric() || " -_'".contains(c) { c } else { ' ' }).collect();
    let clean: String = clean.split_whitespace().collect::<Vec<_>>().join(" ").chars().take(60).collect();
    anyhow::ensure!(!clean.is_empty(), "the name is empty");
    let parent = dir.parent().ok_or_else(|| anyhow::anyhow!("the project has no folder around it"))?;
    let to = parent.join(format!("{clean}.sj"));
    if to == dir {
        return Ok(to);
    }
    anyhow::ensure!(!to.exists(), "there is already a project called \"{clean}\"");
    std::fs::rename(dir, &to).with_context(|| format!("cannot rename {}", dir.display()))?;
    if current().is_some_and(|c| c == dir) {
        set_current(&to)?;
    }
    Ok(to)
}

/// Keeps a project folder to what the person made, once per process and project: caches an older
/// SuperJam kept inside it go, song versions are gzipped, and its WAVs become FLAC in the background.
fn tidy(dir: &std::path::Path) {
    static DONE: std::sync::Mutex<Vec<PathBuf>> = std::sync::Mutex::new(vec![]);
    {
        let mut d = DONE.lock().unwrap_or_else(|e| e.into_inner());
        if d.iter().any(|p| p == dir) {
            return;
        }
        d.push(dir.to_path_buf());
    }
    song::cache::tidy_project(dir);
    song::store::compress_old_versions(dir);
    crate::convert::sounds_to_flac_in_background(dir);
}

impl Session {
    /// Opens the session folder: the one given, `SJ_SESSION`, the project the window has open, or the standard one.
    pub fn open(dir: Option<PathBuf>) -> Result<Self> {
        let named = dir.or_else(|| std::env::var("SJ_SESSION").ok().map(PathBuf::from));
        let followed = named.is_none();
        let dir = named.unwrap_or_else(standard_dir);
        std::fs::create_dir_all(dir.join("blocks")).with_context(|| format!("cannot create {}", dir.display()))?;
        tidy(&dir);
        if !followed {
            crate::listing::noted(&dir);
        }
        Ok(Self { dir, followed })
    }

    pub fn state_path(&self) -> PathBuf {
        self.dir.join("state.json")
    }

    pub fn block_dir(&self, id: &str, version: u32) -> PathBuf {
        self.dir.join("blocks").join(id).join(format!("v{version}"))
    }

    /// Where renders nobody asked to keep go: the project's cache folder, outside the project (made here).
    pub fn renders_dir(&self) -> PathBuf {
        let d = song::cache::renders_dir(&self.dir);
        let _ = std::fs::create_dir_all(&d);
        d
    }

    /// Where exports go when no file is named.
    pub fn exports_dir(&self) -> PathBuf {
        let d = self.dir.join("exports");
        let _ = std::fs::create_dir_all(&d);
        d
    }

    pub fn load(&self) -> Result<State> {
        match std::fs::read_to_string(self.state_path()) {
            Ok(s) => serde_json::from_str(&s).context("state.json is damaged"),
            Err(_) => Ok(State::default()),
        }
    }

    fn save(&self, st: &State) -> Result<()> {
        let tmp = self.dir.join(format!("state.json.tmp{}", std::process::id()));
        std::fs::write(&tmp, serde_json::to_string_pretty(st)?)?;
        std::fs::rename(&tmp, self.state_path())?;
        Ok(())
    }

    /// Changes the state under a lock, so the player and a tool call cannot
    /// overwrite each other.
    pub fn update<T>(&self, f: impl FnOnce(&mut State) -> Result<T>) -> Result<T> {
        let lock = File::create(self.dir.join("lock"))?;
        lock.lock()?;
        let res = (|| {
            let mut st = self.load()?;
            let out = f(&mut st)?;
            st.rev += 1;
            self.save(&st)?;
            Ok(out)
        })();
        let _ = lock.unlock();
        res
    }

    /// Appends one line to the session log (used to measure how well agents do).
    pub fn log(&self, entry: &serde_json::Value) {
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(self.dir.join("log.jsonl")) {
            let _ = writeln!(f, "{entry}");
        }
    }
}

pub fn now_ms() -> u128 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0)
}
