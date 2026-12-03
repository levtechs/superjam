//! The stem cache: re-rendering a song after a change renders only the pieces that changed,
//! and the assembled stems sound like a whole-song render.

use song::model::{BassPart, DrumPart, NotePart, Section, Song};
use song::perform::{Performance, index, perform};
use render::RATE;
use song::render::{StemCache, stems, stems_cached, stems_cached_in};

fn grooves(words: &str) -> Vec<String> {
    let (c, _) = band::follow::search_words(index().unwrap(), words, 8);
    c.into_iter().filter(|c| index().unwrap().find(&c.id).map(|f| f.meter == (4, 4)).unwrap_or(false)).map(|c| c.id).collect()
}

fn dp() -> DrumPart {
    serde_json::from_str("{}").unwrap()
}

fn test_song() -> Song {
    let g = grooves("rock 120")[0].clone();
    let mut v = Section::new("verse");
    v.bars = 4;
    v.tempo = 120.0;
    v.chords = "E | C#m | A | B".into();
    v.drums = Some(DrumPart { groove: Some(g.clone()), ..dp() });
    v.bass = Some(BassPart::default());
    v.parts.insert("guitar".into(), NotePart { instrument: "guitar".into(), comp: Some("ballad".into()), notes: vec![], vel: 80, octave: 0, level_db: 0.0 });
    let mut c = Section::new("chorus");
    c.bars = 4;
    c.tempo = 120.0;
    c.chords = "A | E | B | C#m B".into();
    c.drums = Some(DrumPart { groove: Some(g), intensity: 0.8, ..dp() });
    c.bass = Some(BassPart::default());
    c.parts.insert("keys".into(), NotePart { instrument: "organ".into(), comp: Some("held".into()), notes: vec![], vel: 70, octave: 0, level_db: 0.0 });
    let mut b = Section::new("bridge");
    b.bars = 4;
    b.tempo = 120.0;
    b.chords = "C#m | A | E | B".into();
    b.bass = Some(BassPart::default());
    b.parts.insert("keys".into(), NotePart { instrument: "organ".into(), comp: Some("held".into()), notes: vec![], vel: 70, octave: 0, level_db: 0.0 });
    Song {
        title: "cache test".into(),
        key: "E".into(),
        seed: 5,
        sections: vec![v, c, b],
        order: vec!["verse".into(), "chorus".into(), "verse".into(), "chorus".into(), "bridge".into()],
        ..Default::default()
    }
}

fn mix(st: &[kit::Stem]) -> Vec<f32> {
    let n = st.iter().map(|s| s.l.len()).max().unwrap_or(0);
    let mut m = vec![0.0f32; n];
    for s in st {
        for (i, (l, r)) in s.l.iter().zip(&s.r).enumerate() {
            m[i] += 0.5 * (l + r);
        }
    }
    m
}

fn db(x: &[f32]) -> f64 {
    let e: f64 = x.iter().map(|v| (*v as f64) * (*v as f64)).sum::<f64>() / x.len().max(1) as f64;
    10.0 * e.max(1e-20).log10()
}

fn span(perf: &Performance, i: usize) -> (usize, usize) {
    let p = &perf.placed[i];
    ((p.start_s * RATE as f64) as usize, ((p.start_s + p.len_s) * RATE as f64) as usize)
}

#[test]
fn second_render_is_identical_and_renders_nothing() {
    let song = test_song();
    let perf = perform(&song).unwrap();
    let mut cache = StemCache::default();
    let a = stems_cached(&song, &perf, RATE, &mut cache).unwrap();
    let first = cache.renders;
    assert!(first > 0);
    // The two verses (and the two choruses) differ only by their place, so some pieces are shared.
    let b = stems_cached(&song, &perf, RATE, &mut cache).unwrap();
    assert_eq!(cache.renders, first, "second pass rendered {:?}", cache.last_rendered);
    assert!(cache.last_rendered.is_empty());
    assert_eq!(a.len(), b.len());
    for (x, y) in a.iter().zip(&b) {
        assert!(x.l == y.l && x.r == y.r, "second pass is not bit-identical");
    }
}

#[test]
fn groove_change_renders_only_that_section() {
    let song = test_song();
    let perf = perform(&song).unwrap();
    let mut cache = StemCache::default();
    stems_cached(&song, &perf, RATE, &mut cache).unwrap();

    let mut changed = song.clone();
    let old = changed.sections[1].drums.as_ref().unwrap().groove.clone();
    let other = grooves("funk 100").into_iter().chain(grooves("rock 120")).find(|g| Some(g) != old.as_ref()).expect("another groove");
    changed.sections[1].drums.as_mut().unwrap().groove = Some(other);
    let perf2 = perform(&changed).unwrap();
    let before = cache.renders;
    stems_cached(&changed, &perf2, RATE, &mut cache).unwrap();
    assert!(cache.renders > before, "the new groove was not rendered");
    // The chorus is places 1 and 3; its neighbours (0, 2, 4) may change only by a fill or a crash.
    for (place, what) in &cache.last_rendered {
        let chorus = [1, 3].contains(place);
        assert!(chorus || what == "drums", "re-rendered {what} at place {place}");
    }
    assert!(cache.last_rendered.iter().all(|(p, _)| *p <= 4));
    // Nothing outside the drums and the bass (which follows the kick) changed.
    assert!(cache.last_rendered.iter().all(|(_, w)| w == "drums" || w == "bass"), "{:?}", cache.last_rendered);
}

#[test]
fn removing_the_last_section_renders_nothing_new_but_the_lead_in() {
    let song = test_song();
    let perf = perform(&song).unwrap();
    let mut cache = StemCache::default();
    stems_cached(&song, &perf, RATE, &mut cache).unwrap();
    let mut less = song.clone();
    less.order.pop();
    let perf2 = perform(&less).unwrap();
    let out = stems_cached(&less, &perf2, RATE, &mut cache).unwrap();
    // Only the drums of the new last place (its fill led into the removed section) and of the
    // ending ring after it (place 4 here: the ring now follows a chorus, not the drumless bridge).
    assert!(cache.last_rendered.iter().all(|(p, w)| (*p == 3 || *p == 4) && w == "drums"), "{:?}", cache.last_rendered);
    let frames = (perf2.total_s * RATE as f64).ceil() as usize;
    assert!(out.iter().all(|s| s.l.len() == frames));
}

#[test]
fn removing_a_repeat_renders_nothing_new() {
    // verse, chorus, verse, chorus -> verse, chorus: the first two places stay as they were.
    let mut song = test_song();
    song.order = vec!["verse".into(), "chorus".into(), "verse".into(), "chorus".into()];
    let perf = perform(&song).unwrap();
    let mut cache = StemCache::default();
    stems_cached(&song, &perf, RATE, &mut cache).unwrap();
    let mut less = song.clone();
    less.order.truncate(2);
    let perf2 = perform(&less).unwrap();
    stems_cached(&less, &perf2, RATE, &mut cache).unwrap();
    assert!(cache.last_rendered.is_empty(), "rendered {:?}", cache.last_rendered);
}

#[test]
fn loudness_matches_whole_render_and_joins_do_not_click() {
    let song = test_song();
    let perf = perform(&song).unwrap();
    let whole = mix(&stems(&song, &perf, RATE).unwrap());
    let mut cache = StemCache::default();
    let st = stems_cached(&song, &perf, RATE, &mut cache).unwrap();
    assert_eq!(st.len(), render::sources::SOURCES.len());
    let cached = mix(&st);
    assert_eq!(whole.len(), cached.len());
    for i in 0..perf.placed.len() {
        let (a, b) = span(&perf, i);
        let (w, c) = (db(&whole[a..b]), db(&cached[a..b]));
        assert!((w - c).abs() < 0.5, "place {i}: whole {w:.2} dB, cached {c:.2} dB");
    }
    // The largest step between samples at each join is no larger than inside the pieces.
    let step = |x: &[f32]| x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    let joins: Vec<usize> = (1..perf.placed.len()).map(|i| span(&perf, i).0).collect();
    let near = |i: usize| joins.iter().any(|j| i + 32 >= *j && i <= j + 32);
    let mut inside = 0.0f32;
    let mut k = 0;
    while k + 1 < cached.len() {
        if !near(k) {
            inside = inside.max((cached[k + 1] - cached[k]).abs());
        }
        k += 1;
    }
    for j in joins {
        let s = step(&cached[j.saturating_sub(32)..(j + 32).min(cached.len())]);
        assert!(s <= inside, "join at {j}: step {s} > {inside} inside the pieces");
    }
}

/// Kept on disk in the project's cache folder: a new cache (the song opened again) reads every piece
/// back and renders none; the sound is within the 16-bit step of the first render; a damaged
/// piece is rendered again.
#[test]
fn opening_again_reads_the_pieces_from_disk() {
    let song = test_song();
    let perf = perform(&song).unwrap();
    let project = std::env::temp_dir().join(format!("sj-open-again-{}.sj", std::process::id()));
    let _ = std::fs::remove_dir_all(&project);
    let mut cache = StemCache::default();
    let a = stems_cached_in(&song, &perf, RATE, &mut cache, Some(&project)).unwrap();
    let rendered = cache.renders;
    cache.flush();
    let dir = song::stem_disk::dir(&project);
    let files: Vec<_> = std::fs::read_dir(&dir).unwrap().flatten().map(|e| e.path()).collect();
    assert_eq!(files.len(), rendered);

    let mut again = StemCache::default();
    let b = stems_cached_in(&song, &perf, RATE, &mut again, Some(&project)).unwrap();
    assert_eq!(again.renders, 0, "rendered {:?}", again.last_rendered);
    assert_eq!(again.from_disk, rendered);
    let peak = a.iter().flat_map(|s| s.l.iter().chain(&s.r)).fold(0f32, |m, x| m.max(x.abs()));
    for (x, y) in a.iter().zip(&b) {
        assert_eq!(x.l.len(), y.l.len());
        for (u, v) in x.l.iter().zip(&y.l).chain(x.r.iter().zip(&y.r)) {
            // Each piece is within half a 16-bit step of its block; a few pieces overlap.
            assert!((u - v).abs() <= 4.0 * peak / 32767.0, "{u} vs {v}");
        }
    }

    // A damaged piece is rendered again, the others still come from disk.
    std::fs::write(&files[0], b"not a piece").unwrap();
    let mut third = StemCache::default();
    stems_cached_in(&song, &perf, RATE, &mut third, Some(&project)).unwrap();
    assert_eq!(third.renders, 1);
    assert_eq!(third.from_disk, rendered - 1);
    third.flush();
    let _ = std::fs::remove_dir_all(song::cache::project_dir(&project));
    let _ = std::fs::remove_dir_all(&project);
}
