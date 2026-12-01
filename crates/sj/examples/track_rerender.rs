//! How long the song's own tracks take to render, cold and after one change.
//! `cargo run --release -p sj --example track_rerender [scratch folder]`. Writes a project there (default: a temp
//! folder), never plays sound. The song is 4:47 with 15 tracks (about 5000 notes, three long recordings, fx, a
//! reverb bus); it is rendered as render_song does and as the window's whole-song path does.

use song::model::{Section, Song};
use song::tracks::{AudioClip, Bus, Clip, Duck, Fx, Key, Note, NoteClip, Track};
use std::collections::BTreeMap;
use std::path::Path;
use std::time::Instant;

const TPQ: i64 = 960;
const BAR: i64 = TPQ * 4;

fn n(at: i64, len: i64, key: Key, vel: u8) -> Note {
    Note { at, len, key, vel, glide: 0 }
}

fn wav(path: &Path, secs: f64, f: f64) {
    let r = render::RATE;
    let spec = hound::WavSpec { channels: 2, sample_rate: r, bits_per_sample: 16, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    let mut seed = 1u32;
    for i in 0..(secs * r as f64) as usize {
        let t = i as f64 / r as f64;
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let noise = (seed >> 9) as f64 / (1u32 << 23) as f64 - 0.5;
        let env = 0.5 + 0.5 * (t * 0.7).sin();
        let v = ((t * f * std::f64::consts::TAU).sin() * 0.3 + noise * 0.05) * env;
        w.write_sample((v * 20000.0) as i16).unwrap();
        w.write_sample((v * 19000.0) as i16).unwrap();
    }
    w.finalize().unwrap();
}

fn fx(block: &str, slider: f32) -> Fx {
    Fx { block: block.into(), slider: Some(slider), ..Default::default() }
}

fn track(id: &str, sound: &str) -> Track {
    Track { id: id.into(), name: id.into(), role: String::new(), sound: sound.into(), out: "master".into(), ..Default::default() }
}

fn notes_clip(id: &str, notes: Vec<Note>) -> Clip {
    Clip::Notes(NoteClip { id: id.into(), notes, ..Default::default() })
}

fn song(dir: &Path) -> Song {
    let secs = [("intro", 8), ("verse", 16), ("chorus", 16), ("bridge", 8), ("outro", 8)];
    let sections: Vec<Section> = secs
        .iter()
        .map(|(id, bars)| {
            let mut s = Section::new(id);
            s.bars = *bars;
            s.tempo = 100.0;
            s.chords = "Am | F | C | G".into();
            s
        })
        .collect();
    let order: Vec<String> = ["intro", "verse", "chorus", "verse", "chorus", "bridge", "chorus", "chorus", "outro"].iter().map(|s| s.to_string()).collect();
    let roots = [57u8, 53, 48, 55];
    let mut tracks: Vec<Track> = Vec::new();
    let mut add = |mut t: Track, make: &dyn Fn(u32) -> Vec<Note>| {
        for (id, bars) in secs {
            t.parts.insert(id.into(), vec![notes_clip(&format!("{}-{id}", t.id), make(bars))]);
        }
        tracks.push(t);
    };
    let row = |r: &str| Key::Row(r.into());
    let mut kick = track("kick", "kit:naked-drums");
    kick.role = "drums".into();
    kick.fx = vec![fx("transient-shaper", 0.4)];
    add(kick, &|bars| (0..bars as i64 * 4).map(|b| n(b * TPQ, 240, row("BD"), 110)).collect());
    let mut snare = track("snare", "kit:club");
    snare.sends.insert("verb".into(), -8.0);
    add(snare, &|bars| (0..bars as i64 * 2).map(|b| n(b * 2 * TPQ + TPQ, 240, row("snare"), 100)).collect());
    let mut hats = track("hats", "kit:naked-drums");
    hats.pan = -0.2;
    add(hats, &|bars| (0..bars as i64 * 16).map(|s| n(s * TPQ / 4, 120, row("HH"), 60 + (s % 4 == 0) as u8 * 30)).collect());
    let mut bass = track("bass", "sub");
    bass.role = "bass".into();
    bass.fx = vec![fx("drive", 0.3)];
    bass.duck = Some(Duck { by: "kick".into(), depth: 0.5, release: 0.5 });
    add(bass, &|bars| (0..bars as i64 * 4).map(|b| n(b * TPQ, TPQ - 60, Key::Pitch(roots[(b / 4 % 4) as usize] - 24), 100)).collect());
    let mut chords = track("chords", "supersaw");
    chords.fx = vec![fx("chorus-wide", 0.5)];
    chords.sends.insert("verb".into(), -6.0);
    chords.duck = Some(Duck { by: "kick".into(), depth: 0.6, release: 1.0 });
    add(chords, &|bars| (0..bars as i64).flat_map(|b| [0u8, 3, 7].map(|i| n(b * BAR, BAR - 120, Key::Pitch(roots[(b % 4) as usize] + i + 12), 80))).collect());
    let mut pluck = track("pluck", "pluck");
    pluck.fx = vec![fx("delay", 0.4)];
    add(pluck, &|bars| (0..bars as i64 * 8).map(|e| n(e * TPQ / 2, TPQ / 2 - 40, Key::Pitch(roots[(e / 8 % 4) as usize] + 24 + [0, 7, 12, 7][(e % 4) as usize]), 90)).collect());
    let mut pad = track("pad", "pad");
    pad.sends.insert("verb".into(), -3.0);
    add(pad, &|bars| (0..bars as i64 / 2).flat_map(|b| [0u8, 7].map(|i| n(b * 2 * BAR, 2 * BAR, Key::Pitch(roots[(b * 2 % 4) as usize] + i), 70))).collect());
    let mut piano = track("piano", "fm-piano");
    piano.fx = vec![fx("tilt", 0.3)];
    add(piano, &|bars| (0..bars as i64 * 2).flat_map(|h| [0u8, 4, 7].map(|i| n(h * 2 * TPQ, TPQ, Key::Pitch(roots[(h / 2 % 4) as usize] + i + 12), 75))).collect());
    let mut stab = track("stab", "brass-stab");
    add(stab.clone(), &|bars| (0..bars as i64).map(|b| n(b * BAR + 3 * TPQ + TPQ / 2, TPQ / 2, Key::Pitch(roots[(b % 4) as usize] + 12), 90)).collect());
    stab.id = "lead".into();
    stab.name = "lead".into();
    stab.sound = "growl".into();
    stab.fx = vec![fx("delay", 0.3), fx("room", 0.3)];
    add(stab, &|bars| (0..bars as i64 * 2).map(|h| n(h * 2 * TPQ, TPQ * 3 / 2, Key::Pitch(69 + [0, 3, 5, 7, 10][(h % 5) as usize]), 95)).collect());
    let mut wob = track("wobble", "wobble");
    wob.level_db = -6.0;
    add(wob, &|bars| (0..bars as i64).map(|b| n(b * BAR, BAR, Key::Pitch(roots[(b % 4) as usize] - 12), 90)).collect());
    let mut reese = track("reese", "reese");
    reese.level_db = -10.0;
    add(reese, &|bars| (0..bars as i64 / 2).map(|b| n(b * 2 * BAR, 2 * BAR, Key::Pitch(roots[(b * 2 % 4) as usize] - 12), 80)).collect());
    // Three long recordings: a vocal over each verse and chorus, a guitar loop, an ambience bed.
    for (id, file, f) in [("vocal", "vocal.wav", 330.0), ("guitar", "guitar.wav", 196.0), ("bed", "bed.wav", 110.0)] {
        wav(&dir.join(file), 60.0, f);
        let mut t = track(id, "");
        t.fx = vec![fx("tilt", 0.2)];
        if id == "vocal" {
            t.fx.push(fx("glue-compress", 0.4));
            t.sends.insert("verb".into(), -6.0);
        }
        for (s, _) in secs {
            if id == "vocal" && !matches!(s, "verse" | "chorus") {
                continue;
            }
            let c = AudioClip { id: format!("{id}-{s}"), file: file.into(), gain_db: -3.0, ..Default::default() };
            t.parts.insert(s.into(), vec![Clip::Audio(c)]);
        }
        tracks.push(t);
    }
    let buses = vec![Bus { name: "verb".into(), fx: vec![fx("reverb", 0.6)], out: "master".into(), ..Default::default() }];
    Song { title: "bench".into(), key: "Am".into(), seed: 7, sections, order, tracks, buses, dir: Some(dir.to_path_buf()), ..Default::default() }
}

/// PROJECT=<folder.sj> TRACK=<name>: the window's whole-song path on a real project, cold, unchanged, then one
/// note of TRACK moved (three times, each a different note).
fn project(p: &std::path::Path) {
    let s = song::store::load(p).unwrap().expect("no song in the project");
    let perf = song::perform(&s).unwrap();
    println!("song: {:.0} s, {} tracks, {} buses", perf.total_s, s.tracks.len(), s.buses.len());
    let d2 = p.to_path_buf();
    let resolve = move |id: &str| sj::song_tools::track_block(&d2, id);
    let window_path = |s: &Song| {
        let t1 = Instant::now();
        let perf = song::perform(s).unwrap();
        let mut stems = song::render::stems(s, &perf, render::RATE).unwrap();
        song::render::add_tracks(s, &perf, &mut stems, Some(&resolve)).unwrap();
        t1.elapsed().as_secs_f64()
    };
    println!("cold                 {:>6.2} s", window_path(&s));
    println!("nothing changed      {:>6.2} s", window_path(&s));
    let name = std::env::var("TRACK").unwrap_or_else(|_| "Organ Bass".into());
    let mut cur = s.clone();
    for i in 0..3 {
        let t = cur.tracks.iter_mut().find(|t| t.name == name || t.id == name).expect("no such track");
        let c = t.parts.values_mut().flat_map(|v| v.iter_mut()).filter_map(|c| if let Clip::Notes(n) = c { Some(n) } else { None }).find(|n| n.notes.len() > i).expect("no notes");
        c.notes[i].vel = c.notes[i].vel.saturating_sub(17).max(1);
        println!("one note of {name} #{i} {:>6.2} s", window_path(&cur));
    }
}

fn main() {
    if let Some(p) = std::env::var_os("PROJECT") {
        return project(std::path::Path::new(&p));
    }
    let dir = std::env::args().nth(1).map(std::path::PathBuf::from).unwrap_or_else(|| std::env::temp_dir().join("sj-track-rerender"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let s = song(&dir);
    let count: usize = s.tracks.iter().map(|t| {
        let perf_ids = ["intro", "verse", "chorus", "verse", "chorus", "bridge", "chorus", "chorus", "outro"];
        perf_ids.iter().map(|id| t.parts.get(*id).map(|cs| cs.iter().map(|c| if let Clip::Notes(n) = c { n.notes.len() } else { 0 }).sum::<usize>()).unwrap_or(0)).sum::<usize>()
    }).sum();
    let perf = song::perform(&s).unwrap();
    println!("song: {:.0} s, {} tracks, {count} notes played", perf.total_s, s.tracks.len());
    let d2 = dir.clone();
    let resolve = move |id: &str| sj::song_tools::track_block(&d2, id);
    // Compile the recipes once so that the first render is not timing the Faust compiler.
    for t in &s.tracks {
        for f in &t.fx {
            resolve(&f.block).unwrap();
        }
    }
    resolve("reverb").unwrap();
    let setup = render::mix::Setup::default();

    // Each path is timed on its own change: WINDOW_FIRST=1 runs the window's path first (render_song then
    // finds the tracks made), otherwise render_song goes first.
    let window_first = std::env::var_os("WINDOW_FIRST").is_some();
    let time = |label: &str, s: &Song| {
        let song_path = || {
            let t0 = Instant::now();
            let r = song::render::render_song_with(s, &setup, Some(&resolve)).unwrap();
            let a = t0.elapsed().as_secs_f64();
            (a, r.audio.l.iter().fold(0f32, |m, v| m.max(v.abs())))
        };
        let window_path = || {
            let t1 = Instant::now();
            let perf = song::perform(s).unwrap();
            let mut stems = song::render::stems(s, &perf, render::RATE).unwrap();
            song::render::add_tracks(s, &perf, &mut stems, Some(&resolve)).unwrap();
            t1.elapsed().as_secs_f64()
        };
        // ONLY=window or ONLY=song times one path alone (to read its memory peak on its own).
        let only = std::env::var("ONLY").unwrap_or_default();
        if only == "window" {
            println!("{label:<38} whole-song path {:>6.2} s", window_path());
            return;
        }
        if only == "song" {
            let (a, _) = song_path();
            println!("{label:<38} render_song {a:>6.2} s");
            return;
        }
        let ((a, peak), b) = if window_first {
            let b = window_path();
            (song_path(), b)
        } else {
            let a = song_path();
            (a, window_path())
        };
        println!("{label:<38} render_song {a:>6.2} s   whole-song path {b:>6.2} s   (peak {peak:.2})");
    };
    time("cold", &s);
    time("again, nothing changed", &s);
    let mut one = s.clone();
    if let Some(Clip::Notes(c)) = one.tracks.iter_mut().find(|t| t.id == "pluck").unwrap().parts.get_mut("chorus").unwrap().first_mut() {
        c.notes[5].key = Key::Pitch(80);
    }
    time("one pluck note in the chorus", &one);
    let mut two = one.clone();
    if let Some(Clip::Notes(c)) = two.tracks.iter_mut().find(|t| t.id == "snare").unwrap().parts.get_mut("verse").unwrap().first_mut() {
        c.notes[3].vel = 60;
    }
    time("one snare hit in the verse (sent to verb)", &two);
    let mut three = two.clone();
    three.tracks.iter_mut().find(|t| t.id == "vocal").unwrap().level_db = -2.0;
    time("vocal level", &three);
    let mut four = three.clone();
    four.tracks.iter_mut().find(|t| t.id == "lead").unwrap().fx[0].slider = Some(0.5);
    time("lead delay slider", &four);
    let _ = BTreeMap::<u8, u8>::new();
}
