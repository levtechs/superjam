//! `measure_tracks`: the song's own tracks rendered in memory (no WAV written) and measured one by one in every
//! section: loudness, peak, crest, width and six bands, then the places where two tracks fight for the same band.

use crate::ctx::Ctx;
use crate::tools::{Out, ToolDef};
use anyhow::{Result, anyhow, bail};
use render::measure::{lufs, mid, rms, spectrum};
use serde_json::{Value, json};
use song::tracks::Track;
use song::{Song, store};
use std::collections::BTreeSet;

pub const BANDS: [(&str, f32, f32); 6] = [("sub", 20.0, 60.0), ("low", 60.0, 250.0), ("low-mid", 250.0, 1000.0), ("mid", 1000.0, 4000.0), ("high", 4000.0, 10000.0), ("air", 10000.0, 20000.0)];

/// A band carries this much of a track's own sound before the track counts as loud there.
const SHARE: f32 = 0.2;
/// Two tracks are both loud in a band when the quieter one is within this of the louder one there.
const NEAR_DB: f32 = 6.0;

pub fn defs() -> Vec<ToolDef> {
    vec![ToolDef {
        name: "measure_tracks",
        description: "Renders the song's own tracks in memory (no file) and measures each track in each section: loudness (LUFS over the section), peak, crest (peak over average, dB), width (0 mono, 1 wide) and six bands (sub <60 Hz, low 60-250, low-mid 250-1k, mid 1-4k, high 4-10k, air >10k) in dB against the track's own mean band. Then lists clashes: two tracks loud in the same band in the same section, with the usual fix. Short by default (detail: true for every number); by: \"bar\" gives loudness per bar, bands: \"low\" the low end in 1/3 octaves with who fills what. Measures the first time each section plays; naming sections or tracks renders less. Use it instead of your own analysis scripts.",
        schema: json!({"type": "object", "properties": {
            "section": {"description": "A section id or a list of them; all when left out."},
            "tracks": {"type": "array", "items": {"type": "string"}, "description": "Track names; all when left out."},
            "by": {"type": "string", "enum": ["bar"], "description": "\"bar\": loudness of every bar of each track (LUFS), a table per section, with all of them together and their low end (under 120 Hz) per bar."},
            "bands": {"type": "string", "enum": ["low"], "description": "\"low\": the low end in 1/3 octaves (25-250 Hz) per track and all together, and where two tracks both fill a band (kick against sub)."},
            "detail": {"type": "boolean", "description": "Peak, crest, width and six bands for every track, and every clash. Left out: one line a section."},
            "as": {"type": "string", "description": "Your short name."}
        }}),
    }]
}

pub fn has(name: &str) -> bool {
    name == "measure_tracks"
}

fn names(v: Option<&Value>) -> Option<BTreeSet<String>> {
    match v? {
        Value::String(s) if !s.is_empty() => Some([s.clone()].into()),
        Value::Array(a) if !a.is_empty() => Some(a.iter().filter_map(|x| x.as_str().map(String::from)).collect()),
        _ => None,
    }
}

/// One track in one section.
#[derive(Clone, Debug)]
pub struct Meter {
    pub track: String,
    pub lufs: f32,
    pub peak_db: f32,
    pub crest_db: f32,
    pub width: f32,
    /// Each band against the mean of the six, dB.
    pub bands: [f32; 6],
    /// Each band's share of the track's sound (0-1).
    pub share: [f32; 6],
    /// Each band's own level, dB full scale, to compare tracks.
    pub level: [f32; 6],
}

fn pdb(p: f32) -> f32 {
    if p > 1e-12 { 10.0 * p.log10() } else { -120.0 }
}

fn measure(l: &[f32], r: &[f32], rate: u32, track: &str) -> Option<Meter> {
    let st = kit::Stem { l: l.to_vec(), r: r.to_vec() };
    let pk = l.iter().chain(r).fold(0f32, |m, v| m.max(v.abs()));
    if pk < 1e-5 {
        return None;
    }
    // Loudness over the whole section: gated loudness scaled by how much of it sounds (as render_song reads it).
    let win = (rate / 10) as usize;
    let all = l.len().div_ceil(win).max(1);
    let on = l.chunks(win).zip(r.chunks(win)).filter(|(a, b)| a.iter().chain(*b).map(|v| v * v).sum::<f32>() / (2 * a.len()) as f32 > 1e-6).count();
    let loud = if on == 0 { -70.0 } else { (lufs(&st, rate) + 10.0 * (on as f32 / all as f32).log10()).max(-70.0) };
    let avg = (0.5 * (rms(l).powi(2) + rms(r).powi(2))).sqrt();
    let m = mid(&st);
    let side: Vec<f32> = l.iter().zip(r).map(|(a, b)| 0.5 * (a - b)).collect();
    let (pm, ps) = (rms(&m).powi(2), rms(&side).powi(2));
    let sp = spectrum(&m, rate);
    let p: Vec<f32> = BANDS.iter().map(|(_, lo, hi)| sp.band(*lo, hi.min(rate as f32 * 0.49))).collect();
    let total: f32 = p.iter().sum::<f32>().max(1e-18);
    let mean = total / 6.0;
    let mut out = Meter { track: track.to_string(), lufs: loud, peak_db: 20.0 * pk.log10(), crest_db: 20.0 * (pk / avg.max(1e-9)).log10(), width: if pm + ps > 0.0 { 2.0 * ps / (pm + ps) } else { 0.0 }, bands: [0.0; 6], share: [0.0; 6], level: [0.0; 6] };
    // The spectrum's power is per sample of the mid signal; scaled to the section's loudness so tracks compare.
    let scale = 10f32.powf(loud / 10.0) / total;
    for i in 0..6 {
        out.bands[i] = pdb(p[i]) - pdb(mean);
        out.share[i] = p[i] / total;
        out.level[i] = pdb(p[i] * scale);
    }
    Some(out)
}

#[derive(Clone, Debug)]
pub struct Clash {
    pub section: String,
    /// The bands they share, low to high.
    pub bands: Vec<&'static str>,
    pub a: String,
    pub b: String,
    pub fix: String,
}

fn is_kick(t: &Track) -> bool {
    let n = t.name.to_lowercase();
    n.contains("kick") || n.contains("bd") || (t.role == "drums" && n.contains("drum"))
}

fn is_bass(t: &Track) -> bool {
    let n = t.name.to_lowercase();
    t.role == "bass" || n.contains("bass") || n.contains("sub") || n.contains("808") || n.contains("reese") || n.contains("wobble")
}

fn ducks(t: &Track, by: &Track) -> bool {
    t.duck.as_ref().is_some_and(|d| d.by == by.name || d.by == by.id)
}

/// The usual fix for two tracks loud in one band. `x` is the one the band matters less to.
fn fix(band: usize, x: &Track, y: &Track) -> String {
    let (kick, bass) = if is_kick(y) && is_bass(x) {
        (Some(y), Some(x))
    } else if is_kick(x) && is_bass(y) {
        (Some(x), Some(y))
    } else {
        (None, None)
    };
    match band {
        0 | 1 => match (kick, bass) {
            (Some(k), Some(b)) if ducks(b, k) => format!("{} already ducks under {}: duck it deeper, or cut the lowest end of one of them", b.name, k.name),
            (Some(k), Some(b)) => format!("duck {} under {} (set_track duck), or cut the lowest end of one of them", b.name, k.name),
            _ if ducks(x, y) => format!("{} already ducks under {}: cut low on {}, or duck it deeper", x.name, y.name, x.name),
            _ => format!("cut low on {} (a filter block), or move it an octave up, or duck it under {}", x.name, y.name),
        },
        2 => format!("cut a little low-mid on {}, or move it an octave up so they don't stack", x.name),
        3 => format!("pan {} and {} apart, or move {} an octave, or give them turns", x.name, y.name, x.name),
        _ => format!("pan {} and {} apart, or take some top off {}", x.name, y.name, x.name),
    }
}

/// Pairs of tracks both loud in the same band of one section.
pub fn clashes(song: &Song, section: &str, ms: &[Meter]) -> Vec<Clash> {
    let mut out = vec![];
    let tr = |n: &str| song.tracks.iter().find(|t| t.name == n);
    for (bi, (band, _, _)) in BANDS.iter().enumerate() {
        let loud: Vec<&Meter> = ms.iter().filter(|m| m.share[bi] >= SHARE && m.lufs > -50.0).collect();
        for i in 0..loud.len() {
            for j in i + 1..loud.len() {
                let (p, q) = (loud[i], loud[j]);
                if (p.level[bi] - q.level[bi]).abs() > NEAR_DB {
                    continue;
                }
                let (Some(tp), Some(tq)) = (tr(&p.track), tr(&q.track)) else { continue };
                // The fix goes to the track that is neither the kick nor the bass, else to the one the band
                // matters less to (the smaller share of its sound there).
                let main = |t: &Track| is_kick(t) || is_bass(t);
                let (x, y) = if main(tp) != main(tq) {
                    if main(tp) { (tq, tp) } else { (tp, tq) }
                } else if p.share[bi] < q.share[bi] {
                    (tp, tq)
                } else {
                    (tq, tp)
                };
                // One line per pair: the lowest band they share names the fix.
                match out.iter_mut().find(|c: &&mut Clash| c.a == p.track && c.b == q.track) {
                    Some(c) => c.bands.push(band),
                    None => out.push(Clash { section: section.to_string(), bands: vec![band], a: p.track.clone(), b: q.track.clone(), fix: fix(bi, x, y) }),
                }
            }
        }
    }
    out
}

/// One track's numbers for each measured section, made while the track is in memory.
#[derive(Default)]
struct Per {
    bars: Vec<Vec<f32>>,
    lows: Vec<[f32; 11]>,
    meters: Vec<Option<Meter>>,
}

fn r1(x: f32) -> f64 {
    (x as f64 * 10.0).round() / 10.0
}

/// Runs `f` over `0..n` on every core, results in order.
fn par<T: Send + Clone, F: Fn(usize) -> T + Sync>(n: usize, empty: T, f: F) -> Vec<T> {
    let mut out = vec![empty; n];
    if n == 0 {
        return out;
    }
    let threads = std::thread::available_parallelism().map(|x| x.get()).unwrap_or(4).min(n);
    let size = n.div_ceil(threads);
    std::thread::scope(|sc| {
        for (ci, chunk) in out.chunks_mut(size).enumerate() {
            let f = &f;
            sc.spawn(move || {
                for (k, slot) in chunk.iter_mut().enumerate() {
                    *slot = f(ci * size + k);
                }
            });
        }
    });
    out
}

/// The 1/3-octave bands of the low end, by their middle (Hz).
pub const LOW: [f32; 11] = [25.0, 31.5, 40.0, 50.0, 63.0, 80.0, 100.0, 125.0, 160.0, 200.0, 250.0];
/// A track fills a low band when it carries at least this share of what all the tracks put there.
const FILL: f32 = 0.25;
/// A low band matters when the song has this much in it, against its loudest low band in that section (dB).
const MATTERS_DB: f32 = 15.0;

fn hz(x: f32) -> String {
    if x.fract() == 0.0 { format!("{x:.0}") } else { format!("{x:.1}") }
}

/// Power in each low band (one sixth of an octave either side of its middle), of the mid of `l`/`r`.
fn low_bands(l: &[f32], r: &[f32], rate: u32) -> [f32; 11] {
    let m: Vec<f32> = l.iter().zip(r).map(|(a, b)| 0.5 * (a + b)).collect();
    let sp = spectrum(&m, rate);
    let k = 2f32.powf(1.0 / 6.0);
    LOW.map(|c| sp.band(c / k, c * k))
}

/// The ITU K-weighting filter (two biquads), so loudness per bar is in LUFS like the rest.
struct KWeight {
    b: [[f64; 3]; 2],
    a: [[f64; 3]; 2],
}

impl KWeight {
    fn new(rate: u32) -> Self {
        let fs = rate as f64;
        let (f0, g, q) = (1681.974450955533, 3.999843853973347, 0.7071752369554196);
        let k = (std::f64::consts::PI * f0 / fs).tan();
        let vh = 10f64.powf(g / 20.0);
        let vb = vh.powf(0.4996667741545416);
        let a0 = 1.0 + k / q + k * k;
        let shelf_b = [(vh + vb * k / q + k * k) / a0, 2.0 * (k * k - vh) / a0, (vh - vb * k / q + k * k) / a0];
        let shelf_a = [1.0, 2.0 * (k * k - 1.0) / a0, (1.0 - k / q + k * k) / a0];
        let (f0, q) = (38.13547087602444, 0.5003270373238773);
        let k = (std::f64::consts::PI * f0 / fs).tan();
        let d = 1.0 + k / q + k * k;
        KWeight { b: [shelf_b, [1.0, -2.0, 1.0]], a: [shelf_a, [1.0, 2.0 * (k * k - 1.0) / d, (1.0 - k / q + k * k) / d]] }
    }

    /// Sum of squares of the weighted signal in each window of `win` samples.
    fn energy(&self, x: &[f32], win: &[(usize, usize)]) -> Vec<f64> {
        let mut y = Vec::with_capacity(x.len());
        let mut s = [[0f64; 2]; 2];
        for &v in x {
            let mut u = v as f64;
            for st in 0..2 {
                let (b, a) = (&self.b[st], &self.a[st]);
                let out = b[0] * u + s[st][0];
                s[st][0] = b[1] * u - a[1] * out + s[st][1];
                s[st][1] = b[2] * u - a[2] * out;
                u = out;
            }
            y.push(u);
        }
        win.iter().map(|&(a, b)| y[a.min(y.len())..b.min(y.len())].iter().map(|v| v * v).sum()).collect()
    }
}

/// Loudness of each bar of `l`/`r` (LUFS, not gated; -70 for silence). `bars` are sample ranges in the slice.
fn bar_lufs(l: &[f32], r: &[f32], rate: u32, bars: &[(usize, usize)]) -> Vec<f32> {
    let kw = KWeight::new(rate);
    let (el, er) = (kw.energy(l, bars), kw.energy(r, bars));
    bars.iter().zip(el.iter().zip(&er)).map(|(&(a, b), (x, y))| {
        let n = b.saturating_sub(a).max(1) as f64;
        let ms = (x + y) / n;
        if ms < 1e-10 { -70.0 } else { (-0.691 + 10.0 * ms.log10()).max(-70.0) as f32 }
    }).collect()
}

/// Level of the low end of each bar of `l`/`r`: the mid through a 4th-order low-pass at 120 Hz, RMS in dBFS
/// (-70 for silence). The row to read for "is the drop's low end bigger than the build's".
fn bar_lows(l: &[f32], r: &[f32], rate: u32, bars: &[(usize, usize)]) -> Vec<f32> {
    // RBJ low-pass, Q = 1/sqrt(2), run twice (24 dB an octave).
    let w0 = 2.0 * std::f64::consts::PI * 120.0 / rate as f64;
    let (c, al) = (w0.cos(), w0.sin() / (2.0 * std::f64::consts::FRAC_1_SQRT_2));
    let a0 = 1.0 + al;
    let b = [(1.0 - c) / 2.0 / a0, (1.0 - c) / a0, (1.0 - c) / 2.0 / a0];
    let a = [-2.0 * c / a0, (1.0 - al) / a0];
    let mut s = [[0f64; 2]; 2];
    let mut y = Vec::with_capacity(l.len());
    for (x, z) in l.iter().zip(r) {
        let mut u = 0.5 * (*x as f64 + *z as f64);
        for st in &mut s {
            let out = b[0] * u + st[0];
            st[0] = b[1] * u - a[0] * out + st[1];
            st[1] = b[2] * u - a[1] * out;
            u = out;
        }
        y.push(u);
    }
    bars.iter().map(|&(p, q)| {
        let v = &y[p.min(y.len())..q.min(y.len())];
        let ms = v.iter().map(|x| x * x).sum::<f64>() / v.len().max(1) as f64;
        if ms < 1e-10 { -70.0 } else { (10.0 * ms.log10()).max(-70.0) as f32 }
    }).collect()
}

/// The song cut to what was asked: the order up to the last asked section (later ones cannot change it), and
/// only the asked tracks with the tracks that duck them.
fn trimmed(song: &Song, secs: Option<&BTreeSet<String>>, tracks: Option<&BTreeSet<String>>) -> Song {
    let mut s = song.clone();
    if let Some(w) = secs {
        // Where the last asked section first plays; nothing after it is needed.
        if let Some(end) = w.iter().filter_map(|id| s.order.iter().position(|x| x == id)).max() {
            if end + 1 < s.order.len() {
                s.order.truncate(end + 1);
                s.ending = "stop".into();
            }
        }
    }
    if let Some(w) = tracks {
        let mut keep: BTreeSet<String> = w.clone();
        loop {
            let more: Vec<String> = s.tracks.iter().filter(|t| keep.contains(&t.name)).filter_map(|t| t.duck.as_ref()).filter_map(|d| s.tracks.iter().find(|x| x.name == d.by || x.id == d.by)).map(|x| x.name.clone()).filter(|n| !keep.contains(n)).collect();
            if more.is_empty() {
                break;
            }
            keep.extend(more);
        }
        s.tracks.retain(|t| keep.contains(&t.name));
    }
    s
}

pub fn call(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let t0 = std::time::Instant::now();
    let song = store::load(&ctx.session.dir)?.ok_or_else(|| anyhow!("there is no song yet. Start with set_song and set_section, or send a whole song with apply_song_change"))?;
    if song.tracks.is_empty() {
        bail!("the song has no free tracks yet; add_track or apply_song_change puts some in. render_song measures the band parts");
    }
    let want_secs = names(a.get("section"));
    let want_tracks = names(a.get("tracks"));
    let by_bar = match a.get("by").and_then(|v| v.as_str()) {
        None | Some("section") => false,
        Some("bar") => true,
        Some(x) => bail!("by is \"bar\" (loudness per bar) or left out (per section), not \"{x}\""),
    };
    let low = match a.get("bands").and_then(|v| v.as_str()) {
        None | Some("six") => false,
        Some("low") => true,
        Some(x) => bail!("bands is \"low\" (the low end in 1/3 octaves, 25-250 Hz) or left out, not \"{x}\""),
    };
    let detail = a.get("detail").and_then(|v| v.as_bool()).unwrap_or(false);
    if let Some(w) = &want_secs {
        for s in w {
            if song.section(s).is_none() {
                bail!("no section '{s}'. Sections: {}", crate::track_check::sec_ids(&song));
            }
        }
    }
    if let Some(w) = &want_tracks {
        for n in w {
            if !song.tracks.iter().any(|t| &t.name == n) {
                bail!("no track '{n}'. Tracks: {}", song.tracks.iter().map(|t| t.name.as_str()).collect::<Vec<_>>().join(", "));
            }
        }
    }
    let part = trimmed(&song, want_secs.as_ref(), want_tracks.as_ref());
    let perf = song::perform(&part)?;
    let dir = ctx.session.dir.clone();
    let resolve = move |id: &str| crate::song_tools::track_block(&dir, id);
    let rate = render::RATE;
    let places: Vec<&song::Placed> = perf.placed.iter().filter(|p| p.nth == 0 && want_secs.as_ref().is_none_or(|w| w.contains(&p.id))).collect();
    if places.is_empty() {
        bail!("none of those sections is in the order, so none of them plays");
    }
    let span = |pl: &song::Placed, len: usize| {
        let a = ((pl.start_s * rate as f64) as usize).min(len);
        let b = (((pl.start_s + pl.len_s) * rate as f64) as usize).min(len);
        (a, b)
    };
    let bars_of = |pl: &song::Placed, a: usize, b: usize| -> Vec<(usize, usize)> {
        let bar = (b - a) as f64 / pl.bars.max(1) as f64;
        (0..pl.bars as usize).map(|i| ((i as f64 * bar) as usize, ((i + 1) as f64 * bar) as usize)).collect()
    };
    // Each track is measured as soon as it is made and then let go, so only a few tracks are in memory at once
    // (a 30-track song held whole took gigabytes).
    let per: std::sync::Mutex<std::collections::HashMap<String, Per>> = Default::default();
    let each = |t: &Track, st: &kit::Stem, _w: &[(usize, usize)]| {
        if want_tracks.as_ref().is_some_and(|w| !w.contains(&t.name)) {
            return;
        }
        // The sections in parallel: the render hands tracks over one at a time.
        let at = |p: usize| span(places[p], st.l.len());
        let r = Per {
            bars: if by_bar { par(places.len(), Vec::new(), |p| { let (a, b) = at(p); bar_lufs(&st.l[a..b], &st.r[a..b], rate, &bars_of(places[p], a, b)) }) } else { vec![] },
            lows: if low { par(places.len(), [0f32; 11], |p| { let (a, b) = at(p); if b <= a { [0.0; 11] } else { low_bands(&st.l[a..b], &st.r[a..b], rate) } }) } else { vec![] },
            meters: if !by_bar && !low { par(places.len(), None, |p| { let (a, b) = at(p); measure(&st.l[a..b], &st.r[a..b], rate, &t.name) }) } else { vec![] },
        };
        per.lock().unwrap().insert(t.name.clone(), r);
    };
    let _turn = song::guard::heavy("measuring tracks");
    let mix = song::track_render::render_each(&part, &perf, rate, Some(&resolve), Some(&each), None)?.ok_or_else(|| anyhow!("the song has no free tracks"))?;
    let t_render = t0.elapsed().as_secs_f32();
    let per = per.into_inner().unwrap();
    // In the song's track order.
    let stems: Vec<(String, &Per)> = part.tracks.iter().filter_map(|t| per.get(&t.name).map(|r| (t.name.clone(), r))).collect();
    let sum_name = if want_tracks.is_some() { "(these together)" } else { "(all together)" };
    let mut text = String::new();
    let mut data = serde_json::Map::new();
    data.insert("rev".into(), json!(song.rev));

    if by_bar {
        // Loudness per bar: one row per track that sounds in the section, then all of them together.
        let st = &mix.stereo;
        let sums = par(places.len(), Vec::new(), |p| {
            let (a, b) = span(places[p], st.l.len());
            bar_lufs(&st.l[a..b], &st.r[a..b], rate, &bars_of(places[p], a, b))
        });
        let lows = par(places.len(), Vec::new(), |p| {
            let (a, b) = span(places[p], st.l.len());
            bar_lows(&st.l[a..b], &st.r[a..b], rate, &bars_of(places[p], a, b))
        });
        let low_name = "(lows, <120 Hz)";
        let mut secs = vec![];
        text.push_str("Loudness per bar (LUFS, '.' for silence; the lows row is dBFS RMS under 120 Hz of all of them together):\n");
        for (pi, pl) in places.iter().enumerate() {
            let w = stems.iter().map(|(n, _)| n.chars().count()).max().unwrap_or(0).max(sum_name.len()).max(low_name.len());
            text.push_str(&format!("{} ({} bars at {:.0} bpm)\n  {:w$} {}\n", pl.id, pl.bars, pl.tempo, "bar", (1..=pl.bars).map(|b| format!("{b:>4}")).collect::<String>()));
            let mut tr = serde_json::Map::new();
            for t in 0..=stems.len() {
                let v = if t < stems.len() { &stems[t].1.bars[pi] } else { &sums[pi] };
                if t < stems.len() && v.iter().all(|x| *x <= -69.9) {
                    continue;
                }
                let name = if t < stems.len() { stems[t].0.as_str() } else { sum_name };
                text.push_str(&format!("  {name:w$} {}\n", v.iter().map(|x| if *x <= -69.9 { format!("{:>4}", ".") } else { format!("{:>4.0}", x) }).collect::<String>()));
                tr.insert(if t < stems.len() { name.to_string() } else { "all".into() }, json!(v.iter().map(|x| r1(*x)).collect::<Vec<_>>()));
            }
            let lv = &lows[pi];
            text.push_str(&format!("  {low_name:w$} {}\n", lv.iter().map(|x| if *x <= -69.9 { format!("{:>4}", ".") } else { format!("{:>4.0}", x) }).collect::<String>()));
            secs.push(json!({"id": pl.id, "bars": pl.bars, "start_s": pl.start_s, "tracks": tr, "lows": lv.iter().map(|x| r1(*x)).collect::<Vec<_>>()}));
        }
        data.insert("bars".into(), json!(secs));
    }

    if low {
        // The low end in 1/3 octaves: each track against the loudest low band of all of them together.
        let st = &mix.stereo;
        let sums = par(places.len(), [0f32; 11], |p| {
            let (a, b) = span(places[p], st.l.len());
            if b <= a { [0.0; 11] } else { low_bands(&st.l[a..b], &st.r[a..b], rate) }
        });
        text.push_str(&format!("Low end in 1/3 octaves (dB against the loudest low band of {}; '.' is more than 40 dB down):\n", &sum_name[1..sum_name.len() - 1]));
        let mut secs = vec![];
        let mut fills: Vec<(String, String, String, String)> = vec![]; // section, a, b, range
        for (pi, pl) in places.iter().enumerate() {
            let row = |t: usize| if t < stems.len() { &stems[t].1.lows[pi] } else { &sums[pi] };
            let sum = row(stems.len());
            let top = sum.iter().cloned().fold(0f32, f32::max).max(1e-20);
            let w = stems.iter().map(|(n, _)| n.chars().count()).max().unwrap_or(0).max(sum_name.len());
            text.push_str(&format!("{}\n  {:w$} {}\n", pl.id, "Hz", LOW.iter().map(|c| format!("{:>5}", hz(*c))).collect::<String>()));
            let cell = |p: f32| {
                let d = pdb(p) - pdb(top);
                if d < -40.0 { format!("{:>5}", ".") } else { format!("{:>5.0}", d) }
            };
            let mut tr = serde_json::Map::new();
            for t in 0..=stems.len() {
                let v = row(t);
                if t < stems.len() && v.iter().all(|p| pdb(*p) - pdb(top) < -40.0) {
                    continue;
                }
                let name = if t < stems.len() { stems[t].0.as_str() } else { sum_name };
                text.push_str(&format!("  {name:w$} {}\n", v.iter().map(|p| cell(*p)).collect::<String>()));
                tr.insert(if t < stems.len() { name.to_string() } else { "all".into() }, json!(v.iter().map(|p| r1(pdb(*p) - pdb(top))).collect::<Vec<_>>()));
            }
            // Who fills each band that matters: tracks with a quarter or more of what the tracks put there.
            let mut by_pair: Vec<((usize, usize), Vec<usize>)> = vec![];
            for b in 0..11 {
                if pdb(sum[b]) - pdb(top) < -MATTERS_DB {
                    continue;
                }
                let total: f32 = (0..stems.len()).map(|t| row(t)[b]).sum::<f32>().max(1e-20);
                let full: Vec<usize> = (0..stems.len()).filter(|&t| row(t)[b] / total >= FILL).collect();
                for i in 0..full.len() {
                    for j in i + 1..full.len() {
                        match by_pair.iter_mut().find(|(p, _)| *p == (full[i], full[j])) {
                            Some((_, bs)) => bs.push(b),
                            None => by_pair.push(((full[i], full[j]), vec![b])),
                        }
                    }
                }
            }
            let mut fj = vec![];
            for ((x, y), bs) in by_pair {
                // Bands next to each other read as one range.
                let mut ranges: Vec<(usize, usize)> = vec![];
                for b in bs {
                    match ranges.last_mut() {
                        Some(r) if r.1 + 1 == b => r.1 = b,
                        _ => ranges.push((b, b)),
                    }
                }
                let txt: Vec<String> = ranges.iter().map(|(a, b)| if a == b { format!("{} Hz", hz(LOW[*a])) } else { format!("{}-{} Hz", hz(LOW[*a]), hz(LOW[*b])) }).collect();
                let range = txt.join(" and ");
                fj.push(json!({"tracks": [stems[x].0, stems[y].0], "hz": ranges.iter().map(|(a, b)| [LOW[*a], LOW[*b]]).collect::<Vec<_>>()}));
                fills.push((pl.id.clone(), stems[x].0.clone(), stems[y].0.clone(), range));
            }
            secs.push(json!({"id": pl.id, "tracks": tr, "both_fill": fj}));
        }
        if fills.is_empty() {
            text.push_str(&format!("No two tracks both fill a low band (each a quarter or more of it).\n"));
        } else {
            text.push_str("Both fill the same low band (each carries a quarter or more of it):\n");
            let mut lines: Vec<(Vec<&str>, &(String, String, String, String))> = vec![];
            for f in &fills {
                match lines.iter_mut().find(|(_, x)| x.1 == f.1 && x.2 == f.2 && x.3 == f.3) {
                    Some((s, _)) => s.push(&f.0),
                    None => lines.push((vec![&f.0], f)),
                }
            }
            for (secs, f) in lines {
                let (tx, ty) = (part.tracks.iter().find(|t| t.name == f.1), part.tracks.iter().find(|t| t.name == f.2));
                let tip = match (tx, ty) {
                    (Some(x), Some(y)) => {
                        let main = |t: &Track| is_kick(t) || is_bass(t);
                        let (p, q) = if main(x) && !main(y) { (y, x) } else { (x, y) };
                        format!(" Try: {}.", fix(0, p, q))
                    }
                    _ => String::new(),
                };
                text.push_str(&format!("- {} and {} both fill {} in {}.{tip}\n", f.1, f.2, f.3, secs.join(", ")));
            }
        }
        data.insert("low".into(), json!({"hz": LOW, "sections": secs}));
    }

    if !by_bar && !low {
        let mut secs_json = vec![];
        let mut all_clashes = vec![];
        for (pi, pl) in places.iter().enumerate() {
            let mut ms: Vec<Meter> = stems.iter().filter_map(|(_, r)| r.meters[pi].clone()).collect();
            if detail {
                text.push_str(&format!("{} ({} bars at {:.0} bpm):\n", pl.id, pl.bars, pl.tempo));
                if ms.is_empty() {
                    text.push_str("  silent\n");
                }
                let w = ms.iter().map(|m| m.track.chars().count()).max().unwrap_or(0);
                for m in &ms {
                    let bands: Vec<String> = BANDS.iter().zip(m.bands).map(|((n, _, _), v)| format!("{n} {v:+.0}")).collect();
                    text.push_str(&format!("  {:w$}  {:.1} LUFS, peak {:.1}, crest {:.0}, width {:.2} | {}\n", m.track, m.lufs, m.peak_db, m.crest_db, m.width, bands.join(" ")));
                }
            } else {
                // One line a section: the tracks loudest first, with the band each one lives in.
                let mut by = ms.clone();
                by.sort_by(|a, b| b.lufs.total_cmp(&a.lufs));
                let faint = by.iter().filter(|m| m.lufs <= -40.0).count();
                let mut parts: Vec<String> = by.iter().filter(|m| m.lufs > -40.0).map(|m| {
                    let bi = (0..6).max_by(|a, b| m.share[*a].total_cmp(&m.share[*b])).unwrap_or(0);
                    format!("{} {:.0} {}", m.track, m.lufs, BANDS[bi].0)
                }).collect();
                if faint > 0 {
                    parts.push(format!("{faint} more below -40"));
                }
                text.push_str(&format!("{} ({} bars): {}\n", pl.id, pl.bars, if parts.is_empty() { "silent".to_string() } else { parts.join(", ") }));
            }
            ms.retain(|m| m.lufs > -70.0 || detail);
            let cl = clashes(&song, &pl.id, &ms);
            secs_json.push(json!({
                "id": pl.id, "start_s": pl.start_s, "len_s": pl.len_s,
                "tracks": ms.iter().map(|m| json!({
                    "name": m.track, "lufs": r1(m.lufs), "peak_db": r1(m.peak_db), "crest_db": r1(m.crest_db), "width": (m.width as f64 * 100.0).round() / 100.0,
                    "bands": BANDS.iter().zip(m.bands).map(|((n, _, _), v)| (n.to_string(), json!(r1(v)))).collect::<serde_json::Map<_, _>>(),
                    "band_share": BANDS.iter().zip(m.share).map(|((n, _, _), v)| (n.to_string(), json!((v as f64 * 100.0).round() / 100.0))).collect::<serde_json::Map<_, _>>(),
                })).collect::<Vec<_>>(),
            }));
            all_clashes.extend(cl);
        }
        // The same clash in several sections is one line naming them all; low bands and the widest spread first.
        let mut lines: Vec<(Vec<&str>, &Clash)> = vec![];
        for c in &all_clashes {
            match lines.iter_mut().find(|(_, x)| x.a == c.a && x.b == c.b && x.bands == c.bands && x.fix == c.fix) {
                Some((secs, _)) => secs.push(&c.section),
                None => lines.push((vec![&c.section], c)),
            }
        }
        let rank = |c: &Clash| BANDS.iter().position(|b| b.0 == c.bands[0]).unwrap_or(9);
        lines.sort_by_key(|(s, c)| (rank(c), std::cmp::Reverse(s.len())));
        let show = if detail { lines.len() } else { 8.min(lines.len()) };
        if lines.is_empty() {
            text.push_str("Clashes: none (no two tracks loud in the same band of a section).\n");
        } else {
            text.push_str(&format!("Clashes ({}, lowest bands first):\n", lines.len()));
            for (secs, c) in &lines[..show] {
                text.push_str(&format!("- {}, {}: {} and {} are both loud. Try: {}.\n", secs.join(", "), c.bands.join(" and "), c.a, c.b, c.fix));
            }
            if show < lines.len() {
                text.push_str(&format!("  {} more with detail: true.\n", lines.len() - show));
            }
        }
        data.insert("sections".into(), json!(secs_json));
        data.insert("clashes".into(), json!(all_clashes.iter().map(|c| json!({"section": c.section, "bands": c.bands, "tracks": [c.a, c.b], "fix": c.fix})).collect::<Vec<_>>()));
    }
    if !mix.notes.is_empty() {
        text.push_str(&format!("Notes: {}\n", mix.notes.join("; ")));
    }
    let how = if by_bar || low {
        String::new()
    } else if detail {
        "Loudness in LUFS; bands are dB against the track's own mean band. ".into()
    } else {
        "Each track: LUFS and the band it lives in. detail: true gives peak, crest, width and six bands; by: \"bar\" gives loudness per bar; bands: \"low\" splits 25-250 Hz. ".into()
    };
    text.push_str(&format!("{how}First time each section plays; measured in {:.1} s ({:.1} s rendering).", t0.elapsed().as_secs_f32(), t_render));
    data.insert("notes".into(), json!(mix.notes));
    data.insert("seconds".into(), json!(t0.elapsed().as_secs_f32()));
    Ok(Out { text, data: Some(Value::Object(data)), ..Default::default() })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f32, secs: f32, amp: f32) -> Vec<f32> {
        let n = (secs * 48000.0) as usize;
        (0..n).map(|i| amp * (2.0 * std::f32::consts::PI * hz * i as f32 / 48000.0).sin()).collect()
    }

    #[test]
    fn bands_and_clash() {
        let low = sine(45.0, 2.0, 0.5);
        let m = measure(&low, &low, 48000, "Kick").unwrap();
        assert!(m.share[0] > 0.8, "{m:?}");
        assert!(m.width < 0.01);
        let m2 = measure(&low, &low, 48000, "Bass").unwrap();
        let hi = sine(3000.0, 2.0, 0.5);
        let m3 = measure(&hi, &hi, 48000, "Lead").unwrap();
        assert!(m3.share[3] > 0.8, "{m3:?}");
        let mut song = Song::default();
        for (n, role) in [("Kick", "drums"), ("Bass", "bass"), ("Lead", "lead")] {
            song.tracks.push(Track { id: n.to_lowercase(), name: n.into(), role: role.into(), ..Default::default() });
        }
        let c = clashes(&song, "drop", &[m, m2, m3]);
        assert_eq!(c.len(), 1, "{c:?}");
        assert_eq!(c[0].bands, vec!["sub"]);
        assert!(c[0].fix.contains("duck Bass under Kick"), "{}", c[0].fix);
    }

    #[test]
    fn low_thirds_and_bars() {
        // A 50 Hz tone lands in the 50 Hz third, far above 125 Hz.
        let s = sine(50.0, 2.0, 0.5);
        let b = low_bands(&s, &s, 48000);
        let top = (0..b.len()).max_by(|x, y| b[*x].total_cmp(&b[*y])).unwrap();
        assert_eq!(top, 3, "{b:?}");
        assert!(b[3] - b[7] > 20.0, "{b:?}");
        // Bar 2 is silent, bar 1 is loud.
        let mut t = sine(1000.0, 1.0, 0.5);
        t.extend(vec![0.0; 48000]);
        let l = bar_lufs(&t, &t, 48000, &[(0, 48000), (48000, 96000)]);
        assert!(l[0] > -15.0 && l[0] < 0.0, "{l:?}");
        assert!(l[1] < -40.0 || !l[1].is_finite(), "{l:?}");
        // The lows row hears a 50 Hz bar and not a 1 kHz one (the 50 Hz ring-down spills a little into bar 2).
        let mut u = sine(50.0, 1.0, 0.5);
        u.extend(sine(1000.0, 1.0, 0.5));
        let lo = bar_lows(&u, &u, 48000, &[(0, 48000), (48000, 96000)]);
        assert!(lo[0] > -12.0 && lo[0] - lo[1] > 20.0, "{lo:?}");
    }

    #[test]
    fn contrast_names_what_the_limiter_took() {
        // Quiet half, then a half pushed into the soft clip.
        let clip = |x: f32| -> f32 {
            let k = 0.89;
            if x.abs() <= k { x } else { (k + (1.0 - k) * ((x.abs() - k) / (1.0 - k)).tanh()).copysign(x) }
        };
        let mut l = sine(200.0, 2.0, 0.2);
        l.extend(sine(200.0, 2.0, 1.6).into_iter().map(clip));
        let st = kit::Stem { l: l.clone(), r: l };
        let (text, data) = crate::render_notes::contrast(&st, 48000, &[("verse".into(), 0.0, 2.0), ("drop".into(), 2.0, 2.0)]);
        assert!(text.contains("drop is") && text.contains("louder than verse"), "{text}");
        let rows = data.as_array().unwrap();
        let gap = |k: &str| rows[1][k].as_f64().unwrap() - rows[0][k].as_f64().unwrap();
        assert!((gap("before_limiter_lufs") - 18.1).abs() < 0.5, "{data}");
        assert!(gap("after_lufs") < gap("before_limiter_lufs") - 1.0, "{data}");
    }
}
