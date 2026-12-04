//! The song's own tracks (`Song::tracks`, `Song::buses`) to one stereo sound: every clip of every track in every
//! place its section plays, each track through its blocks, ducking, level, pan and sends, then the buses, summed.
//!
//! Work is kept between renders at two levels: a rendered clip (notes through a sound, a cut of a recording) by
//! what it holds and the tempo it plays at, and a finished track by everything that went into it. A changed note
//! makes one clip and one track again; a section that repeats renders its clips once.

use crate::model::{Song, TPQ};
use crate::perform::{Performance, Placed};
use crate::tracks::{AudioClip, Bus, Clip, Curve, Duck, Fx, Key, KitDef, Library, NoteClip, SamplerDef, Track, resolve_file};
use anyhow::{Context, Result, anyhow, bail};
use kit::Stem;
use pedal::{BlockDef, BlockRt};
use std::collections::{BTreeMap, HashMap};
use std::hash::Hasher;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

/// Finds a block by the id a track names (`Fx::block`): its program, and a stamp that changes when the block does
/// (so a revised block is heard).
pub type Resolve<'a> = &'a (dyn Fn(&str) -> Result<(BlockDef, String)> + Sync);

/// Called with every track as soon as it is made (muted ones too), from several threads at once: the track, its
/// sound as it goes to its output (after its blocks, level and pan) and the stretches that hold sound. The sound is
/// let go after the call (unless the render keeps it), so a caller that measures or writes each track here never
/// holds more than a few whole tracks at once.
pub type Each<'a> = &'a (dyn Fn(&Track, &Stem, &[(usize, usize)]) + Sync);
/// Called with every bus something reached and that is not muted, after its blocks, level and pan.
pub type EachBus<'a> = &'a (dyn Fn(&Bus, &Stem) + Sync);

/// The song's tracks mixed, and each track as it goes to its output (after its blocks, level and pan).
pub struct FreeMix {
    /// The whole song long (`ceil(total_s * rate)` frames).
    pub stereo: Stem,
    /// (track id, its sound) for every track, muted ones too.
    pub tracks: Vec<(String, Arc<Stem>)>,
    /// Things worth telling (a note a sound cannot play, an unknown bus).
    pub notes: Vec<String>,
    /// (bus name, its sound after its blocks, level and pan, as it goes on to the master or the next bus) for
    /// every bus something reached; a muted bus is left out.
    pub buses: Vec<(String, Arc<Stem>)>,
    /// How far each ducked track or bus is pushed down, per place a section plays.
    pub ducks: Vec<DuckMeter>,
    /// For each of `tracks`, the stretches that hold sound (frames); outside them the track is silent.
    pub(crate) sounding: Vec<Arc<Vec<(usize, usize)>>>,
    /// Only from `render_live`: each track and bus straight to the master on its own, for the player.
    pub live: Vec<render::mix::FreeStem>,
}

/// How a track or bus with `duck` is pushed down: the gain the duck applies (0 dB = untouched), per place a
/// section plays.
#[derive(Clone, Debug, PartialEq)]
pub struct DuckMeter {
    /// Track id, or bus name for a bus.
    pub id: String,
    pub bus: bool,
    /// The track or bus it ducks under.
    pub by: String,
    /// (section id, which time it plays from 0, deepest dip in dB, average gain in dB over the place).
    pub sections: Vec<(String, usize, f32, f32)>,
}

fn duck_meter(id: &str, bus: bool, d: &Duck, ctx: &Ctx) -> Option<DuckMeter> {
    let g = duck_gain(d, ctx)?;
    let r = ctx.rate as f64;
    let sections = ctx
        .perf
        .placed
        .iter()
        .map(|p| {
            let a = ((p.start_s * r).round() as usize).min(g.len());
            let b = (((p.start_s + p.len_s) * r).round() as usize).min(g.len());
            let part = &g[a..b];
            let min = part.iter().fold(1.0f32, |m, &x| m.min(x));
            let avg = if part.is_empty() { 1.0 } else { (part.iter().map(|&x| x as f64).sum::<f64>() / part.len() as f64) as f32 };
            (p.id.clone(), p.nth, 20.0 * min.max(1e-6).log10(), 20.0 * avg.max(1e-6).log10())
        })
        .collect();
    Some(DuckMeter { id: id.to_string(), bus, by: d.by.clone(), sections })
}

/// How loud a track is: its peak over the song and its loudness in each place a section plays.
#[derive(Clone, Debug, PartialEq)]
pub struct TrackMeter {
    pub id: String,
    pub name: String,
    pub peak_db: f32,
    /// (section id, which time it plays (0 the first), loudness over the whole section in LUFS, silence counted;
    /// -70 when silent there).
    pub sections: Vec<(String, usize, f32)>,
}

const BLOCK: usize = 64;
const GUARD_S: f64 = 0.005;
const NOTE_TAIL_S: f64 = 1.5;

fn db(x: f32) -> f32 {
    10f32.powf(x / 20.0)
}

fn hash_of(parts: &[&dyn erased::H]) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for p in parts {
        p.feed(&mut h);
    }
    h.finish()
}

mod erased {
    pub trait H {
        fn feed(&self, h: &mut std::collections::hash_map::DefaultHasher);
    }
    impl<T: std::hash::Hash + ?Sized> H for T {
        fn feed(&self, h: &mut std::collections::hash_map::DefaultHasher) {
            self.hash(h)
        }
    }
}

fn json<T: serde::Serialize>(v: &T) -> String {
    serde_json::to_string(v).unwrap_or_default()
}

/// Size and time of a file, so that a changed file is read again.
fn stamp(p: &Path) -> (u64, u128) {
    // A sound converted to FLAC is stamped by its FLAC.
    let m = std::fs::metadata(kit::sound_file::find(p)).ok();
    (m.as_ref().map(|m| m.len()).unwrap_or(0), m.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0))
}

fn tick_s(p: &Placed, ticks: f64) -> f64 {
    ticks / TPQ as f64 * 60.0 / p.tempo
}

fn bar_beats(p: &Placed) -> f64 {
    p.meter[0] as f64 * 4.0 / p.meter[1].max(1) as f64
}

/// Phase times printed to stderr when `SJ_TIMES` is set.
pub struct Lap {
    what: &'static str,
    t: Mutex<std::time::Instant>,
    on: bool,
}

impl Lap {
    pub fn new(what: &'static str) -> Self {
        Lap { what, t: Mutex::new(std::time::Instant::now()), on: std::env::var_os("SJ_TIMES").is_some() }
    }
    pub fn at(&self, phase: &str) {
        if self.on {
            let mut t = self.t.lock().unwrap();
            let mem = if std::env::var_os("SJ_MEM").is_some() {
                let out = std::process::Command::new("ps").args(["-o", "rss=", "-p", &std::process::id().to_string()]).output();
                let kept = format!("clips {} MB, bus pieces {} MB, tracks {} MB kept", chunks().lock().unwrap().bytes >> 20, fx_pieces().lock().unwrap().bytes >> 20, lasts().lock().unwrap().bytes >> 20);
                out.ok().and_then(|o| String::from_utf8_lossy(&o.stdout).trim().parse::<u64>().ok()).map(|kb| format!(" ({} MB in use; {kept})", kb / 1024)).unwrap_or_default()
            } else {
                String::new()
            };
            eprintln!("[{}] {phase}: {:.0} ms{mem}", self.what, t.elapsed().as_secs_f64() * 1000.0);
            *t = std::time::Instant::now();
        }
    }
}

// ---------------------------------------------------------------- caches

static LEAN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Keeps the memory caches small, for a process that renders once or a few times and then
/// ends (`sj call`, `sj run`, the MCP server): its next render starts warm from the piece files
/// on disk anyway, so holding every track in memory only costs the machine RAM. The window
/// keeps the large caches, where a one-note change is heard from memory. Call before the
/// first render.
pub fn lean() {
    LEAN.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// A cache's size: `full`, or an eighth of it (at least 32 MB) in a lean process.
fn cap(full: usize) -> usize {
    if LEAN.load(std::sync::atomic::Ordering::Relaxed) { (full / 8).max(32 << 20) } else { full }
}

struct Lru<V> {
    map: HashMap<u64, (V, u64, usize)>,
    tick: u64,
    bytes: usize,
    cap: usize,
}

impl<V: Clone> Lru<V> {
    fn new(cap: usize) -> Self {
        Self { map: HashMap::new(), tick: 0, bytes: 0, cap }
    }
    fn get(&mut self, k: u64) -> Option<V> {
        self.tick += 1;
        let t = self.tick;
        self.map.get_mut(&k).map(|e| {
            e.1 = t;
            e.0.clone()
        })
    }
    fn put(&mut self, k: u64, v: V, size: usize) {
        self.tick += 1;
        if let Some(old) = self.map.insert(k, (v, self.tick, size)) {
            self.bytes -= old.2;
        }
        self.bytes += size;
        while self.bytes > self.cap && self.map.len() > 1 {
            let Some(oldest) = self.map.iter().min_by_key(|(_, e)| e.1).map(|(k, _)| *k) else { break };
            if let Some(e) = self.map.remove(&oldest) {
                self.bytes -= e.2;
            }
        }
    }
}

/// A rendered clip: its sound, starting `offset_s` after the start of its section.
struct Chunk {
    offset_s: f64,
    st: Stem,
}

fn chunks() -> &'static Mutex<Lru<Arc<Chunk>>> {
    static C: OnceLock<Mutex<Lru<Arc<Chunk>>>> = OnceLock::new();
    // A quarter even when lean: a song repeats its clips across sections, and each one found here is not made again.
    C.get_or_init(|| Mutex::new(Lru::new(if LEAN.load(std::sync::atomic::Ordering::Relaxed) { 128 << 20 } else { 512 << 20 })))
}

struct Decoded {
    rate: f64,
    /// One or two channels.
    ch: Vec<Vec<f32>>,
}

/// A WAV file, read once while it stays the same.
fn decoded_cache() -> &'static Mutex<Lru<Arc<Decoded>>> {
    static C: OnceLock<Mutex<Lru<Arc<Decoded>>>> = OnceLock::new();
    // Kept whole even when lean: one long recording is often cut into many clips, and reading it again for each one
    // costs seconds.
    C.get_or_init(|| Mutex::new(Lru::new(256 << 20)))
}

fn decoded(path: &Path) -> Result<Arc<Decoded>> {
    let c = decoded_cache();
    let path = &kit::sound_file::find(path);
    let key = hash_of(&[&path, &stamp(path)]);
    if let Some(d) = c.lock().unwrap().get(key) {
        return Ok(d);
    }
    let s = kit::sound_file::read(path)?;
    let ch = if s.channels >= 2 { vec![s.channel(0), s.channel(1)] } else { vec![s.samples] };
    let d = Arc::new(Decoded { rate: s.rate as f64, ch });
    let size = d.ch.iter().map(|c| c.len() * 4).sum();
    c.lock().unwrap().put(key, d.clone(), size);
    Ok(d)
}

// ---------------------------------------------------------------- sounds

/// Where SuperJam's own kits are: `assets/kits/<id>` beside the sources, or `Resources/kits/<id>` in the app.
pub fn builtin_kit_dir(id: &str) -> Option<PathBuf> {
    let mut places = Vec::new();
    if let Ok(p) = std::env::var("SJ_ASSETS") {
        places.push(PathBuf::from(p).join("kits"));
    }
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("../Resources/kits"))) {
        places.push(d);
    }
    places.push(Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/kits"));
    places.into_iter().map(|p| p.join(id)).find(|p| p.join("kit.json").is_file())
}

/// What plays a track's notes.
enum Sound {
    Inst(Arc<dyn inst::Instrument>),
    /// The multi-microphone acoustic kit, with each microphone's level in dB (the track's `mics`).
    Naked(BTreeMap<String, f32>),
    /// A kit made of files, and the folder its files are named from.
    Kit(KitDef, Option<PathBuf>),
    Sampler(SamplerDef),
}

fn sound(name: &str, lib: &Library) -> Result<Sound> {
    let n = name.trim();
    // The shared sound library (library worker's one change here).
    if crate::library::is_lib(n) {
        return Ok(match crate::library::resolve(n)?.1 {
            crate::library::Def::Kit(k) => Sound::Kit(k, None),
            crate::library::Def::Sampler(s) => Sound::Sampler(s),
            crate::library::Def::Instrument(d) => Sound::Inst(crate::library::instrument(&d)?),
        });
    }
    if let Some(id) = n.strip_prefix("kit:") {
        if id == "naked-drums" {
            return Ok(Sound::Naked(BTreeMap::new()));
        }
        if let Some(k) = lib.kits.get(id) {
            return Ok(Sound::Kit(k.clone(), None));
        }
        if let Some(dir) = builtin_kit_dir(id) {
            let k: KitDef = serde_json::from_slice(&std::fs::read(dir.join("kit.json"))?).with_context(|| format!("the kit '{id}' is damaged"))?;
            return Ok(Sound::Kit(k, Some(dir)));
        }
        bail!("there is no kit called '{id}'");
    }
    if let Some(id) = n.strip_prefix("sampler:") {
        return lib.samplers.get(id).cloned().map(Sound::Sampler).ok_or_else(|| anyhow!("there is no sampler called '{id}'"));
    }
    Ok(Sound::Inst(crate::render::instrument(n)?))
}

/// Something that changes when the sound does (for the caches).
fn sound_stamp(name: &str, lib: &Library, dir: Option<&Path>) -> String {
    let n = name.trim();
    let files = |files: Vec<&str>, base: Option<&Path>| -> String { files.iter().map(|f| format!("{:?}", stamp(&resolve_file(base, f)))).collect::<Vec<_>>().join(",") };
    if let Some(id) = n.strip_prefix("kit:") {
        if let Some(k) = lib.kits.get(id) {
            return format!("{}{}", json(k), files(k.rows.values().flat_map(|r| std::iter::once(r.file.as_str()).chain(r.alt.iter().map(|s| s.as_str()))).collect(), dir));
        }
        if let Some(d) = builtin_kit_dir(id) {
            return format!("{:?}", stamp(&d.join("kit.json")));
        }
    }
    if let Some(id) = n.strip_prefix("sampler:")
        && let Some(s) = lib.samplers.get(id)
    {
        return format!("{}{}", json(s), files(s.zones.iter().map(|z| z.file.as_str()).collect(), dir));
    }
    if crate::library::is_lib(n) {
        return crate::library::stamp(n);
    }
    inst::cache_key(n)
}

/// The acoustic kit's key for a row name ("kick", "snare", "hat", ... or the drum tab's codes).
fn naked_key(row: &str) -> Option<u8> {
    let r = row.trim().to_lowercase();
    let k = match r.as_str() {
        "kick" | "bd" | "bass-drum" => 36,
        "kick2" | "k2" => 35,
        "snare" | "sd" => 38,
        "rim" | "rimshot" | "rs" => 40,
        "sidestick" | "side-stick" | "stick" | "ss" => 37,
        "hat" | "hats" | "hh" | "closed-hat" | "hat-closed" => 42,
        "open-hat" | "hat-open" | "ohh" | "ho" => 46,
        "pedal" | "hat-pedal" | "pedal-hat" | "hp" => 44,
        "ride" | "rd" => 51,
        "ride-bell" | "bell" | "rb" => 53,
        "crash" | "cr" => 55,
        "crash2" | "c2" => 57,
        "china" | "ch" => 52,
        "hat-tip" | "ht" => 39,
        "hat-edge" | "oh" => 49,
        "tom" | "tom1" | "high-tom" | "tom-hi" | "t1" => 48,
        "tom2" | "mid-tom" | "tom-mid" | "t2" => 47,
        "tom3" | "low-tom" | "t3" => 45,
        "tom4" | "floor-tom" | "tom-lo" | "t4" => 43,
        "tom5" | "t5" => 41,
        _ => {
            let up = r.to_uppercase();
            return band::tab::ROWS.iter().find(|x| x.0 == up).map(|x| x.1).or_else(|| up.strip_prefix('K').and_then(|n| n.parse().ok()));
        }
    };
    Some(k)
}

/// The acoustic kit's rows by name, each with its key; `naked_row` gives these names back.
pub const NAKED_ROWS: [(&str, u8); 20] = [
    ("kick", 36),
    ("kick2", 35),
    ("snare", 38),
    ("rim", 40),
    ("sidestick", 37),
    ("hat-tip", 39),
    ("hat", 42),
    ("open-hat", 46),
    ("pedal", 44),
    ("ride", 51),
    ("ride-bell", 53),
    ("crash", 55),
    ("crash2", 57),
    ("hat-edge", 49),
    ("china", 52),
    ("tom", 48),
    ("tom2", 47),
    ("tom3", 45),
    ("tom4", 43),
    ("tom5", 41),
];

/// The row name `naked_key` reads back as this key ("kick" for 36; "k60" for a key with no name).
pub fn naked_row(key: u8) -> String {
    NAKED_ROWS.iter().find(|r| r.1 == key).map(|r| r.0.to_string()).unwrap_or_else(|| format!("k{key}"))
}

/// A kit's row for a key given as a number (General MIDI drum keys).
fn kit_row<'a>(k: &'a KitDef, key: &Key) -> Option<(&'a String, &'a crate::tracks::KitRow)> {
    match key {
        Key::Row(r) => k.rows.get_key_value(r.as_str()),
        Key::Pitch(p) => {
            let names: &[&str] = match p {
                35 | 36 => &["kick"],
                37 => &["rim", "snare"],
                38 | 40 => &["snare", "clap"],
                39 => &["clap", "snare"],
                42 | 44 => &["hat", "hat-closed", "closed-hat"],
                46 => &["open-hat", "hat-open", "ohh", "hat"],
                49 | 55 | 57 | 52 => &["crash", "cymbal"],
                51 | 53 | 59 => &["ride", "crash"],
                41 | 43 | 45 | 47 | 48 | 50 => &["tom", "tom-low", "tom-mid", "tom-high"],
                _ => &[],
            };
            names.iter().find_map(|n| k.rows.get_key_value(*n))
        }
    }
}

/// Places a buffer (one or two channels at `rate_in`) into `out` from frame `at`, read with a speed of `ratio`
/// times its own, `max_len` output frames at most, with `gain` per side and a fade-in/out in frames. Returns the
/// number of frames written.
#[allow(clippy::too_many_arguments)]
fn place_sample(out: &mut Stem, at: usize, ch: &[Vec<f32>], start: usize, end: usize, step: f64, max_len: usize, gains: (f32, f32), fade_in: usize, fade_out: usize) -> usize {
    let src_len = end.saturating_sub(start);
    if src_len == 0 || ch.is_empty() {
        return 0;
    }
    let n = (((src_len as f64) / step).floor() as usize).min(max_len);
    if out.l.len() < at + n {
        out.l.resize(at + n, 0.0);
        out.r.resize(at + n, 0.0);
    }
    let (l, r) = (&ch[0][start..end], &ch[ch.len() - 1][start..end]);
    for i in 0..n {
        let pos = i as f64 * step;
        let mut g = 1.0f32;
        if i < fade_in {
            g *= i as f32 / fade_in as f32;
        }
        if n - i <= fade_out {
            g *= (n - i) as f32 / fade_out.max(1) as f32;
        }
        let (a, b) = if step == 1.0 { (l[i], r[i]) } else { (kit::hermite(l, pos), kit::hermite(r, pos)) };
        out.l[at + i] += a * g * gains.0;
        out.r[at + i] += b * g * gains.1;
    }
    n
}

/// Constant-power pan with the middle at full level on both sides (-1 left .. 1 right).
fn pan_gains(p: f32) -> (f32, f32) {
    let a = (p.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    (a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2)
}

/// One hit or note, in seconds from the chunk's start.
struct Ev {
    t: f64,
    dur: f64,
    key: Key,
    vel: u8,
    /// Slides in from the note before (a mono synth glides when a note starts before the last one ends).
    glide: bool,
}

/// How long a note held for a glide overlaps the next (more than the 6 ms a synth may move a note either way).
const GLIDE_OVERLAP_S: f64 = 0.02;

fn render_kit(k: &KitDef, base: Option<&Path>, evs: &[Ev], rate: u32, notes: &mut Vec<String>) -> Result<Stem> {
    let mut out = Stem::default();
    let r = rate as f64;
    let mut turn: BTreeMap<&str, usize> = BTreeMap::new();
    let rows: Vec<Option<(&String, &crate::tracks::KitRow)>> = evs.iter().map(|e| kit_row(k, &e.key)).collect();
    for (i, e) in evs.iter().enumerate() {
        let Some((name, row)) = rows[i] else {
            let m = format!("the kit has no '{}'", e.key.label());
            if !notes.contains(&m) {
                notes.push(m);
            }
            continue;
        };
        let n = turn.entry(name.as_str()).or_default();
        let files: Vec<&String> = std::iter::once(&row.file).chain(row.alt.iter()).collect();
        let file = files[*n % files.len()];
        *n += 1;
        let d = decoded(&resolve_file(base, file))?;
        let len = d.ch[0].len();
        let a = ((row.start_s * d.rate) as usize).min(len);
        let b = row.len_s.map(|l| a + (l * d.rate) as usize).unwrap_or(len).min(len);
        let step = d.rate / r * 2f64.powf(row.semitones as f64 / 12.0);
        // Rows in one choke group stop each other.
        let mut max_len = usize::MAX;
        let mut fade_out = 0;
        if !row.choke.is_empty()
            && let Some(j) = (i + 1..evs.len()).find(|&j| rows[j].is_some_and(|(_, o)| o.choke == row.choke))
        {
            max_len = ((evs[j].t - e.t) * r) as usize + (GUARD_S * r) as usize;
            fade_out = (GUARD_S * r) as usize;
        }
        let vg = (e.vel as f32 / 127.0).powf(row.vel_amount.max(0.0));
        let (gl, gr) = pan_gains(row.pan);
        let g = db(row.gain_db) * vg;
        let at = (e.t * r).round().max(0.0) as usize;
        let written = place_sample(&mut out, at, &d.ch, a, b, step, max_len, (g * gl, g * gr), 0, if max_len == usize::MAX { (0.002 * r) as usize } else { fade_out });
        let _ = written;
    }
    Ok(out)
}

fn render_sampler(s: &SamplerDef, dir: Option<&Path>, evs: &[Ev], rate: u32, notes: &mut Vec<String>) -> Result<Stem> {
    let mut out = Stem::default();
    let r = rate as f64;
    for e in evs {
        let Key::Pitch(key) = e.key else {
            let m = format!("a sampler plays notes, not '{}'", e.key.label());
            if !notes.contains(&m) {
                notes.push(m);
            }
            continue;
        };
        let z = s.zones.iter().filter(|z| (z.lo..=z.hi).contains(&key) && (z.vel_lo..=z.vel_hi).contains(&e.vel)).min_by_key(|z| (z.root as i32 - key as i32).abs());
        let Some(z) = z.or_else(|| s.zones.iter().min_by_key(|z| (z.root as i32 - key as i32).abs())) else { continue };
        let d = decoded(&resolve_file(dir, &z.file))?;
        let len = d.ch[0].len();
        let a = ((z.start_s * d.rate) as usize).min(len);
        let b = z.len_s.map(|l| a + (l * d.rate) as usize).unwrap_or(len).min(len);
        let step = d.rate / r * 2f64.powf((key as f64 - z.root as f64) / 12.0);
        let rel = (s.release_s.max(0.002) as f64 * r) as usize;
        let max_len = if s.oneshot { usize::MAX } else { (e.dur * r) as usize + rel };
        let g = db(z.gain_db) * (e.vel as f32 / 127.0);
        let at = (e.t * r).round().max(0.0) as usize;
        let fade_in = ((s.attack_s as f64 * r) as usize).max(16);
        place_sample(&mut out, at, &d.ch, a, b, step, max_len, (g, g), fade_in, if s.oneshot { (0.002 * r) as usize } else { rel });
    }
    Ok(out)
}

fn render_notes(snd: &Sound, base: Option<&Path>, evs: &[Ev], rate: u32, seed: u64, moves: &[inst::Move], notes: &mut Vec<String>) -> Result<Stem> {
    if !moves.is_empty() && !matches!(snd, Sound::Inst(_)) {
        let m = format!("only a synth has controls a curve can move ('{}' is left still)", moves[0].control);
        if !notes.contains(&m) {
            notes.push(m);
        }
    }
    match snd {
        Sound::Inst(i) => {
            let mut ns = Vec::new();
            let mut glides = Vec::new();
            for e in evs {
                match e.key {
                    Key::Pitch(k) => {
                        ns.push(inst::Note { start_s: e.t, dur_s: e.dur, key: k, vel: e.vel });
                        glides.push(e.glide);
                    }
                    Key::Row(ref row) => {
                        let m = format!("{} plays notes, not '{row}'", i.name());
                        if !notes.contains(&m) {
                            notes.push(m);
                        }
                    }
                }
            }
            // A gliding note: hold the note before it until just after it starts, so the synth slides.
            for i in 0..ns.len() {
                if !glides[i] {
                    continue;
                }
                let at = ns[i].start_s;
                let before = (0..ns.len()).filter(|&j| j != i && ns[j].start_s < at).max_by(|&a, &b| ns[a].start_s.total_cmp(&ns[b].start_s));
                if let Some(j) = before {
                    ns[j].dur_s = ns[j].dur_s.max(at - ns[j].start_s + GLIDE_OVERLAP_S);
                }
            }
            let end = ns.iter().map(|n| n.start_s + n.dur_s).fold(0.0, f64::max);
            if moves.is_empty() {
                Ok(i.render(&ns, rate, end + NOTE_TAIL_S, seed))
            } else {
                i.render_moving(&ns, rate, end + NOTE_TAIL_S, seed, moves)
            }
        }
        Sound::Naked(mics) => {
            let kit = crate::render::kit()?;
            let mut hits = Vec::new();
            for e in evs {
                let k = match &e.key {
                    Key::Pitch(p) => Some(*p),
                    Key::Row(r) => naked_key(r),
                };
                match k {
                    Some(key) => hits.push(kit::TimedHit { time_s: e.t, key, vel: e.vel }),
                    None => {
                        let m = format!("the acoustic kit has no '{}'", e.key.label());
                        if !notes.contains(&m) {
                            notes.push(m);
                        }
                    }
                }
            }
            let end = hits.iter().map(|h| h.time_s).fold(0.0, f64::max);
            let stems = kit.render_straight_short(&hits, end + crate::render::DRUM_TAIL_S, rate, seed)?;
            let mut out = Stem::default();
            for (bus, s) in stems {
                // The hi-hat sits a little left, and each drum is trimmed, as in the band's kit.
                let mut s = if bus == "hats" { crate::render::pan(&s, -0.3) } else { s };
                crate::render::scale(&mut s, crate::render::trim_db(&bus) + mics.get(bus.as_str()).copied().unwrap_or(0.0));
                crate::render::add_into(&mut out, &s);
            }
            Ok(out)
        }
        Sound::Kit(k, own) => render_kit(k, own.as_deref().or(base), evs, rate, notes),
        Sound::Sampler(s) => render_sampler(s, base, evs, rate, notes),
    }
}

/// A notes clip in one place: its notes through its sound, from its earliest note (a pickup starts before the
/// section) to the end of its last sound.
fn note_chunk(c: &NoteClip, curves: &[Curve], snd: &Sound, p: &Placed, ctx: &Ctx, seed: u64, notes: &mut Vec<String>) -> Result<Chunk> {
    let first = c.notes.iter().map(|n| n.at).min().unwrap_or(0).min(0);
    let offset_s = tick_s(p, first as f64);
    let evs: Vec<Ev> = c.notes.iter().map(|n| Ev { t: tick_s(p, (n.at - first) as f64), dur: tick_s(p, n.len as f64), key: n.key.clone(), vel: n.vel, glide: n.glide != 0 }).collect();
    if c.notes.iter().any(|n| n.glide != 0) && !matches!(snd, Sound::Inst(_)) {
        let m = "only a synth glides from one note to the next (the glide is left out)".to_string();
        if !notes.contains(&m) {
            notes.push(m);
        }
    }
    let end = evs.iter().map(|e| e.t + e.dur).fold(0.0, f64::max) + NOTE_TAIL_S;
    let moves = sound_moves(curves, p, first, end);
    let mut st = render_notes(snd, ctx.dir, &evs, ctx.rate, seed, &moves, notes)?;
    crate::render::scale(&mut st, c.gain_db);
    crate::render::trim_tail(&mut st);
    Ok(Chunk { offset_s, st })
}

/// The `sound:<control>` curves of one section as control moves in seconds from the chunk's start (which is
/// `first` ticks from the section's start), read every 10 ms (every 64 frames with an lfo) so that step and
/// curved shapes come through.
fn sound_moves(curves: &[Curve], p: &Placed, first: i64, end_s: f64) -> Vec<inst::Move> {
    let mut out = Vec::new();
    for c in curves {
        let Some(control) = c.param.strip_prefix("sound:") else { continue };
        if c.points.is_empty() && c.lfos.is_empty() {
            continue;
        }
        // A wobble needs many readings a cycle (a 1/32 at 175 is 43 ms): every 64 frames at 48 kHz.
        let step = if c.lfos.is_empty() { 0.01 } else { BLOCK as f64 / 48_000.0 };
        let n = (end_s / step).ceil() as usize + 1;
        let ticks_per_s = p.tempo / 60.0 * TPQ as f64;
        let points = (0..n).filter_map(|i| {
            let t = i as f64 * step;
            c.value_at(first as f64 + t * ticks_per_s).map(|v| (t, v))
        });
        out.push(inst::Move { control: control.to_string(), points: points.collect() });
    }
    out
}

/// A piece of a recording in one place: cut, stretched to the section's tempo, moved in pitch, turned round,
/// sped or slowed, repeated, faded.
fn audio_chunk(c: &AudioClip, p: &Placed, ctx: &Ctx) -> Result<Chunk> {
    let path = resolve_file(ctx.dir, &c.file);
    let k = c.played_bpm.filter(|b| *b > 0.0).map(|b| b / p.tempo).unwrap_or(1.0);
    let (frate, ch): (f64, Arc<Vec<Vec<f32>>>) = if k == 1.0 && c.semitones == 0.0 {
        let d = decoded(&path)?;
        (d.rate, Arc::new(d.ch.clone()))
    } else {
        (crate::takes::wav_rate(&path)?, crate::takes::audio_moved(&path, k, c.semitones)?)
    };
    let n = ch.first().map(|c| c.len()).unwrap_or(0);
    let a = ((c.src_start_s.max(0.0) * k * frate) as usize).min(n);
    let b = c.len_s.map(|l| a + (l.max(0.0) * k * frate) as usize).unwrap_or(n).min(n);
    let mut cut: Vec<Vec<f32>> = ch.iter().map(|x| x[a..b].to_vec()).collect();
    if cut.len() == 1 {
        cut.push(cut[0].clone());
    }
    if c.reverse {
        cut.iter_mut().for_each(|x| x.reverse());
    }
    let cut_s = (b - a) as f64 / frate;
    let r = ctx.rate as f64;
    let total_s = c.loop_bars.filter(|x| *x > 0.0).map(|lb| lb * bar_beats(p) * 60.0 / p.tempo).unwrap_or(cut_s);
    let frames = (total_s * r).round() as usize;
    let mut st = Stem { l: Vec::with_capacity(frames), r: Vec::with_capacity(frames) };
    let looping = c.loop_bars.is_some_and(|x| x > 0.0);
    let (v0, v1) = c.speed.map(|s| (s[0].max(0.0) as f64, s[1].max(0.0) as f64)).unwrap_or((1.0, 1.0));
    for j in 0..frames {
        let u = j as f64 / r;
        let mut pos = if c.speed.is_some() { v0 * u + (v1 - v0) * u * u / (2.0 * total_s.max(1e-9)) } else { u };
        let mut g = 1.0f32;
        if looping && cut_s > 0.0 {
            pos %= cut_s;
            // A short fade at each join, so the repeat does not click.
            g = ((pos / GUARD_S).min((cut_s - pos) / GUARD_S)).clamp(0.0, 1.0) as f32;
        } else if pos >= cut_s {
            break;
        }
        let x = pos * frate;
        st.l.push(kit::hermite(&cut[0], x) * g);
        st.r.push(kit::hermite(&cut[1], x) * g);
    }
    let len = st.l.len();
    let fi = (c.fade_in_s.unwrap_or(GUARD_S).max(0.0) * r) as usize;
    let fo = (c.fade_out_s.unwrap_or(GUARD_S).max(0.0) * r) as usize;
    let gp: Vec<(f64, f32)> = c.gain_points.iter().map(|q| (tick_s(p, q[0]), q[1] as f32)).collect();
    let gain_at = |u: f64| -> f32 {
        match gp.iter().position(|q| u < q.0) {
            None => gp.last().map(|q| q.1).unwrap_or(0.0),
            Some(0) => gp[0].1,
            Some(i) => {
                let (a, b) = (gp[i - 1], gp[i]);
                a.1 + (b.1 - a.1) * ((u - a.0) / (b.0 - a.0).max(1e-9)) as f32
            }
        }
    };
    let base = db(c.gain_db);
    for i in 0..len {
        let mut g = base;
        if i < fi {
            g *= i as f32 / fi as f32;
        }
        if len - i <= fo {
            g *= (len - i) as f32 / fo.max(1) as f32;
        }
        if !gp.is_empty() {
            g *= db(gain_at(i as f64 / r));
        }
        st.l[i] *= g;
        st.r[i] *= g;
    }
    Ok(Chunk { offset_s: tick_s(p, c.at as f64), st })
}

// ---------------------------------------------------------------- the song

struct Ctx<'a> {
    song: &'a Song,
    perf: &'a Performance,
    rate: u32,
    frames: usize,
    dir: Option<&'a Path>,
    lib: Library,
    resolve: Option<Resolve<'a>>,
}

impl Ctx<'_> {
    /// Where a frame falls: the place in the order and the tick from that section's start.
    fn at(&self, frame: usize) -> (&Placed, f64) {
        let t = frame as f64 / self.rate as f64;
        let pl = &self.perf.placed;
        let i = pl.partition_point(|p| p.start_s <= t).saturating_sub(1);
        let p = &pl[i];
        (p, (t - p.start_s) * p.tempo / 60.0 * TPQ as f64)
    }

    fn block(&self, id: &str) -> Result<(BlockDef, String)> {
        match self.resolve {
            Some(r) => r(id),
            None => bail!("the block '{id}' cannot be loaded here"),
        }
    }
}

/// The value of a setting at a frame: its curve in that section, else `fixed`.
fn curve_value(curves: &BTreeMap<String, Vec<Curve>>, param: &str, p: &Placed, tick: f64) -> Option<f32> {
    curves.get(&p.id)?.iter().find(|c| c.param == param)?.value_at(tick)
}

fn has_curve(curves: &BTreeMap<String, Vec<Curve>>, param: &str) -> bool {
    curves.values().flatten().any(|c| c.param == param)
}

/// Where the notes and clips of a track start, in seconds over the song (what another track ducks under).
fn onsets(t: &Track, ctx: &Ctx) -> Vec<f64> {
    let mut v = Vec::new();
    for p in &ctx.perf.placed {
        for c in t.parts.get(&p.id).map(|v| v.as_slice()).unwrap_or(&[]) {
            match c {
                Clip::Notes(n) => v.extend(n.notes.iter().map(|n| p.start_s + tick_s(p, n.at as f64))),
                Clip::Audio(a) => v.push(p.start_s + tick_s(p, a.at as f64)),
            }
        }
    }
    v.sort_by(|a, b| a.partial_cmp(b).unwrap());
    v
}

fn find_track<'a>(song: &'a Song, by: &str) -> Option<&'a Track> {
    song.tracks.iter().find(|t| t.id == by).or_else(|| song.tracks.iter().find(|t| t.name.eq_ignore_ascii_case(by)))
}

/// The level (0..1) of something ducking under `d.by`, frame by frame: down by `depth` at each of its notes in
/// 3 ms, back up over `release` beats.
fn duck_gain(d: &Duck, ctx: &Ctx) -> Option<Vec<f32>> {
    let by = find_track(ctx.song, &d.by)?;
    let ons = onsets(by, ctx);
    let r = ctx.rate as f64;
    let att = (0.003 * r) as usize;
    let mut g = vec![1.0f32; ctx.frames];
    let depth = d.depth.clamp(0.0, 1.0);
    let env_at = |from: usize, start_env: f32, to: usize, rel: usize, g: &mut [f32]| {
        for (i, x) in g.iter_mut().enumerate().take(to).skip(from) {
            let k = i - from;
            let e = if k < att { start_env + (1.0 - start_env) * k as f32 / att as f32 } else { (1.0 - (k - att) as f32 / rel.max(1) as f32).max(0.0) };
            *x = 1.0 - depth * e;
        }
    };
    let mut starts: Vec<usize> = ons.iter().map(|t| (t * r).round().max(0.0) as usize).filter(|&f| f < ctx.frames).collect();
    starts.dedup();
    for (i, &s) in starts.iter().enumerate() {
        let next = starts.get(i + 1).copied().unwrap_or(ctx.frames);
        let (p, _) = ctx.at(s);
        let rel = (d.release.max(0.01) as f64 * 60.0 / p.tempo * r) as usize;
        let before = if s > 0 { (1.0 - g[s - 1]) / depth.max(1e-6) } else { 0.0 };
        env_at(s, before.clamp(0.0, 1.0), next.min(s + att + rel), rel, &mut g);
    }
    Some(g)
}

/// How far before a piece of the song its blocks start listening, so that echoes, reverb and compressors are
/// already going when the piece starts.
const PRE_S: f64 = 5.0;
/// How long two neighbouring pieces overlap and cross over.
const XF_S: f64 = 0.01;
/// Longest piece; a longer section is cut in equal parts.
const PIECE_S: f64 = 16.0;

/// A quick fingerprint of some audio (both sides), to know whether a block's input changed.
fn audio_hash(l: &[f32], r: &[f32]) -> u64 {
    let mut h = [0x9E37_79B9_7F4A_7C15u64, 0xC2B2_AE3D_27D4_EB4F, 0x1656_67B1_9E37_79F9, 0x27D4_EB2F_1656_67C5];
    for side in [l, r] {
        let mut it = side.chunks_exact(4);
        for c in &mut it {
            for k in 0..4 {
                h[k] = (h[k] ^ c[k].to_bits() as u64).wrapping_mul(0x0000_0100_0000_01B3).rotate_left(29);
            }
        }
        for (k, v) in it.remainder().iter().enumerate() {
            h[k] = (h[k] ^ v.to_bits() as u64).wrapping_mul(0x0000_0100_0000_01B3).rotate_left(29);
        }
        h[0] ^= side.len() as u64;
    }
    h.iter().fold(0u64, |a, b| a.rotate_left(17) ^ b.wrapping_mul(0x9E37_79B9_7F4A_7C15))
}

/// Pieces of the song the blocks run on one at a time: each section's place, longer ones cut in equal parts.
fn pieces(ctx: &Ctx) -> Vec<(usize, usize)> {
    let r = ctx.rate as f64;
    let n = ctx.frames;
    let mut cuts: Vec<usize> = Vec::new();
    for p in &ctx.perf.placed {
        let a = (p.start_s * r).round() as usize;
        let parts = (p.len_s / PIECE_S).ceil().max(1.0) as usize;
        for k in 0..parts {
            cuts.push(a + (p.len_s * r * k as f64 / parts as f64).round() as usize);
        }
    }
    cuts.push(n);
    cuts.retain(|&c| c <= n);
    cuts.sort_unstable();
    cuts.dedup();
    if cuts.first() != Some(&0) {
        cuts.insert(0, 0);
    }
    // The ending's ring-out after the last section goes with the last piece when it is short.
    let mut out: Vec<(usize, usize)> = cuts.windows(2).map(|w| (w[0], w[1])).filter(|(a, b)| b > a).collect();
    if out.len() > 1 && out.last().is_some_and(|(a, b)| ((b - a) as f64) < r * 4.0) {
        let (_, b) = out.pop().unwrap();
        out.last_mut().unwrap().1 = b;
    }
    out
}

/// Pieces the blocks have run on, since the program started (for tests).
pub(crate) static FX_RUNS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

/// A bus's pieces after its blocks: each piece's length and its sound (`None` when silent).
type BusPiece = Arc<(usize, Option<Body>)>;

fn fx_pieces() -> &'static Mutex<Lru<BusPiece>> {
    static C: OnceLock<Mutex<Lru<BusPiece>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(Lru::new(cap(512 << 20))))
}

struct FxSpec {
    def: BlockDef,
    label: String,
    slider: f32,
    options: BTreeMap<String, f32>,
}

/// The blocks a list names, loaded (one that does not load is found here, once), and their stamps.
fn fx_specs(fx: &[Fx], ctx: &Ctx, who: &str) -> Result<(Vec<FxSpec>, Vec<String>)> {
    let mut specs = Vec::new();
    let mut stamps = Vec::new();
    for f in fx.iter().filter(|f| !f.bypass) {
        let (def, stamp) = ctx.block(&f.block).with_context(|| format!("{who}: the block '{}'", f.block))?;
        BlockRt::new(&def, ctx.rate, false)?;
        stamps.push(stamp);
        specs.push(FxSpec { slider: f.slider.unwrap_or(def.manifest.slider.default), options: f.options.iter().map(|(k, v)| (k.clone(), *v)).collect(), label: f.label().to_string(), def });
    }
    Ok((specs, stamps))
}

/// The curves of one section that move these blocks.
fn fx_curves<'a>(curves: &'a BTreeMap<String, Vec<Curve>>, specs: &[FxSpec], pid: &str) -> Vec<&'a Curve> {
    curves.get(pid).map(|cs| cs.iter().filter(|c| specs.iter().any(|s| c.param == format!("fx:{}", s.label) || c.param.starts_with(&format!("fx:{}.", s.label)))).collect()).unwrap_or_default()
}

/// The places (and their curves) that a stretch of frames touches.
fn near<'a>(ctx: &Ctx, curves: &'a BTreeMap<String, Vec<Curve>>, s0: usize, e: usize) -> Vec<(String, u64, u64, Option<&'a Vec<Curve>>)> {
    let r = ctx.rate as f64;
    let (t0, t1) = (s0 as f64 / r, e as f64 / r);
    let last = ctx.perf.placed.len().saturating_sub(1);
    ctx.perf
        .placed
        .iter()
        .enumerate()
        .filter(|(i, p)| p.start_s < t1 && (p.start_s + p.len_s > t0 || *i == last))
        .map(|(_, p)| (p.id.clone(), p.start_s.to_bits(), p.tempo.to_bits(), curves.get(&p.id)))
        .collect()
}

/// Runs fresh blocks over a stretch of sound that starts at frame `s0` of the song, with their curves.
fn run_blocks(specs: &[FxSpec], curves: &BTreeMap<String, Vec<Curve>>, moving: bool, ctx: &Ctx, s0: usize, l: &mut [f32], r: &mut [f32]) -> Result<()> {
    FX_RUNS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let mut blocks = Vec::new();
    for sp in specs {
        let mut b = BlockRt::new(&sp.def, ctx.rate, false)?;
        b.budget = f32::INFINITY;
        b.set_slider(sp.slider);
        for (k, v) in &sp.options {
            b.set_option(k, *v);
        }
        // Where a section has no curve for the slider or an option, the block goes back to its own setting, so a
        // curve in one section never carries over into the next (or depends on where a piece starts).
        let base = b.option_values();
        blocks.push((b, sp.label.as_str(), sp.slider, base));
    }
    let mut first = true;
    let mut at = 0;
    while at < l.len() {
        let len = (l.len() - at).min(BLOCK);
        if moving || first {
            let (p, tick) = ctx.at(s0 + at);
            for (b, label, slider, base) in &mut blocks {
                b.set_slider(curve_value(curves, &format!("fx:{label}"), p, tick).unwrap_or(*slider));
                let cs = curves.get(&p.id).map(|v| v.as_slice()).unwrap_or(&[]);
                let prefix = format!("fx:{label}.");
                for (opt, v0) in base.iter() {
                    let v = cs.iter().filter(|c| c.param.strip_prefix(&prefix) == Some(opt.as_str())).find_map(|c| c.value_at(tick)).unwrap_or(*v0);
                    b.set_option(opt, v);
                }
                // A wobble moves faster than the slider's smoothing would follow: jump to each reading
                // (64 frames apart, so it moves in small steps rather than lagging behind).
                if first || curves.get(&p.id).is_some_and(|cs| cs.iter().any(|c| !c.lfos.is_empty() && c.param == format!("fx:{label}"))) {
                    b.snap();
                }
            }
            first = false;
        }
        for (b, ..) in &mut blocks {
            b.process(&mut l[at..at + len], &mut r[at..at + len]);
        }
        at += len;
    }
    Ok(())
}

/// Runs `jobs` on all the threads there are, in order of index, and gives back the results by index.
fn on_threads<T: Send>(n: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let workers = std::thread::available_parallelism().map(|v| v.get()).unwrap_or(4).min(n).max(1);
    let next = std::sync::atomic::AtomicUsize::new(0);
    let mut done: Vec<(usize, T)> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..workers)
            .map(|_| {
                sc.spawn(|| {
                    let mut out = Vec::new();
                    loop {
                        let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        if i >= n {
                            break;
                        }
                        out.push((i, job(i)));
                    }
                    out
                })
            })
            .collect();
        hs.into_iter().flat_map(|h| h.join().expect("a piece of a render panicked")).collect()
    });
    done.sort_by_key(|d| d.0);
    done.into_iter().map(|d| d.1).collect()
}

/// Puts pieces (each from its start to `XF_S` past its end) together over the song, each crossing over into the
/// next.
fn assemble(dst: &mut Stem, ps: &[(usize, usize)], got: &[Arc<Stem>], xf: usize) {
    for (i, &(a, b)) in ps.iter().enumerate() {
        let piece = &got[i];
        let has_next = i + 1 < ps.len();
        for (d, src) in [(&mut dst.l, &piece.l), (&mut dst.r, &piece.r)] {
            for (k, v) in src.iter().enumerate() {
                let f = a + k;
                if f >= d.len() || (f >= b && !has_next) {
                    break;
                }
                let w_in = if i > 0 && k < xf { k as f32 / xf as f32 } else { 1.0 };
                let w_out = if f >= b { 1.0 - (f - b) as f32 / xf as f32 } else { 1.0 };
                if i > 0 && k < xf {
                    // The previous piece's tail is already here, fading out.
                    d[f] += v * w_in * w_out;
                } else {
                    d[f] = v * w_in * w_out;
                }
            }
        }
    }
}

/// Runs a whole sound (a bus) through blocks in place, piece by piece. Each piece starts its blocks fresh `PRE_S`
/// earlier and crosses over into the next in `XF_S`; a piece whose input, blocks and curves are as before is
/// taken from the last render, so a change in one section runs the blocks again only around it.
fn run_fx(st: &mut Stem, fx: &[Fx], curves: &BTreeMap<String, Vec<Curve>>, ctx: &Ctx, who: &str) -> Result<()> {
    let (specs, stamps) = fx_specs(fx, ctx, who)?;
    if specs.is_empty() {
        return Ok(());
    }
    let moving = ctx.perf.placed.iter().any(|p| !fx_curves(curves, &specs, &p.id).is_empty());
    let n = ctx.frames;
    let r = ctx.rate as f64;
    let pre = (PRE_S * r) as usize;
    let xf = (XF_S * r) as usize;
    let base = hash_of(&[&json(&fx.iter().filter(|f| !f.bypass).collect::<Vec<_>>()), &stamps, &ctx.rate, &n]);
    let ps = pieces(ctx);
    let inp: &Stem = st;
    let keys: Vec<u64> = on_threads(ps.len(), |i| {
        let (a, b) = ps[i];
        let s0 = a.saturating_sub(pre);
        let e = (b + xf).min(n);
        let nr: Vec<_> = near(ctx, curves, s0, e).into_iter().map(|(id, st, tp, cs)| (id, st, tp, cs.map(|v| v.iter().filter(|c| c.param.starts_with("fx:")).collect::<Vec<_>>()))).collect();
        hash_of(&[&base, &a, &b, &json(&nr), &audio_hash(&inp.l[s0..e], &inp.r[s0..e])])
    });
    let mut cached: Vec<Option<BusPiece>> = {
        let mut c = fx_pieces().lock().unwrap();
        keys.iter().map(|k| c.get(*k)).collect()
    };
    let disk_dir = disk::dir(ctx);
    if let Some(d) = &disk_dir {
        let want: Vec<usize> = (0..ps.len()).filter(|&i| cached[i].is_none()).collect();
        let found = on_threads(want.len(), |w| disk::load_bus(d, keys[want[w]]));
        let mut c = fx_pieces().lock().unwrap();
        for (w, got) in found.into_iter().enumerate() {
            if let Some(p) = got {
                let i = want[w];
                c.put(keys[i], p.clone(), p.1.as_ref().map_or(64, |b| b.bytes()));
                cached[i] = Some(p);
            }
        }
    }
    let missing: Vec<usize> = (0..ps.len()).filter(|&i| cached[i].is_none()).collect();
    let input: &Stem = st;
    let made = on_threads(missing.len(), |j| -> Result<Stem> {
        let (a, b) = ps[missing[j]];
        let s0 = a.saturating_sub(pre);
        let e = (b + xf).min(n);
        let mut l = input.l[s0..e].to_vec();
        let mut rr = input.r[s0..e].to_vec();
        run_blocks(&specs, curves, moving, ctx, s0, &mut l, &mut rr)?;
        Ok(Stem { l: l[a - s0..].to_vec(), r: rr[a - s0..].to_vec() })
    });
    let mut got = cached;
    {
        let mut c = fx_pieces().lock().unwrap();
        for (j, res) in made.into_iter().enumerate() {
            let i = missing[j];
            let res = res?;
            let len = res.l.len();
            let piece = Arc::new((len, Body::of(&res.l, &res.r)));
            if let Some(d) = &disk_dir {
                disk::save_bus(d, keys[i], &piece);
            }
            c.put(keys[i], piece.clone(), piece.1.as_ref().map_or(64, |b| b.bytes()));
            got[i] = Some(piece);
        }
    }
    // One piece read back at a time (what plays is what is kept, made now or before).
    let got: Vec<BusPiece> = got.into_iter().map(|g| g.expect("every piece is made")).collect();
    let got: Vec<Arc<Stem>> = on_threads(got.len(), |i| {
        let g = &got[i];
        let mut s = Stem { l: vec![0.0; g.0], r: vec![0.0; g.0] };
        if let Some(b) = &g.1 {
            b.write(&mut s.l, &mut s.r);
        }
        Arc::new(s)
    });
    assemble(st, &ps, &got, xf);
    Ok(())
}

/// Level and pan (with their curves) over a stretch of sound that starts at frame `from` of the song. The gain
/// moves in straight lines between points every `BLOCK` frames of the song, so pieces join without a step.
#[allow(clippy::too_many_arguments)]
fn level_pan(l: &mut [f32], r: &mut [f32], from: usize, curves: &BTreeMap<String, Vec<Curve>>, level_db: f32, pan: f32, ctx: &Ctx) {
    let n = ctx.frames;
    if !(has_curve(curves, "level") || has_curve(curves, "pan")) {
        let (gl0, gr0) = pan_gains(pan);
        let (gl, gr) = (db(level_db) * gl0, db(level_db) * gr0);
        if gl != 1.0 || gr != 1.0 {
            l.iter_mut().for_each(|v| *v *= gl);
            r.iter_mut().for_each(|v| *v *= gr);
        }
        return;
    }
    let gains = |f: usize| {
        let (p, tick) = ctx.at(f.min(n.saturating_sub(1)));
        let lv = level_db + curve_value(curves, "level", p, tick).unwrap_or(0.0);
        let pn = curve_value(curves, "pan", p, tick).unwrap_or(pan);
        let (gl, gr) = pan_gains(pn);
        (db(lv) * gl, db(lv) * gr)
    };
    let mut k = 0;
    while k < l.len() {
        let f = from + k;
        let g = f / BLOCK * BLOCK;
        let end = (g + BLOCK - from).min(l.len());
        let (g0, g1) = (gains(g), gains(g + BLOCK));
        for j in k..end {
            let t = (from + j - g) as f32 / BLOCK as f32;
            l[j] *= g0.0 + (g1.0 - g0.0) * t;
            r[j] *= g0.1 + (g1.1 - g0.1) * t;
        }
        k = end;
    }
}

/// Runs a sound through blocks, ducking, level and pan, with their curves, in place.
#[allow(clippy::too_many_arguments)]
fn channel_strip(st: &mut Stem, fx: &[Fx], curves: &BTreeMap<String, Vec<Curve>>, level_db: f32, pan: f32, duck: Option<&Duck>, ctx: &Ctx, who: &str) -> Result<()> {
    let level_moves = has_curve(curves, "level") || has_curve(curves, "pan");
    let dg = duck.and_then(|d| duck_gain(d, ctx));
    let n = ctx.frames;
    if st.l.len() < n {
        st.l.resize(n, 0.0);
        st.r.resize(n, 0.0);
    }
    st.l.truncate(n);
    st.r.truncate(n);
    run_fx(st, fx, curves, ctx, who)?;
    if level_moves {
        let gains = |f: usize| {
            let (p, tick) = ctx.at(f.min(n.saturating_sub(1)));
            let lv = level_db + curve_value(curves, "level", p, tick).unwrap_or(0.0);
            let pn = curve_value(curves, "pan", p, tick).unwrap_or(pan);
            let (l, r) = pan_gains(pn);
            (db(lv) * l, db(lv) * r)
        };
        let mut at = 0;
        let mut g0 = gains(0);
        while at < n {
            let len = (n - at).min(BLOCK);
            let g1 = gains(at + len);
            for k in 0..len {
                let t = k as f32 / len as f32;
                st.l[at + k] *= g0.0 + (g1.0 - g0.0) * t;
                st.r[at + k] *= g0.1 + (g1.1 - g0.1) * t;
            }
            g0 = g1;
            at += len;
        }
    } else {
        let (l, r) = pan_gains(pan);
        let (gl, gr) = (db(level_db) * l, db(level_db) * r);
        if gl != 1.0 || gr != 1.0 {
            st.l.iter_mut().for_each(|v| *v *= gl);
            st.r.iter_mut().for_each(|v| *v *= gr);
        }
    }
    if let Some(g) = dg {
        for (i, x) in g.iter().enumerate() {
            st.l[i] *= x;
            st.r[i] *= x;
        }
    }
    Ok(())
}

/// Where clips land and how long they sound, by their key, so that a piece of a track can tell which clips
/// reach it without rendering them.
fn extents() -> &'static Mutex<HashMap<u64, (f64, usize)>> {
    static C: OnceLock<Mutex<HashMap<u64, (f64, usize)>>> = OnceLock::new();
    C.get_or_init(Default::default)
}

/// A track as last rendered: its pieces' keys, the start and end of each piece as made (where they cross over),
/// and the whole track.
struct Last {
    ps: Vec<(usize, usize)>,
    keys: Vec<u64>,
    heads: Vec<Stem>,
    tails: Vec<Stem>,
    /// What each piece's stretch of the track holds (seams included); `None` where it is silent.
    bodies: Vec<Option<Arc<Body>>>,
}

/// One piece's stretch of sound as kept between renders: 16 bits a sample against the piece's own peak (the error
/// is 96 dB under that peak, as on a CD), one channel when both sides are the same. What is played is always read
/// back from this, so a piece sounds the same whether it was just made or kept from before.
struct Body {
    scale: f32,
    l: Vec<i16>,
    /// `None`: the same as `l`.
    r: Option<Vec<i16>>,
}

impl Body {
    fn of(l: &[f32], r: &[f32]) -> Option<Body> {
        let peak = l.iter().chain(r).fold(0f32, |m, v| m.max(v.abs()));
        if peak == 0.0 || !peak.is_finite() {
            return None;
        }
        let scale = peak / 32767.0;
        let q = |s: &[f32]| s.iter().map(|v| (v / scale).round().clamp(-32767.0, 32767.0) as i16).collect::<Vec<i16>>();
        Some(Body { scale, l: q(l), r: if l == r { None } else { Some(q(r)) } })
    }
    fn len(&self) -> usize {
        self.l.len()
    }
    /// Writes the piece over `l` and `r` (as long as the shorter).
    fn write(&self, l: &mut [f32], r: &mut [f32]) {
        let s = self.scale;
        l.iter_mut().zip(&self.l).for_each(|(d, v)| *d = *v as f32 * s);
        r.iter_mut().zip(self.r.as_ref().unwrap_or(&self.l)).for_each(|(d, v)| *d = *v as f32 * s);
    }
    fn bytes(&self) -> usize {
        (self.l.len() + self.r.as_ref().map_or(0, |r| r.len())) * 2
    }
}

/// A finished track and the stretches of it that hold sound (outside them it is silence that was never
/// written, so the system has not given it memory; readers that skip it keep it that way).
type Posted = (Arc<Stem>, Arc<Vec<(usize, usize)>>);

/// A whole-song stem of silence that takes no memory until written (fresh zeroed pages).
fn silence(n: usize) -> Stem {
    Stem { l: vec![0.0; n], r: vec![0.0; n] }
}

/// Piece folders a track's last render was read back from (tests check the files are used).
#[cfg(test)]
static DISK_LOADS: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

/// Drops every render kept in memory, as a new process starts.
#[cfg(test)]
fn forget_memory() {
    release();
}

/// Drops every track, piece and decoded file kept in memory. The window calls it when it leaves a project (for
/// the start page or another project): what it held is that project's, and coming back starts warm from the
/// piece files on disk.
pub fn release() {
    *lasts().lock().unwrap() = Lru::new(cap(1024 << 20));
    *chunks().lock().unwrap() = Lru::new(if LEAN.load(std::sync::atomic::Ordering::Relaxed) { 128 << 20 } else { 512 << 20 });
    *fx_pieces().lock().unwrap() = Lru::new(cap(512 << 20));
    *decoded_cache().lock().unwrap() = Lru::new(256 << 20);
    extents().lock().unwrap().clear();
}

/// Each track's last render, by project, track, length and rate.
fn lasts() -> &'static Mutex<Lru<Arc<Last>>> {
    static C: OnceLock<Mutex<Lru<Arc<Last>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(Lru::new(cap(1024 << 20))))
}

fn last_size(l: &Last) -> usize {
    l.bodies.iter().flatten().map(|b| b.bytes()).sum::<usize>() + l.heads.iter().chain(&l.tails).map(|h| (h.l.len() + h.r.len()) * 4).sum::<usize>()
}

/// One track, finished: its clips everywhere they play, through its blocks, level, pan and ducking.
///
/// The song is cut in pieces (`pieces`); a piece is made again only when something that reaches it changed (a
/// clip sounding there, the blocks, the curves near it, the notes it ducks under). Blocks start `PRE_S` before
/// their piece so that echoes and reverb are going when it starts.
fn render_track(t: &Track, ctx: &Ctx, notes: &mut Vec<String>) -> Result<Posted> {
    let t0 = std::time::Instant::now();
    let r = ctx.rate as f64;
    let n = ctx.frames;
    // Every clip in every place, by what it holds: a section that plays again with the same tempo is rendered once.
    let mut jobs: Vec<(u64, &Placed, &Clip)> = Vec::new();
    for p in &ctx.perf.placed {
        for c in t.parts.get(&p.id).map(|v| v.as_slice()).unwrap_or(&[]) {
            let k = match c {
                Clip::Notes(nc) => {
                    let s = if nc.sound.is_empty() { &t.sound } else { &nc.sound };
                    let moving: Vec<&Curve> = t.curves.get(&p.id).map(|v| v.iter().filter(|c| c.param.starts_with("sound:")).collect()).unwrap_or_default();
                    hash_of(&[&json(c), s, &sound_stamp(s, &ctx.lib, ctx.dir), &p.tempo.to_bits(), &ctx.rate, &ctx.song.seed, &t.id, &json(&moving), &json(&t.mics)])
                }
                Clip::Audio(a) => hash_of(&[&json(c), &stamp(&resolve_file(ctx.dir, &a.file)), &p.tempo.to_bits(), &p.meter, &ctx.rate, &ctx.dir]),
            };
            jobs.push((k, p, c));
        }
    }
    let mut sounds: BTreeMap<String, Sound> = BTreeMap::new();
    let mut held: HashMap<usize, Arc<Chunk>> = HashMap::new();
    let mut chunk = |j: usize, notes: &mut Vec<String>, held: &mut HashMap<usize, Arc<Chunk>>| -> Result<Arc<Chunk>> {
        if let Some(c) = held.get(&j) {
            return Ok(c.clone());
        }
        let (k, p, c) = jobs[j];
        let got = chunks().lock().unwrap().get(k);
        let ch = match got {
            Some(c) => c,
            None => {
                let made = match c {
                    Clip::Notes(nc) => {
                        let s = if nc.sound.is_empty() { t.sound.clone() } else { nc.sound.clone() };
                        if s.is_empty() {
                            bail!("the track '{}' has notes but no sound to play them", t.name);
                        }
                        if !sounds.contains_key(&s) {
                            let mut snd = sound(&s, &ctx.lib).with_context(|| format!("the track '{}'", t.name))?;
                            if let Sound::Naked(m) = &mut snd {
                                m.clone_from(&t.mics);
                            }
                            sounds.insert(s.clone(), snd);
                        }
                        let seed = crate::perform::seed_for(ctx.song.seed, 0, &format!("{}/{}", t.id, nc.id));
                        let curves = t.curves.get(&p.id).map(|v| v.as_slice()).unwrap_or(&[]);
                        note_chunk(nc, curves, &sounds[&s], p, ctx, seed, notes)?
                    }
                    Clip::Audio(a) => audio_chunk(a, p, ctx).with_context(|| format!("the track '{}', clip '{}'", t.name, a.id))?,
                };
                let c = Arc::new(made);
                let size = (c.st.l.len() + c.st.r.len()) * 4;
                chunks().lock().unwrap().put(k, c.clone(), size);
                c
            }
        };
        {
            let mut e = extents().lock().unwrap();
            if e.len() > 1_000_000 {
                e.clear();
            }
            e.insert(k, (ch.offset_s, ch.st.l.len()));
        }
        held.insert(j, ch.clone());
        Ok(ch)
    };
    let (specs, stamps) = fx_specs(&t.fx, ctx, &t.name)?;
    // Pieces hold the sound after the blocks; level, pan and ducking go on after, over the whole track, so a
    // change to them runs no block again.
    let base = hash_of(&[&json(&t.fx.iter().filter(|f| !f.bypass).collect::<Vec<_>>()), &stamps, &ctx.rate, &n]);
    // By the track's settings too: a change to them remakes every piece anyway, and going back to earlier
    // settings (trying a slider both ways) then finds that render still here.
    let who = hash_of(&[&ctx.dir, &t.id, &base]);
    // A new process finds the last render in the project's piece files (with where its clips land, so no clip
    // is rendered just to place it).
    let disk_dir = disk::dir(ctx);
    if let Some(d) = &disk_dir {
        let in_memory = lasts().lock().unwrap().get(who).is_some();
        if !in_memory {
            if let Some((l, ext)) = disk::load_last(d, who) {
                #[cfg(test)]
                DISK_LOADS.lock().unwrap().push(d.clone());
                {
                    let mut e = extents().lock().unwrap();
                    for (k, v) in ext {
                        e.insert(k, v);
                    }
                }
                let size = last_size(&l);
                lasts().lock().unwrap().put(who, Arc::new(l), size);
            }
        }
    }
    // Where each clip lands and how long it sounds (a clip never rendered is rendered now).
    let mut span: Vec<(i64, usize)> = Vec::with_capacity(jobs.len());
    for j in 0..jobs.len() {
        let known = extents().lock().unwrap().get(&jobs[j].0).copied();
        let (off, len) = match known {
            Some(e) => e,
            None => {
                let c = chunk(j, notes, &mut held)?;
                (c.offset_s, c.st.l.len())
            }
        };
        span.push((((jobs[j].1.start_s + off) * r).round() as i64, len));
    }
    let t1 = std::time::Instant::now();
    let moving = ctx.perf.placed.iter().any(|p| !fx_curves(&t.curves, &specs, &p.id).is_empty());
    let pre = if specs.is_empty() { 0 } else { (PRE_S * r) as usize };
    let xf = (XF_S * r) as usize;
    let fx_curves_only: BTreeMap<String, Vec<Curve>> = t.curves.iter().map(|(k, v)| (k.clone(), v.iter().filter(|c| c.param.starts_with("fx:")).cloned().collect::<Vec<_>>())).filter(|(_, v)| !v.is_empty()).collect();
    let mix_curves: BTreeMap<String, Vec<Curve>> = t.curves.iter().map(|(k, v)| (k.clone(), v.iter().filter(|c| c.param == "level" || c.param == "pan").cloned().collect::<Vec<_>>())).filter(|(_, v)| !v.is_empty()).collect();
    let ps = pieces(ctx);
    let reach: Vec<(usize, usize)> = ps.iter().map(|&(a, b)| (a.saturating_sub(pre), (b + xf).min(n))).collect();
    let keys: Vec<u64> = ps
        .iter()
        .zip(&reach)
        .map(|(&(a, b), &(s0, e))| {
            let here: Vec<(u64, i64)> = jobs.iter().zip(&span).filter(|(_, (at, len))| *at < e as i64 && at + *len as i64 > s0 as i64).map(|(j, (at, _))| (j.0, *at)).collect();
            hash_of(&[&base, &a, &b, &json(&near(ctx, &fx_curves_only, s0, e)), &here])
        })
        .collect();
    let last = lasts().lock().unwrap().get(who).filter(|l| l.ps == ps);
    let missing: Vec<usize> = (0..ps.len()).filter(|&i| last.as_ref().is_none_or(|l| l.keys[i] != keys[i])).collect();
    // The clips the missing pieces hear, held for this render.
    for &i in &missing {
        let (s0, e) = reach[i];
        for j in 0..jobs.len() {
            let (at, len) = span[j];
            if at < e as i64 && at + len as i64 > s0 as i64 {
                chunk(j, notes, &mut held)?;
            }
        }
    }
    let made = on_threads(missing.len(), |m| -> Result<Stem> {
        let i = missing[m];
        let (a, _) = ps[i];
        let (s0, e) = reach[i];
        let mut l = vec![0.0f32; e - s0];
        let mut rr = vec![0.0f32; e - s0];
        for (j, &(at, len)) in span.iter().enumerate() {
            if !(at < e as i64 && at + len as i64 > s0 as i64) {
                continue;
            }
            let ch = &held[&j];
            // Source frames that fall in [s0, e).
            let from = (s0 as i64 - at).max(0) as usize;
            let to = ((e as i64 - at) as usize).min(len).min(ch.st.l.len());
            let dst0 = (at + from as i64 - s0 as i64) as usize;
            for (d, s) in [(&mut l, &ch.st.l), (&mut rr, &ch.st.r)] {
                for (x, y) in d[dst0..dst0 + (to - from)].iter_mut().zip(&s[from..to]) {
                    *x += y;
                }
            }
        }
        if !specs.is_empty() {
            run_blocks(&specs, &t.curves, moving, ctx, s0, &mut l, &mut rr)?;
        }
        Ok(Stem { l: l.split_off(a - s0), r: rr.split_off(a - s0) })
    });
    let mut made_by_index: HashMap<usize, Stem> = HashMap::new();
    for (m, res) in made.into_iter().enumerate() {
        made_by_index.insert(missing[m], res.with_context(|| format!("the track '{}'", t.name))?);
    }
    // Start from silence, put back the stretches of the last render that did not change, write the pieces made
    // now, then the seams around them.
    let mut st = silence(n);
    let mut heads: Vec<Stem> = Vec::with_capacity(ps.len());
    let mut tails: Vec<Stem> = Vec::with_capacity(ps.len());
    for (i, &(a, b)) in ps.iter().enumerate() {
        match made_by_index.get(&i) {
            Some(piece) => {
                let body = if i > 0 { xf.min(piece.l.len()) } else { 0 };
                let end = (b - a).min(piece.l.len());
                if piece.l.iter().chain(&piece.r).any(|&x| x != 0.0) {
                    st.l[a + body..a + end].copy_from_slice(&piece.l[body..end]);
                    st.r[a + body..a + end].copy_from_slice(&piece.r[body..end]);
                }
                heads.push(Stem { l: piece.l[..body].to_vec(), r: piece.r[..body].to_vec() });
                tails.push(Stem { l: piece.l[end..].to_vec(), r: piece.r[end..].to_vec() });
            }
            None => {
                let l = last.as_ref().expect("a piece not made comes from the last render");
                if let Some(bd) = &l.bodies[i] {
                    bd.write(&mut st.l[a..a + bd.len()], &mut st.r[a..a + bd.len()]);
                }
                heads.push(l.heads[i].clone());
                tails.push(l.tails[i].clone());
            }
        }
    }
    drop(made_by_index);
    for i in 0..ps.len().saturating_sub(1) {
        if !(missing.contains(&i) || missing.contains(&(i + 1))) {
            continue;
        }
        let b = ps[i].1;
        let (tl, hd) = (&tails[i], &heads[i + 1]);
        let quiet = tl.l.iter().chain(&tl.r).chain(&hd.l).chain(&hd.r).all(|&x| x == 0.0);
        for k in 0..hd.l.len().min(st.l.len().saturating_sub(b)) {
            if quiet && st.l[b + k] == 0.0 && st.r[b + k] == 0.0 {
                continue;
            }
            let w_in = k as f32 / xf as f32;
            let (ol, or) = (tl.l.get(k).copied().unwrap_or(0.0), tl.r.get(k).copied().unwrap_or(0.0));
            st.l[b + k] = ol * (1.0 - w_in) + hd.l[k] * w_in;
            st.r[b + k] = or * (1.0 - w_in) + hd.r[k] * w_in;
        }
    }
    if std::env::var_os("SJ_TIMES").is_some() {
        eprintln!("[track {}] clips {:.0} ms, {} of {} pieces made, {:.0} ms", t.id, (t1 - t0).as_secs_f64() * 1000.0, missing.len(), ps.len(), t1.elapsed().as_secs_f64() * 1000.0);
    }
    // Keep each piece's stretch (silence is not kept, one side when both are the same).
    let bodies: Vec<Option<Arc<Body>>> = ps
        .iter()
        .enumerate()
        .map(|(i, &(a, b))| {
            let touched = missing.contains(&i) || (i > 0 && missing.contains(&(i - 1)));
            match (&last, touched) {
                (Some(l), false) => l.bodies[i].clone(),
                _ => Body::of(&st.l[a..b], &st.r[a..b]).map(Arc::new),
            }
        })
        .collect();
    // What plays is what is kept: a piece made now is read back from its kept form too.
    for (i, &(a, b)) in ps.iter().enumerate() {
        if let (Some(bd), true) = (&bodies[i], last.is_none() || missing.contains(&i) || (i > 0 && missing.contains(&(i - 1)))) {
            bd.write(&mut st.l[a..b], &mut st.r[a..b]);
        }
    }
    let sounding: Vec<(usize, usize)> = ps.iter().zip(&bodies).filter(|(_, b)| b.is_some()).map(|(&p, _)| p).fold(Vec::new(), |mut v: Vec<(usize, usize)>, (a, b)| {
        match v.last_mut() {
            Some(l) if l.1 == a => l.1 = b,
            _ => v.push((a, b)),
        }
        v
    });
    if !missing.is_empty() {
        let l = Arc::new(Last { ps, keys, heads, tails, bodies });
        lasts().lock().unwrap().put(who, l.clone(), last_size(&l));
        if let Some(d) = &disk_dir {
            let ext: Vec<(u64, (f64, usize))> = {
                let e = extents().lock().unwrap();
                jobs.iter().filter_map(|j| e.get(&j.0).map(|v| (j.0, *v))).collect()
            };
            disk::save_last(d, who, &l, &ext);
        }
    }
    Ok(finish_track(t, ctx, st, sounding, &mix_curves))
}

/// Level, pan and ducking on a track, over the stretches that hold sound only.
fn finish_track(t: &Track, ctx: &Ctx, st: Stem, sounding: Vec<(usize, usize)>, mix_curves: &BTreeMap<String, Vec<Curve>>) -> Posted {
    let dg = t.duck.as_ref().and_then(|d| duck_gain(d, ctx));
    let mut post = st;
    {
        let mut jobs: Vec<(usize, &mut [f32], &mut [f32])> = Vec::new();
        let (mut l_rest, mut r_rest, mut at) = (&mut post.l[..], &mut post.r[..], 0usize);
        for &(a, b) in &sounding {
            // Split long stretches so every core has a share.
            let mut x = a;
            while x < b {
                let y = (x + (1 << 18)).min(b);
                let (_, l2) = std::mem::take(&mut l_rest).split_at_mut(x - at);
                let (_, r2) = std::mem::take(&mut r_rest).split_at_mut(x - at);
                let (lj, l3) = l2.split_at_mut(y - x);
                let (rj, r3) = r2.split_at_mut(y - x);
                jobs.push((x, lj, rj));
                (l_rest, r_rest, at) = (l3, r3, y);
                x = y;
            }
        }
        let jobs = Mutex::new(jobs);
        let (mc, dg) = (&mix_curves, &dg);
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
        std::thread::scope(|sc| {
            for _ in 0..threads {
                let jobs = &jobs;
                sc.spawn(move || {
                    loop {
                        let job = jobs.lock().unwrap().pop();
                        let Some((from, l, rr)) = job else { break };
                        level_pan(l, rr, from, mc, t.level_db, t.pan, ctx);
                        if let Some(g) = dg {
                            for (j, (x, y)) in l.iter_mut().zip(rr.iter_mut()).enumerate() {
                                *x *= g[from + j];
                                *y *= g[from + j];
                            }
                        }
                    }
                });
            }
        });
    }
    (Arc::new(post), Arc::new(sounding))
}

/// A send's level over the song (linear, per frame), or one level when it does not move.
fn send_gain(curves: &BTreeMap<String, Vec<Curve>>, bus: &str, fixed_db: f32, ctx: &Ctx) -> Result<Vec<f32>, f32> {
    let param = format!("send:{bus}");
    if !has_curve(curves, &param) {
        return Err(db(fixed_db));
    }
    let mut v = vec![0.0; ctx.frames];
    let mut at = 0;
    while at < ctx.frames {
        let len = (ctx.frames - at).min(BLOCK);
        let (p, tick) = ctx.at(at);
        let g = db(curve_value(curves, &param, p, tick).unwrap_or(fixed_db));
        let (p1, tick1) = ctx.at((at + BLOCK).min(ctx.frames - 1));
        let g1 = db(curve_value(curves, &param, p1, tick1).unwrap_or(fixed_db));
        // A straight line to the next reading, so a wobbling send has no steps.
        for (j, x) in v[at..at + len].iter_mut().enumerate() {
            *x = g + (g1 - g) * j as f32 / BLOCK as f32;
        }
        at += len;
    }
    Ok(v)
}

fn add_scaled(dst: &mut Stem, src: &Stem, g: &Result<Vec<f32>, f32>) {
    match g {
        Err(k) => {
            if *k == 0.0 {
                return;
            }
            dst.l.iter_mut().zip(&src.l).for_each(|(a, b)| *a += b * k);
            dst.r.iter_mut().zip(&src.r).for_each(|(a, b)| *a += b * k);
        }
        Ok(v) => {
            dst.l.iter_mut().zip(&src.l).zip(v).for_each(|((a, b), k)| *a += b * k);
            dst.r.iter_mut().zip(&src.r).zip(v).for_each(|((a, b), k)| *a += b * k);
        }
    }
}

/// `add_scaled` over the stretches of `src` that hold sound only.
fn add_in(dst: &mut Stem, src: &Stem, g: &Result<Vec<f32>, f32>, sounding: &[(usize, usize)]) {
    if matches!(g, Err(k) if *k == 0.0) {
        return;
    }
    for &(a, b) in sounding {
        let b = b.min(dst.l.len()).min(src.l.len());
        if a >= b {
            continue;
        }
        let s = src;
        {
            let (dl, dr) = (&mut dst.l[a..b], &mut dst.r[a..b]);
            match g {
                Err(k) => {
                    dl.iter_mut().zip(&s.l[a..b]).for_each(|(x, y)| *x += y * k);
                    dr.iter_mut().zip(&s.r[a..b]).for_each(|(x, y)| *x += y * k);
                }
                Ok(v) => {
                    dl.iter_mut().zip(&s.l[a..b]).zip(&v[a..b]).for_each(|((x, y), k)| *x += y * k);
                    dr.iter_mut().zip(&s.r[a..b]).zip(&v[a..b]).for_each(|((x, y), k)| *x += y * k);
                }
            }
        }
    }
}

/// Buses in an order where every bus comes after those that feed it.
fn bus_order(buses: &[Bus]) -> Result<Vec<usize>> {
    let mut order: Vec<usize> = Vec::new();
    let feeds = |a: &Bus, b: &Bus| a.out == b.name;
    while order.len() < buses.len() {
        let before = order.len();
        for (i, b) in buses.iter().enumerate() {
            if order.contains(&i) {
                continue;
            }
            let waiting = buses.iter().enumerate().any(|(j, o)| j != i && !order.contains(&j) && feeds(o, b));
            if !waiting {
                order.push(i);
            }
        }
        if order.len() == before {
            bail!("the buses feed each other in a circle");
        }
    }
    Ok(order)
}

/// The song's tracks mixed to stereo, `ceil(perf.total_s * rate)` frames; `None` for a song without tracks (it
/// sounds exactly as before). `resolve` finds the blocks tracks and buses use.
/// One note of a track on its own, as the editor plays it when a note is placed or a key clicked: the track's
/// sound at its level and pan, without its effects. At most `max_s` long, faded at the end.
pub fn audition(track: &Track, dir: Option<&Path>, key: Key, vel: u8, dur_s: f64, rate: u32, max_s: f64) -> Result<Stem> {
    let lib = dir.map(Library::load).unwrap_or_default();
    let mut snd = sound(&track.sound, &lib)?;
    if let Sound::Naked(m) = &mut snd {
        m.clone_from(&track.mics);
    }
    let evs = [Ev { t: 0.0, dur: dur_s.max(0.02), key, vel: vel.clamp(1, 127), glide: false }];
    let mut notes = Vec::new();
    let mut st = render_notes(&snd, dir, &evs, rate, 1, &[], &mut notes)?;
    let max = (max_s * rate as f64) as usize;
    st.l.truncate(max);
    st.r.truncate(max);
    let n = st.l.len().min(st.r.len());
    let fade = ((0.02 * rate as f64) as usize).min(n);
    let (gl, gr) = pan_gains(track.pan);
    let g = db(track.level_db);
    for i in 0..n {
        let f = if i + fade >= n { (n - i) as f32 / fade.max(1) as f32 } else { 1.0 };
        st.l[i] *= g * gl * f;
        st.r[i] *= g * gr * f;
    }
    crate::render::trim_tail(&mut st);
    Ok(st)
}

pub fn render(song: &Song, perf: &Performance, rate: u32, resolve: Option<Resolve>) -> Result<Option<FreeMix>> {
    render_keeping(song, perf, rate, resolve, true, false, None, None)
}

/// `render_mix` that hands each track (`each`) and bus (`each_bus`) to the caller as it is made, then lets it go:
/// the way to measure or write every track of a long song without holding all of them in memory.
pub fn render_each(song: &Song, perf: &Performance, rate: u32, resolve: Option<Resolve>, each: Option<Each>, each_bus: Option<EachBus>) -> Result<Option<FreeMix>> {
    render_keeping(song, perf, rate, resolve, false, false, each, each_bus)
}

/// `render` without keeping each track's sound: every track is added into the mix and let go as soon as it is
/// made, so only a few tracks are in memory at once (`FreeMix::tracks` comes back empty). For playing.
pub fn render_mix(song: &Song, perf: &Performance, rate: u32, resolve: Option<Resolve>) -> Result<Option<FreeMix>> {
    render_keeping(song, perf, rate, resolve, false, false, None, None)
}

/// `render_mix` for playing in the window: also each track and bus that goes straight to the master on its own
/// (`FreeMix::live`), kept small, so the player can mute, solo and move it at once (`render::mix::FreeStem`).
/// Muted buses are made too (not mixed), so unmuting one is heard at once.
pub fn render_live(song: &Song, perf: &Performance, rate: u32, resolve: Option<Resolve>) -> Result<Option<FreeMix>> {
    render_keeping(song, perf, rate, resolve, false, true, None, None)
}

/// How many tracks are made at once (each one runs its own pieces on every core).
const TRACKS_AT_ONCE: usize = 4;

#[allow(clippy::too_many_arguments)]
fn render_keeping(song: &Song, perf: &Performance, rate: u32, resolve: Option<Resolve>, keep: bool, live: bool, each: Option<Each>, each_bus: Option<EachBus>) -> Result<Option<FreeMix>> {
    if song.tracks.is_empty() {
        return Ok(None);
    }
    if perf.placed.is_empty() {
        bail!("the song has no sections in its order");
    }
    let frames = (perf.total_s * rate as f64).ceil() as usize;
    let dir = song.dir.as_deref();
    let lap = Lap::new("tracks");
    let ctx = Ctx { song, perf, rate, frames, dir, lib: dir.map(Library::load).unwrap_or_default(), resolve };
    lap.at("library");
    let any_solo = song.tracks.iter().any(|t| t.solo);
    let empty = || Stem { l: vec![0.0; frames], r: vec![0.0; frames] };
    let bus_index = |name: &str| song.buses.iter().position(|b| b.name == name);
    // The fade at the end of a song that fades, as a gain per frame (the mix gets it below; a stem kept for the
    // player gets it as it is packed).
    let fade = (song.ending == "fade").then(|| {
        let r = rate as f64;
        let fade_s = 8f64.min(perf.end_s * 0.3);
        (((perf.end_s - fade_s) * r) as usize, (perf.end_s * r) as usize)
    });
    let fade_gain = move |i: usize| match fade {
        Some((a, b)) if i >= a => {
            if i >= b {
                0.0
            } else {
                (1.0 - (i - a) as f32 / (b - a) as f32).powi(2)
            }
        }
        _ => 1.0,
    };
    let to_master = |out: &str| matches!(out, "master" | "") || bus_index(out).is_none();
    let live_stem = |id: &str, bus: bool, level_db: f32, pan: f32, curves: &BTreeMap<String, Vec<Curve>>, heard: bool, st: &Stem, w: &[(usize, usize)]| render::mix::FreeStem {
        id: id.to_string(),
        bus,
        level_db,
        pan,
        level_moves: has_curve(curves, "level"),
        pan_moves: has_curve(curves, "pan"),
        heard,
        sound: render::mix::Packed::pack(st, w, fade_gain),
    };
    struct Sum {
        master: Stem,
        inputs: Vec<Option<Stem>>,
        kept: Vec<Option<(Posted, Vec<String>)>>,
        notes: Vec<Vec<String>>,
        /// Made but not yet added: tracks go into the mix in their order, so the sum is the same every time.
        waiting: BTreeMap<usize, Option<Posted>>,
        added: usize,
        live: Vec<Option<render::mix::FreeStem>>,
    }
    let sum = Mutex::new(Sum { master: empty(), inputs: song.buses.iter().map(|_| None).collect(), kept: song.tracks.iter().map(|_| None).collect(), notes: song.tracks.iter().map(|_| Vec::new()).collect(), waiting: BTreeMap::new(), added: 0, live: song.tracks.iter().map(|_| None).collect() });
    let next = std::sync::atomic::AtomicUsize::new(0);
    std::thread::scope(|sc| {
        for _ in 0..TRACKS_AT_ONCE.min(song.tracks.len()) {
            let (ctx, sum, next, empty, bus_index, to_master, live_stem) = (&ctx, &sum, &next, &empty, &bus_index, &to_master, &live_stem);
            sc.spawn(move || loop {
                let i = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                let Some(t) = song.tracks.get(i) else { break };
                let mut notes = Vec::new();
                let mut made = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| render_track(t, ctx, &mut notes)));
                // A track whose blocks cannot be loaded still plays, without them.
                if !matches!(made, Ok(Ok(_))) && !t.fx.is_empty() {
                    let why = match &made {
                        Ok(Err(e)) => format!("{e:#}"),
                        _ => "making its sound failed".to_string(),
                    };
                    let bare = Track { fx: Vec::new(), ..t.clone() };
                    let mut bare_notes = Vec::new();
                    let again = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| render_track(&bare, ctx, &mut bare_notes)));
                    if matches!(again, Ok(Ok(_))) {
                        notes = bare_notes;
                        notes.push(format!("plays without its effects: {why}"));
                        made = again;
                    }
                }
                // Handed over here, outside the lock, so the tracks being made at once are measured side by side.
                if let (Some(f), Ok(Ok((s, w)))) = (each, &made) {
                    f(t, s, w);
                }
                // Packed here, outside the lock, so the tracks being made at once pack side by side.
                let packed = match (&made, live && to_master(&t.out)) {
                    (Ok(Ok((s, w))), true) => Some(live_stem(&t.id, false, t.level_db, t.pan, &t.curves, !(t.mute || (any_solo && !t.solo)), s, w)),
                    _ => None,
                };
                let mut g = sum.lock().unwrap();
                g.live[i] = packed;
                // One track that cannot play (a missing instrument or file) plays nothing and says why; the
                // others still play.
                let got = match made {
                    Ok(Ok(x)) => Some(x),
                    Ok(Err(e)) => {
                        notes.push(format!("plays nothing: {e:#}"));
                        None
                    }
                    Err(_) => {
                        notes.push("plays nothing: making its sound failed".to_string());
                        None
                    }
                };
                g.notes[i].append(&mut notes);
                g.waiting.insert(i, got);
                loop {
                    let at = g.added;
                    let Some(got) = g.waiting.remove(&at) else { break };
                    g.added += 1;
                    let Some((s, w)) = got else { continue };
                    let t = &song.tracks[at];
                    let mut notes = Vec::new();
                if !(t.mute || (any_solo && !t.solo)) {
                    let g = &mut *g;
                    match (t.out.as_str(), bus_index(&t.out)) {
                        ("master" | "", _) => add_in(&mut g.master, &s, &Err(1.0), &w),
                        (_, Some(b)) => add_in(g.inputs[b].get_or_insert_with(empty), &s, &Err(1.0), &w),
                        (o, None) => {
                            notes.push(format!("there is no bus called '{o}', so it plays straight into the mix"));
                            add_in(&mut g.master, &s, &Err(1.0), &w);
                        }
                    }
                    for (bus, level) in &t.sends {
                        match bus_index(bus) {
                            Some(b) => add_in(g.inputs[b].get_or_insert_with(empty), &s, &send_gain(&t.curves, bus, *level, ctx), &w),
                            None => notes.push(format!("there is no bus called '{bus}' to send to")),
                        }
                    }
                }
                g.notes[at].append(&mut notes);
                if keep {
                    g.kept[at] = Some(((s, w), Vec::new()));
                }
                }
            });
        }
    });
    let Sum { mut master, mut inputs, kept, notes: by_track, live: track_live, .. } = sum.into_inner().unwrap();
    let mut live_stems: Vec<render::mix::FreeStem> = track_live.into_iter().flatten().collect();
    lap.at("each track");
    let mut tracks = Vec::new();
    let mut sounding = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for ((t, k), n) in song.tracks.iter().zip(kept).zip(by_track) {
        for m in n {
            let m = format!("{}: {m}", t.name);
            if !notes.contains(&m) {
                notes.push(m);
            }
        }
        if let Some(((s, w), _)) = k {
            sounding.push(w);
            tracks.push((t.id.clone(), s));
        }
    }
    lap.at("sum");
    let mut bus_out: Vec<(String, Arc<Stem>)> = Vec::new();
    for i in bus_order(&song.buses)? {
        let b = &song.buses[i];
        let Some(mut st) = inputs[i].take() else { continue };
        if b.mute && !(live && to_master(&b.out)) {
            continue;
        }
        channel_strip(&mut st, &b.fx, &b.curves, b.level_db, b.pan, b.duck.as_ref(), &ctx, &b.name)?;
        if let (Some(f), false) = (each_bus, b.mute) {
            f(b, &st);
        }
        if live && to_master(&b.out) {
            live_stems.push(live_stem(&b.name, true, b.level_db, b.pan, &b.curves, !b.mute, &st, &[(0, frames)]));
        }
        if b.mute {
            continue;
        }
        match bus_index(&b.out) {
            Some(j) if b.out != "master" => add_scaled(inputs[j].get_or_insert_with(empty), &st, &Err(1.0)),
            _ => add_scaled(&mut master, &st, &Err(1.0)),
        }
        if keep {
            bus_out.push((b.name.clone(), Arc::new(st)));
        }
    }
    let mut ducks: Vec<DuckMeter> = song.tracks.iter().filter_map(|t| duck_meter(&t.id, false, t.duck.as_ref()?, &ctx)).collect();
    ducks.extend(song.buses.iter().filter_map(|b| duck_meter(&b.name, true, b.duck.as_ref()?, &ctx)));
    lap.at("buses");
    if song.ending == "fade" {
        let r = rate as f64;
        let fade_s = 8f64.min(perf.end_s * 0.3);
        let a = ((perf.end_s - fade_s) * r) as usize;
        let b = (perf.end_s * r) as usize;
        for ch in [&mut master.l, &mut master.r] {
            for (i, v) in ch.iter_mut().enumerate().skip(a) {
                let g = if i >= b { 0.0 } else { (1.0 - (i - a) as f32 / (b - a) as f32).powi(2) };
                *v *= g;
            }
        }
    }
    if let Some(d) = disk::dir(&ctx) {
        disk::prune(&d);
    }
    Ok(Some(FreeMix { stereo: master, tracks, notes, buses: bus_out, ducks, sounding, live: live_stems }))
}

/// Each track's peak and its loudness in every place a section plays (before mute and solo).
pub fn meters(song: &Song, perf: &Performance, mix: &FreeMix, rate: u32) -> Vec<TrackMeter> {
    std::thread::scope(|sc| {
        let hs: Vec<_> = mix.tracks.iter().zip(&mix.sounding).map(|((id, s), w)| sc.spawn(move || meter(song, perf, id, s, w, rate))).collect();
        hs.into_iter().map(|h| h.join().expect("a track meter panicked")).collect()
    })
}

/// One track's peak and its loudness in every place a section plays. Only the stretches `w` that hold sound are
/// read (the rest is silence that takes no memory until read).
pub fn meter(song: &Song, perf: &Performance, id: &String, s: &Stem, w: &[(usize, usize)], rate: u32) -> TrackMeter {
    static SEEN: OnceLock<Mutex<HashMap<u64, f32>>> = OnceLock::new();
    let seen = SEEN.get_or_init(Default::default);
    let r = rate as f64;
    let name = song.tracks.iter().find(|t| &t.id == id).map(|t| t.name.clone()).unwrap_or_default();
    let peak = w.iter().map(|&(a, b)| (a.min(s.l.len()), b.min(s.l.len()))).flat_map(|(a, b)| s.l[a..b].iter().chain(&s.r[a..b])).fold(0f32, |m, v| m.max(v.abs()));
    let sections = perf
        .placed
        .iter()
        .map(|p| {
            let a = ((p.start_s * r) as usize).min(s.l.len());
            let b = (((p.start_s + p.len_s) * r) as usize).min(s.l.len());
            if !w.iter().any(|&(x, y)| x < b && y > a) {
                return (p.id.clone(), p.nth, -70.0);
            }
            let key = hash_of(&[&audio_hash(&s.l[a..b], &s.r[a..b]), &rate]);
            if let Some(l) = seen.lock().unwrap().get(&key) {
                return (p.id.clone(), p.nth, *l);
            }
            // Gated loudness reads a short tail as loud as a part playing all through; scaled by how much
            // of the section sounds, it is the loudness over the whole section.
            let (pl, pr) = (&s.l[a..b], &s.r[a..b]);
            let win = (rate / 10) as usize;
            let all = pl.len().div_ceil(win).max(1);
            let on = pl.chunks(win).zip(pr.chunks(win)).filter(|(l, r)| l.iter().chain(*r).map(|v| v * v).sum::<f32>() / (2 * l.len()) as f32 > 1e-6).count();
            let l = if on == 0 {
                -70.0
            } else {
                let part = Stem { l: pl.to_vec(), r: pr.to_vec() };
                (render::measure::lufs(&part, rate) + 10.0 * (on as f32 / all as f32).log10()).max(-70.0)
            };
            let mut m = seen.lock().unwrap();
            if m.len() > 100_000 {
                m.clear();
            }
            m.insert(key, l);
            (p.id.clone(), p.nth, l)
        })
        .collect();
    TrackMeter { id: id.clone(), name, peak_db: if peak > 0.0 { 20.0 * peak.log10() } else { -120.0 }, sections }
}

/// A bus's peak and its loudness (gated, over the whole place) in every place a section plays, as `TrackMeter`
/// with the bus name for id and name.
pub fn bus_meter(name: &str, st: &Stem, perf: &Performance, rate: u32) -> TrackMeter {
    let r = rate as f64;
    let peak = st.l.iter().chain(&st.r).fold(0f32, |m, v| m.max(v.abs()));
    let sections = perf
        .placed
        .iter()
        .map(|p| {
            let a = ((p.start_s * r) as usize).min(st.l.len());
            let b = (((p.start_s + p.len_s) * r) as usize).min(st.l.len());
            let l = if b > a { crate::balance::lufs_of(st, rate, a, b) } else { -70.0 };
            (p.id.clone(), p.nth, if l.is_finite() { l.max(-70.0) } else { -70.0 })
        })
        .collect();
    TrackMeter { id: name.to_string(), name: name.to_string(), peak_db: if peak > 0.0 { 20.0 * peak.log10() } else { -180.0 }, sections }
}

/// Finds a project's own block: the newest version in `<project>/blocks/<id>/`.
pub fn project_block(dir: &Path, id: &str) -> Result<(BlockDef, String)> {
    let base = dir.join("blocks").join(id);
    let v = std::fs::read_dir(&base)
        .with_context(|| format!("there is no block '{id}' in the project"))?
        .filter_map(|e| e.ok()?.file_name().to_str()?.strip_prefix('v')?.parse::<u32>().ok())
        .max()
        .ok_or_else(|| anyhow!("the block '{id}' has no version"))?;
    let vd = base.join(format!("v{v}"));
    let def = BlockDef::load_dir(&vd)?;
    Ok((def, format!("{}:{v}:{:?}", vd.display(), stamp(&vd.join("block.wasm")))))
}

/// Whether a project already has its tracks' pieces kept on disk (from an earlier render in any process). Then
/// the whole song is quick to make, and making a first part on its own first would only slow it down.
pub fn has_kept_pieces(project: &Path) -> bool {
    if std::env::var_os("SJ_NO_PIECE_FILES").is_some() {
        return false;
    }
    std::fs::read_dir(crate::cache::project_dir(project).join("pieces")).is_ok_and(|mut d| d.any(|e| e.is_ok_and(|e| e.file_name().to_string_lossy().starts_with("t-"))))
}

/// A number that changes when a file the song's tracks read changes outside the song: the project's
/// library.json, the sample files its kits and samplers name, the audio files the clips play, and the
/// project blocks the tracks and buses use. 0 for a song without tracks. Cheap enough to ask on every look.
pub fn inputs_stamp(song: &Song) -> u64 {
    if song.tracks.is_empty() {
        return 0;
    }
    let dir = song.dir.as_deref();
    let mut files: Vec<PathBuf> = Vec::new();
    if let Some(d) = dir {
        files.push(d.join("library.json"));
    }
    let lib = dir.map(Library::load).unwrap_or_default();
    let mut used: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    let mut blocks: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for t in &song.tracks {
        used.insert(t.sound.as_str());
        for c in t.parts.values().flatten() {
            match c {
                Clip::Notes(n) if !n.sound.is_empty() => {
                    used.insert(n.sound.as_str());
                }
                Clip::Audio(a) => files.push(resolve_file(dir, &a.file)),
                _ => {}
            }
        }
        blocks.extend(t.fx.iter().map(|f| f.block.as_str()));
    }
    for b in &song.buses {
        blocks.extend(b.fx.iter().map(|f| f.block.as_str()));
    }
    for s in used {
        if let Some(id) = s.strip_prefix("kit:") {
            if let Some(k) = lib.kits.get(id) {
                for row in k.rows.values() {
                    files.push(resolve_file(dir, &row.file));
                    files.extend(row.alt.iter().map(|f| resolve_file(dir, f)));
                }
            }
        } else if let Some(id) = s.strip_prefix("sampler:") {
            if let Some(sm) = lib.samplers.get(id) {
                files.extend(sm.zones.iter().map(|z| resolve_file(dir, &z.file)));
            }
        }
    }
    let mut h = std::collections::hash_map::DefaultHasher::new();
    use std::hash::{Hash, Hasher};
    for f in &files {
        stamp(f).hash(&mut h);
    }
    if let Some(d) = dir {
        for id in blocks {
            let base = d.join("blocks").join(id);
            let mut vs: Vec<_> = std::fs::read_dir(&base).map(|r| r.filter_map(|e| e.ok().map(|e| e.file_name())).collect()).unwrap_or_default();
            vs.sort();
            for v in vs {
                v.hash(&mut h);
                stamp(&base.join(&v).join("block.wasm")).hash(&mut h);
                stamp(&base.join(&v).join("manifest.json")).hash(&mut h);
            }
        }
    }
    h.finish()
}

// ---------------------------------------------------------------- pieces kept on disk

/// Track and bus pieces kept in `<project>/tmp/pieces`, so that a new process (each `sj call`, a window opened
/// again) finds what an earlier one made instead of rendering the whole song. Files carry a hash of the sound
/// source that wrote them: files from source that sounds different are not read (a new one replaces them). The folder is trimmed to `CAP`, the
/// least recently used first. `SJ_NO_PIECE_FILES` turns it off.
mod disk {
    use super::*;
    use std::io::Write;

    /// Most bytes of pieces per project (all caches together are capped too: `crate::cache::CAP`).
    pub const CAP: u64 = 1536 << 20;
    const MAGIC: &[u8; 4] = b"SJP1";
    const HEAD: usize = 12;

    pub fn dir(ctx: &Ctx) -> Option<PathBuf> {
        if std::env::var_os("SJ_NO_PIECE_FILES").is_some() {
            return None;
        }
        ctx.dir.map(|d| crate::cache::project_dir(d).join("pieces"))
    }

    /// The source that decides how a track sounds (the song, kit, band, instrument, render and block crates, the
    /// built-in synths, the block recipes and the locked dependencies; hashed by build.rs). Pieces stay valid
    /// across rebuilds and installs that change none of it, so the first open after an update starts warm.
    fn build() -> u64 {
        static B: OnceLock<u64> = OnceLock::new();
        *B.get_or_init(|| hash_of(&[&env!("SJ_SOUND_SOURCE"), &env!("CARGO_PKG_VERSION")]))
    }

    struct W(Vec<u8>);
    impl W {
        fn u64(&mut self, v: u64) {
            self.0.extend_from_slice(&v.to_le_bytes());
        }
        fn f32(&mut self, v: f32) {
            self.0.extend_from_slice(&v.to_le_bytes());
        }
        fn f64(&mut self, v: f64) {
            self.0.extend_from_slice(&v.to_le_bytes());
        }
        fn f32s(&mut self, v: &[f32]) {
            self.u64(v.len() as u64);
            self.0.reserve(v.len() * 4);
            v.iter().for_each(|x| self.0.extend_from_slice(&x.to_le_bytes()));
        }
        fn i16s(&mut self, v: &[i16]) {
            self.u64(v.len() as u64);
            self.0.reserve(v.len() * 2);
            v.iter().for_each(|x| self.0.extend_from_slice(&x.to_le_bytes()));
        }
        fn stem(&mut self, s: &Stem) {
            self.f32s(&s.l);
            self.f32s(&s.r);
        }
        fn body(&mut self, b: Option<&Body>) {
            match b {
                None => self.0.push(0),
                Some(b) => {
                    self.0.push(if b.r.is_some() { 2 } else { 1 });
                    self.f32(b.scale);
                    self.i16s(&b.l);
                    if let Some(r) = &b.r {
                        self.i16s(r);
                    }
                }
            }
        }
    }

    struct R<'a>(&'a [u8], usize);
    impl R<'_> {
        fn take(&mut self, n: usize) -> Option<&[u8]> {
            let s = self.0.get(self.1..self.1.checked_add(n)?)?;
            self.1 += n;
            Some(s)
        }
        fn u8(&mut self) -> Option<u8> {
            Some(self.take(1)?[0])
        }
        fn u64(&mut self) -> Option<u64> {
            Some(u64::from_le_bytes(self.take(8)?.try_into().ok()?))
        }
        fn len(&mut self) -> Option<usize> {
            usize::try_from(self.u64()?).ok()
        }
        fn f32(&mut self) -> Option<f32> {
            Some(f32::from_le_bytes(self.take(4)?.try_into().ok()?))
        }
        fn f64(&mut self) -> Option<f64> {
            Some(f64::from_le_bytes(self.take(8)?.try_into().ok()?))
        }
        fn f32s(&mut self) -> Option<Vec<f32>> {
            let n = self.len()?;
            let b = self.take(n.checked_mul(4)?)?;
            Some(b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect())
        }
        fn i16s(&mut self) -> Option<Vec<i16>> {
            let n = self.len()?;
            let b = self.take(n.checked_mul(2)?)?;
            Some(b.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect())
        }
        fn stem(&mut self) -> Option<Stem> {
            Some(Stem { l: self.f32s()?, r: self.f32s()? })
        }
        fn body(&mut self) -> Option<Option<Body>> {
            match self.u8()? {
                0 => Some(None),
                k @ (1 | 2) => {
                    let scale = self.f32()?;
                    let l = self.i16s()?;
                    let r = if k == 2 { Some(self.i16s()?) } else { None };
                    Some(Some(Body { scale, l, r }))
                }
                _ => None,
            }
        }
    }

    fn path(dir: &Path, kind: char, key: u64) -> PathBuf {
        dir.join(format!("{kind}-{key:016x}.bin"))
    }

    /// Written whole to a temporary name, then renamed: a reader never sees half a file.
    fn write(dir: &Path, kind: char, key: u64, w: W) {
        if std::fs::create_dir_all(dir).is_err() {
            return;
        }
        let tmp = dir.join(format!(".{kind}-{key:016x}.{}.tmp", std::process::id()));
        let ok = std::fs::File::create(&tmp).and_then(|mut f| {
            f.write_all(MAGIC)?;
            f.write_all(&build().to_le_bytes())?;
            f.write_all(&w.0)
        });
        if ok.is_ok() {
            let _ = std::fs::rename(&tmp, path(dir, kind, key));
        } else {
            let _ = std::fs::remove_file(&tmp);
        }
    }

    fn read(dir: &Path, kind: char, key: u64) -> Option<Vec<u8>> {
        let p = path(dir, kind, key);
        let data = std::fs::read(&p).ok()?;
        if data.len() < HEAD || &data[..4] != MAGIC || data[4..HEAD] != build().to_le_bytes() {
            return None;
        }
        // Used now: the folder is trimmed oldest first.
        if let Ok(f) = std::fs::File::options().write(true).open(&p) {
            let _ = f.set_modified(std::time::SystemTime::now());
        }
        Some(data)
    }

    pub fn save_last(dir: &Path, who: u64, l: &Last, ext: &[(u64, (f64, usize))]) {
        let mut w = W(Vec::new());
        w.u64(l.ps.len() as u64);
        for (i, &(a, b)) in l.ps.iter().enumerate() {
            w.u64(a as u64);
            w.u64(b as u64);
            w.u64(l.keys[i]);
            w.stem(&l.heads[i]);
            w.stem(&l.tails[i]);
            w.body(l.bodies[i].as_deref());
        }
        w.u64(ext.len() as u64);
        for (k, (off, len)) in ext {
            w.u64(*k);
            w.f64(*off);
            w.u64(*len as u64);
        }
        write(dir, 't', who, w);
    }

    pub fn load_last(dir: &Path, who: u64) -> Option<(Last, Vec<(u64, (f64, usize))>)> {
        let data = read(dir, 't', who)?;
        let mut r = R(&data, HEAD);
        let n = r.len()?;
        let (mut ps, mut keys, mut heads, mut tails, mut bodies) = (Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new());
        for _ in 0..n {
            let a = r.len()?;
            let b = r.len()?;
            ps.push((a, b));
            keys.push(r.u64()?);
            heads.push(r.stem()?);
            tails.push(r.stem()?);
            bodies.push(r.body()?.map(Arc::new));
        }
        let m = r.len()?;
        let mut ext = Vec::with_capacity(m.min(1 << 20));
        for _ in 0..m {
            let k = r.u64()?;
            let off = r.f64()?;
            let len = r.len()?;
            ext.push((k, (off, len)));
        }
        Some((Last { ps, keys, heads, tails, bodies }, ext))
    }

    pub fn save_bus(dir: &Path, key: u64, p: &(usize, Option<Body>)) {
        let mut w = W(Vec::new());
        w.u64(p.0 as u64);
        w.body(p.1.as_ref());
        write(dir, 'b', key, w);
    }

    pub fn load_bus(dir: &Path, key: u64) -> Option<BusPiece> {
        let data = read(dir, 'b', key)?;
        let mut r = R(&data, HEAD);
        let len = r.len()?;
        let b = r.body()?;
        Some(Arc::new((len, b)))
    }

    /// Keeps the folder under `CAP`, removing the files used longest ago (and stray half-written ones).
    pub fn prune(dir: &Path) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        let mut files: Vec<(std::time::SystemTime, u64, PathBuf)> = rd
            .flatten()
            .filter_map(|e| {
                let m = e.metadata().ok()?;
                m.is_file().then(|| (m.modified().unwrap_or(std::time::UNIX_EPOCH), m.len(), e.path()))
            })
            .collect();
        let mut total: u64 = files.iter().map(|f| f.1).sum();
        if total <= CAP {
            crate::cache::prune();
            return;
        }
        files.sort_by_key(|f| f.0);
        for (_, len, p) in files {
            if total <= CAP {
                break;
            }
            if std::fs::remove_file(&p).is_ok() {
                total -= len;
            }
        }
        crate::cache::prune();
    }
}

#[cfg(test)]
#[path = "track_render_tests.rs"]
mod tests;
