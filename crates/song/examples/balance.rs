//! Prints how the default balance sits on a rock section (drums, bass,
//! guitar, keys): octave bands against pink, kick against bass, per source.
//!
//! cargo run -p song --example balance

use song::balance::{OCTAVES, band_name, bass_under_kick, low_db, pink};
use song::model::{BassPart, DrumPart, NotePart, Section, Song};
use song::render::{heard, render_song};

fn main() -> anyhow::Result<()> {
    let s = rock(std::env::args().nth(1).as_deref().unwrap_or("keys"));
    let mut setup = render::mix::Setup::default();
    // GAINS="guitar:-12,bass:-6" tries other levels.
    for kv in std::env::var("GAINS").unwrap_or_default().split(',').filter(|x| !x.is_empty()) {
        let (k, v) = kv.split_once(':').unwrap();
        setup.gains_db.insert(k.to_string(), v.parse().unwrap());
    }
    let r = render_song(&s, &setup)?;
    let rate = render::RATE;
    let row = |name: &str, st: &kit::Stem| {
        let p = pink(st, rate);
        let lv = render::measure::lufs(st, rate);
        println!("{name:>10} {lv:6.1} LUFS  {}", p.iter().zip(OCTAVES).map(|(d, lo)| format!("{}:{d:+.1}", band_name(lo))).collect::<Vec<_>>().join(" "));
    };
    row("mix", &r.audio);
    let h = heard(&r.loops, &setup)?;
    for (i, src) in render::sources::SOURCES.iter().enumerate() {
        let st = h.stem(i);
        if st.l.iter().any(|v| *v != 0.0) {
            row(src, &st);
            println!("{:>10} low {:.1} dB", "", low_db(&st, rate));
        }
    }
    let ix = |n: &str| render::sources::source_index(n).unwrap();
    println!("bass under kick: {:?} dB", bass_under_kick(&h.stem(ix("kick")), &h.stem(ix("bass")), rate));
    Ok(())
}

pub fn rock(keys: &str) -> Song {
    let (c, _) = band::follow::search_words(song::perform::index().unwrap(), "rock 120", 5);
    let g = c.into_iter().find(|c| song::perform::index().unwrap().find(&c.id).map(|f| f.meter == (4, 4)).unwrap_or(false)).expect("a groove").id;
    let mut v = Section::new("chorus");
    v.bars = 8;
    v.tempo = 120.0;
    v.chords = "E | C#m | A | B | E | C#m | A | B".into();
    v.drums = Some(DrumPart { groove: Some(g), intensity: 0.8, ..serde_json::from_str("{}").unwrap() });
    v.bass = Some(BassPart::default());
    v.parts.insert("guitar".into(), NotePart { instrument: "guitar".into(), comp: Some("strum8".into()), notes: vec![], vel: 90, octave: 0, level_db: 0.0 });
    v.parts.insert("keys".into(), NotePart { instrument: keys.into(), comp: Some("held".into()), notes: vec![], vel: 75, octave: 0, level_db: 0.0 });
    Song { title: "balance".into(), key: "E".into(), seed: 5, sections: vec![v], order: vec!["chorus".into()], ..Default::default() }
}
