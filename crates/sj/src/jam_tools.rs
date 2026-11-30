//! Recording tools: an agent takes a rough recording (a WAV someone played)
//! and makes it sit on the beat, then puts it into the song. The work is done
//! by `jam` (phrases, tempo, key, chords, tightening, the cleanest pass) and
//! `bass` (a bass line made from a guitar take); these tools only read files,
//! call them and say what came out.

use crate::ctx::Ctx;
use crate::tools::{Out, ToolDef};
use anyhow::{Context, Result, anyhow, bail};
use render::canvas::Canvas;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

const NAMES: [&str; 3] = ["read_recording", "keep_phrase", "bass_from_take"];

pub fn has(name: &str) -> bool {
    NAMES.contains(&name)
}

fn schema(props: Value, required: &[&str]) -> Value {
    let mut p = props;
    p["as"] = json!({"type": "string", "description": "Your name, when several agents share the session."});
    json!({"type": "object", "properties": p, "required": required})
}

pub fn defs() -> Vec<ToolDef> {
    let file = json!({"type": "string", "description": "A WAV file: absolute, '~/...', or relative to the session folder."});
    let from = json!({"type": "number", "description": "Seconds into the file where the stretch to look at starts (default the start)."});
    let to = json!({"type": "number", "description": "Seconds into the file where it ends (default the end)."});
    let sec = json!({"type": "string", "description": "A section of the song to place the result in (it must exist; make it with set_section)."});
    vec![
        ToolDef {
            name: "read_recording",
            description: "Listens to a recording without changing anything: the phrases in it (start, end, loudness), the tempo with the other readings it could be, the key, the chords bar by bar, and whether it is a single line (riff or melody) or chords. The picture is the waveform with the phrases shaded and the beats and bar lines drawn. Use it before keep_phrase to choose from_s/to_s and to see whether the tempo was read right.",
            schema: schema(json!({"file": file, "from_s": from, "to_s": to, "known_bpm": {"type": "number", "description": "The tempo it was played at, if known."}}), &["file"]),
        },
        ToolDef {
            name: "keep_phrase",
            description: "Keeps one phrase of a recording as a take: cut on bar lines into a loop of whole bars, pulled onto the beat (tighten), and when the same thing was played several times, only the cleanest pass (best_pass). Writes takes/<id>.wav (the loop) and takes/<id>-played.wav (as played). Answers with what was kept, the file to give to set_take, and drummers' grooves and bass styles that fit the playing. With `section` and `lane` it also places the take there, looped from bar 1.",
            schema: schema(
                json!({
                    "file": file, "from_s": from, "to_s": to,
                    "known_bpm": {"type": "number", "description": "The tempo it was played at, if known (for example the song's tempo when it was played over the song). Then it is not guessed."},
                    "tighten": {"type": "boolean", "description": "Pull the playing onto the beat (default true)."},
                    "best_pass": {"type": "boolean", "description": "Keep only the cleanest pass when it was played round several times (default true)."},
                    "genre": {"type": "string", "description": "A style word for the band that should fit (rock, funk, bossa, ...)."},
                    "beats_per_bar": {"type": "integer", "description": "Default 4."},
                    "section": sec,
                    "lane": {"type": "string", "enum": ["guitar", "lead", "bass", "keys", "voice"], "description": "With section: the lane the take plays on (default guitar)."},
                    "take": {"type": "string", "description": "With section: the take's id in the song (default the kept file's id)."}
                }),
                &["file"],
            ),
        },
        ToolDef {
            name: "bass_from_take",
            description: "Makes a bass line from a single-note guitar take (a riff). Two ways: 'replayed' reads the notes (with the player's timing, loudness, slides and dead notes) and plays them on the sampled bass; 'shifted' is the recording itself an octave down, shaped like a bass. Default: replayed when the notes read cleanly and the bass samples are there, otherwise shifted; the answer says which and why. Writes takes/<id>-bass.wav; with `section` it also places it on the bass lane (the section's generated bass then still plays: remove it with remove_from_song part bass if the take should replace it).",
            schema: schema(
                json!({
                    "take": {"type": "string", "description": "A kept take's id (takes/<id>.wav), e.g. t1."},
                    "file": file,
                    "way": {"type": "string", "enum": ["replayed", "shifted"]},
                    "section": sec
                }),
                &[],
            ),
        },
    ]
}

pub fn call(ctx: &mut Ctx, name: &str, a: &Value) -> Result<Out> {
    match name {
        "read_recording" => read_recording(ctx, a),
        "keep_phrase" => keep_phrase(ctx, a),
        "bass_from_take" => bass_from_take(ctx, a),
        other => bail!("no recording tool named '{other}'"),
    }
}

fn s(a: &Value, k: &str) -> Option<String> {
    a.get(k).and_then(|v| v.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty())
}

fn f(a: &Value, k: &str) -> Option<f64> {
    a.get(k).and_then(|v| v.as_f64())
}

fn b(a: &Value, k: &str) -> Option<bool> {
    a.get(k).and_then(|v| v.as_bool())
}

fn resolve(session: &Path, p: &str) -> PathBuf {
    let p: PathBuf = match p.strip_prefix("~/") {
        Some(rest) => std::env::var_os("HOME").map(|h| PathBuf::from(h).join(rest)).unwrap_or_else(|| p.into()),
        None => p.into(),
    };
    if p.is_absolute() { p } else { session.join(p) }
}

/// A WAV as mono samples and its rate.
pub fn read_mono(path: &Path) -> Result<(Vec<f32>, u32)> {
    let mut r = hound::WavReader::open(path).with_context(|| format!("cannot open {} as a WAV file", path.display()))?;
    let spec = r.spec();
    let ch = spec.channels.max(1) as usize;
    let raw: Vec<f32> = match spec.sample_format {
        hound::SampleFormat::Float => r.samples::<f32>().collect::<std::result::Result<_, _>>()?,
        hound::SampleFormat::Int => {
            let full = (1i64 << (spec.bits_per_sample - 1)) as f32;
            r.samples::<i32>().map(|x| x.map(|v| v as f32 / full)).collect::<std::result::Result<_, _>>()?
        }
    };
    let mono: Vec<f32> = raw.chunks(ch).map(|c| c.iter().sum::<f32>() / ch as f32).collect();
    if mono.is_empty() {
        bail!("{} is empty", path.display());
    }
    Ok((mono, spec.sample_rate))
}

fn write_stem(path: &Path, st: &kit::Stem, rate: u32) -> Result<()> {
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    let spec = hound::WavSpec { channels: 2, sample_rate: rate, bits_per_sample: 24, sample_format: hound::SampleFormat::Int };
    let mut w = hound::WavWriter::create(path, spec)?;
    let n = st.l.len().min(st.r.len());
    for i in 0..n {
        for x in [st.l[i], st.r[i]] {
            w.write_sample((x.clamp(-1.0, 1.0) * 8_388_607.0) as i32)?;
        }
    }
    w.finalize()?;
    Ok(())
}

fn span(a: &Value, len_s: f64) -> Result<(f64, f64)> {
    let from = f(a, "from_s").unwrap_or(0.0).max(0.0);
    let to = f(a, "to_s").unwrap_or(len_s).min(len_s);
    if to <= from + 0.5 {
        bail!("from_s {from:.2} to to_s {to:.2} is too short (the file is {len_s:.1} s); give at least a bar");
    }
    Ok((from, to))
}

/// The chords of each bar, as `jam::chords` reads them (the same reader the window uses when it
/// keeps a phrase): `(data, text)`. Bar times are moved by `from` seconds. A bar may hold several
/// chords ("C G" is half and half, "C . . G" a change on beat 4).
fn bar_chords(r: &jam::chords::Reading, from: f64) -> (Vec<Value>, String) {
    let data = r
        .bars
        .iter()
        .map(|b| {
            json!({
                "bar": b.bar,
                "start_s": from + b.start_s,
                "chords": b.chords.iter().map(|(beat, c)| json!({"beat": beat + 1, "chord": c})).collect::<Vec<_>>(),
                "text": b.text(r.beats_per_bar),
                "sure": b.sure,
                "silent": b.silent,
            })
        })
        .collect();
    (data, r.text())
}

/// "Not sure of bars 3, 5. Nothing was heard in bar 8 (the chord before is carried on).", or "".
fn bar_doubts(r: &jam::chords::Reading) -> String {
    let list = |v: Vec<u32>| v.iter().map(|b| b.to_string()).collect::<Vec<_>>().join(", ");
    let unsure = r.unsure_bars();
    let silent: Vec<u32> = r.bars.iter().filter(|b| b.silent).map(|b| b.bar).collect();
    let mut t = String::new();
    if !unsure.is_empty() {
        t.push_str(&format!("Not sure of bar{} {}. ", if unsure.len() == 1 { "" } else { "s" }, list(unsure)));
    }
    if !silent.is_empty() {
        t.push_str(&format!("Nothing was heard in bar{} {} (the chord before is carried on). ", if silent.len() == 1 { "" } else { "s" }, list(silent)));
    }
    t.trim_end().to_string()
}

fn read_recording(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let file = s(a, "file").ok_or_else(|| anyhow!("give `file`, the WAV to read"))?;
    let path = resolve(&ctx.session.dir, &file);
    let (audio, rate) = read_mono(&path)?;
    let len_s = audio.len() as f64 / rate as f64;
    let (from, to) = span(a, len_s)?;
    let cut = &audio[(from * rate as f64) as usize..((to * rate as f64) as usize).min(audio.len())];
    let ph = capture::phrase::phrases(cut, rate, &jam::phrase_params());
    let mut opts = analyze::AnalyzeOptions::default();
    opts.known_bpm = f(a, "known_bpm");
    let an = analyze::analyze(cut, rate, &opts);
    let mut t = format!("{} ({:.1} s at {} Hz), looked at {:.1} s to {:.1} s.\n", file, len_s, rate, from, to);
    if ph.is_empty() {
        t.push_str("Nothing was played in that stretch (no attacks found).\n");
    } else {
        t.push_str(&format!("Phrases ({}):\n", ph.len()));
        for (i, p) in ph.iter().enumerate() {
            t.push_str(&format!("  {}. {:.2} s to {:.2} s, {} attacks, {:.0} dB RMS\n", i + 1, from + p.start, from + p.end, p.onsets, p.loudness_db));
        }
    }
    let key = an.key.key.name();
    let mut bars_data = vec![];
    match &an.grid {
        Some(g) => {
            let others: Vec<String> = g.candidates.iter().filter(|c| (c.bpm / g.bpm - 1.0).abs() > 0.03).take(3).map(|c| format!("{:.0} ({:.0}%)", c.bpm, c.score * 100.0)).collect();
            t.push_str(&format!("Tempo {:.1} bpm, {} beats to the bar{}.\n", g.bpm, g.beats_per_bar, if others.is_empty() { String::new() } else { format!("; it could also be read as {}", others.join(", ")) }));
            let bpb = g.beats_per_bar.max(1) as usize;
            let first = g.beats.get(g.downbeat).copied().unwrap_or(0.0);
            t.push_str(&format!("Bar 1 starts at {:.2} s.\n", from + first));
            // Whole bars from bar one to the end of the stretch.
            let bars = ((g.beat_of(cut.len() as f64 / rate as f64) + 1e-6) / bpb as f64).floor().max(0.0) as u32;
            let r = jam::chords::read(cut, rate, g, 0, bars, &jam::key_chord(&key));
            let (data, text) = bar_chords(&r, from);
            bars_data = data;
            if !text.is_empty() {
                t.push_str(&format!("Chords by bar (as the window keeps them; \"C G\" is half a bar each, \"C . . G\" a change on beat 4, % repeats the bar): {text}\n"));
                let d = bar_doubts(&r);
                if !d.is_empty() {
                    t.push_str(&d);
                    t.push('\n');
                }
            }
        }
        None => t.push_str("No steady beat was found; give known_bpm if it was played to a tempo.\n"),
    }
    t.push_str(&format!(
        "Key {} ({:.0}% sure). {}.\nNext: keep_phrase with from_s/to_s around the phrase you want (and known_bpm if the tempo above is wrong).",
        key,
        an.key.confidence * 100.0,
        if an.single_line { "A single line (riff or melody): bass_from_take can make a bass from it" } else { "Chords, not a single line" }
    ));
    let png = picture(cut, rate, from, &ph, an.grid.as_ref());
    let data = json!({
        "file": file, "rate": rate, "seconds": len_s, "from_s": from, "to_s": to,
        "phrases": ph.iter().map(|p| json!({"start_s": from + p.start, "end_s": from + p.end, "attacks": p.onsets, "rms_db": p.loudness_db, "peak_db": p.peak_db})).collect::<Vec<_>>(),
        "bpm": an.grid.as_ref().map(|g| g.bpm),
        "other_tempos": an.grid.as_ref().map(|g| g.candidates.iter().map(|c| json!({"bpm": c.bpm, "score": c.score})).collect::<Vec<_>>()),
        "beats_per_bar": an.grid.as_ref().map(|g| g.beats_per_bar),
        "beats_s": an.grid.as_ref().map(|g| g.beats.iter().map(|b| from + b).collect::<Vec<_>>()),
        "key": key, "key_sure": an.key.confidence, "single_line": an.single_line, "bars": bars_data,
    });
    Ok(Out { text: t, data: Some(data), pictures: vec![("recording.png".into(), png)], is_error: false })
}

fn picture(x: &[f32], rate: u32, from: f64, ph: &[capture::phrase::Phrase], grid: Option<&analyze::BeatGrid>) -> Vec<u8> {
    let (w, h) = (1200usize, 260usize);
    let (top, mid_h) = (24i32, 200i32);
    let mut c = Canvas::new(w, h, [18, 18, 22]);
    let len_s = x.len() as f64 / rate as f64;
    let xs = |t: f64| ((t / len_s) * w as f64) as i32;
    for p in ph {
        let (a, b) = (xs(p.start), xs(p.end));
        c.rect(a, top, (b - a).max(1), mid_h, [34, 48, 64]);
    }
    if let Some(g) = grid {
        let bpb = g.beats_per_bar.max(1) as usize;
        for (i, bt) in g.beats.iter().enumerate() {
            let bar = i >= g.downbeat && (i - g.downbeat) % bpb == 0;
            let col = if bar { [200, 160, 60] } else { [70, 70, 80] };
            let px = xs(*bt);
            c.line(px, top, px, top + mid_h, col);
            if bar {
                c.text(px + 2, top + 2, &format!("{}", (i - g.downbeat) / bpb + 1), [200, 160, 60], 1);
            }
        }
    }
    let per = (x.len() / w).max(1);
    let cy = top + mid_h / 2;
    for px in 0..w {
        let seg = &x[(px * per).min(x.len())..((px + 1) * per).min(x.len())];
        let pk = seg.iter().fold(0f32, |m, v| m.max(v.abs())).min(1.0);
        let hgt = (pk * (mid_h as f32 / 2.0)) as i32;
        c.line(px as i32, cy - hgt, px as i32, cy + hgt, [120, 200, 140]);
    }
    let mut s = 0.0;
    let step = if len_s > 60.0 { 10.0 } else if len_s > 20.0 { 5.0 } else { 1.0 };
    while s <= len_s {
        let px = xs(s);
        c.line(px, top + mid_h, px, top + mid_h + 6, [150, 150, 150]);
        c.text(px + 2, top + mid_h + 10, &format!("{:.0}s", from + s), [150, 150, 150], 1);
        s += step;
    }
    c.text(4, 6, "waveform; shaded = phrases; gold = bar lines (numbered), grey = beats", [200, 200, 200], 1);
    c.png()
}

fn keep_phrase(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let file = s(a, "file").ok_or_else(|| anyhow!("give `file`, the WAV to keep a phrase from"))?;
    let path = resolve(&ctx.session.dir, &file);
    let (audio, rate) = read_mono(&path)?;
    let len_s = audio.len() as f64 / rate as f64;
    let rough = span(a, len_s)?;
    let mut o = jam::Options::default();
    o.genre = s(a, "genre");
    o.known_bpm = f(a, "known_bpm");
    if let Some(v) = b(a, "tighten") {
        o.tighten = v;
    }
    if let Some(v) = b(a, "best_pass") {
        o.best_pass = v;
    }
    // A range that was asked for is kept as asked, not widened to the whole phrase.
    o.exact = a.get("from_s").is_some() || a.get("to_s").is_some();
    if let Some(v) = a.get("beats_per_bar").and_then(|v| v.as_u64()) {
        o.beats_per_bar = v.clamp(1, 16) as u32;
    }
    let take = jam::keep(&audio, rate, rough, &o, &ctx.session.dir)?;
    // The chords as the take keeps them: the same reader as read_recording and the window.
    let reading = jam::chords::Reading { beats_per_bar: take.beats_per_bar, bars: take.chord_bars.clone() };
    let (bars_data, _) = bar_chords(&reading, 0.0);
    let band = jam::band_for(&take, o.genre.as_deref(), 3).ok();
    let mut t = format!("{}\nFiles: {} (the loop, {} bars, {:.2} s) and {} (as played). Kept from {:.2} s to {:.2} s.\n", take.says(), take.file, take.bars, take.seconds(), take.played_file, take.from_s, take.to_s);
    if !take.chords.is_empty() {
        t.push_str(&format!("Chords by bar (\"C G\" is half a bar each, \"C . . G\" a change on beat 4, % repeats the bar): {}\n", take.chords));
        let d = bar_doubts(&reading);
        if !d.is_empty() {
            t.push_str(&d);
            t.push('\n');
        }
    }
    if take.single_line {
        t.push_str("It is a single line: bass_from_take can make a bass from it.\n");
    }
    if let Some(bd) = &band {
        if !bd.grooves.is_empty() {
            t.push_str("Grooves that fit (set_drums groove):\n");
            for g in &bd.grooves {
                t.push_str(&format!("  {} ({}, recorded at {:.0} bpm): {}\n", g.id, g.style, g.bpm, g.why));
            }
        }
        if !bd.bass.is_empty() {
            let names: Vec<String> = bd.bass.iter().take(3).map(|s| format!("{} ({})", s.name, s.why)).collect();
            t.push_str(&format!("Bass styles that fit (set_bass style): {}\n", names.join("; ")));
        }
    }
    let mut placed = Value::Null;
    if let Some(sec) = s(a, "section") {
        let lane = s(a, "lane").unwrap_or_else(|| "guitar".into());
        let tid = s(a, "take").unwrap_or_else(|| take.id.clone());
        let args = json!({"section": sec, "take": tid, "lane": lane, "file": take.file, "at_bar": 0, "looped": true, "name": format!("kept from {file}")});
        let r = crate::song_tools::call(ctx, "set_take", &args)?;
        t.push_str(&r.text);
        t.push('\n');
        if let Some(st) = song::store::load(&ctx.session.dir)?.as_ref().and_then(|s| s.section(&sec).map(|x| x.tempo)) {
            if (take.bpm / st as f64 - 1.0).abs() > 0.02 {
                t.push_str(&format!(
                    "Careful: the take is at {:.0} bpm but '{sec}' is at {st} bpm, so it will drift against the band. Set the section's tempo to {:.0} with set_section, or set_take {{\"section\": \"{sec}\", \"take\": \"{tid}\", \"played_bpm\": {:.1}}} to stretch it to the section's tempo (pitch unchanged), or keep the phrase again with known_bpm {st} if it was played to that tempo.\n",
                    take.bpm, take.bpm, take.bpm
                ));
            }
        }
        placed = json!({"section": sec, "take": tid, "lane": lane});
    } else {
        t.push_str(&format!(
            "Next: set_section with tempo {:.0}{} and chords '{}', then set_take with file {} and looped true; or call keep_phrase again with section and lane to do it in one go.",
            take.bpm,
            if take.beats_per_bar == 4 { String::new() } else { format!(" and meter {}/4", take.beats_per_bar) },
            take.chords,
            take.file
        ));
    }
    let data = json!({"take": take, "band": band, "placed": placed, "bars": bars_data});
    Ok(Out { text: t, data: Some(data), pictures: vec![], is_error: false })
}

fn bass_from_take(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let (rel, id) = match (s(a, "take"), s(a, "file")) {
        (Some(t), _) => (format!("takes/{t}.wav"), t),
        (None, Some(f)) => {
            let stem = Path::new(&f).file_stem().map(|x| x.to_string_lossy().to_string()).unwrap_or_else(|| "take".into());
            (f, stem)
        }
        _ => bail!("give `take` (a kept take's id, e.g. t1) or `file` (a WAV)"),
    };
    let path = resolve(&ctx.session.dir, &rel);
    let (audio, rate) = read_mono(&path)?;
    let way = s(a, "way");
    if let Some(w) = &way {
        if w != "replayed" && w != "shifted" {
            bail!("way is 'replayed' or 'shifted' (got '{w}')");
        }
    }
    let opt = bass::Options { skip_replay: way.as_deref() == Some("shifted"), ..Default::default() };
    let bt = bass::from_take(&audio, rate, &opt)?;
    let notes = bt.notes.len();
    let chords = !analyze::analyze(&audio, rate, &analyze::AnalyzeOptions::default()).single_line;
    let secs = audio.len() as f64 / rate as f64;
    let sampled = bt.replay_instrument == "bass";
    let (chosen, why) = match way.as_deref() {
        Some("shifted") => ("shifted", "you asked for it: the recording itself an octave down".to_string()),
        Some(_) => ("replayed", format!("you asked for it: {notes} notes read and played on the {}", if bt.replay_instrument.is_empty() { "bass" } else { &bt.replay_instrument })),
        None if notes >= 2 && sampled && (notes as f64) < 12.0 * secs => ("replayed", format!("{notes} notes read cleanly, played on the sampled bass with the player's timing")),
        None if notes < 2 => ("shifted", format!("only {notes} note{} could be read (chords or a noisy take), so the recording itself is moved down an octave", if notes == 1 { "" } else { "s" })),
        None if !sampled => ("shifted", "the bass samples are not installed, and the synth bass sounds worse than the shifted recording".to_string()),
        None => ("shifted", format!("{notes} notes in {secs:.1} s is too busy to be single notes, so the recording is moved down an octave")),
    };
    let stem = if chosen == "replayed" && !bt.replayed.l.is_empty() { &bt.replayed } else { &bt.shifted };
    let out_rel = format!("takes/{id}-bass.wav");
    write_stem(&ctx.session.dir.join(&out_rel), stem, rate)?;
    let lo = bt.bass_notes.iter().map(|n| n.key).min();
    let hi = bt.bass_notes.iter().map(|n| n.key).max();
    let mut t = format!("Wrote {out_rel} ({secs:.2} s), {chosen}: {why}.");
    if chords {
        t.push_str(" Careful: this recording reads as chords or strums, not a single line, so what was written follows the lowest string of each strum and is not a real bass line. A written bass (set_bass with a style or notes) will usually sound better here.");
    }
    if let (Some(l), Some(h)) = (lo, hi) {
        t.push_str(&format!(" Bass notes from MIDI {l} to {h}."));
    }
    t.push('\n');
    let mut placed = Value::Null;
    if let Some(sec) = s(a, "section") {
        let tid = format!("{id}-bass");
        let args = json!({"section": sec, "take": tid, "lane": "bass", "file": out_rel, "at_bar": 0, "looped": true, "name": format!("bass {chosen} from {rel}")});
        let r = crate::song_tools::call(ctx, "set_take", &args)?;
        t.push_str(&r.text);
        t.push_str("\nThe section's generated bass still plays too; remove_from_song {section, part: \"bass\"} if the take should replace it.");
        placed = json!({"section": sec, "take": tid, "lane": "bass"});
    } else {
        t.push_str("Next: set_take with this file on the bass lane (looped true), or call again with section.");
    }
    let data = json!({"file": out_rel, "way": chosen, "why": why, "notes": notes, "instrument": bt.replay_instrument, "rate": rate, "seconds": secs, "placed": placed});
    Ok(Out { text: t, data: Some(data), pictures: vec![], is_error: false })
}
