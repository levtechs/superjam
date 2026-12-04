//! The performance to sound: a straight stem per source, then the session's mixer.

use crate::model::Song;
use crate::perform::{Performance, Placed, lane_of, perform, seed_for, voice_db};
use anyhow::{Context, Result};
use kit::{Kit, Stem};
use render::mix::Setup;
use render::sources::{DRUM_BUSES, LoopSpec, Loops, SOURCES};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

pub fn kit() -> Result<&'static Kit> {
    static KIT: OnceLock<std::result::Result<Kit, String>> = OnceLock::new();
    KIT.get_or_init(|| {
        let root = LoopSpec::standard().kit_root;
        Kit::naked_drums(&root).map_err(|e| format!("drum kit not found at {}: {e:#}", root.display()))
    })
    .as_ref()
    .map_err(|e| anyhow::anyhow!("{e}"))
}

/// How far apart the two guitar takes are panned (-1..1 each side).
const GUITAR_SPREAD: f32 = 0.7;

pub(crate) fn add_into(t: &mut Stem, s: &Stem) {
    for (dst, src) in [(&mut t.l, &s.l), (&mut t.r, &s.r)] {
        if dst.len() < src.len() {
            dst.resize(src.len(), 0.0);
        }
        dst.iter_mut().zip(src).for_each(|(a, b)| *a += b);
    }
}

pub(crate) fn scale(st: &mut Stem, db: f32) {
    if db != 0.0 {
        let g = 10f32.powf(db / 20.0);
        st.l.iter_mut().chain(st.r.iter_mut()).for_each(|v| *v *= g);
    }
}

fn scale_all(m: &mut BTreeMap<String, Stem>, db: f32) {
    m.values_mut().for_each(|s| scale(s, db));
}

/// Folds a stem to mono and places it with a constant-power pan (-1 left .. 1 right).
pub(crate) fn pan(s: &Stem, p: f32) -> Stem {
    let a = (p.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    let (gl, gr) = (a.cos() * std::f32::consts::SQRT_2, a.sin() * std::f32::consts::SQRT_2);
    let m: Vec<f32> = s.l.iter().zip(&s.r).map(|(l, r)| 0.5 * (l + r)).collect();
    Stem { l: m.iter().map(|v| v * gl).collect(), r: m.iter().map(|v| v * gr).collect() }
}

/// Level trims so the dry instruments sit like a band before any block (dB),
/// on top of the mixer's default levels (`render::sources::default_gain_db`).
/// Set on a rock section (drums, bass, strummed guitar, held keys) so that with
/// no blocks the mix is within about 4 dB of pink noise per octave from 63 Hz
/// to 4 kHz, the 8 kHz octave about 5 dB under, and kick and bass level below
/// 120 Hz (`tests/balance.rs` holds it there). The dry guitar is the loudest
/// thing the instruments make and the cymbals the quietest, hence the spread.
pub fn trim_db(src: &str) -> f32 {
    match src {
        "kick" => 2.5,
        "snare" => -2.0,
        "hats" => 9.0,
        "toms" => -3.0,
        "overheads" => 7.0,
        "room" => -5.0,
        "bass" => -4.5,
        "guitar" => -10.0,
        "keys" => -7.0,
        "lead" => -5.0,
        _ => 0.0,
    }
}

pub struct SongRender {
    pub perf: Performance,
    /// One stem per source (`SOURCES` order), the whole song.
    pub loops: Arc<Loops>,
    pub audio: Stem,
    pub limiter_hits: u64,
    pub faults: Vec<String>,
    /// Where each source plays, in seconds.
    pub lanes: Vec<(String, Vec<(f64, f64)>)>,
    pub seconds_to_render: f64,
    /// The song's own tracks (v2): each one's loudness per section and peak, after its own fx, level and pan.
    /// Empty for a song without tracks.
    pub track_meters: Vec<crate::track_render::TrackMeter>,
    /// Each track's sound after its fx, level and pan, by track id (empty without tracks).
    /// Each bus something reached, measured like a track (peak, loudness per place); muted buses left out.
    pub bus_meters: Vec<crate::track_render::TrackMeter>,
    /// What the track renderer could not do (an unknown sound, a missing file), in plain words.
    pub track_notes: Vec<String>,
    /// How far each ducked track or bus is pushed down per place a section plays (deepest and average, in dB).
    pub track_ducks: Vec<crate::track_render::DuckMeter>,
}

/// `st` at exactly `frames` frames. A source that plays nothing gets fresh zeroed memory (the system hands it
/// out without touching it, so a silent source costs next to nothing until something writes to it).
pub(crate) fn full_length(mut st: Stem, frames: usize) -> Stem {
    if st.l.is_empty() && st.r.is_empty() {
        return Stem { l: vec![0.0; frames], r: vec![0.0; frames] };
    }
    st.l.resize(frames, 0.0);
    st.r.resize(frames, 0.0);
    st
}

/// Renders the performance to one stem per source, at `rate`.
pub fn stems(song: &Song, perf: &Performance, rate: u32) -> Result<Vec<Stem>> {
    let frames = (perf.total_s * rate as f64).ceil() as usize;
    let mut tracks: BTreeMap<String, Stem> = BTreeMap::new();
    let drums = std::thread::scope(|sc| -> Result<BTreeMap<String, Stem>> {
        let dh = if perf.drums.is_empty() {
            None
        } else {
            Some(sc.spawn(|| -> Result<BTreeMap<String, Stem>> {
                // Sections whose drums have their own level are rendered as their own group
                // and scaled; one group (and one straight pass) when every level is 0 dB.
                let mut dbs: Vec<f32> = perf.drum_db.clone();
                dbs.sort_by(|a, b| a.partial_cmp(b).unwrap());
                dbs.dedup();
                if dbs.len() <= 1 {
                    let mut m = kit()?.render_straight(&perf.drums, perf.total_s, rate, seed_for(song.seed, 0, "kit"))?;
                    scale_all(&mut m, dbs.first().copied().unwrap_or(0.0));
                    return Ok(m);
                }
                let mut out: BTreeMap<String, Stem> = BTreeMap::new();
                for db in dbs {
                    let hits: Vec<kit::TimedHit> = perf.drums.iter().zip(&perf.drum_db).filter(|(_, d)| **d == db).map(|(h, _)| *h).collect();
                    let mut m = kit()?.render_straight(&hits, perf.total_s, rate, seed_for(song.seed, 0, "kit"))?;
                    scale_all(&mut m, db);
                    for (k, v) in m {
                        match out.get_mut(&k) {
                            Some(t) => add_into(t, &v),
                            None => {
                                out.insert(k, v);
                            }
                        }
                    }
                }
                Ok(out)
            }))
        };
        let mut hs = Vec::new();
        for (voice, (iname, notes)) in &perf.notes {
            hs.push((voice.clone(), sc.spawn(move || -> Result<Stem> {
                let i = inst::load(iname)?;
                let seed = seed_for(song.seed, 0, voice);
                if voice.starts_with("guitar") && matches!(i.name(), "guitar" | "acoustic-guitar") {
                    // Rock rhythm guitar is tracked twice and panned apart: two takes of the
                    // same part, each with its own small timing and touch differences.
                    let a = i.render(notes, rate, perf.total_s, seed);
                    let b = i.render(notes, rate, perf.total_s, seed ^ 0x9e37_79b9_7f4a_7c15);
                    let mut st = pan(&a, -GUITAR_SPREAD);
                    add_into(&mut st, &pan(&b, GUITAR_SPREAD));
                    st.l.iter_mut().chain(st.r.iter_mut()).for_each(|v| *v *= std::f32::consts::FRAC_1_SQRT_2);
                    return Ok(st);
                }
                Ok(i.render(notes, rate, perf.total_s, seed))
            })));
        }
        for (voice, h) in hs {
            let mut st = h.join().map_err(|_| anyhow::anyhow!("the {voice} render panicked"))??;
            scale(&mut st, voice_db(&voice));
            let lane = lane_of(&voice).to_string();
            match tracks.get_mut(&lane) {
                Some(t) => add_into(t, &st),
                None => {
                    tracks.insert(lane, st);
                }
            }
        }
        match dh {
            Some(h) => h.join().map_err(|_| anyhow::anyhow!("the drum render panicked"))?,
            None => Ok(BTreeMap::new()),
        }
    })?;
    tracks.extend(drums);
    finish(song, perf, rate, frames, tracks, None)
}

/// What depends on the whole song, applied to the summed band: the trims, the takes
/// (rendered here unless `takes` already holds them), the hi-hat pan, the length, the fade.
fn finish(song: &Song, perf: &Performance, rate: u32, frames: usize, mut tracks: BTreeMap<String, Stem>, takes: Option<BTreeMap<String, Stem>>) -> Result<Vec<Stem>> {
    // The trims balance what the band plays; recorded takes keep their own level.
    for (src, st) in tracks.iter_mut() {
        scale(st, trim_db(src));
    }
    match takes {
        None => crate::takes::render_into(&mut tracks, &perf.takes, rate, frames)?,
        Some(t) => {
            for (lane, st) in t {
                add_into(tracks.entry(lane).or_default(), &st);
            }
        }
    }
    // The hi-hat sits to the drummer's left of centre, as an engineer would pan it.
    if let Some(h) = tracks.get_mut("hats") {
        *h = pan(h, -0.3);
    }
    let mut out = Vec::new();
    for s in SOURCES {
        match tracks.remove(s) {
            Some(st) => out.push(full_length(st, frames)),
            // A song with its own tracks leaves a band part that plays nothing empty (the mixer skips it), so
            // the band costs no memory there; a song without tracks keeps every part full length as before.
            None if !song.tracks.is_empty() => out.push(Stem::default()),
            None => out.push(full_length(Stem::default(), frames)),
        }
    }
    if song.ending == "fade" {
        let r = rate as f64;
        let fade_s = 8f64.min(perf.end_s * 0.3);
        let a = ((perf.end_s - fade_s) * r) as usize;
        let b = (perf.end_s * r) as usize;
        for st in &mut out {
            for ch in [&mut st.l, &mut st.r] {
                for (i, v) in ch.iter_mut().enumerate().skip(a) {
                    let g = if i >= b { 0.0 } else { (1.0 - (i - a) as f32 / (b - a) as f32).powi(2) };
                    *v *= g;
                }
            }
        }
    }
    Ok(out)
}

/// How long a piece goes on after its last hit or note ends, so that it rings out
/// (seconds), measured by `examples/rerender.rs --tails`. Drums: the longest sample in
/// the kit (the ride, key 51, rings 12.1 s), so that no hit is cut short. Notes: the
/// longest release of any instrument is under half a second.
pub const DRUM_TAIL_S: f64 = 12.5;
pub const NOTE_TAIL_S: f64 = 1.5;
/// Drum pieces other than the hi-hat cover this many seconds each.
pub const DRUM_CHUNK_S: f64 = 1.0;
/// The hi-hat's keys (closed, pedal, half, open, edge, tight): they stop each other.
const HAT_KEYS: [u8; 6] = [26, 39, 42, 44, 46, 49];

/// Pieces rendered in one place in the order, made relative to its start.
#[derive(Clone)]
enum Job {
    /// Drum hits and the level of each hit's part.
    Drums(Vec<(kit::TimedHit, f32)>),
    /// The notes of one voice (lane, instrument, level).
    Voice { voice: String, inst: String, notes: Vec<inst::Note> },
    /// One recorded take, starting at 0.
    Take(crate::takes::PlacedTake),
}

/// A piece to render: where it starts in the song, and its parts (name -> offset from the
/// start in seconds, job).
struct Spec {
    origin: f64,
    parts: BTreeMap<String, (f64, Job)>,
}

struct Piece {
    stems: Arc<Vec<(String, Stem)>>,
    bytes: usize,
    used: u64,
}

/// Rendered pieces of songs (one section's drums, one voice's notes in one place in the
/// order, one take), kept in memory so that a song change only renders what it changed.
/// See `stems_cached` and `docs/fast-rerender.md`.
pub struct StemCache {
    pieces: std::collections::HashMap<u64, Piece>,
    tick: u64,
    bytes: usize,
    /// Most bytes of audio kept; the least recently used pieces go first. About 1 GB.
    pub cap_bytes: usize,
    /// Pieces rendered, and pieces found already rendered, since the cache was made.
    pub renders: usize,
    pub hits: usize,
    /// The pieces the last call rendered: (position in the order, or the order's length for
    /// the ending; what: "drums", the voice, or "take <id>").
    pub last_rendered: Vec<(usize, String)>,
    /// Pieces found on disk (in the project's `cache/stems`) since the cache was made.
    pub from_disk: usize,
    /// Pieces still being written to disk.
    writing: Vec<std::thread::JoinHandle<()>>,
}

impl Default for StemCache {
    fn default() -> Self {
        StemCache { pieces: Default::default(), tick: 0, bytes: 0, cap_bytes: 1 << 30, renders: 0, hits: 0, last_rendered: vec![], from_disk: 0, writing: vec![] }
    }
}

impl StemCache {
    /// Bytes of audio held.
    pub fn bytes(&self) -> usize {
        self.bytes
    }
    pub fn len(&self) -> usize {
        self.pieces.len()
    }
    pub fn is_empty(&self) -> bool {
        self.pieces.is_empty()
    }
    /// Waits until the pieces rendered so far are on disk.
    pub fn flush(&mut self) {
        for h in self.writing.drain(..) {
            let _ = h.join();
        }
    }
    pub fn clear(&mut self) {
        self.pieces.clear();
        self.bytes = 0;
    }
    fn evict(&mut self) {
        while self.bytes > self.cap_bytes && !self.pieces.is_empty() {
            let (&k, _) = self.pieces.iter().min_by_key(|(_, p)| p.used).unwrap();
            let p = self.pieces.remove(&k).unwrap();
            self.bytes -= p.bytes;
        }
    }
}

/// A time made relative to a piece's start, rounded to a tenth of a microsecond so that
/// the same part played at another place in the song comes out exactly the same.
fn rel(t: f64, origin: f64) -> i64 {
    ((t - origin) * 1e7).round() as i64
}

pub(crate) fn instrument(name: &str) -> Result<Arc<dyn inst::Instrument>> {
    static INSTS: OnceLock<std::sync::Mutex<BTreeMap<String, Arc<dyn inst::Instrument>>>> = OnceLock::new();
    let m = INSTS.get_or_init(Default::default);
    // A project instrument ("custom:<id>") is keyed by its project and version too.
    let key = inst::cache_key(name);
    if let Some(i) = m.lock().unwrap().get(&key) {
        return Ok(i.clone());
    }
    let i: Arc<dyn inst::Instrument> = Arc::from(inst::load(name)?);
    m.lock().unwrap().insert(key, i.clone());
    Ok(i)
}

/// Drops the near-silent end of a stem (under -140 dB of full scale).
pub(crate) fn trim_tail(st: &mut Stem) {
    let n = st.l.iter().zip(&st.r).rposition(|(l, r)| l.abs() > 1e-7 || r.abs() > 1e-7).map(|i| i + 1).unwrap_or(0);
    st.l.truncate(n);
    st.r.truncate(n);
    st.l.shrink_to_fit();
    st.r.shrink_to_fit();
}

fn render_job(job: &Job, len_s: f64, seed: u64, rate: u32) -> Result<Vec<(String, Stem)>> {
    let mut out: Vec<(String, Stem)> = match job {
        Job::Drums(hits) => {
            let mut dbs: Vec<f32> = hits.iter().map(|h| h.1).collect();
            dbs.sort_by(|a, b| a.partial_cmp(b).unwrap());
            dbs.dedup();
            let mut out: BTreeMap<String, Stem> = BTreeMap::new();
            for db in dbs {
                let hs: Vec<kit::TimedHit> = hits.iter().filter(|h| h.1 == db).map(|h| h.0).collect();
                // Each stem ends where it falls silent: most of a part's tail is not filled.
                let mut m = kit()?.render_straight_short(&hs, len_s, rate, seed)?;
                scale_all(&mut m, db);
                for (k, v) in m {
                    add_into(out.entry(k).or_default(), &v);
                }
            }
            out.into_iter().collect()
        }
        Job::Voice { voice, inst, notes } => {
            let i = instrument(inst)?;
            let mut st = if voice.starts_with("guitar") && matches!(i.name(), "guitar" | "acoustic-guitar") {
                // Rock rhythm guitar is tracked twice and panned apart (as in `stems`).
                let a = i.render(notes, rate, len_s, seed);
                let b = i.render(notes, rate, len_s, seed ^ 0x9e37_79b9_7f4a_7c15);
                let mut st = pan(&a, -GUITAR_SPREAD);
                add_into(&mut st, &pan(&b, GUITAR_SPREAD));
                st.l.iter_mut().chain(st.r.iter_mut()).for_each(|v| *v *= std::f32::consts::FRAC_1_SQRT_2);
                st
            } else {
                i.render(notes, rate, len_s, seed)
            };
            scale(&mut st, voice_db(voice));
            vec![(lane_of(voice).to_string(), st)]
        }
        Job::Take(t) => {
            let mut m = BTreeMap::new();
            crate::takes::render_into(&mut m, std::slice::from_ref(t), rate, (t.dur_s * rate as f64).ceil() as usize + 1)?;
            m.into_iter().collect()
        }
    };
    for (_, st) in &mut out {
        trim_tail(st);
    }
    Ok(out)
}

/// Renders the performance like `stems` (the same stems, the same length), but piece by
/// piece: each place in the order renders its drums, each voice's notes and each take on
/// its own, and a piece already in `cache` (the same events, instruments, levels and seed)
/// is reused. Identical places in the order (a chorus played the same three times) share
/// one piece. The trims, the hi-hat pan and the fade are applied to the assembled song.
pub fn stems_cached(song: &Song, perf: &Performance, rate: u32, cache: &mut StemCache) -> Result<Vec<Stem>> {
    stems_cached_in(song, perf, rate, cache, None)
}

/// `stems_cached`, also keeping rendered pieces on disk in the project folder `project`
/// (`cache/stems`, see `stem_disk`), so that the song is ready at once when opened again.
/// Pieces are read from disk before any is rendered; new ones are written on a thread of
/// their own after the call returns. Takes are not kept (they are read from their files).
pub fn stems_cached_in(song: &Song, perf: &Performance, rate: u32, cache: &mut StemCache, project: Option<&std::path::Path>) -> Result<Vec<Stem>> {
    use std::hash::{Hash, Hasher};
    let t0 = std::time::Instant::now();
    let frames = (perf.total_s * rate as f64).ceil() as usize;
    let n = perf.placed.len();
    // Piece origins: each place in the order, then the ending (whatever starts at or after the last bar).
    let origin = |i: usize| if i < n { perf.placed[i].start_s } else { perf.end_s };
    let place_of = |t: f64| if t >= perf.end_s { n } else { perf.placed.partition_point(|p| p.start_s <= t).saturating_sub(1) };

    // Split the performance into pieces, (place, what) -> its start and its parts.
    // A piece is what is kept; its parts are rendered separately, on every core.
    let mut split: BTreeMap<(usize, String), Spec> = BTreeMap::new();
    // A place whose cymbals are choked (keys 60-66 stop a ringing cymbal) keeps its cymbals together.
    let mut choked = std::collections::BTreeSet::new();
    let place_of_hit = |k: usize, t: f64| perf.drum_beats.get(k).map(|b| b.0).filter(|i| *i < n && t < perf.end_s).unwrap_or_else(|| place_of(t));
    for (k, h) in perf.drums.iter().enumerate() {
        if (60..=66).contains(&h.key) {
            choked.insert(place_of_hit(k, h.time_s));
        }
    }
    for (k, (h, db)) in perf.drums.iter().zip(&perf.drum_db).enumerate() {
        let i = place_of_hit(k, h.time_s);
        let o = origin(i);
        // The hi-hat (its keys stop each other) is one part; the rest of the kit is cut in
        // short parts, so that one place's drums render on every core.
        let (part, off) = if HAT_KEYS.contains(&h.key) {
            ("hats".to_string(), 0.0)
        } else if choked.contains(&i) && (50..=66).contains(&h.key) {
            ("cymbals".to_string(), 0.0)
        } else {
            let c = ((h.time_s - o) / DRUM_CHUNK_S).floor().max(0.0);
            (format!("{c}"), c * DRUM_CHUNK_S)
        };
        let mut h = *h;
        h.time_s = rel(h.time_s, o + off) as f64 / 1e7;
        let spec = split.entry((i, "drums".into())).or_insert_with(|| Spec { origin: o, parts: BTreeMap::new() });
        match &mut spec.parts.entry(part).or_insert_with(|| (off, Job::Drums(vec![]))).1 {
            Job::Drums(v) => v.push((h, *db)),
            _ => unreachable!(),
        }
    }
    for (voice, (iname, notes)) in &perf.notes {
        for nt in notes {
            let i = place_of(nt.start_s);
            let mut nt = *nt;
            nt.start_s = rel(nt.start_s, origin(i)) as f64 / 1e7;
            let spec = split.entry((i, voice.clone())).or_insert_with(|| Spec { origin: origin(i), parts: BTreeMap::new() });
            match &mut spec.parts.entry(String::new()).or_insert_with(|| (0.0, Job::Voice { voice: voice.clone(), inst: iname.clone(), notes: vec![] })).1 {
                Job::Voice { notes, .. } => notes.push(nt),
                _ => unreachable!(),
            }
        }
    }
    for t in &perf.takes {
        let i = place_of(t.start_s);
        let mut t = t.clone();
        let o = t.start_s;
        t.start_s = 0.0;
        split.insert((i, format!("take {}", t.id)), Spec { origin: o, parts: [(String::new(), (0.0, Job::Take(t)))].into_iter().collect() });
    }

    // Key each part by what changes its sound (the key is also its seed), and each piece by its parts.
    struct Ref {
        key: u64,
        at: usize,
        take: bool,
    }
    struct Todo {
        key: u64,
        place: usize,
        what: String,
        frames: usize,
        /// (offset in frames, job, seconds to render, seed)
        parts: Vec<(usize, Job, f64, u64)>,
    }
    let mut refs: Vec<Ref> = Vec::new();
    let mut todo: Vec<Todo> = Vec::new();
    for ((i, what), spec) in split {
        let mut piece = std::collections::hash_map::DefaultHasher::new();
        let mut parts = Vec::new();
        let mut piece_frames = 0;
        for (name, (off, job)) in spec.parts {
            let mut hs = std::collections::hash_map::DefaultHasher::new();
            song.seed.hash(&mut hs);
            rate.hash(&mut hs);
            let mut end: f64 = 0.0;
            match &job {
                Job::Drums(v) => {
                    "drums".hash(&mut hs);
                    for (h, db) in v {
                        (h.time_s.to_bits(), h.key, h.vel, db.to_bits()).hash(&mut hs);
                        end = end.max(h.time_s);
                    }
                }
                Job::Voice { voice, inst, notes } => {
                    // The lane decides the doubled guitar, the level comes with the voice.
                    (lane_of(voice), voice_db(voice).to_bits(), inst::cache_key(inst)).hash(&mut hs);
                    for nt in notes {
                        (nt.start_s.to_bits(), nt.dur_s.to_bits(), nt.key, nt.vel).hash(&mut hs);
                        end = end.max(nt.start_s + nt.dur_s);
                    }
                }
                Job::Take(t) => {
                    let meta = std::fs::metadata(&t.path).ok();
                    ("take", &t.lane, &t.path, meta.as_ref().map(|m| m.len()), meta.and_then(|m| m.modified().ok())).hash(&mut hs);
                    (t.dur_s.to_bits(), t.src_start_s.to_bits(), t.loop_s.map(f64::to_bits), t.gain.to_bits(), t.stretch.to_bits(), t.semitones.to_bits()).hash(&mut hs);
                    end = t.dur_s;
                }
            }
            let seed = hs.finish();
            (&name, off.to_bits(), seed).hash(&mut piece);
            let len_s = match job {
                Job::Take(_) => 0.0,
                Job::Drums(_) => end + DRUM_TAIL_S,
                Job::Voice { .. } => end + NOTE_TAIL_S,
            };
            let at = (off * rate as f64).round() as usize;
            piece_frames = piece_frames.max(at + (len_s.max(end) * rate as f64).ceil() as usize + 2);
            parts.push((at, job, len_s, seed));
        }
        let key = piece.finish();
        let take = what.starts_with("take ");
        refs.push(Ref { key, at: (spec.origin * rate as f64).round() as usize, take });
        if cache.pieces.contains_key(&key) || todo.iter().any(|t| t.key == key) {
            cache.hits += 1;
        } else {
            todo.push(Todo { key, place: i, what, frames: piece_frames, parts });
        }
    }

    // Pieces kept on disk, read on every core.
    let disk = project.map(crate::stem_disk::dir);
    if let Some(dir) = &disk {
        // Earlier writes are not waited for: a piece is renamed into place only once whole.
        cache.writing.retain(|h| !h.is_finished());
        let found: Vec<std::sync::Mutex<Option<Vec<(String, Stem)>>>> = todo.iter().map(|_| Default::default()).collect();
        let next = std::sync::atomic::AtomicUsize::new(0);
        let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(todo.len());
        std::thread::scope(|sc| {
            for _ in 0..workers {
                sc.spawn(|| loop {
                    let j = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                    let Some(td) = todo.get(j) else { return };
                    if !td.what.starts_with("take ") {
                        *found[j].lock().unwrap() = crate::stem_disk::load(dir, td.key);
                    }
                });
            }
        });
        let mut left = Vec::new();
        for (td, f) in todo.into_iter().zip(found) {
            match f.into_inner().unwrap() {
                Some(st) => {
                    let bytes = st.iter().map(|(_, s)| (s.l.len() + s.r.len()) * 4).sum();
                    cache.bytes += bytes;
                    cache.from_disk += 1;
                    cache.pieces.insert(td.key, Piece { stems: Arc::new(st), bytes, used: 0 });
                }
                None => left.push(td),
            }
        }
        todo = left;
    }

    // Render the missing parts, the longest first, on every core, each added into its piece.
    let acc: Vec<std::sync::Mutex<BTreeMap<String, Stem>>> = todo.iter().map(|_| Default::default()).collect();
    let mut work: Vec<(usize, usize)> = todo.iter().enumerate().flat_map(|(t, td)| (0..td.parts.len()).map(move |p| (t, p))).collect();
    work.sort_by(|a, b| todo[b.0].parts[b.1].2.partial_cmp(&todo[a.0].parts[a.1].2).unwrap());
    let next = std::sync::atomic::AtomicUsize::new(0);
    let workers = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(work.len());
    std::thread::scope(|sc| -> Result<()> {
        let hs: Vec<_> = (0..workers)
            .map(|_| {
                sc.spawn(|| -> Result<()> {
                    loop {
                        let j = next.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                        let Some(&(t, p)) = work.get(j) else { return Ok(()) };
                        let td = &todo[t];
                        let (at, job, len_s, seed) = &td.parts[p];
                        let tp = std::time::Instant::now();
                        let st = render_job(job, *len_s, *seed, rate).with_context(|| format!("rendering the {}", td.what))?;
                        if std::env::var_os("SJ_TIMES").is_some() {
                            eprintln!("  part {} {} of {:.1} s: {:.3} s", td.place, td.what, len_s, tp.elapsed().as_secs_f64());
                        }
                        let mut a = acc[t].lock().unwrap();
                        for (src, s) in st {
                            let d = a.entry(src).or_insert_with(|| Stem { l: vec![0.0; td.frames], r: vec![0.0; td.frames] });
                            for (dst, s) in [(&mut d.l, &s.l), (&mut d.r, &s.r)] {
                                let m = s.len().min(td.frames.saturating_sub(*at));
                                dst[*at..*at + m].iter_mut().zip(&s[..m]).for_each(|(x, y)| *x += y);
                            }
                        }
                    }
                })
            })
            .collect();
        for h in hs {
            h.join().map_err(|_| anyhow::anyhow!("a piece render panicked"))??;
        }
        Ok(())
    })?;
    cache.last_rendered = todo.iter().map(|t| (t.place, t.what.clone())).collect();
    cache.renders += todo.len();
    for (td, a) in todo.iter().zip(acc) {
        let mut st: Vec<(String, Stem)> = a.into_inner().unwrap().into_iter().collect();
        for (_, s) in &mut st {
            trim_tail(s);
        }
        let bytes = st.iter().map(|(_, s)| (s.l.len() + s.r.len()) * 4).sum();
        cache.bytes += bytes;
        cache.pieces.insert(td.key, Piece { stems: Arc::new(st), bytes, used: 0 });
    }
    if let Some(dir) = disk {
        let new: Vec<(u64, Arc<Vec<(String, Stem)>>)> = todo.iter().filter(|t| !t.what.starts_with("take ")).map(|t| (t.key, cache.pieces[&t.key].stems.clone())).collect();
        if !new.is_empty() {
            cache.writing.push(std::thread::spawn(move || crate::stem_disk::store(&dir, &new, crate::stem_disk::CAP_BYTES)));
        }
    }
    let t_render = t0.elapsed().as_secs_f64();

    // Assemble: every piece added in at its place, clipped to the song's length, a source per core.
    cache.tick += 1;
    let mut by_src: BTreeMap<(bool, String), Vec<(usize, Arc<Vec<(String, Stem)>>, usize)>> = BTreeMap::new();
    for r in &refs {
        let p = cache.pieces.get_mut(&r.key).expect("rendered above");
        p.used = cache.tick;
        for (k, (src, _)) in p.stems.iter().enumerate() {
            by_src.entry((r.take, src.clone())).or_default().push((r.at, p.stems.clone(), k));
        }
    }
    let summed: Vec<((bool, String), Stem)> = std::thread::scope(|sc| {
        let hs: Vec<_> = by_src
            .into_iter()
            .map(|(k, v)| {
                sc.spawn(move || {
                    let mut t = Stem { l: vec![0.0; frames], r: vec![0.0; frames] };
                    for (at, p, i) in &v {
                        let st = &p[*i].1;
                        for (dst, s) in [(&mut t.l, &st.l), (&mut t.r, &st.r)] {
                            if *at < frames {
                                let m = s.len().min(frames - at);
                                dst[*at..*at + m].iter_mut().zip(&s[..m]).for_each(|(a, b)| *a += b);
                            }
                        }
                    }
                    (k, t)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().unwrap()).collect()
    });
    let mut band: BTreeMap<String, Stem> = BTreeMap::new();
    let mut takes: BTreeMap<String, Stem> = BTreeMap::new();
    for ((take, src), st) in summed {
        if take { takes.insert(src, st) } else { band.insert(src, st) };
    }
    cache.evict();
    let t_asm = t0.elapsed().as_secs_f64();
    let out = finish(song, perf, rate, frames, band, Some(takes));
    if std::env::var_os("SJ_TIMES").is_some() {
        eprintln!("stems_cached: split+render {t_render:.3} s, assemble {:.3} s, finish {:.3} s", t_asm - t_render, t0.elapsed().as_secs_f64() - t_asm);
    }
    out
}

fn lanes(perf: &Performance) -> Vec<(String, Vec<(f64, f64)>)> {
    let mut out = Vec::new();
    let merge = |mut v: Vec<(f64, f64)>| {
        v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let mut m: Vec<(f64, f64)> = Vec::new();
        for (a, b) in v {
            match m.last_mut() {
                Some(l) if a <= l.1 + 0.35 => l.1 = l.1.max(b),
                _ => m.push((a, b)),
            }
        }
        m
    };
    out.push(("drums".to_string(), merge(perf.drums.iter().map(|h| (h.time_s, h.time_s + 0.3)).collect())));
    for src in ["bass", "guitar", "keys", "lead", "voice"] {
        let v = perf.notes.iter().filter(|(k, _)| lane_of(k) == src).flat_map(|(_, (_, n))| n.iter().map(|n| (n.start_s, n.start_s + n.dur_s))).collect();
        let mut v: Vec<(f64, f64)> = v;
        v.extend(perf.takes.iter().filter(|t| t.lane == src).map(|t| (t.start_s, t.start_s + t.dur_s)));
        out.push((src.to_string(), merge(v)));
    }
    // Only what sounds: a lane with nothing in it is not drawn.
    out.retain(|(_, v)| !v.is_empty());
    out
}

/// Where a stem sounds, in seconds, joined across gaps under a third of a second.
fn sounding(st: &Stem, rate: u32) -> Vec<(f64, f64)> {
    let step = (rate / 20) as usize;
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (i, (l, r)) in st.l.chunks(step).zip(st.r.chunks(step)).enumerate() {
        if l.iter().chain(r).any(|v| v.abs() > 1e-3) {
            let (a, b) = ((i * step) as f64 / rate as f64, ((i + 1) * step) as f64 / rate as f64);
            match out.last_mut() {
                Some(x) if a <= x.1 + 0.35 => x.1 = b,
                _ => out.push((a, b)),
            }
        }
    }
    out
}

/// Renders the whole song (or the order it has) through the mixer setup.
pub fn render_song(song: &Song, setup: &Setup) -> Result<SongRender> {
    render_song_with(song, setup, None)
}

/// Adds the song's own tracks (mixed to stereo) as one extra stem after the sources; the mixer adds it to the
/// master. A song without tracks gets no extra stem, so it renders exactly as before.
/// For playing: each track is let go once it is in the mix (the `FreeMix` comes back without them).
pub fn add_tracks(song: &Song, perf: &Performance, stems: &mut Vec<Stem>, resolve: Option<crate::track_render::Resolve>) -> Result<Option<crate::track_render::FreeMix>> {
    add_tracks_keeping(song, perf, stems, resolve, false)
}

/// `add_tracks` for the window's player: the `FreeMix` also holds each track and bus straight to the master on its
/// own (`live`), to give the mixer (`Mix::set_free`) so mute, solo, level and pan are heard at once.
pub fn add_tracks_live(song: &Song, perf: &Performance, stems: &mut Vec<Stem>, resolve: Option<crate::track_render::Resolve>) -> Result<Option<crate::track_render::FreeMix>> {
    let Some(free) = crate::track_render::render_live(song, perf, render::RATE, resolve)? else { return Ok(None) };
    Ok(Some(put_free(free, perf, stems)))
}

fn add_tracks_keeping(song: &Song, perf: &Performance, stems: &mut Vec<Stem>, resolve: Option<crate::track_render::Resolve>, keep: bool) -> Result<Option<crate::track_render::FreeMix>> {
    let made = if keep { crate::track_render::render(song, perf, render::RATE, resolve)? } else { crate::track_render::render_mix(song, perf, render::RATE, resolve)? };
    let Some(free) = made else { return Ok(None) };
    Ok(Some(put_free(free, perf, stems)))
}

fn put_free(mut free: crate::track_render::FreeMix, perf: &Performance, stems: &mut Vec<Stem>) -> crate::track_render::FreeMix {
    let frames = (perf.total_s * render::RATE as f64).ceil() as usize;
    let mut st = std::mem::take(&mut free.stereo);
    st.l.resize(frames, 0.0);
    st.r.resize(frames, 0.0);
    stems.truncate(SOURCES.len());
    stems.push(st);
    free
}

/// `render_song`, with a way to find the blocks the tracks' fx name (None: tracks with fx fail with a note).
pub fn render_song_with(song: &Song, setup: &Setup, resolve: Option<crate::track_render::Resolve>) -> Result<SongRender> {
    render_song_each(song, setup, resolve, None, None)
}

/// `render_song_with` that also hands every track and bus to `each` / `each_bus` as it is made (to write stems or
/// keep one track). Tracks are measured as they are made and let go, so a long song with many tracks never has
/// all of them in memory at once.
pub fn render_song_each(song: &Song, setup: &Setup, resolve: Option<crate::track_render::Resolve>, each: Option<crate::track_render::Each>, each_bus: Option<crate::track_render::EachBus>) -> Result<SongRender> {
    let _turn = crate::guard::heavy(&format!("rendering '{}'", song.title));
    let t0 = std::time::Instant::now();
    let perf = perform(song)?;
    let lap = crate::track_render::Lap::new("render_song");
    // Not the cached band: a song without tracks must sound exactly as it did.
    let mut tracks = stems(song, &perf, render::RATE)?;
    lap.at("band");
    // Each track measured (and drawn as a lane) as it is made, then let go.
    let n = song.tracks.len();
    let measured: Mutex<Vec<Option<(crate::track_render::TrackMeter, Vec<(f64, f64)>)>>> = Mutex::new((0..n).map(|_| None).collect());
    let bus_measured: Mutex<Vec<Option<crate::track_render::TrackMeter>>> = Mutex::new((0..song.buses.len()).map(|_| None).collect());
    let perf_ref = &perf;
    let on_track = |t: &crate::tracks::Track, st: &Stem, w: &[(usize, usize)]| {
        let m = crate::track_render::meter(song, perf_ref, &t.id, st, w, render::RATE);
        let lane = if w.is_empty() { Vec::new() } else { sounding(st, render::RATE) };
        if let Some(i) = song.tracks.iter().position(|x| x.id == t.id) {
            measured.lock().unwrap()[i] = Some((m, lane));
        }
        if let Some(f) = each {
            f(t, st, w);
        }
    };
    let on_bus = |b: &crate::tracks::Bus, st: &Stem| {
        let m = crate::track_render::bus_meter(&b.name, st, perf_ref, render::RATE);
        if let Some(i) = song.buses.iter().position(|x| x.name == b.name) {
            bus_measured.lock().unwrap()[i] = Some(m);
        }
        if let Some(f) = each_bus {
            f(b, st);
        }
    };
    let free = match crate::track_render::render_each(song, &perf, render::RATE, resolve, Some(&on_track), Some(&on_bus))? {
        Some(f) => Some(put_free(f, &perf, &mut tracks)),
        None => None,
    };
    lap.at("tracks");
    let frames = (perf.total_s * render::RATE as f64).ceil() as usize;
    let first = &perf.placed[0];
    let beats: f64 = perf.placed.iter().map(|p| p.len_s * p.tempo / 60.0).sum();
    let loops = Arc::new(Loops { rate: render::RATE, frames, bpm: first.tempo, beats, tracks, about: format!("song '{}'", song.title) });
    let r = render::mix::render(&loops, setup, None, 1, true).context("the mixer failed")?;
    lap.at("mixer");
    let mut lanes = lanes(&perf);
    let (mut track_meters, mut track_notes, mut track_ducks) = (Vec::new(), Vec::new(), Vec::new());
    if let Some(f) = free {
        for (t, m) in song.tracks.iter().zip(measured.into_inner().unwrap()) {
            let Some((m, v)) = m else { continue };
            track_meters.push(m);
            if !v.is_empty() {
                lanes.push((if t.name.is_empty() { t.id.clone() } else { t.name.clone() }, v));
            }
        }
        track_notes = f.notes;
        track_ducks = f.ducks;
    }
    let bus_meters: Vec<crate::track_render::TrackMeter> = bus_measured.into_inner().unwrap().into_iter().flatten().collect();
    lap.at("meters");
    Ok(SongRender {
        lanes,
        track_meters,
        bus_meters,
        track_notes,
        track_ducks,
        perf,
        loops,
        audio: r.audio,
        limiter_hits: r.limiter_hits,
        faults: r.faults.iter().map(|(t, b, f)| format!("{t}/{b}: {f:?}")).collect(),
        seconds_to_render: t0.elapsed().as_secs_f64(),
    })
}

/// One section as a loop for building blocks: it plays twice in a row and the
/// second pass is kept, so the tails of the bar before ring into its start.
pub fn section_loops(song: &Song, id: &str) -> Result<Loops> {
    let dir = song.dir.clone();
    let project = move |b: &str| match &dir {
        Some(d) => crate::track_render::project_block(d, b),
        None => anyhow::bail!("the song is not in a project, so it has no block '{b}'"),
    };
    section_loops_with(song, id, Some(&project))
}

/// `section_loops` with the song's tracks running their blocks as `resolve` finds them.
pub fn section_loops_with(song: &Song, id: &str, resolve: Option<crate::track_render::Resolve>) -> Result<Loops> {
    let sec = song.section(id).with_context(|| format!("no section '{id}' in the song"))?;
    let mut s = song.clone();
    s.order = vec![id.to_string(), id.to_string()];
    s.ending = "stop".into();
    for x in &mut s.sections {
        if let Some(d) = &mut x.drums {
            // No crash on the loop's downbeat: it is the same section going round.
            d.crash = false;
        }
    }
    let perf = perform(&s)?;
    let mut tracks = stems(&s, &perf, render::RATE)?;
    // The song's own tracks play in the loop too, through their blocks; when a block cannot be loaded they play
    // without blocks rather than not at all.
    if add_tracks(&s, &perf, &mut tracks, resolve).is_err() {
        tracks.truncate(SOURCES.len());
        let mut bare = s.clone();
        bare.tracks.iter_mut().for_each(|t| t.fx.clear());
        bare.buses.iter_mut().for_each(|b| b.fx.clear());
        if add_tracks(&bare, &perf, &mut tracks, None).is_err() {
            tracks.truncate(SOURCES.len());
        }
    }
    let p: &Placed = &perf.placed[1];
    let a = (p.start_s * render::RATE as f64).round() as usize;
    let n = (p.len_s * render::RATE as f64).round() as usize;
    let tracks: Vec<Stem> = tracks
        .into_iter()
        .map(|t| {
            let take = |x: &Vec<f32>| -> Vec<f32> { (0..n).map(|i| x.get(a + i).copied().unwrap_or(0.0)).collect() };
            Stem { l: take(&t.l), r: take(&t.r) }
        })
        .collect();
    let _ = DRUM_BUSES;
    Ok(Loops {
        rate: render::RATE,
        frames: n,
        bpm: sec.tempo,
        beats: sec.ticks() as f64 / crate::model::TPQ as f64,
        tracks,
        about: format!("section '{id}' of song '{}' ({} bars at {} bpm)", song.title, sec.bars, sec.tempo),
    })
}

/// Each band source as heard (after its blocks and its mixer level, before the master), for measuring.
/// Without memory to spare for 11 more copies of the song: a source without blocks is read from the render itself
/// (its level is a dB offset), a silent or muted one is nothing, and only a source with blocks is rendered through
/// them, one at a time.
pub struct Heard<'a> {
    loops: &'a Loops,
    parts: Vec<HeardPart>,
}

enum HeardPart {
    Silent,
    /// The render's own stem of this source, `gain_db` louder.
    Same(f32),
    Own(Stem),
}

impl Heard<'_> {
    pub fn len(&self) -> usize {
        self.parts.len()
    }
    pub fn is_empty(&self) -> bool {
        self.parts.is_empty()
    }
    /// The loudness (LUFS) of source `i` between frames `a0` and `a1`; -120 where it is silent.
    pub fn lufs_in(&self, i: usize, rate: u32, a0: usize, a1: usize) -> f64 {
        let (st, off) = match &self.parts[i] {
            HeardPart::Silent => return -120.0,
            HeardPart::Same(g) => (&self.loops.tracks[i], *g as f64),
            HeardPart::Own(st) => (st, 0.0),
        };
        let a1 = a1.min(st.l.len());
        if a1 <= a0 {
            return -120.0;
        }
        let l = crate::balance::lufs_of(st, rate, a0, a1) as f64;
        if l.is_finite() { l + off } else { -120.0 }
    }
    /// Source `i` as heard (a copy only when its level is not 0 dB).
    pub fn stem(&self, i: usize) -> std::borrow::Cow<'_, Stem> {
        match &self.parts[i] {
            HeardPart::Silent => std::borrow::Cow::Owned(Stem::default()),
            HeardPart::Same(g) if *g == 0.0 => std::borrow::Cow::Borrowed(&self.loops.tracks[i]),
            HeardPart::Same(g) => {
                let mut st = self.loops.tracks[i].clone();
                scale(&mut st, *g);
                std::borrow::Cow::Owned(st)
            }
            HeardPart::Own(st) => std::borrow::Cow::Borrowed(st),
        }
    }
}

pub fn heard<'a>(loops: &'a Arc<Loops>, setup: &Setup) -> Result<Heard<'a>> {
    let mut parts = Vec::with_capacity(SOURCES.len());
    for (i, src) in SOURCES.iter().enumerate() {
        let muted = setup.mute.contains(*src) || (DRUM_BUSES.contains(src) && setup.mute.contains("drums")) || setup.solo.as_deref().is_some_and(|s| s != *src && !(s == "drums" && DRUM_BUSES.contains(src)));
        let silent = loops.tracks.get(i).is_none_or(|t| !t.l.iter().chain(&t.r).any(|v| *v != 0.0));
        parts.push(if muted || silent {
            HeardPart::Silent
        } else {
            match setup.chains.get(*src).filter(|c| !c.is_empty()) {
                Some(chain) => {
                    let one = Setup { chains: [(src.to_string(), chain.clone())].into_iter().collect(), gains_db: setup.gains_db.clone(), mute: Default::default(), solo: None };
                    HeardPart::Own(render::mix::render(loops, &one, Some(src), 1, false)?.audio)
                }
                None => HeardPart::Same(setup.gain_db(src)),
            }
        });
    }
    Ok(Heard { loops, parts })
}
