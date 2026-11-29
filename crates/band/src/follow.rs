//! "Drummer follows you": rank the groove library against what was heard in a
//! guitar phrase, and search it by words (for the AI agent).
//!
//! Input is plain data (`Phrase`), so this does not depend on the analysis crate.
//! The ranking is diversified (maximal marginal relevance): each next candidate
//! is the best-scoring groove after a penalty for being close to one already
//! picked, so the first three differ in a useful way.

use crate::index::{FileInfo, Index, swing_of};
use serde::{Deserialize, Serialize};

/// What the app heard in a guitar phrase.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Phrase {
    pub bpm: f64,
    pub beats_per_bar: f64,
    /// Onset positions in beats from the phrase start, with strengths 0..1.
    pub onsets: Vec<(f64, f32)>,
    /// Optional genre the player or agent asked for ("bossa", "funk", ...).
    /// Matching grooves get a boost; the rhythm alone often cannot tell bossa
    /// comping from a rock strum.
    #[serde(default)]
    pub genre: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ScoreParts {
    pub tempo: f32,
    pub rhythm: f32,
    pub swing: f32,
    pub density: f32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Candidate {
    pub id: String,
    pub style: String,
    pub bpm: f64,
    /// Tempo it should be played at to follow the phrase (the phrase tempo, or
    /// the groove's natural half / double).
    pub play_bpm: f64,
    pub score: f32,
    pub parts: ScoreParts,
    /// File index in `Index::files`.
    pub file: usize,
    pub loop_start: u32,
    pub why: String,
}

/// What a phrase looks like on the sixteenth grid.
#[derive(Clone, Debug)]
pub struct PhraseShape {
    pub profile: Vec<f32>,
    pub swing: f32,
    /// Onsets per beat.
    pub density: f32,
    /// Share of onset weight on the beat (quarter notes).
    pub on_beat: f32,
}

pub fn shape(p: &Phrase) -> PhraseShape {
    let steps = (p.beats_per_bar * 4.0).round().max(1.0) as usize;
    let mut profile = vec![0f32; steps];
    let mut fracs = Vec::new();
    let mut on = 0f32;
    let mut tot = 0f32;
    for &(b, s) in &p.onsets {
        let st = ((b * 4.0).round() as i64).rem_euclid(steps as i64) as usize;
        let w = s.clamp(0.05, 1.0);
        profile[st] += w;
        if st % 4 == 0 {
            on += w;
        }
        tot += w;
        fracs.push(b.rem_euclid(1.0));
    }
    let span = p.onsets.iter().map(|o| o.0).fold(0f64, f64::max).max(p.beats_per_bar);
    let span = (span / p.beats_per_bar).ceil() * p.beats_per_bar;
    PhraseShape {
        profile,
        swing: swing_of(&fracs),
        density: p.onsets.len() as f32 / span as f32,
        on_beat: if tot > 0.0 { on / tot } else { 0.0 },
    }
}

fn cos(a: &[f32], b: &[f32]) -> f32 {
    let (mut ab, mut aa, mut bb) = (0f32, 0f32, 0f32);
    for (x, y) in a.iter().zip(b) {
        ab += x * y;
        aa += x * x;
        bb += y * y;
    }
    if aa <= 0.0 || bb <= 0.0 { 0.0 } else { ab / (aa * bb).sqrt() }
}

fn hits_per_beat(f: &FileInfo) -> f32 {
    // Time-keeping hits per beat (hat or ride), the layer a strummer lines up with.
    f.hat_p.iter().sum::<f32>() / f.beats_per_bar as f32
}

/// Score one groove against a phrase. Returns None if the meter does not fit.
/// `prior` is a style-popularity weight (see `style_priors`); 1.0 for none.
pub fn score(f: &FileInfo, ps: &PhraseShape, phrase: &Phrase, prior: f32) -> Option<(f32, ScoreParts, f64)> {
    if (f.beats_per_bar - phrase.beats_per_bar).abs() > 1e-6 || f.kick_p.len() != ps.profile.len() {
        return None;
    }
    // Tempo: same tempo best; the groove's half or double time is a fair second.
    let mut best = (0f32, phrase.bpm);
    for (mult, pen) in [(1.0, 1.0f32), (2.0, 0.6), (0.5, 0.6)] {
        let r = (f.bpm * mult / phrase.bpm).ln();
        let s = pen * (-(r * r) / (2.0 * 0.09 * 0.09)).exp() as f32;
        if s > best.0 {
            best = (s, phrase.bpm);
        }
    }
    let tempo = best.0;
    // Rhythm: guitar accents line up with kick and snare; the strum grid with the hats.
    let ks: Vec<f32> = f.kick_p.iter().zip(&f.snare_p).map(|(k, s)| k + 0.8 * s).collect();
    let rhythm = 0.6 * cos(&ps.profile, &ks) + 0.4 * cos(&ps.profile, &f.hat_p);
    let swing = (1.0 - (ps.swing - f.swing).abs() * 2.0).clamp(0.0, 1.0);
    let dr = (hits_per_beat(f).max(0.25) / ps.density.max(0.25)).ln();
    let density = (-(dr * dr) / (2.0 * 0.6 * 0.6)).exp();
    if f.entry.fill || f.bars.len() < 4 {
        return None;
    }
    let total = (0.35 * tempo + 0.35 * rhythm + 0.15 * swing + 0.15 * density) * prior;
    Some((total, ScoreParts { tempo, rhythm, swing, density }, best.1))
}

/// How different two grooves are, 0 (same) to 1: 0.6 pattern (1 - cosine of
/// the kick, snare and hat step profiles), 0.2 style (0.5 for a sub-style of the
/// same family), 0.2 tempo (15% apart counts as fully different).
pub fn distance(a: &FileInfo, b: &FileInfo) -> f32 {
    let va: Vec<f32> = a.kick_p.iter().chain(&a.snare_p).chain(&a.hat_p).copied().collect();
    let vb: Vec<f32> = b.kick_p.iter().chain(&b.snare_p).chain(&b.hat_p).copied().collect();
    let pat = if va.len() == vb.len() { 1.0 - cos(&va, &vb) } else { 1.0 };
    let style = if a.entry.full_style == b.entry.full_style {
        0.0
    } else if a.entry.style == b.entry.style {
        0.5
    } else {
        1.0
    };
    let tempo = ((a.bpm / b.bpm).ln().abs() / 0.15).min(1.0) as f32;
    0.6 * pat.clamp(0.0, 1.0) + 0.2 * style + 0.2 * tempo
}

/// Maximal-marginal-relevance pick from scored files.
fn diversify(ix: &Index, mut scored: Vec<(usize, f32)>, n: usize, lambda: f32) -> Vec<usize> {
    scored.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap());
    scored.truncate(200);
    // Eligible: the 30 best, plus anything within 80% of the best score, so
    // variety never wins over fit but there is always something to vary over.
    let best = scored.first().map(|x| x.1).unwrap_or(0.0);
    let mut k = 0;
    scored.retain(|x| {
        k += 1;
        k <= 30.max(n) || x.1 >= 0.8 * best
    });
    let mut out: Vec<usize> = Vec::new();
    let mut left = scored;
    while out.len() < n && !left.is_empty() {
        let (k, _) = left
            .iter()
            .enumerate()
            .map(|(k, &(i, s))| {
                let sim = out.iter().map(|&j| 1.0 - distance(&ix.files[i], &ix.files[j])).fold(0f32, f32::max);
                (k, lambda * s - (1.0 - lambda) * sim)
            })
            .max_by(|a, b| a.1.partial_cmp(&b.1).unwrap())
            .unwrap();
        out.push(left.remove(k).0);
    }
    out
}

/// Weight per top-level style from how much of the library it is: rare styles
/// (two highlife files) should not outrank rock on a plain eighth-note strum
/// just because they are different. (count / max)^0.15, so rock 1.0,
/// funk 0.89, jazz 0.83, reggae 0.65, highlife 0.46.
pub fn style_priors(ix: &Index) -> std::collections::HashMap<String, f32> {
    let mut c: std::collections::HashMap<String, f32> = std::collections::HashMap::new();
    for f in &ix.files {
        *c.entry(f.entry.style.clone()).or_default() += 1.0;
    }
    let max = c.values().copied().fold(1.0, f32::max);
    c.into_iter().map(|(k, v)| (k, (v / max).powf(0.15))).collect()
}

/// Ranked, diversified grooves for a phrase.
pub fn follow(ix: &Index, phrase: &Phrase, n: usize) -> Vec<Candidate> {
    let ps = shape(phrase);
    let priors = style_priors(ix);
    let mut parts = std::collections::HashMap::new();
    let scored: Vec<(usize, f32)> = ix
        .files
        .iter()
        .enumerate()
        .filter_map(|(i, f)| {
            let mut prior = priors.get(&f.entry.style).copied().unwrap_or(1.0);
            if let Some(g) = &phrase.genre {
                let g = g.to_lowercase();
                if f.entry.full_style.split('/').any(|s| s == g || s.contains(&g)) {
                    prior = 1.3;
                }
            }
            let (s, p, bpm) = score(f, &ps, phrase, prior)?;
            parts.insert(i, (p, bpm));
            Some((i, s))
        })
        .collect();
    let scores: std::collections::HashMap<usize, f32> = scored.iter().copied().collect();
    diversify(ix, scored, n, 0.65)
        .into_iter()
        .map(|i| {
            let f = &ix.files[i];
            let (p, play_bpm) = parts[&i].clone();
            let why = format!(
                "{} at {:.0} bpm; tempo {:.2}, rhythm {:.2}, swing {:.2}, density {:.2}",
                f.entry.full_style, f.bpm, p.tempo, p.rhythm, p.swing, p.density
            );
            Candidate {
                id: f.entry.id.clone(),
                style: f.entry.full_style.clone(),
                bpm: f.bpm,
                play_bpm,
                score: scores[&i],
                parts: p,
                file: i,
                loop_start: f.loop_start,
                why,
            }
        })
        .collect()
}

/// Search by words, for the agent: style names ("funk", "bossa", "shuffle"),
/// "busy"/"sparse", "half time", "double time", "fill", "swing"/"straight",
/// "fast"/"slow", "ride", "ghost", "toms", "soft"/"loud", a tempo ("90", "90bpm")
/// and a meter ("3/4", "6/8", "waltz"). Unknown words are ignored and listed.
pub fn search_words(ix: &Index, query: &str, n: usize) -> (Vec<Candidate>, Vec<String>) {
    let q = query.to_lowercase().replace("half-time", "halftime").replace("half time", "halftime");
    let q = q.replace("double time", "doubletime").replace("double-time", "doubletime");
    let words: Vec<&str> = q.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()).collect();
    let styles: std::collections::BTreeSet<String> = ix
        .files
        .iter()
        .flat_map(|f| f.entry.full_style.split(['/', '-']).map(String::from).collect::<Vec<_>>())
        .collect();
    let mut unknown = Vec::new();
    let mut tempo: Option<f64> = None;
    let mut meter: Option<f64> = None;
    let mut style_words = Vec::new();
    let mut prefs: Vec<&str> = Vec::new();
    for w in &words {
        let wt = w.trim_end_matches("bpm");
        if let Ok(t) = wt.parse::<f64>() {
            if (30.0..=300.0).contains(&t) {
                tempo = Some(t);
                continue;
            }
        }
        match *w {
            "3/4" | "waltz" => meter = Some(3.0),
            "4/4" => meter = Some(4.0),
            "6/8" => meter = Some(3.0),
            "5/4" => meter = Some(5.0),
            "busy" | "busier" | "dense" | "sparse" | "simple" | "simpler" | "halftime" | "doubletime" | "fill" | "fills"
            | "swing" | "swung" | "shuffle" | "straight" | "fast" | "slow" | "ride" | "ghost" | "ghosts" | "toms" | "soft"
            | "quiet" | "loud" | "hard" | "beat" | "groove" => {
                prefs.push(w);
                if *w == "swing" || *w == "shuffle" {
                    style_words.push(w.to_string());
                }
            }
            "hip-hop" | "hiphop" | "rap" => style_words.push("hiphop".into()),
            "afro-cuban" => style_words.push("afrocuban".into()),
            "new" | "orleans" => style_words.push("neworleans".into()),
            "brazilian" | "bossa" | "samba" | "baiao" | "mambo" | "songo" | "chacarera" | "rock" | "funk" | "jazz" | "latin"
            | "soul" | "punk" | "pop" | "reggae" | "country" | "gospel" | "afrobeat" | "blues" | "dance" | "disco" | "motown" => {
                style_words.push(w.to_string())
            }
            _ if styles.contains(*w) => style_words.push(w.to_string()),
            _ => unknown.push(w.to_string()),
        }
    }
    let want_fill = prefs.iter().any(|p| p.starts_with("fill"));
    let mut scored = Vec::new();
    for (i, f) in ix.files.iter().enumerate() {
        if let Some(m) = meter {
            if (f.beats_per_bar - m).abs() > 1e-6 && !(m == 3.0 && f.meter == (6, 8)) {
                continue;
            }
        }
        let mut s = 1.0f32;
        let fs = &f.entry.full_style;
        for w in &style_words {
            let hit = fs.split(['/', '-']).any(|p| p == w || (w == "neworleans" && p == "neworleans"));
            let swing_hit = (w == "swing" || w == "shuffle") && f.swing > 0.35;
            s *= if hit { 2.0 } else if swing_hit { 1.5 } else { 0.3 };
        }
        for p in &prefs {
            s *= match *p {
                "busy" | "busier" | "dense" => (f.density / 4.0).clamp(0.2, 2.0),
                "sparse" | "simple" | "simpler" => (2.5 / f.density.max(0.5)).clamp(0.2, 2.0),
                "halftime" => 0.3 + 2.0 * f.half_time_share,
                "doubletime" => {
                    if hits_per_beat(f) >= 3.5 { 1.5 } else { 0.6 }
                }
                "fill" | "fills" => {
                    if f.entry.fill { 2.0 } else { 0.2 + f.fill_share }
                }
                "beat" | "groove" => {
                    if f.entry.fill { 0.3 } else { 1.0 }
                }
                "swung" => 0.3 + 2.0 * f.swing.clamp(0.0, 1.0),
                "straight" => (1.3 - f.swing.clamp(0.0, 1.0)).max(0.1),
                "fast" => (f.bpm / 120.0).powf(2.0) as f32,
                "slow" => (90.0 / f.bpm).powf(2.0) as f32,
                "ride" => 0.2 + 2.0 * f.ride_share,
                "ghost" | "ghosts" => 0.3 + 4.0 * f.ghost_share,
                "toms" => 0.3 + f.tom_rate * 3.0,
                "soft" | "quiet" => (70.0 / f.vel_mean.max(20.0)).powf(2.0),
                "loud" | "hard" => (f.vel_mean / 80.0).powf(2.0),
                _ => 1.0,
            };
        }
        if !want_fill && f.entry.fill {
            s *= 0.15;
        }
        if let Some(t) = tempo {
            let r = (f.bpm / t).ln();
            s *= 0.1 + (-(r * r) / (2.0 * 0.08 * 0.08)).exp() as f32;
        }
        // Longer takes give more to loop on.
        s *= 1.0 + 0.1 * (f.bars.len() as f32).min(16.0) / 16.0;
        scored.push((i, s));
    }
    let max = scored.iter().map(|x| x.1).fold(0f32, f32::max).max(1e-9);
    for x in &mut scored {
        x.1 /= max;
    }
    let scores: std::collections::HashMap<usize, f32> = scored.iter().copied().collect();
    let picks = diversify(ix, scored, n, 0.7);
    let out = picks
        .into_iter()
        .map(|i| {
            let f = &ix.files[i];
            Candidate {
                id: f.entry.id.clone(),
                style: f.entry.full_style.clone(),
                bpm: f.bpm,
                play_bpm: tempo.unwrap_or(f.bpm),
                score: scores[&i],
                parts: ScoreParts::default(),
                file: i,
                loop_start: f.loop_start,
                why: format!(
                    "{}{} at {:.0} bpm, {:.1} hits/beat, swing {:.2}",
                    f.entry.full_style,
                    if f.entry.fill { " fill" } else { "" },
                    f.bpm,
                    f.density,
                    f.swing
                ),
            }
        })
        .collect();
    (out, unknown)
}
