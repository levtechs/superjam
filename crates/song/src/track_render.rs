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

/// The song's tracks mixed, and each track as it goes to its output (after its blocks, level and pan).
pub struct FreeMix {
    /// The whole song long (`ceil(total_s * rate)` frames).
    pub stereo: Stem,
    /// (track id, its sound) for every track, muted ones too.
    pub tracks: Vec<(String, Arc<Stem>)>,
    /// Things worth telling (a note a sound cannot play, an unknown bus).
    pub notes: Vec<String>,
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
    let m = std::fs::metadata(p).ok();
    (m.as_ref().map(|m| m.len()).unwrap_or(0), m.and_then(|m| m.modified().ok()).and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_nanos()).unwrap_or(0))
}

fn tick_s(p: &Placed, ticks: f64) -> f64 {
    ticks / TPQ as f64 * 60.0 / p.tempo
}

fn bar_beats(p: &Placed) -> f64 {
    p.meter[0] as f64 * 4.0 / p.meter[1].max(1) as f64
}

// ---------------------------------------------------------------- caches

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
    C.get_or_init(|| Mutex::new(Lru::new(768 << 20)))
}

fn finished() -> &'static Mutex<Lru<Arc<Stem>>> {
    static C: OnceLock<Mutex<Lru<Arc<Stem>>>> = OnceLock::new();
    C.get_or_init(|| Mutex::new(Lru::new(1536 << 20)))
}

struct Decoded {
    rate: f64,
    /// One or two channels.
    ch: Vec<Vec<f32>>,
}

/// A WAV file, read once while it stays the same.
fn decoded(path: &Path) -> Result<Arc<Decoded>> {
    static C: OnceLock<Mutex<Lru<Arc<Decoded>>>> = OnceLock::new();
    let c = C.get_or_init(|| Mutex::new(Lru::new(512 << 20)));
    let key = hash_of(&[&path, &stamp(path)]);
    if let Some(d) = c.lock().unwrap().get(key) {
        return Ok(d);
    }
    let mut r = hound::WavReader::open(path).with_context(|| format!("cannot open {}", path.display()))?;
    let s = r.spec();
    let n = s.channels.max(1) as usize;
    let v: Vec<f32> = match s.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().collect::<std::result::Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let k = 1.0 / (1u64 << (s.bits_per_sample - 1)) as f32;
            r.samples::<i32>().map(|x| x.map(|x| x as f32 * k)).collect::<std::result::Result<_, _>>()?
        }
    };
    let mut ch = vec![Vec::with_capacity(v.len() / n); n.min(2)];
    for f in v.chunks(n) {
        ch[0].push(f[0]);
        if n >= 2 {
            ch[1].push(f[1]);
        }
    }
    let d = Arc::new(Decoded { rate: s.sample_rate as f64, ch });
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
    /// The multi-microphone acoustic kit.
    Naked,
    /// A kit made of files, and the folder its files are named from.
    Kit(KitDef, Option<PathBuf>),
    Sampler(SamplerDef),
}

fn sound(name: &str, lib: &Library) -> Result<Sound> {
    let n = name.trim();
    if let Some(id) = n.strip_prefix("kit:") {
        if id == "naked-drums" {
            return Ok(Sound::Naked);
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
        "tom" | "tom1" | "high-tom" | "t1" => 48,
        "tom2" | "mid-tom" | "t2" => 47,
        "tom3" | "low-tom" | "t3" => 45,
        "tom4" | "floor-tom" | "t4" => 43,
        "tom5" | "t5" => 41,
        _ => {
            let up = r.to_uppercase();
            return band::tab::ROWS.iter().find(|x| x.0 == up).map(|x| x.1).or_else(|| up.strip_prefix('K').and_then(|n| n.parse().ok()));
        }
    };
    Some(k)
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
}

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
            for e in evs {
                match e.key {
                    Key::Pitch(k) => ns.push(inst::Note { start_s: e.t, dur_s: e.dur, key: k, vel: e.vel }),
                    Key::Row(ref row) => {
                        let m = format!("{} plays notes, not '{row}'", i.name());
                        if !notes.contains(&m) {
                            notes.push(m);
                        }
                    }
                }
            }
            let end = ns.iter().map(|n| n.start_s + n.dur_s).fold(0.0, f64::max);
            if moves.is_empty() {
                Ok(i.render(&ns, rate, end + NOTE_TAIL_S, seed))
            } else {
                i.render_moving(&ns, rate, end + NOTE_TAIL_S, seed, moves)
            }
        }
        Sound::Naked => {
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
                // The hi-hat sits a little left, as in the band's kit.
                let s = if bus == "hats" { crate::render::pan(&s, -0.3) } else { s };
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
    let evs: Vec<Ev> = c.notes.iter().map(|n| Ev { t: tick_s(p, (n.at - first) as f64), dur: tick_s(p, n.len as f64), key: n.key.clone(), vel: n.vel }).collect();
    let end = evs.iter().map(|e| e.t + e.dur).fold(0.0, f64::max) + NOTE_TAIL_S;
    let moves = sound_moves(curves, p, first, end);
    let mut st = render_notes(snd, ctx.dir, &evs, ctx.rate, seed, &moves, notes)?;
    crate::render::scale(&mut st, c.gain_db);
    crate::render::trim_tail(&mut st);
    Ok(Chunk { offset_s, st })
}

/// The `sound:<control>` curves of one section as control moves in seconds from the chunk's start (which is
/// `first` ticks from the section's start), read every 10 ms so that step and curved shapes come through.
fn sound_moves(curves: &[Curve], p: &Placed, first: i64, end_s: f64) -> Vec<inst::Move> {
    let mut out = Vec::new();
    for c in curves {
        let Some(control) = c.param.strip_prefix("sound:") else { continue };
        if c.points.is_empty() {
            continue;
        }
        let step = 0.01;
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

/// Runs a sound through blocks, ducking, level and pan, with their curves, in place.
#[allow(clippy::too_many_arguments)]
fn channel_strip(st: &mut Stem, fx: &[Fx], curves: &BTreeMap<String, Vec<Curve>>, level_db: f32, pan: f32, duck: Option<&Duck>, ctx: &Ctx, who: &str) -> Result<()> {
    let mut blocks: Vec<(BlockRt, String)> = Vec::new();
    for f in fx.iter().filter(|f| !f.bypass) {
        let (def, _) = ctx.block(&f.block).with_context(|| format!("{who}: the block '{}'", f.block))?;
        let mut b = BlockRt::new(&def, ctx.rate, false)?;
        b.budget = f32::INFINITY;
        b.set_slider(f.slider.unwrap_or(def.manifest.slider.default));
        for (k, v) in &f.options {
            b.set_option(k, *v);
        }
        b.snap();
        blocks.push((b, f.label().to_string()));
    }
    let moving = !blocks.is_empty() && blocks.iter().any(|(_, l)| curves.values().flatten().any(|c| c.param == format!("fx:{l}") || c.param.starts_with(&format!("fx:{l}."))));
    let level_moves = has_curve(curves, "level") || has_curve(curves, "pan");
    let dg = duck.and_then(|d| duck_gain(d, ctx));
    let n = ctx.frames;
    if st.l.len() < n {
        st.l.resize(n, 0.0);
        st.r.resize(n, 0.0);
    }
    st.l.truncate(n);
    st.r.truncate(n);
    if !blocks.is_empty() {
        let mut first = true;
        let mut at = 0;
        while at < n {
            let len = (n - at).min(BLOCK);
            if moving {
                let (p, tick) = ctx.at(at);
                for (b, label) in &mut blocks {
                    if let Some(v) = curve_value(curves, &format!("fx:{label}"), p, tick) {
                        b.set_slider(v);
                    }
                    if let Some(cs) = curves.get(&p.id) {
                        for c in cs {
                            if let Some(opt) = c.param.strip_prefix(&format!("fx:{label}."))
                                && let Some(v) = c.value_at(tick)
                            {
                                b.set_option(opt, v);
                            }
                        }
                    }
                    if first {
                        b.snap();
                    }
                }
                first = false;
            }
            for (b, _) in &mut blocks {
                b.process(&mut st.l[at..at + len], &mut st.r[at..at + len]);
            }
            at += len;
        }
    }
    if level_moves {
        let gains = |f: usize| {
            let (p, tick) = ctx.at(f.min(n.saturating_sub(1)));
            let lv = curve_value(curves, "level", p, tick).unwrap_or(level_db);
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

/// One track, finished: its clips everywhere they play, through its strip.
fn render_track(t: &Track, ctx: &Ctx, notes: &mut Vec<String>) -> Result<Arc<Stem>> {
    // Every clip in every place, by what it holds: a section that plays again with the same tempo is rendered once.
    let mut jobs: Vec<(u64, &Placed, &Clip)> = Vec::new();
    for p in &ctx.perf.placed {
        for c in t.parts.get(&p.id).map(|v| v.as_slice()).unwrap_or(&[]) {
            let k = match c {
                Clip::Notes(n) => {
                    let s = if n.sound.is_empty() { &t.sound } else { &n.sound };
                    let moving: Vec<&Curve> = t.curves.get(&p.id).map(|v| v.iter().filter(|c| c.param.starts_with("sound:")).collect()).unwrap_or_default();
                    hash_of(&[&json(c), s, &sound_stamp(s, &ctx.lib, ctx.dir), &p.tempo.to_bits(), &ctx.rate, &ctx.song.seed, &t.id, &json(&moving)])
                }
                Clip::Audio(a) => hash_of(&[&json(c), &stamp(&resolve_file(ctx.dir, &a.file)), &p.tempo.to_bits(), &p.meter, &ctx.rate, &ctx.dir]),
            };
            jobs.push((k, p, c));
        }
    }
    let fx_stamps: Vec<String> = t.fx.iter().filter(|f| !f.bypass).map(|f| ctx.block(&f.block).map(|b| b.1).unwrap_or_default()).collect();
    let duck_by = t.duck.as_ref().and_then(|d| find_track(ctx.song, &d.by)).map(|b| json(&b.parts)).unwrap_or_default();
    let places: Vec<(String, u64, u64)> = ctx.perf.placed.iter().map(|p| (p.id.clone(), p.start_s.to_bits(), p.tempo.to_bits())).collect();
    let key = hash_of(&[&jobs.iter().map(|j| j.0).collect::<Vec<_>>(), &json(&t.fx), &json(&t.curves), &json(&t.duck), &t.level_db.to_bits(), &t.pan.to_bits(), &fx_stamps, &duck_by, &places, &ctx.frames, &ctx.rate]);
    if let Some(s) = finished().lock().unwrap().get(key) {
        return Ok(s);
    }
    let mut st = Stem { l: vec![0.0; ctx.frames], r: vec![0.0; ctx.frames] };
    let mut sounds: BTreeMap<String, Sound> = BTreeMap::new();
    for (k, p, c) in jobs {
        let got = chunks().lock().unwrap().get(k);
        let ch = match got {
            Some(c) => c,
            None => {
                let made = match c {
                    Clip::Notes(n) => {
                        let s = if n.sound.is_empty() { t.sound.clone() } else { n.sound.clone() };
                        if s.is_empty() {
                            bail!("the track '{}' has notes but no sound to play them", t.name);
                        }
                        if !sounds.contains_key(&s) {
                            sounds.insert(s.clone(), sound(&s, &ctx.lib).with_context(|| format!("the track '{}'", t.name))?);
                        }
                        let seed = crate::perform::seed_for(ctx.song.seed, 0, &format!("{}/{}", t.id, n.id));
                        let curves = t.curves.get(&p.id).map(|v| v.as_slice()).unwrap_or(&[]);
                        note_chunk(n, curves, &sounds[&s], p, ctx, seed, notes)?
                    }
                    Clip::Audio(a) => audio_chunk(a, p, ctx).with_context(|| format!("the track '{}', clip '{}'", t.name, a.id))?,
                };
                let c = Arc::new(made);
                let size = (c.st.l.len() + c.st.r.len()) * 4;
                chunks().lock().unwrap().put(k, c.clone(), size);
                c
            }
        };
        // Clips play to their end (a vocal across several sections), cut only by the end of the song.
        let at = ((p.start_s + ch.offset_s) * ctx.rate as f64).round() as i64;
        for (dst, src) in [(&mut st.l, &ch.st.l), (&mut st.r, &ch.st.r)] {
            for (i, v) in src.iter().enumerate() {
                let f = at + i as i64;
                if f >= 0 && (f as usize) < dst.len() {
                    dst[f as usize] += v;
                }
            }
        }
    }
    channel_strip(&mut st, &t.fx, &t.curves, t.level_db, t.pan, t.duck.as_ref(), ctx, &t.name)?;
    let st = Arc::new(st);
    finished().lock().unwrap().put(key, st.clone(), ctx.frames * 8);
    Ok(st)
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
        v[at..at + len].fill(g);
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
pub fn render(song: &Song, perf: &Performance, rate: u32, resolve: Option<Resolve>) -> Result<Option<FreeMix>> {
    if song.tracks.is_empty() {
        return Ok(None);
    }
    if perf.placed.is_empty() {
        bail!("the song has no sections in its order");
    }
    let frames = (perf.total_s * rate as f64).ceil() as usize;
    let dir = song.dir.as_deref();
    let ctx = Ctx { song, perf, rate, frames, dir, lib: dir.map(Library::load).unwrap_or_default(), resolve };
    let results: Vec<Result<(Arc<Stem>, Vec<String>)>> = std::thread::scope(|sc| {
        let hs: Vec<_> = song
            .tracks
            .iter()
            .map(|t| {
                let ctx = &ctx;
                sc.spawn(move || {
                    let mut notes = Vec::new();
                    render_track(t, ctx, &mut notes).map(|s| (s, notes))
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().map_err(|_| anyhow!("a track render panicked"))?).collect()
    });
    let mut tracks = Vec::new();
    let mut notes: Vec<String> = Vec::new();
    for (t, r) in song.tracks.iter().zip(results) {
        let (s, n) = r?;
        for m in n {
            let m = format!("{}: {m}", t.name);
            if !notes.contains(&m) {
                notes.push(m);
            }
        }
        tracks.push((t.id.clone(), s));
    }
    let any_solo = song.tracks.iter().any(|t| t.solo);
    let empty = || Stem { l: vec![0.0; frames], r: vec![0.0; frames] };
    let mut master = empty();
    let mut inputs: Vec<Option<Stem>> = song.buses.iter().map(|_| None).collect();
    let bus_index = |name: &str| song.buses.iter().position(|b| b.name == name);
    for (t, (_, s)) in song.tracks.iter().zip(&tracks) {
        if t.mute || (any_solo && !t.solo) {
            continue;
        }
        match (t.out.as_str(), bus_index(&t.out)) {
            ("master" | "", _) => add_scaled(&mut master, s, &Err(1.0)),
            (_, Some(i)) => add_scaled(inputs[i].get_or_insert_with(empty), s, &Err(1.0)),
            (o, None) => {
                notes.push(format!("{}: there is no bus called '{o}', so it plays straight into the mix", t.name));
                add_scaled(&mut master, s, &Err(1.0));
            }
        }
        for (bus, level) in &t.sends {
            match bus_index(bus) {
                Some(i) => add_scaled(inputs[i].get_or_insert_with(empty), s, &send_gain(&t.curves, bus, *level, &ctx)),
                None => notes.push(format!("{}: there is no bus called '{bus}' to send to", t.name)),
            }
        }
    }
    for i in bus_order(&song.buses)? {
        let b = &song.buses[i];
        let Some(mut st) = inputs[i].take() else { continue };
        if b.mute {
            continue;
        }
        channel_strip(&mut st, &b.fx, &b.curves, b.level_db, b.pan, b.duck.as_ref(), &ctx, &b.name)?;
        match bus_index(&b.out) {
            Some(j) if b.out != "master" => add_scaled(inputs[j].get_or_insert_with(empty), &st, &Err(1.0)),
            _ => add_scaled(&mut master, &st, &Err(1.0)),
        }
    }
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
    Ok(Some(FreeMix { stereo: master, tracks, notes }))
}

/// Each track's peak and its loudness in every place a section plays (before mute and solo).
pub fn meters(song: &Song, perf: &Performance, mix: &FreeMix, rate: u32) -> Vec<TrackMeter> {
    let r = rate as f64;
    mix.tracks
        .iter()
        .map(|(id, s)| {
            let name = song.tracks.iter().find(|t| &t.id == id).map(|t| t.name.clone()).unwrap_or_default();
            let peak = s.l.iter().chain(&s.r).fold(0f32, |m, v| m.max(v.abs()));
            let sections = perf
                .placed
                .iter()
                .map(|p| {
                    let a = ((p.start_s * r) as usize).min(s.l.len());
                    let b = (((p.start_s + p.len_s) * r) as usize).min(s.l.len());
                    let part = Stem { l: s.l[a..b].to_vec(), r: s.r[a..b].to_vec() };
                    // Gated loudness reads a short tail as loud as a part playing all through; scaled by how much
                    // of the section sounds, it is the loudness over the whole section.
                    let win = (rate / 10) as usize;
                    let all = part.l.len().div_ceil(win).max(1);
                    let on = part.l.chunks(win).zip(part.r.chunks(win)).filter(|(l, r)| l.iter().chain(*r).map(|v| v * v).sum::<f32>() / (2 * l.len()) as f32 > 1e-6).count();
                    let l = if on == 0 { -70.0 } else { (render::measure::lufs(&part, rate) + 10.0 * (on as f32 / all as f32).log10()).max(-70.0) };
                    (p.id.clone(), p.nth, l)
                })
                .collect();
            TrackMeter { id: id.clone(), name, peak_db: if peak > 0.0 { 20.0 * peak.log10() } else { -120.0 }, sections }
        })
        .collect()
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

#[cfg(test)]
#[path = "track_render_tests.rs"]
mod tests;
