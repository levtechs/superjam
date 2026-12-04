use super::*;
use crate::model::Section;
use crate::tracks::{KitRow, Lfo, LfoShape, Point, Shape, Zone};

const R: u32 = 48_000;
/// How close a rendered sample comes to the exact value: tracks are kept as 16-bit pieces scaled to each
/// piece's peak (about 1/32767 of it).
const Q: f32 = 1e-4;

fn tmp(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("sj-track-render-{}-{name}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn wav(path: &Path, x: &[f32]) {
    let spec = hound::WavSpec { channels: 1, sample_rate: R, bits_per_sample: 32, sample_format: hound::SampleFormat::Float };
    let mut w = hound::WavWriter::create(path, spec).unwrap();
    for v in x {
        w.write_sample(*v).unwrap();
    }
    w.finalize().unwrap();
}

fn sine(f: f64, n: usize) -> Vec<f32> {
    (0..n).map(|i| (std::f64::consts::TAU * f * i as f64 / R as f64).sin() as f32 * 0.5).collect()
}

/// One empty section of `bars` bars at 120 (two seconds a bar), played once, ending dead.
fn song(dir: &Path, bars: u32) -> Song {
    let mut s = Section::new("a");
    s.bars = bars;
    s.tempo = 120.0;
    Song { sections: vec![s], order: vec!["a".into()], ending: "stop".into(), dir: Some(dir.to_path_buf()), ..Default::default() }
}

fn track(id: &str, sound: &str, clips: Vec<Clip>) -> Track {
    let mut t = Track { id: id.into(), name: id.into(), sound: sound.into(), out: "master".into(), ..Default::default() };
    t.parts.insert("a".into(), clips);
    t
}

fn note(at: i64, len: i64, key: Key, vel: u8) -> crate::tracks::Note {
    crate::tracks::Note { at, len, key, vel, glide: 0 }
}

fn notes(id: &str, ns: Vec<crate::tracks::Note>) -> Clip {
    Clip::Notes(NoteClip { id: id.into(), notes: ns, ..Default::default() })
}

fn audio(id: &str, file: &str) -> AudioClip {
    AudioClip { id: id.into(), file: file.into(), fade_in_s: Some(0.0), fade_out_s: Some(0.0), ..Default::default() }
}

fn mix(s: &Song) -> FreeMix {
    let perf = crate::perform::perform(s).unwrap();
    render(s, &perf, R, None).unwrap().expect("a mix")
}

fn crossings(x: &[f32]) -> usize {
    x.windows(2).filter(|w| w[0] <= 0.0 && w[1] > 0.0).count()
}

#[test]
fn kit_rows_round_robin_and_choke() {
    let d = tmp("kit");
    wav(&d.join("kick.wav"), &vec![0.5; 1000]);
    wav(&d.join("kick2.wav"), &vec![0.25; 1000]);
    wav(&d.join("open.wav"), &vec![0.4; 24000]);
    wav(&d.join("closed.wav"), &vec![0.1; 1000]);
    let mut lib = Library::default();
    let mut k = KitDef { id: "mine".into(), ..Default::default() };
    k.rows.insert("kick".into(), KitRow { file: "kick.wav".into(), alt: vec!["kick2.wav".into()], vel_amount: 1.0, ..Default::default() });
    k.rows.insert("open-hat".into(), KitRow { file: "open.wav".into(), choke: "hat".into(), vel_amount: 1.0, ..Default::default() });
    k.rows.insert("hat".into(), KitRow { file: "closed.wav".into(), choke: "hat".into(), vel_amount: 0.0, ..Default::default() });
    lib.kits.insert("mine".into(), k);
    lib.save(&d).unwrap();
    let mut s = song(&d, 1);
    let row = |r: &str| Key::Row(r.into());
    // Kick on beat 2 and beat 3 (the second plays the other file), at full and half velocity; an open hat on
    // beat 1 cut by a closed hat a quarter second later.
    s.tracks.push(track("t1", "kit:mine", vec![notes("c1", vec![note(960, 240, row("kick"), 127), note(1920, 240, row("kick"), 127), note(0, 240, row("open-hat"), 127), note(480, 240, row("hat"), 10)])]));
    let m = mix(&s);
    let l = &m.stereo.l;
    // One bar (2 s) and the three seconds a stopped song is left to ring.
    assert_eq!(l.len(), 5 * R as usize);
    assert_eq!(l[23_999], 0.0);
    assert!((l[24_000 + 10] - 0.5).abs() < Q, "{}", l[24_010]);
    assert!((l[48_000 + 10] - 0.25).abs() < Q, "{}", l[48_010]);
    // The open hat is on until the closed hat comes in, then gone 5 ms later; the closed hat ignores velocity.
    assert!((l[100] - 0.4).abs() < Q);
    assert!((l[12_000 + 400] - 0.1).abs() < Q, "{}", l[12_400]);
    assert!((l[11_000] - 0.4).abs() < Q);
    assert_eq!(m.stereo.l, m.stereo.r);
}

#[test]
fn sampler_moves_pitch_and_ends_notes() {
    let d = tmp("sampler");
    wav(&d.join("a.wav"), &sine(441.0, 2 * R as usize));
    let mut lib = Library::default();
    lib.samplers.insert("s".into(), SamplerDef { id: "s".into(), zones: vec![Zone { file: "a.wav".into(), root: 69, lo: 0, hi: 127, vel_lo: 1, vel_hi: 127, ..Default::default() }], release_s: 0.05, attack_s: 0.0, oneshot: false });
    lib.save(&d).unwrap();
    let mut s = song(&d, 1);
    // An octave up, half a second long, from the start.
    s.tracks.push(track("t1", "sampler:s", vec![notes("c", vec![note(0, 960, Key::Pitch(81), 127)])]));
    let m = mix(&s);
    let l = &m.stereo.l;
    let n = crossings(&l[0..R as usize / 4]);
    assert!((218..=224).contains(&n), "{n} rises in a quarter second");
    let after = l[(0.56 * R as f64) as usize..].iter().fold(0f32, |a, v| a.max(v.abs()));
    assert_eq!(after, 0.0);
    assert!(l[(0.52 * R as f64) as usize..(0.53 * R as f64) as usize].iter().any(|v| v.abs() > 0.01), "the release rings");
}

#[test]
fn audio_clip_reverse_semitones_speed_loop() {
    let d = tmp("audio");
    let ramp: Vec<f32> = (0..R as usize).map(|i| i as f32 / R as f32).collect();
    wav(&d.join("ramp.wav"), &ramp);
    wav(&d.join("sine.wav"), &sine(300.0, R as usize));
    let one = |c: AudioClip| {
        let mut s = song(&d, 2);
        s.tracks.push(track("t1", "", vec![Clip::Audio(c)]));
        mix(&s).stereo.l
    };
    // As it is, a beat in.
    let l = one(AudioClip { at: 960, ..audio("c", "ramp.wav") });
    assert_eq!(l[23_999], 0.0);
    assert!((l[24_000 + 1000] - 1000.0 / 48000.0).abs() < Q);
    assert_eq!(l[24_000 + 48_000 + 10], 0.0);
    // Turned round.
    let l = one(AudioClip { reverse: true, ..audio("c", "ramp.wav") });
    assert!((l[1000] - (47_999.0 - 1000.0) / 48000.0).abs() < Q, "{}", l[1000]);
    // A cut: from 0.25 s, 0.5 s long; then a click guard when the fades are left out.
    let l = one(AudioClip { src_start_s: 0.25, len_s: Some(0.5), ..audio("c", "ramp.wav") });
    assert!((l[100] - (12_100.0 / 48000.0)).abs() < Q);
    assert_eq!(l[24_000 + 5], 0.0);
    let l = one(AudioClip { fade_in_s: None, ..audio("c", "ramp.wav") });
    assert!(l[120] < 120.0 / 48000.0 * 0.6);
    // Up an octave, same length.
    let l = one(AudioClip { semitones: 12.0, ..audio("c", "sine.wav") });
    let n = crossings(&l[4800..43_200]);
    assert!((470..=490).contains(&n), "{n} rises in 0.8 s");
    assert!(l[(0.99 * R as f64) as usize..R as usize].iter().any(|v| v.abs() > 0.05), "it still plays at the end");
    // A tape stop: speed 1 down to 0 over the clip's second; the read position is u - u²/2.
    let l = one(AudioClip { speed: Some([1.0, 0.0]), ..audio("c", "ramp.wav") });
    assert!((l[24_000] - 0.375).abs() < 1e-3, "{}", l[24_000]);
    assert!((l[47_000] - 0.4999).abs() < 2e-3, "{}", l[47_000]);
    // Looped to fill one bar (2 s): the second pass starts again from the beginning.
    let l = one(AudioClip { len_s: Some(0.5), loop_bars: Some(1.0), ..audio("c", "ramp.wav") });
    assert!((l[24_000 + 1000] - 1000.0 / 48000.0).abs() < 1e-4, "{}", l[25_000]);
    assert!((l[72_000 + 1000] - 1000.0 / 48000.0).abs() < 1e-4);
    assert_eq!(l[96_000 + 10], 0.0);
    // Played at 60 bpm in a 120 section: stretched to half its length.
    let l = one(AudioClip { played_bpm: Some(60.0), ..audio("c", "sine.wav") });
    assert!(l[(0.45 * R as f64) as usize..(0.49 * R as f64) as usize].iter().any(|v| v.abs() > 0.05));
    assert!(l[(0.51 * R as f64) as usize..].iter().all(|v| v.abs() < Q));
    // Gain points: 0 dB at the start, -20 dB a beat in.
    let l = one(AudioClip { file: "ramp.wav".into(), gain_points: vec![[0.0, 0.0], [960.0, -20.0]], ..audio("c", "ramp.wav") });
    let at = 36_000;
    assert!((l[at] / (at as f32 / 48000.0) - 0.1).abs() < 1e-3);
}

#[test]
fn audio_clip_tempo_fades_and_speed() {
    let d = tmp("audio2");
    wav(&d.join("ones.wav"), &vec![0.5; R as usize]);
    wav(&d.join("sine.wav"), &sine(300.0, R as usize));
    let one = |c: AudioClip| {
        let mut s = song(&d, 2);
        s.tracks.push(track("t1", "", vec![Clip::Audio(c)]));
        mix(&s).stereo.l
    };
    // Played at 60 a minute in a 120 section: half as long, the same pitch (300 rises a second).
    let l = one(AudioClip { played_bpm: Some(60.0), ..audio("c", "sine.wav") });
    let n = crossings(&l[2400..21_600]);
    assert!((110..=130).contains(&n), "{n} rises in 0.4 s");
    // Played at 240: twice as long, the same pitch.
    let l = one(AudioClip { played_bpm: Some(240.0), ..audio("c", "sine.wav") });
    assert!(l[(1.9 * R as f64) as usize..(1.98 * R as f64) as usize].iter().any(|v| v.abs() > 0.05));
    let n = crossings(&l[48_000..86_400]);
    assert!((230..=250).contains(&n), "{n} rises in 0.8 s");
    // A fade in of 0.1 s and a fade out of 0.2 s: half way up at 0.05 s, full in the middle, half way down 0.1 s
    // before the end.
    let l = one(AudioClip { fade_in_s: Some(0.1), fade_out_s: Some(0.2), ..audio("c", "ones.wav") });
    assert!(l[0].abs() < 0.01);
    assert!((l[2400] - 0.25).abs() < 0.05, "{}", l[2400]);
    assert!((l[24_000] - 0.5).abs() < 1e-4);
    assert!((l[43_200] - 0.25).abs() < 0.05, "{}", l[43_200]);
    // A fade of 0 is no fade at all: full from the first sample.
    let l = one(AudioClip { fade_in_s: Some(0.0), fade_out_s: Some(0.0), ..audio("c", "ones.wav") });
    assert!((l[0] - 0.5).abs() < 1e-4 && (l[47_999] - 0.5).abs() < 1e-4, "{} {}", l[0], l[47_999]);
    // Twice as fast all the way: an octave up and half as long.
    let l = one(AudioClip { speed: Some([2.0, 2.0]), ..audio("c", "sine.wav") });
    let n = crossings(&l[2400..21_600]);
    assert!((230..=250).contains(&n), "{n} rises in 0.4 s");
    assert!(l[(0.51 * R as f64) as usize..].iter().all(|v| v.abs() < 1e-6));
}

#[test]
fn clips_play_past_their_section() {
    let d = tmp("past");
    wav(&d.join("long.wav"), &vec![0.3; 5 * R as usize]);
    let mut s = song(&d, 1);
    let mut b = Section::new("b");
    b.bars = 2;
    b.tempo = 120.0;
    s.sections.push(b);
    s.order.push("b".into());
    s.tracks.push(track("t1", "", vec![Clip::Audio(audio("c", "long.wav"))]));
    let l = mix(&s).stereo.l;
    assert_eq!(l.len(), 9 * R as usize);
    assert!((l[(4.5 * R as f64) as usize] - 0.3).abs() < 1e-6);
    assert_eq!(l[(5.5 * R as f64) as usize], 0.0);
}

fn dc(d: &Path) -> Clip {
    wav(&d.join("dc.wav"), &vec![0.5; 2 * R as usize]);
    Clip::Audio(audio("c", "dc.wav"))
}

#[test]
fn level_curve_pan_and_mute() {
    let d = tmp("curve");
    let mut s = song(&d, 1);
    let mut t = track("t1", "", vec![dc(&d)]);
    t.curves.insert("a".into(), vec![Curve { param: "level".into(), points: vec![Point { at: 0, value: 0.0, shape: Shape::Lin }, Point { at: 1920, value: -12.0, shape: Shape::Lin }], lfos: vec![] }]);
    s.tracks.push(t);
    let l = mix(&s).stereo.l;
    assert!((l[100] - 0.5).abs() < 3e-3);
    // Half way through the ramp: -6 dB.
    assert!((l[24_000] - 0.5 * db(-6.0)).abs() < 2e-3, "{}", l[24_000]);
    assert!((l[60_000] - 0.5 * db(-12.0)).abs() < 1e-3);
    // Hard left: all of it on the left, at +3 dB.
    s.tracks[0].curves.clear();
    s.tracks[0].pan = -1.0;
    let m = mix(&s);
    assert!((m.stereo.l[100] - 0.5 * std::f32::consts::SQRT_2).abs() < 1e-4);
    assert!(m.stereo.r[100].abs() < 1e-6);
    s.tracks[0].mute = true;
    assert!(mix(&s).stereo.l.iter().all(|v| *v == 0.0));
    // A soloed track leaves the others out.
    s.tracks[0].mute = false;
    let mut other = track("t2", "", vec![dc(&d)]);
    other.solo = true;
    other.level_db = -6.0;
    s.tracks.push(other);
    let m = mix(&s);
    assert!((m.stereo.l[100] - 0.5 * db(-6.0)).abs() < 1e-4);
}

#[test]
fn duck_dips_at_each_note() {
    let d = tmp("duck");
    wav(&d.join("click.wav"), &vec![0.0; 100]);
    let mut lib = Library::default();
    let mut k = KitDef { id: "k".into(), ..Default::default() };
    k.rows.insert("kick".into(), KitRow { file: "click.wav".into(), vel_amount: 1.0, ..Default::default() });
    lib.kits.insert("k".into(), k);
    lib.save(&d).unwrap();
    let mut s = song(&d, 1);
    let mut pad = track("pad", "", vec![dc(&d)]);
    pad.duck = Some(Duck { by: "kick".into(), depth: 0.8, release: 0.5 });
    s.tracks.push(pad);
    let mut kick = track("t2", "kit:k", vec![notes("n", vec![note(960, 100, Key::Row("kick".into()), 100)])]);
    kick.name = "Kick".into();
    s.tracks.push(kick);
    let l = mix(&s).stereo.l;
    assert!((l[23_000] - 0.5).abs() < 1e-6);
    // 3 ms down, then back over half a beat (0.25 s).
    let low = 24_000 + 144;
    assert!((l[low] - 0.5 * 0.2).abs() < 1e-3, "{}", l[low]);
    assert!((l[low + 6000] - 0.5 * 0.6).abs() < 1e-2, "{}", l[low + 6000]);
    assert!((l[low + 12_100] - 0.5).abs() < 1e-6);
}

#[test]
fn bus_with_a_send_and_a_group() {
    let d = tmp("bus");
    let mut s = song(&d, 1);
    let mut t = track("t1", "", vec![dc(&d)]);
    t.sends.insert("room".into(), -6.0);
    s.tracks.push(t);
    s.buses.push(Bus { name: "room".into(), level_db: -6.0, out: "master".into(), ..Default::default() });
    let l = mix(&s).stereo.l;
    assert!((l[100] - (0.5 + 0.5 * db(-12.0))).abs() < 1e-4, "{}", l[100]);
    s.buses[0].mute = true;
    assert!((mix(&s).stereo.l[100] - 0.5).abs() < 1e-6);
    // A group: the track goes only through the bus, which feeds another bus.
    s.buses[0].mute = false;
    s.buses.push(Bus { name: "all".into(), level_db: -3.0, out: "master".into(), ..Default::default() });
    s.buses[0].out = "all".into();
    s.tracks[0].sends.clear();
    s.tracks[0].out = "room".into();
    assert!((mix(&s).stereo.l[100] - 0.5 * db(-9.0)).abs() < 1e-4);
    s.buses[1].out = "room".into();
    let perf = crate::perform::perform(&s).unwrap();
    assert!(render(&s, &perf, R, None).is_err());
}

#[test]
fn unchanged_tracks_come_from_the_cache() {
    let d = tmp("cache");
    let mut s = song(&d, 2);
    let _ = dc(&d);
    s.tracks.push(track("t2", "", vec![Clip::Audio(AudioClip { at: 960, ..audio("c", "dc.wav") })]));
    // A tone, not a steady level, so the loudness reading (which ignores a steady offset) has something to read.
    wav(&d.join("tone.wav"), &sine(1000.0, 2 * R as usize));
    s.tracks.insert(0, track("t1", "", vec![Clip::Audio(audio("c", "tone.wav"))]));
    let a = mix(&s);
    s.tracks[1].level_db = -3.0;
    let b = mix(&s);
    assert_eq!(a.tracks[0].1.l, b.tracks[0].1.l);
    assert_ne!(a.tracks[1].1.l, b.tracks[1].1.l);
    let perf = crate::perform::perform(&s).unwrap();
    let m = meters(&s, &perf, &b, R);
    assert_eq!(m.len(), 2);
    assert!((m[0].peak_db - 20.0 * 0.5f32.log10()).abs() < 1e-3);
    assert_eq!(m[0].sections.len(), 1);
    assert!(m[0].sections[0].2 > -20.0 && m[0].sections[0].2 < 0.0);
}

#[test]
fn a_new_process_reads_the_piece_files() {
    let d = tmp("disk");
    let mut s = song(&d, 2);
    wav(&d.join("tone.wav"), &sine(440.0, 3 * R as usize));
    s.tracks.push(track("t1", "", vec![Clip::Audio(audio("c", "tone.wav"))]));
    let a = mix(&s);
    let pieces = crate::cache::project_dir(&d).join("pieces");
    assert!(std::fs::read_dir(&pieces).unwrap().count() > 0, "no piece files written");
    forget_memory();
    let b = mix(&s);
    assert!(DISK_LOADS.lock().unwrap().contains(&pieces), "the second render did not read the files");
    assert_eq!(a.stereo.l, b.stereo.l);
    assert_eq!(a.stereo.r, b.stereo.r);
    // A file that does not read back whole is skipped, and the track is rendered again.
    for e in std::fs::read_dir(&pieces).unwrap().flatten() {
        let data = std::fs::read(e.path()).unwrap();
        std::fs::write(e.path(), &data[..data.len() / 2]).unwrap();
    }
    forget_memory();
    let c = mix(&s);
    assert_eq!(a.stereo.l, c.stereo.l);
}

#[test]
fn a_song_without_tracks_has_no_mix() {
    let d = tmp("none");
    let s = song(&d, 1);
    let perf = crate::perform::perform(&s).unwrap();
    assert!(render(&s, &perf, R, None).unwrap().is_none());
}

#[test]
fn builtin_kits_are_found() {
    assert!(builtin_kit_dir("club").is_some());
    assert_eq!(naked_key("kick"), Some(36));
    assert_eq!(naked_key("HH"), Some(42));
    assert_eq!(naked_key("K49"), Some(49));
}

/// A long song with many tracks: how long the first render and a one-note change take.
#[test]
fn many_tracks_timing() {
    let d = tmp("big");
    wav(&d.join("loop.wav"), &sine(220.0, 2 * R as usize));
    wav(&d.join("hit.wav"), &sine(80.0, R as usize / 4));
    let mut lib = Library::default();
    let mut k = KitDef { id: "k".into(), ..Default::default() };
    k.rows.insert("kick".into(), KitRow { file: "hit.wav".into(), vel_amount: 1.0, ..Default::default() });
    lib.kits.insert("k".into(), k);
    lib.save(&d).unwrap();
    let mut s = song(&d, 8);
    s.sections[0].id = "a".into();
    // 8 bars at 120 = 16 s, played 19 times: about 5 minutes.
    s.order = vec!["a".into(); 19];
    for i in 0..20 {
        let t = if i % 2 == 0 {
            track(&format!("t{i}"), "", vec![Clip::Audio(AudioClip { loop_bars: Some(8.0), ..audio("c", "loop.wav") })])
        } else {
            track(&format!("t{i}"), "kit:k", vec![notes("n", (0..32).map(|b| note(b * 960, 100, Key::Row("kick".into()), 100)).collect())])
        };
        s.tracks.push(t);
    }
    let perf = crate::perform::perform(&s).unwrap();
    let t0 = std::time::Instant::now();
    render(&s, &perf, R, None).unwrap();
    let first = t0.elapsed().as_secs_f64();
    if let Clip::Notes(n) = &mut s.tracks[1].parts.get_mut("a").unwrap()[0] {
        n.notes[3].vel = 90;
    }
    let t0 = std::time::Instant::now();
    render(&s, &perf, R, None).unwrap();
    let again = t0.elapsed().as_secs_f64();
    eprintln!("20 tracks, {:.0} s of song: first {first:.2} s, one note changed {again:.3} s", perf.total_s);
    // Tracks without blocks are put together from their clips on every render, so when the clips are as
    // quick to make as these, a change costs about what the first render did; it must not cost more.
    assert!(again < first * 1.5 + 0.2, "first {first:.3} s, again {again:.3} s");
}


#[test]
fn sound_curves_move_a_synth_control() {
    let d = tmp("soundcurve");
    let i = inst::load("wobble").expect("wobble loads");
    let ctl = i.controls().into_iter().next().expect("wobble has a control");
    let mut s = song(&d, 1);
    s.tracks.push(track("t1", "wobble", vec![notes("n", vec![note(0, 3840, Key::Pitch(40), 100)])]));
    let still = mix(&s).stereo;
    let curve = Curve { param: format!("sound:{}", ctl.name), points: vec![Point { at: 0, value: ctl.min, shape: Shape::Lin }, Point { at: 3840, value: ctl.max, shape: Shape::Lin }], lfos: vec![] };
    s.tracks[0].curves.insert("a".into(), vec![curve]);
    let moved = mix(&s);
    assert!(moved.notes.is_empty(), "{:?}", moved.notes);
    let diff = still.l.iter().zip(&moved.stereo.l).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(diff > 1e-3, "the control did not change the sound ({diff})");
    // A kit has no controls: the curve is left out with a note, the sound stays.
    let mut k = song(&d, 1);
    let mut t = track("t2", "kit:naked-drums", vec![notes("n", vec![note(0, 240, Key::Row("BD".into()), 100)])]);
    t.curves.insert("a".into(), vec![Curve { param: "sound:cutoff".into(), points: vec![Point { at: 0, value: 1.0, shape: Shape::Lin }], lfos: vec![] }]);
    k.tracks.push(t);
    let m = mix(&k);
    assert!(m.notes.iter().any(|n| n.contains("only a synth")), "{:?}", m.notes);
    assert!(m.stereo.l.iter().any(|v| v.abs() > 0.01));
}

#[test]
fn glide_slides_from_the_note_before() {
    let d = tmp("glide");
    // 120 a minute: 960 ticks is half a second.
    let two = |glide: i64| {
        let mut s = song(&d, 1);
        let mut b = note(960, 960, Key::Pitch(43), 100);
        b.glide = glide;
        // A gap before the second note: without the glide the synth starts it again.
        s.tracks.push(track("t1", "sub", vec![notes("n", vec![note(0, 840, Key::Pitch(36), 100), b])]));
        mix(&s)
    };
    let (plain, glided) = (two(0), two(60));
    assert!(glided.notes.is_empty(), "{:?}", glided.notes);
    let half = R as usize / 2;
    // The same until the first note would have ended, different after (it is held into the second, which slides).
    let before = plain.stereo.l[..half - R as usize / 16 - 512].iter().zip(&glided.stereo.l[..half - R as usize / 16 - 512]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(before < Q, "{before}");
    let after = plain.stereo.l[half..half + R as usize / 4].iter().zip(&glided.stereo.l[half..half + R as usize / 4]).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
    assert!(after > 1e-3, "{after}");
    // A kit cannot glide: it says so and plays the hits.
    let mut k = song(&d, 1);
    let mut hit = note(480, 240, Key::Row("SD".into()), 100);
    hit.glide = 30;
    k.tracks.push(track("t2", "kit:naked-drums", vec![notes("n", vec![note(0, 240, Key::Row("BD".into()), 100), hit])]));
    let m = mix(&k);
    assert!(m.notes.iter().any(|n| n.contains("glides")), "{:?}", m.notes);
}

#[test]
fn section_loops_run_track_blocks() {
    let _one_at_a_time = BLOCKS.lock().unwrap_or_else(|e| e.into_inner());
    let d = tmp("secloop");
    let mut s = song(&d, 2);
    wav(&d.join("click.wav"), &{
        let mut x = vec![0.0; 4800];
        x[0] = 0.8;
        x
    });
    let mut t = track("t1", "", vec![Clip::Audio(AudioClip { fade_in_s: Some(0.0), fade_out_s: Some(0.0), ..audio("c", "click.wav") })]);
    t.fx.push(Fx { block: "echo".into(), slider: Some(1.0), ..Default::default() });
    s.tracks.push(t);
    let def = echo_block();
    let resolve = move |_: &str| -> Result<(BlockDef, String)> { Ok((def.clone(), "echo-1".into())) };
    let n = render::sources::SOURCES.len();
    let with = crate::render::section_loops_with(&s, "a", Some(&resolve)).unwrap();
    let st = &with.tracks[n];
    assert!(st.l[0].abs() > 0.5, "{}", st.l[0]);
    assert!(st.l[4800].abs() > 0.5, "the echo: {}", st.l[4800]);
    // A block that cannot be found: the track still plays, without it.
    let without = crate::render::section_loops(&s, "a").unwrap();
    let st = &without.tracks[n];
    assert!(st.l[0].abs() > 0.5);
    assert!(st.l[4800].abs() < 1e-6);
}

#[test]
fn inputs_stamp_follows_the_files_tracks_read() {
    let d = tmp("stamp");
    let mut s = song(&d, 1);
    assert_eq!(inputs_stamp(&s), 0, "no tracks, nothing to follow");
    wav(&d.join("a.wav"), &[0.1; 100]);
    let mut t = track("t1", "", vec![Clip::Audio(audio("c", "a.wav"))]);
    t.fx.push(Fx { block: "mine".into(), ..Default::default() });
    s.tracks.push(t);
    let a = inputs_stamp(&s);
    assert_eq!(a, inputs_stamp(&s));
    std::fs::write(d.join("library.json"), "{}").unwrap();
    let b = inputs_stamp(&s);
    assert_ne!(a, b, "library.json");
    std::fs::create_dir_all(d.join("blocks/mine/v1")).unwrap();
    std::fs::write(d.join("blocks/mine/v1/manifest.json"), "{}").unwrap();
    let c = inputs_stamp(&s);
    assert_ne!(b, c, "a block");
    wav(&d.join("a.wav"), &[0.2; 300]);
    assert_ne!(c, inputs_stamp(&s), "an audio file");
}

/// Tests that run blocks take turns: one counts how many pieces ran.
static BLOCKS: std::sync::Mutex<()> = std::sync::Mutex::new(());

fn echo_block() -> BlockDef {
    let dir = tmp("echo-block");
    let c = pedal::faust::compile(
        r#"import("stdfaust.lib");
process = _ <: _, (@(4800) * hslider("mix", 0, 0, 1, 0.01)) :> _;"#,
        "echo",
        &dir,
    )
    .unwrap_or_else(|e| panic!("the echo did not compile: {}", e.message));
    let m: pedal::manifest::Manifest = serde_json::from_str(
        r#"{"id":"echo","name":"Echo","description":"One echo.","target":"guitar","match_loudness":false,
            "slider":{},"params":[{"param":"mix","points":[[0,0],[1,1]]}]}"#,
    )
    .unwrap();
    BlockDef::from_parts(m, &c).unwrap()
}

#[test]
fn blocks_run_in_pieces_that_match_one_long_run_and_only_changed_pieces_run_again() {
    let _one_at_a_time = BLOCKS.lock().unwrap_or_else(|e| e.into_inner());
    let d = tmp("fx-pieces");
    // 20 bars at 120: 40 s, three pieces.
    let mut s = song(&d, 20);
    let x: Vec<f32> = (0..40 * R as usize).map(|i| ((i as f32 * 0.37).sin() * (i as f32 * 0.0013).cos()) * 0.3).collect();
    wav(&d.join("long.wav"), &x);
    let mut t = track("t1", "", vec![Clip::Audio(audio("c", "long.wav")), Clip::Audio(AudioClip { at: 67200, len_s: Some(1.0), ..audio("end", "long.wav") })]);
    t.fx.push(Fx { block: "echo".into(), slider: Some(1.0), ..Default::default() });
    s.tracks.push(t);
    let def = echo_block();
    let resolve = move |_: &str| -> Result<(BlockDef, String)> { Ok((def.clone(), "echo-1".into())) };
    let go = |s: &Song| {
        let perf = crate::perform::perform(s).unwrap();
        render(s, &perf, R, Some(&resolve)).unwrap().unwrap()
    };
    let runs = || FX_RUNS.load(std::sync::atomic::Ordering::Relaxed);
    let before = runs();
    let a = go(&s);
    let cold = runs() - before;
    assert!(cold >= 3, "{cold} pieces");
    // The same as running the block over the whole song in one go.
    let mut dry_song = s.clone();
    dry_song.tracks[0].fx.clear();
    let dry = go(&dry_song).tracks[0].1.l.clone();
    let mut whole = BlockRt::new(&echo_block(), R, false).unwrap();
    whole.budget = f32::INFINITY;
    whole.set_slider(1.0);
    whole.snap();
    let (mut wl, mut wr) = (dry.clone(), dry.clone());
    for (l, r) in wl.chunks_mut(64).zip(wr.chunks_mut(64)) {
        whole.process(l, r);
    }
    let out = &a.tracks[0].1.l;
    let worst = out.iter().zip(&wl).map(|(a, b)| (a - b).abs()).fold(0f32, f32::max);
    assert!(worst < 1e-4, "pieces differ from one run by {worst}");
    assert!((out[4800 + 3] - (dry[4800 + 3] + dry[3])).abs() < 0.02);
    // Nothing changed: no piece runs.
    let before = runs();
    let b = go(&s);
    assert_eq!(runs(), before);
    assert_eq!(a.stereo.l, b.stereo.l);
    // The clip near the end quieter: only the last piece runs again.
    if let Some(Clip::Audio(c)) = s.tracks[0].parts.get_mut("a").and_then(|v| v.get_mut(1)) {
        c.gain_db = -12.0;
    }
    let before = runs();
    let c = go(&s);
    assert_eq!(runs() - before, 1);
    assert_eq!(c.stereo.l[20 * R as usize], b.stereo.l[20 * R as usize]);
    let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
    // The quieter clip plays from 35 s for one second over the long one; after it the sound is as before.
    let (q, after) = ((35.2 * R as f64) as usize..(35.8 * R as f64) as usize, 38 * R as usize..39 * R as usize);
    assert!(rms(&c.stereo.l[q.clone()]) < rms(&b.stereo.l[q]) * 0.9);
    assert!((rms(&c.stereo.l[after.clone()]) - rms(&b.stereo.l[after])).abs() < 1e-3);
}

fn filter_block() -> BlockDef {
    let dir = tmp("filter-block");
    let c = pedal::faust::compile(
        r#"import("stdfaust.lib");
process = fi.lowpass(2, hslider("cutoff", 200, 50, 12000, 1));"#,
        "filter",
        &dir,
    )
    .unwrap_or_else(|e| panic!("the filter did not compile: {}", e.message));
    let m: pedal::manifest::Manifest = serde_json::from_str(
        r#"{"id":"filter","name":"Filter","description":"A low pass.","target":"guitar","match_loudness":false,
            "slider":{},"params":[{"param":"cutoff","points":[[0,100],[1,8000]]}]}"#,
    )
    .unwrap();
    BlockDef::from_parts(m, &c).unwrap()
}

/// The strongest repeat of how loud `x` is (in 1 ms windows), in seconds, looked for between `lo_s` and `hi_s`.
fn wobble_period(x: &[f32], lo_s: f64, hi_s: f64) -> (f64, f32) {
    let w = R as usize / 1000;
    let env: Vec<f32> = x.chunks(w).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
    let mean = env.iter().sum::<f32>() / env.len() as f32;
    let e: Vec<f32> = env.iter().map(|v| v - mean).collect();
    let corr = |lag: usize| e.iter().zip(&e[lag..]).map(|(a, b)| a * b).sum::<f32>() / (e.len() - lag) as f32;
    let zero = corr(0);
    let (lag, c) = ((lo_s * 1000.0) as usize..=(hi_s * 1000.0) as usize).map(|l| (l, corr(l))).fold((0, f32::MIN), |a, b| if b.1 > a.1 { b } else { a });
    (lag as f64 / 1000.0, c / zero)
}

#[test]
fn an_lfo_wobbles_a_filter_in_time_with_the_song() {
    let _one_at_a_time = BLOCKS.lock().unwrap_or_else(|e| e.into_inner());
    let d = tmp("lfo-filter");
    // Noise, so the filter's opening shows as loudness.
    let mut seed = 1u32;
    let noise: Vec<f32> = (0..12 * R as usize)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
        })
        .collect();
    wav(&d.join("noise.wav"), &noise);
    let def = filter_block();
    let resolve = move |_: &str| -> Result<(BlockDef, String)> { Ok((def.clone(), "filter-1".into())) };
    // (tempo, ticks a cycle, cycle in seconds): 1/8 and 1/16 at 120, 1/32 at 175.
    for (tempo, every, shape) in [(120.0, 480, LfoShape::Tri), (120.0, 240, LfoShape::Sine), (175.0, 120, LfoShape::Tri)] {
        let mut s = song(&d, 4);
        s.sections[0].tempo = tempo;
        let mut t = track("t", "", vec![Clip::Audio(audio("n", "noise.wav"))]);
        t.fx.push(Fx { block: "filter".into(), slider: Some(0.5), ..Default::default() });
        let lfo = Lfo { from: 0, to: 4 * 4 * 960, every, shape, lo: 0.02, hi: 1.0, phase: 0.0 };
        t.curves.insert("a".into(), vec![Curve { param: "fx:filter".into(), points: vec![], lfos: vec![lfo] }]);
        s.tracks.push(t);
        let perf = crate::perform::perform(&s).unwrap();
        let m = render(&s, &perf, R, Some(&resolve)).unwrap().unwrap();
        let cycle = every as f64 / 960.0 * 60.0 / tempo;
        let body = &m.stereo.l[R as usize / 2..(perf.placed[0].len_s * R as f64) as usize - R as usize / 2];
        let (found, strength) = wobble_period(body, cycle * 0.6, cycle * 1.4);
        assert!((found - cycle).abs() < 0.0015 + cycle * 0.02, "{tempo} bpm every {every}: repeats every {found:.4} s, the cycle is {cycle:.4} s");
        assert!(strength > 0.5, "{tempo} bpm every {every}: the wobble is weak ({strength:.2})");
        // How loud it gets moves a lot: the filter really opens and closes.
        let w = R as usize / 1000;
        let env: Vec<f32> = body.chunks(w).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
        let (lo, hi) = env.iter().fold((f32::MAX, 0f32), |a, v| (a.0.min(*v), a.1.max(*v)));
        assert!(hi > lo * 3.0, "{tempo} bpm every {every}: loudness only moves from {lo} to {hi}");
    }
}

#[test]
fn a_level_curve_is_db_from_the_tracks_own_level_and_old_songs_sound_the_same() {
    let d = tmp("curve-rel");
    let mut s = song(&d, 1);
    let mut t = track("t1", "", vec![dc(&d)]);
    t.level_db = -6.0;
    t.curves.insert("a".into(), vec![Curve { param: "level".into(), points: vec![Point { at: 0, value: -3.0, shape: Shape::Step }], lfos: vec![] }]);
    s.tracks.push(t);
    // -6 for the track, then 3 dB down: -9.
    let l = mix(&s).stereo.l;
    assert!((l[100] - 0.5 * db(-9.0)).abs() < 1e-4, "{}", l[100]);
    // A song written before level curves were relative held the level itself (-9 meant -9): read in, it plays the same.
    let mut old = s.clone();
    old.format = 0;
    old.tracks[0].curves.get_mut("a").unwrap()[0].points[0].value = -9.0;
    old.upgrade();
    assert_eq!(old.format, crate::model::FORMAT);
    assert_eq!(old.tracks[0].curves["a"][0].points[0].value, -3.0);
    let l = mix(&old).stereo.l;
    assert!((l[100] - 0.5 * db(-9.0)).abs() < 1e-4, "{}", l[100]);
    // Reading it again changes nothing more.
    old.upgrade();
    assert_eq!(old.tracks[0].curves["a"][0].points[0].value, -3.0);
}

#[test]
fn an_lfo_on_level_moves_without_steps() {
    let d = tmp("lfo-level");
    wav(&d.join("tone.wav"), &vec![0.5; 8 * R as usize]);
    let mut s = song(&d, 2);
    let mut t = track("t", "", vec![Clip::Audio(audio("c", "tone.wav"))]);
    let lfo = Lfo { from: 0, to: 2 * 4 * 960, every: 240, shape: LfoShape::Tri, lo: -24.0, hi: 0.0, phase: 0.0 };
    t.curves.insert("a".into(), vec![Curve { param: "level".into(), points: vec![], lfos: vec![lfo] }]);
    s.tracks.push(t);
    let m = mix(&s);
    let x = &m.stereo.l[R as usize / 4..3 * R as usize];
    let (found, _) = wobble_period(x, 0.08, 0.18);
    assert!((found - 0.125).abs() < 0.002, "repeats every {found}");
    // No jumps bigger than a straight ramp would make: the gain moves at most 24 dB in 1/32 of a second.
    let biggest = x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0f32, f32::max);
    assert!(biggest < 0.003, "a step of {biggest}");
}

#[test]
fn a_curve_in_one_section_does_not_carry_into_the_next() {
    let _one_at_a_time = BLOCKS.lock().unwrap_or_else(|e| e.into_inner());
    let d = tmp("curve-carry");
    let mut seed = 7u32;
    let noise: Vec<f32> = (0..9 * R as usize)
        .map(|_| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
        })
        .collect();
    wav(&d.join("noise.wav"), &noise);
    let def = filter_block();
    let resolve = move |_: &str| -> Result<(BlockDef, String)> { Ok((def.clone(), "filter-1".into())) };
    // Section a (2 bars, 4 s) sweeps the filter open; b (2 bars) has no curve, so the filter is back at its slider
    // (0.1: nearly closed; 0 would take the block out).
    let build = |curved: bool| {
        let mut s = song(&d, 2);
        let mut b = Section::new("b");
        b.bars = 2;
        b.tempo = 120.0;
        s.sections.push(b);
        s.order.push("b".into());
        let mut t = track("t", "", vec![Clip::Audio(audio("n", "noise.wav"))]);
        t.fx.push(Fx { block: "filter".into(), slider: Some(0.1), ..Default::default() });
        if curved {
            let pts = vec![Point { at: 0, value: 0.1, shape: Shape::Lin }, Point { at: 2 * 4 * 960, value: 1.0, shape: Shape::Lin }];
            t.curves.insert("a".into(), vec![Curve { param: "fx:filter".into(), points: pts, lfos: vec![] }]);
        }
        s.tracks.push(t);
        let perf = crate::perform::perform(&s).unwrap();
        render(&s, &perf, R, Some(&resolve)).unwrap().unwrap().stereo.l
    };
    let (with, without) = (build(true), build(false));
    let rms = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
    let b = 5 * R as usize..8 * R as usize;
    let (cb, pb) = (rms(&with[b.clone()]), rms(&without[b]));
    assert!((cb / pb - 1.0).abs() < 0.02, "section b with a curve in a: {cb:.4}, without: {pb:.4}");
    // And the sweep in a really opened the filter.
    let end_a = 3 * R as usize..4 * R as usize;
    assert!(rms(&with[end_a.clone()]) > 2.0 * rms(&without[end_a]));
}

#[test]
fn audition_plays_one_note_at_the_tracks_level() {
    let d = tmp("audition");
    wav(&d.join("a.wav"), &sine(441.0, 2 * R as usize));
    let mut lib = Library::default();
    lib.samplers.insert("s".into(), SamplerDef { id: "s".into(), zones: vec![Zone { file: "a.wav".into(), root: 69, lo: 0, hi: 127, vel_lo: 1, vel_hi: 127, ..Default::default() }], release_s: 0.05, attack_s: 0.0, oneshot: false });
    lib.save(&d).unwrap();
    let mut t = track("t1", "sampler:s", vec![]);
    let loud = audition(&t, Some(&d), Key::Pitch(69), 127, 0.5, R, 2.0).unwrap();
    assert!(!loud.l.is_empty() && loud.l.len() <= (0.7 * R as f64) as usize, "{} samples", loud.l.len());
    let peak = |x: &[f32]| x.iter().fold(0f32, |a, v| a.max(v.abs()));
    assert!(peak(&loud.l) > 0.1);
    // The track's level is heard; a long note is cut short and faded.
    t.level_db = -12.0;
    let quiet = audition(&t, Some(&d), Key::Pitch(69), 127, 5.0, R, 1.0).unwrap();
    assert!(quiet.l.len() <= R as usize + 1, "{}", quiet.l.len());
    assert!(peak(&quiet.l) < peak(&loud.l) * 0.4);
    assert!(quiet.l.last().unwrap().abs() < 1e-3);
}

#[test]
fn a_track_that_cannot_play_does_not_silence_the_others() {
    let d = tmp("missing-sound");
    wav(&d.join("dc.wav"), &vec![0.3; 2 * R as usize]);
    let mut s = song(&d, 1);
    s.tracks.push(track("ok", "", vec![Clip::Audio(audio("c", "dc.wav"))]));
    s.tracks.push(track("gone", "custom:nowhere", vec![notes("n", vec![note(0, 960, Key::Pitch(60), 100)])]));
    let m = mix(&s);
    assert!((m.stereo.l[R as usize] - 0.3).abs() < 1e-6, "the track that can play is heard");
    assert!(m.notes.iter().any(|n| n.starts_with("gone: plays nothing")), "the other one says why: {:?}", m.notes);
}
