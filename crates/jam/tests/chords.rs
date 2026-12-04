//! Chords that change in the middle of a bar. A simulated guitarist strums and picks progressions
//! with one chord to a bar, a change half way, and changes on other beats (beat 2 or 4 in 4/4, and
//! in 3/4), at several tempos and with timing wobble. The chords read are scored against what was
//! played, for the reader the app used before (`old_window`) and for the one it uses now.
//!
//! `cargo test -p jam --test chords -- --nocapture` prints the scores.

use analyze::chords::{ChordParams, Quality, parse_label};
use analyze::key::{Key, Mode};
use analyze::sim::{Event, Rng, Score, Strum, Timing, render, voicing};
use analyze::{BeatGrid, ChordRate};

const SR: u32 = 48000;
const LEAD: f64 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Play {
    Quarters,
    Eighths,
    Arpeggio,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Case {
    /// One chord to a bar.
    Whole,
    /// Most bars change half way.
    Half,
    /// Changes on beat 2 or 4 (4/4).
    Beat,
    /// 3/4 time, changes on beat 2 or 3 in most bars.
    Waltz,
}

/// The chords of a key a song would use.
fn pool(key: Key) -> Vec<(u8, Quality)> {
    let s = key.scale();
    let (q, idx): (&[Quality], &[usize]) = match key.mode {
        Mode::Major => (&[Quality::Major, Quality::Minor, Quality::Minor, Quality::Major, Quality::Major, Quality::Minor], &[0, 1, 2, 3, 4, 5]),
        Mode::Minor => (&[Quality::Minor, Quality::Minor, Quality::Major, Quality::Major, Quality::Major, Quality::Major], &[0, 3, 2, 5, 6, 4]),
    };
    idx.iter().zip(q).map(|(&i, &q)| (s[i], q)).collect()
}

/// Chord per beat for `bars` bars of `case`.
fn plan(case: Case, key: Key, bars: usize, rng: &mut Rng) -> (u32, Vec<(u8, Quality)>) {
    let p = pool(key);
    let bpb: u32 = if case == Case::Waltz { 3 } else { 4 };
    let mut out: Vec<(u8, Quality)> = Vec::new();
    let mut last = p[0];
    let next = |rng: &mut Rng, last: (u8, Quality)| loop {
        let c = p[rng.below(p.len())];
        if c.0 != last.0 {
            return c;
        }
    };
    for bar in 0..bars {
        let a = if bar == 0 { p[0] } else { next(rng, last) };
        let b = next(rng, a);
        // Where the second chord starts, if the bar changes.
        let at: Option<u32> = match case {
            Case::Whole => None,
            Case::Half => (rng.uniform() < 0.7).then_some(2),
            Case::Beat => match rng.below(4) {
                0 => Some(1),
                1 => Some(3),
                2 => Some(2),
                _ => None,
            },
            Case::Waltz => match rng.below(3) {
                0 => Some(1),
                1 => Some(2),
                _ => None,
            },
        };
        for k in 0..bpb {
            let c = match at {
                Some(at) if k >= at => b,
                _ => a,
            };
            out.push(c);
        }
        last = *out.last().unwrap();
    }
    (bpb, out)
}

fn score(play: Play, key: Key, bpb: u32, per_beat: &[(u8, Quality)], bpm: f64, rng: &mut Rng) -> Score {
    let mut events = Vec::new();
    let order = [0usize, 2, 3, 4, 1, 3, 4, 2];
    for (i, &(r, q)) in per_beat.iter().enumerate() {
        let b = i as f64;
        let k = i as u32 % bpb;
        let v = voicing(r, q);
        let accent = if k == 0 { 0.95 } else { 0.8 };
        match play {
            Play::Quarters => events.push(Event { beat: b, dur_beats: 0.95, midis: v.clone(), velocity: accent, strum: Strum::Down }),
            Play::Eighths => {
                events.push(Event { beat: b, dur_beats: 0.48, midis: v.clone(), velocity: accent * 0.9, strum: Strum::Down });
                if rng.uniform() >= 0.25 {
                    events.push(Event { beat: b + 0.5, dur_beats: 0.48, midis: v[v.len().saturating_sub(4)..].to_vec(), velocity: 0.7, strum: Strum::Up });
                }
            }
            Play::Arpeggio => {
                for h in 0..2 {
                    let n = v[order[(2 * k as usize + h) % 8] % v.len()];
                    events.push(Event { beat: b + 0.5 * h as f64, dur_beats: 1.5, midis: vec![n], velocity: 0.75, strum: Strum::None });
                }
            }
        }
    }
    Score {
        bpm,
        beats_per_bar: bpb,
        length_beats: per_beat.len() as f64,
        events,
        chord_per_beat: per_beat.iter().map(|&(r, q)| analyze::chords::chord_label(r, q)).collect(),
        key,
        style: format!("{play:?}"),
        single_line: false,
    }
}

/// A bar as read: each chord's start (beats into the bar) and root.
type ReadBar = Vec<(f64, u8)>;

fn root_of(label: &str) -> Option<u8> {
    parse_label(label).map(|x| x.0).or_else(|| {
        // Song spellings the analyser does not write ("Bb", "Ebm").
        let l = label.trim();
        let base = match l.chars().next()? {
            'C' => 0,
            'D' => 2,
            'E' => 4,
            'F' => 5,
            'G' => 7,
            'A' => 9,
            'B' => 11,
            _ => return None,
        };
        let acc = match l.chars().nth(1) {
            Some('#') => 1,
            Some('b') => -1,
            _ => 0,
        };
        Some(((base + acc + 12) % 12) as u8)
    })
}

/// The reader the window used until now (copied from `jam` as it was): chords per beat from the
/// analyser, then at most two to a bar, each half needing 30% of its time and a match of 0.3.
fn old_window(audio: &[f32], grid: &BeatGrid, bars: u32) -> Vec<ReadBar> {
    old_window_rate(audio, SR, grid, bars)
}

fn old_window_rate(audio: &[f32], rate: u32, grid: &BeatGrid, bars: u32) -> Vec<ReadBar> {
    let ch = analyze::chroma::chroma(audio, rate);
    let dur = audio.len() as f64 / rate as f64;
    let spans = analyze::chords::chords(&ch, &analyze::chord_edges(grid, ChordRate::Beat, dur), &ChordParams::default());
    let bpb = grid.beats_per_bar as f64;
    let mut prev: Option<u8> = None;
    let mut out = Vec::new();
    for b in 0..bars as i64 {
        let mut halves: Vec<Option<u8>> = Vec::new();
        for h in 0..2 {
            let t0 = grid.time_of(b as f64 * bpb + h as f64 * bpb / 2.0);
            let t1 = grid.time_of(b as f64 * bpb + (h + 1) as f64 * bpb / 2.0);
            let mut best: Vec<(String, f64, f32)> = Vec::new();
            for c in &spans {
                if c.chord.is_none() {
                    continue;
                }
                let over = (c.end.min(t1) - c.start.max(t0)).max(0.0);
                if over <= 0.0 {
                    continue;
                }
                // The old reader simplified to root and minor; the root is all that is scored.
                let label = c.label.clone();
                match best.iter_mut().find(|x| x.0 == label) {
                    Some(x) => {
                        x.1 += over;
                        x.2 = x.2.max(c.confidence);
                    }
                    None => best.push((label, over, c.confidence)),
                }
            }
            best.sort_by(|x, y| y.1.partial_cmp(&x.1).unwrap());
            match best.first() {
                Some((l, over, conf)) if *over >= 0.3 * (t1 - t0) && *conf >= 0.3 => halves.push(root_of(l)),
                _ => halves.push(None),
            }
        }
        let first = halves[0].or(prev).unwrap_or(0);
        let second = halves[1].unwrap_or(first);
        prev = Some(second);
        out.push(if first == second { vec![(0.0, first)] } else { vec![(0.0, first), (bpb / 2.0, second)] });
    }
    out
}

fn new_reader(audio: &[f32], grid: &BeatGrid, bars: u32, p: &jam::chords::Params) -> Vec<ReadBar> {
    let r = jam::chords::read_with(audio, SR, grid, 0, bars, "C", p);
    r.bars.iter().map(|b| b.chords.iter().map(|(at, c)| (*at as f64, root_of(c).unwrap_or(99))).collect()).collect()
}

#[derive(Default, Clone, Copy, Debug)]
struct Marks {
    plain: u32,
    plain_extra: u32,
    half: u32,
    half_found: u32,
    beat: u32,
    beat_found: u32,
    beats: u32,
    beats_right: u32,
}

impl Marks {
    fn add(&mut self, o: &Marks) {
        self.plain += o.plain;
        self.plain_extra += o.plain_extra;
        self.half += o.half;
        self.half_found += o.half_found;
        self.beat += o.beat;
        self.beat_found += o.beat_found;
        self.beats += o.beats;
        self.beats_right += o.beats_right;
    }
    fn pct(a: u32, b: u32) -> String {
        if b == 0 { "   -".into() } else { format!("{:3.0}%", 100.0 * a as f64 / b as f64) }
    }
    fn line(&self) -> String {
        format!(
            "half-bar changes found {} of {:3} | extra changes {} of {:3} | other-beat changes found {} of {:3} | root right {} of beats",
            Self::pct(self.half_found, self.half),
            self.half,
            Self::pct(self.plain_extra, self.plain),
            self.plain,
            Self::pct(self.beat_found, self.beat),
            self.beat,
            Self::pct(self.beats_right, self.beats)
        )
    }
}

fn mark(truth: &[(u8, Quality)], bpb: u32, read: &[ReadBar]) -> Marks {
    let mut m = Marks::default();
    for (bi, rb) in read.iter().enumerate() {
        let tb: Vec<u8> = (0..bpb as usize).map(|k| truth[bi * bpb as usize + k].0).collect();
        let changes: Vec<usize> = (1..tb.len()).filter(|&k| tb[k] != tb[k - 1]).collect();
        let read_changes: Vec<f64> = rb.iter().skip(1).map(|x| x.0).collect();
        let root_at = |k: usize| rb.iter().rev().find(|x| x.0 <= k as f64 + 0.5).map(|x| x.1).unwrap_or(rb[0].1);
        let right = (0..tb.len()).filter(|&k| root_at(k) == tb[k]).count();
        m.beats += tb.len() as u32;
        m.beats_right += right as u32;
        let same_places = read_changes.len() == changes.len() && changes.iter().zip(&read_changes).all(|(&t, &r)| (t as f64 - r).abs() <= 0.5);
        let found = same_places && right == tb.len();
        if changes.is_empty() {
            m.plain += 1;
            m.plain_extra += (!read_changes.is_empty()) as u32;
        } else if bpb % 2 == 0 && changes == [bpb as usize / 2] {
            m.half += 1;
            m.half_found += found as u32;
        } else {
            m.beat += 1;
            m.beat_found += found as u32;
        }
    }
    m
}

struct Item {
    name: String,
    play: Play,
    case: Case,
    bpm: f64,
    audio: Vec<f32>,
    bpb: u32,
    bars: u32,
    truth: Vec<(u8, Quality)>,
}

fn items() -> Vec<Item> {
    let mut out = Vec::new();
    let mut n = 0u64;
    for case in [Case::Whole, Case::Half, Case::Beat, Case::Waltz] {
        for play in [Play::Quarters, Play::Eighths, Play::Arpeggio] {
            for (bpm, wobble) in [(72.0, 20.0), (96.0, 12.0), (120.0, 25.0), (150.0, 15.0)] {
                n += 1;
                let mut rng = Rng::new(1000 + n);
                let key = Key { tonic: rng.below(12) as u8, mode: if rng.uniform() < 0.5 { Mode::Major } else { Mode::Minor } };
                let bars = 8;
                let (bpb, truth) = plan(case, key, bars, &mut rng);
                let sc = score(play, key, bpb, &truth, bpm, &mut rng);
                let (mut audio, _) = render(&sc, &Timing::human(n * 31, wobble), SR, LEAD);
                audio.extend(std::iter::repeat(0.0).take(SR as usize));
                out.push(Item { name: format!("{case:?}-{play:?}-{bpm:.0}bpm-{wobble:.0}ms"), play, case, bpm, audio, bpb, bars: bars as u32, truth });
            }
        }
    }
    out
}

fn true_grid(it: &Item) -> BeatGrid {
    BeatGrid::steady(it.bpm, LEAD, it.bpb, LEAD, it.audio.len() as f64 / SR as f64)
}

fn run(items: &[Item], p: &jam::chords::Params, verbose: bool) -> (Marks, Marks) {
    let (mut old, mut new) = (Marks::default(), Marks::default());
    for it in items {
        let g = true_grid(it);
        let o = mark(&it.truth, it.bpb, &old_window(&it.audio, &g, it.bars));
        let nr = new_reader(&it.audio, &g, it.bars, p);
        let n = mark(&it.truth, it.bpb, &nr);
        if verbose {
            println!("{:32} old: {}\n{:32} new: {}", it.name, o.line(), "", n.line());
            if n.half_found < n.half || n.plain_extra > 0 || n.beat_found < n.beat {
                let truth: Vec<String> = it.truth.chunks(it.bpb as usize).map(|b| b.iter().map(|c| analyze::chords::chord_label(c.0, c.1)).collect::<Vec<_>>().join(" ")).collect();
                let g2 = jam::chords::read_with(&it.audio, SR, &g, 0, it.bars, "C", p);
                println!("    played: {}\n    read:   {}", truth.join(" | "), g2.text());
            }
        }
        old.add(&o);
        new.add(&n);
    }
    (old, new)
}

#[test]
fn chords_that_change_in_the_middle_of_a_bar_are_read() {
    let items = items();
    let (old, new) = run(&items, &jam::chords::Params::default(), true);
    println!("\nOn the true beat:\n  before: {}\n  now:    {}", old.line(), new.line());
    for play in [Play::Quarters, Play::Eighths, Play::Arpeggio] {
        let sub: Vec<&Item> = items.iter().filter(|i| i.play == play).collect();
        let mut m = Marks::default();
        for it in sub {
            m.add(&mark(&it.truth, it.bpb, &new_reader(&it.audio, &true_grid(it), it.bars, &Default::default())));
        }
        println!("  {play:?}: {}", m.line());
    }
    let _ = Case::Whole;
    assert!(new.half_found as f64 >= 0.8 * new.half as f64, "half-bar changes: {}", new.line());
    assert!(new.plain_extra as f64 <= 0.1 * new.plain as f64, "extra changes: {}", new.line());
    assert!(new.beat_found as f64 >= 0.6 * new.beat as f64, "other-beat changes: {}", new.line());
}

/// The same, with the beat as the app finds it when the tempo is known (bar one is read from the
/// playing), through the whole of `jam::keep`.
#[test]
fn a_kept_phrase_reads_its_half_bar_changes() {
    let items: Vec<Item> = items().into_iter().filter(|i| i.case == Case::Half && i.play != Play::Arpeggio).collect();
    let mut m = Marks::default();
    for it in &items {
        let dir = std::env::temp_dir().join(format!("sj-jam-chords-{}-{}", it.name, std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let o = jam::Options { known_bpm: Some(it.bpm), best_pass: false, ..Default::default() };
        let take = jam::keep(&it.audio, SR, (0.0, it.audio.len() as f64 / SR as f64), &o, &dir).unwrap();
        let _ = std::fs::remove_dir_all(&dir);
        let truth: Vec<String> = it.truth.chunks(it.bpb as usize).map(|b| b.iter().map(|c| analyze::chords::chord_label(c.0, c.1)).collect::<Vec<_>>().join(" ")).collect();
        println!("{}: {} bars\n  played: {}\n  kept:   {}", it.name, take.bars, truth.join(" | "), take.chords);
        if take.bars != it.bars {
            continue;
        }
        let read: Vec<ReadBar> = take.chord_bars.iter().map(|b| b.chords.iter().map(|(at, c)| (*at as f64, root_of(c).unwrap_or(99))).collect()).collect();
        m.add(&mark(&it.truth, it.bpb, &read));
    }
    println!("through keep: {}", m.line());
    assert!(m.half_found as f64 >= 0.8 * m.half as f64, "{}", m.line());
    assert!(m.plain_extra as f64 <= 0.1 * m.plain.max(1) as f64, "{}", m.line());
}

/// The same set on the beat the app finds when it knows the tempo (bar one found from the playing).
/// A take whose bar one is found on the wrong beat counts against both readers.
#[test]
fn on_the_beat_the_app_finds() {
    let items = items();
    let (mut old, mut new, mut off) = (Marks::default(), Marks::default(), 0);
    for it in &items {
        let opts = analyze::AnalyzeOptions { known_bpm: Some(it.bpm), beats_per_bar: it.bpb, ..Default::default() };
        let an = analyze::analyze(&it.audio, SR, &opts);
        let Some(g) = an.grid else {
            off += 1;
            continue;
        };
        // The found bar one nearest the true one.
        let k = (g.beat_of(LEAD) / it.bpb as f64).round() as i64;
        let phase = g.beat_of(LEAD) - (k * it.bpb as i64) as f64;
        if phase.abs() > 0.25 {
            off += 1;
        }
        let r = jam::chords::read(&it.audio, SR, &g, k, it.bars, "C");
        let rb: Vec<ReadBar> = r.bars.iter().map(|b| b.chords.iter().map(|(at, c)| (*at as f64, root_of(c).unwrap_or(99))).collect()).collect();
        new.add(&mark(&it.truth, it.bpb, &rb));
        let mut g0 = g.clone();
        // The old reader counts bars from bar one of the grid it is given.
        g0.t0 = g.time_of((k * it.bpb as i64) as f64);
        g0.downbeat = 0;
        old.add(&mark(&it.truth, it.bpb, &old_window(&it.audio, &g0, it.bars)));
    }
    println!("On the beat as found ({off} of {} takes with bar one off the true one):\n  before: {}\n  now:    {}", items.len(), old.line(), new.line());
    assert!(new.half_found as f64 >= 0.8 * new.half as f64, "{}", new.line());
    assert!(new.plain_extra as f64 <= 0.1 * new.plain as f64, "{}", new.line());
    assert!(new.beat_found as f64 >= 0.6 * new.beat as f64, "{}", new.line());
}

/// Tries other settings of the reader; run by hand when changing it.
#[test]
#[ignore]
fn tune() {
    let items = items();
    let chromas: Vec<_> = items.iter().map(|it| analyze::chroma::chroma(&it.audio, SR)).collect();
    let bass: f32 = std::env::var("BASS").ok().and_then(|v| v.parse().ok()).unwrap_or(0.05);
    for half in [0.0f32, 0.05, 0.1, 0.2] {
        for other in [0.05f32, 0.1, 0.2, 0.3] {
            for one_beat in [0.0f32, 0.05, 0.1, 0.2] {
                let p = jam::chords::Params { half, other, one_beat, bass };
                let mut n = Marks::default();
                for (it, ch) in items.iter().zip(&chromas) {
                    let r = jam::chords::read_chroma(ch, &true_grid(it), 0, it.bars, "C", &p);
                    let rb: Vec<ReadBar> = r.bars.iter().map(|b| b.chords.iter().map(|(at, c)| (*at as f64, root_of(c).unwrap_or(99))).collect()).collect();
                    n.add(&mark(&it.truth, it.bpb, &rb));
                }
                println!("half {half:.2} other {other:.2} one {one_beat:.2}: {}", n.line());
            }
        }
    }
}

/// The owner's own takes (no answer to score against): what the old and the new reader write.
/// `cargo test -p jam --test chords -- --ignored --nocapture owners_takes`
#[test]
#[ignore]
fn owners_takes() {
    let Ok(dirs) = std::fs::read_dir("/Users/lev/Library/Application Support/superjam/recordings/lupe-takes") else { return };
    let mut files: Vec<std::path::PathBuf> = dirs
        .flatten()
        .filter(|d| d.path().extension().map(|e| e == "media").unwrap_or(false))
        .flat_map(|d| std::fs::read_dir(d.path()).into_iter().flatten().flatten().map(|f| f.path()))
        .filter(|p| p.extension().map(|e| e == "wav").unwrap_or(false))
        .collect();
    files.sort();
    for f in files {
        let Ok(mut r) = hound::WavReader::open(&f) else { continue };
        let spec = r.spec();
        let ch = spec.channels as usize;
        let raw: Vec<f32> = match spec.sample_format {
            hound::SampleFormat::Float => r.samples::<f32>().flatten().collect(),
            hound::SampleFormat::Int => {
                let m = (1i64 << (spec.bits_per_sample - 1)) as f32;
                r.samples::<i32>().flatten().map(|x| x as f32 / m).collect()
            }
        };
        let audio: Vec<f32> = raw.chunks(ch).map(|c| c.iter().sum::<f32>() / ch as f32).collect();
        let rate = spec.sample_rate;
        let an = analyze::analyze(&audio, rate, &analyze::AnalyzeOptions::default());
        let name = f.strip_prefix("/Users/lev/Library/Application Support/superjam/recordings/lupe-takes").unwrap_or(&f).display().to_string();
        let Some(g) = an.grid.clone() else {
            println!("{name}: no steady beat found");
            continue;
        };
        let bpb = g.beats_per_bar.max(1);
        let bars = ((g.beat_of(audio.len() as f64 / rate as f64)) / bpb as f64).floor().max(0.0) as u32;
        let new = jam::chords::read(&audio, rate, &g, 0, bars, &jam::key_chord(&an.key.key.name()));
        let names = ["C", "C#", "D", "Eb", "E", "F", "F#", "G", "Ab", "A", "Bb", "B"];
        let mut g0 = g.clone();
        g0.t0 = g.time_of(0.0);
        g0.downbeat = 0;
        let old: Vec<String> = old_window_rate(&audio, rate, &g0, bars)
            .iter()
            .map(|b| b.iter().map(|x| names[x.1 as usize % 12]).collect::<Vec<_>>().join(" "))
            .collect();
        println!(
            "{name}: {:.0} bpm, {bpb}/4, {bars} bars, key {}\n  before (roots): {}\n  now:            {}\n  {}",
            g.bpm,
            an.key.key.name(),
            old.join(" | "),
            new.text(),
            if new.unsure_bars().is_empty() { String::new() } else { format!("not sure of bars {:?}", new.unsure_bars()) }
        );
    }
}
