//! The bass follows the kick, and a downbeat kick the drummer played a hair
//! early (stored at the very end of the groove) still gives bar one its note.

use band::bass::{BassOptions, builtin_styles, generate_with_kick, parse_chord};
use band::pattern::{DrumHit, Pattern};

#[test]
fn an_early_downbeat_kick_still_gives_the_first_bar_its_note() {
    let styles = builtin_styles();
    let style = styles.iter().find(|s| s.name == "root5").expect("root5 style");
    let chords = vec![parse_chord("Em").unwrap(), parse_chord("C").unwrap()];
    // Two bars of 4/4; the kick of bar one's downbeat was played 0.02 beat early.
    let kick = Pattern {
        bpm: 100.0,
        meter: (4, 4),
        beats: 8.0,
        grid: 4,
        hits: vec![
            DrumHit { beat: 7.98, key: 36, vel: 100 },
            DrumHit { beat: 2.5, key: 36, vel: 90 },
            DrumHit { beat: 4.0, key: 36, vel: 100 },
            DrumHit { beat: 6.5, key: 36, vel: 90 },
        ],
    };
    let o = BassOptions { follow_kick: true, ..BassOptions::default() };
    let notes = generate_with_kick(style, &chords, 100.0, 4.0, 2, &o, Some(&kick), 1);
    let first = notes.iter().map(|n| n.beat).fold(f64::MAX, f64::min);
    assert!(first >= 0.0 && first < 0.2, "bar one has no note on its downbeat: first note at beat {first}");
    assert!(notes.iter().any(|n| (n.beat - 4.0).abs() < 0.2), "bar two lost its downbeat");
    // The early kick is not also played as a note at the end of bar two.
    assert!(!notes.iter().any(|n| n.beat > 7.8), "a stray note at the end: {:?}", notes.iter().map(|n| n.beat).collect::<Vec<_>>());
}
