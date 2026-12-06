//! Song tools: an agent writes a whole song (sections, chords, drums, bass,
//! comping and melodies) and renders it through the session's block chains.
//! The song lives in the session folder as `song.json`, every version kept as
//! `song-<rev>.json`.

use crate::ctx::Ctx;
use crate::session::now_ms;
use crate::tools::{Out, ToolDef};
use anyhow::{Context, Result, anyhow, bail};
use render::RATE;
use serde_json::{Map, Value, json};
use song::model::{self, COMPS, NOTE_PARTS, TPQ};
use std::collections::BTreeMap;
use std::sync::Mutex;
use song::{BassPart, DrumPart, NotePart, Section, Song, Take, store};

const NAMES: [&str; 20] =
    ["set_tempo", "set_key", "part_for_playing", "accept_song", "reject_song", "set_take", "get_song_events", "export_song_wav", "get_song", "set_song", "set_section", "find_grooves", "set_drums", "set_bass", "set_part", "remove_from_song", "undo_song", "render_song", "set_song_loop", "get_song_options"];

pub fn has(name: &str) -> bool {
    NAMES.contains(&name)
}

fn schema(props: Value, required: &[&str]) -> Value {
    let mut p = props;
    p["as"] = json!({"type": "string", "description": "Your name, when several agents share the session."});
    json!({"type": "object", "properties": p, "required": required})
}

pub fn defs() -> Vec<ToolDef> {
    let sec = json!({"type": "string", "description": "The section's id, for example verse, chorus, bridge, intro, outro."});
    let level = json!({"type": "number", "description": "The part's level in this section in dB, -40 to +12 (0 = as played). Changes only loudness, not how hard it is played; use it to balance parts."});
    let notes = json!({"type": "string", "description": "Written notes, one per line or separated by ';': 'BAR.BEAT[.SIXTEENTH] KEY LENGTH [VELOCITY]', for example '1.1 E4 1/4 90; 1.2.3 G4+B4 1/8; 2.1 A4 1/2.'. Bars and beats count from 1; KEY is a note name with octave (C4 = middle C) or a MIDI number, '+' joins a chord; LENGTH is 1, 1/2, 1/4, 1/8, 1/16, with 't' for a triplet and '.' for dotted. Replaces the part's notes; give '' to clear them."});
    vec![
        ToolDef {
            name: "get_song",
            description: "The song so far: facts, the order with start times, and every section's bars, tempo, meter, chords and parts with all their settings. Give `section` to also see its drums as a tab and its written notes; add `grid: true` to see that section bar by bar on a sixteenth grid, one row per lane (kick, snare, hats, bass, guitar, keys, lead, voice, takes), to check that a riff sits with the kick without rendering. Call this first; when there is no song yet it says how to start.",
            schema: schema(json!({"section": sec, "grid": {"type": "boolean", "description": "With `section`: show it as a sixteenth grid per bar."}, "bars": {"type": "string", "description": "With grid: which bars, e.g. '1-4' (default the first 8)."}}), &[]),
        },
        ToolDef {
            name: "set_song",
            description: "Sets the song's facts and the order its sections play in. Only what you give changes. `order` is a list of section ids, repeats allowed, e.g. 'intro verse chorus verse chorus bridge chorus outro'.",
            schema: schema(
                json!({
                    "title": {"type": "string"},
                    "key": {"type": "string", "description": "e.g. E, A minor, Bb."},
                    "style": {"type": "string", "description": "One word for the feel the drummer humanises tab drums with: rock, funk, jazz, bossa, pop, blues, ..."},
                    "seed": {"type": "integer", "description": "Changes every human variation (timing, loudness, round robins, which takes of a groove) while keeping the notes."},
                    "order": {"description": "Section ids in play order, as a list or a string separated by spaces.", "anyOf": [{"type": "string"}, {"type": "array", "items": {"type": "string"}}]},
                    "ending": {"type": "string", "description": "ring (a last chord rings out, default), stop (dead stop after the last bar) or fade (fades over the last section)."}
                }),
                &[],
            ),
        },
        ToolDef {
            name: "set_section",
            description: "Creates a section or changes one: bars, tempo, meter and chords. A new section is appended to the order unless you set the order yourself. `copy_from` starts it as a copy of another section (all its parts), which is the quick way to make a second verse or a bigger last chorus.",
            schema: schema(
                json!({
                    "section": sec,
                    "bars": {"type": "integer", "description": "1 to 64."},
                    "tempo": {"type": "number", "description": "bpm, 40 to 260. Sections may differ."},
                    "meter": {"type": "string", "description": "e.g. 4/4, 3/4, 6/8, 12/8."},
                    "chords": {"type": "string", "description": "One entry per bar separated by '|', e.g. 'E | C#m | A | B'. Several chords in a bar share it evenly ('A B'); '.' holds the previous chord for a beat share ('C#m . . B' = three beats C#m, one B); '%' repeats the previous bar; 'N.C.' is no chord. The bars repeat when the list is shorter than the section. Names: C, Cm, C7, Cmaj7, Cm7, C9, C6, Csus4, Cdim, C5 (power chord), C/G (bass note)..."},
                    "copy_from": {"type": "string", "description": "An existing section id to copy everything from first."},
                    "thin": {"type": "boolean", "description": "With copy_from on a new section: keep only the copy's drums and bass (a quiet intro)."},
                    "takes_bars": {"type": "number", "description": "With copy_from on a new section: recorded takes play only up to this bar (an outro whose last bars change chords)."},
                    "rename": {"type": "string", "description": "A new id for this section (one word, like verse or chorus-2); the order, the ideas and the loop follow."},
                    "at": {"type": "integer", "description": "For a new section only: its place in the order, 1 for first (default: the end, but before an outro or ending part)."}
                }),
                &[],
            ),
        },
        ToolDef {
            name: "find_grooves",
            description: "Searches 1,150 real drummers' recorded grooves by words (style, tempo, feel: 'rock 120 driving', 'half time ballad 70', 'bossa', 'shuffle', 'funk busy'). Returns ids to give set_drums. A recorded groove plays as the drummer played it, which is what makes the drums sound human.",
            schema: schema(json!({"words": {"type": "string"}, "n": {"type": "integer", "description": "How many, default 8."}}), &["words"]),
        },
        ToolDef {
            name: "set_drums",
            description: "Sets a section's drums. Give a recorded groove (`groove` id from find_grooves, or `words` to pick the best match), or a `tab` you write. Then shape it: `edits` (half time, double time, ride, simpler, busier, swing, softer), `fill` (end: a fill in the last bar before a different section, default; none; every 4), `crash` on the downbeat after another section, `intensity` 0 to 1 (how hard: verse 0.5, chorus 0.8), and the feel (`tightness`, `dynamics`, `feel`, each 0 to 1). Only what you give changes.",
            schema: schema(
                json!({
                    "section": sec,
                    "groove": {"type": "string", "description": "A groove id from find_grooves."},
                    "words": {"type": "string", "description": "Words to find a groove with, used when no id is given."},
                    "start_bar": {"type": "integer", "description": "Where in the recording to start (bars from 0)."},
                    "tab": {"type": "string", "description": "A drum tab: header 'tempo 120 meter 4/4 grid 4 bars 1' then rows like 'HH|x-x-x-x-x-x-x-x-|', 'SN|----X-------X---|', 'BD|X-------X-x-----|' (x hit, X accent, g ghost). The tab loops over the section and is humanised in the song's style."},
                    "edits": {"description": "Edits in order, as a list or a string separated by commas.", "anyOf": [{"type": "string"}, {"type": "array", "items": {"type": "string"}}]},
                    "fill": {"type": "string"},
                    "crash": {"type": "boolean"},
                    "intensity": {"type": "number"},
                    "tightness": {"type": "number"},
                    "dynamics": {"type": "number"},
                    "feel": {"type": "number"},
                    "level_db": level
                }),
                &["section"],
            ),
        },
        ToolDef {
            name: "set_bass",
            description: "Sets a section's bass. A `style` plays the chords' roots and passing notes locked to the kick drum (root8 eighths, root5, walking, bossa, funk16, onedrop, halftime, waltz), or write `notes` yourself. Only what you give changes.",
            schema: schema(
                json!({
                    "section": sec,
                    "style": {"type": "string"},
                    "notes": notes,
                    "follow_kick": {"type": "boolean", "description": "Place notes with the kick drum (default true). root8, root5, walking and waltz keep their own pulse when the kick is too sparse for it (under 3 notes a bar, as over a half-time groove)."},
                    "busier": {"type": "boolean"},
                    "simpler": {"type": "boolean"},
                    "octave_jumps": {"type": "boolean"},
                    "octave": {"type": "integer", "description": "Octaves up (1) or down (-1) from where the style sits (around E1 to E3); also moves written notes."},
                    "vel": {"type": "integer", "description": "How hard, 1 to 127 (default 90). Written notes are scaled by vel/90. Changes the tone more than the loudness; for loudness use level_db."},
                    "level_db": level,
                    "chords": {"type": "string", "description": "Optional: the part's chords, changed in the same step (as in set_section), e.g. when the notes now spell other chords."}
                }),
                &["section"],
            ),
        },
        ToolDef {
            name: "set_part",
            description: "Sets a section's guitar, keys or lead part: a comping pattern played over the chords (`comp`), written `notes`, or both. `instrument` picks the sound (guitar, keys = electric piano, organ, lead). Only what you give changes. get_song_options lists the patterns.",
            schema: schema(
                json!({
                    "section": sec,
                    "part": {"type": "string", "description": "guitar, keys or lead (the three mixer channels)."},
                    "instrument": {"type": "string"},
                    "comp": {"type": "string", "description": "A pattern name, or '' for none."},
                    "notes": notes,
                    "vel": {"type": "integer", "description": "How hard, 1 to 127 (default 90). Written notes are scaled by vel/90. Changes the tone more than the loudness; for loudness use level_db."},
                    "level_db": level,
                    "chords": {"type": "string", "description": "Optional: the part's chords, changed in the same step (as in set_section), e.g. when the notes now spell other chords."},
                    "octave": {"type": "integer", "description": "Moves the comping up or down by octaves (-2 to 2)."}
                }),
                &["section", "part"],
            ),
        },
        ToolDef {
            name: "set_take",
            description: "Places a recorded take (a WAV file: a guitar part, a sung or played line) into a section, playing into one lane (guitar, lead, bass, keys or voice) from a bar of the section. It was played at `played_bpm` (default: the section's tempo, or the tempo of another take from the same file); when the section's tempo differs it is stretched to fit, pitch unchanged. Give `take` (an id) to change one already placed; only what you give changes. A take sits beside the section's written parts; remove the part with remove_from_song if the take replaces it.",
            schema: schema(
                json!({
                    "section": sec,
                    "take": {"type": "string", "description": "The take's id (new or existing), e.g. gtr1."},
                    "lane": {"type": "string", "description": "guitar, lead, bass, keys or voice (a lane for sung takes)."},
                    "file": {"type": "string", "description": "The WAV, relative to the session folder (e.g. takes/t3.wav) or absolute. Mono or stereo, any rate."},
                    "at_bar": {"type": "number", "description": "Where it starts, in bars from the section's first downbeat (0 = bar 1; 2.5 = half way through bar 3)."},
                    "src_start_s": {"type": "number", "description": "Where in the file to start, seconds (to skip a count-in)."},
                    "len_bars": {"type": "number", "description": "How many bars it plays; default the whole file, or to the section's end when looped."},
                    "looped": {"type": "boolean", "description": "Repeat it as a loop of whole bars (the file's length rounded to bars), with crossfaded joins."},
                    "loop_bars": {"type": "number", "description": "With looped: one turn of the loop in bars (e.g. 1.5); null goes back to the file's length rounded to bars."},
                    "gain_db": {"type": "number"},
                    "name": {"type": "string", "description": "What it is, e.g. 'rhythm guitar take 2'."},
                    "played_bpm": {"type": "number", "description": "The tempo the take was played at. Default: the section's tempo when the take is placed."}
                }),
                &["section"],
            ),
        },
        ToolDef {
            name: "set_tempo",
            description: "Changes the song's tempo. With `bpm` alone the first section of the order goes to that tempo and every other section keeps its tempo relative to it (a slower bridge stays slower). Give `section` too to change only that section. Written parts follow at once; recorded takes are stretched to the new tempo with their pitch unchanged, always from the original recording, so changing back gives back exactly what was there. undo_song goes back.",
            schema: schema(json!({"bpm": {"type": "number", "description": "Quarter notes per minute, 40 to 260."}, "section": {"type": "string", "description": "Only this section (optional)."}}), &["bpm"]),
        },
        ToolDef {
            name: "set_key",
            description: "Moves one section (`section`), or the whole song (no section), to another key. Give `semitones` (-12 to 12; 2 is a whole step up) or `key` (\"E minor\", \"G major\", ...): with `key` the part moves the smallest way (at most 6 semitones) to that key signature (E minor and G major count as one). The chords are respelled for the new key, written notes of the bass and the note parts move with them, drums stay, and recorded takes are pitch-shifted from the original recording with their tempo unchanged, so moving back gives back exactly what was there. A section that is a kept idea gets its idea's key updated. One song version; undo_song goes back.",
            schema: schema(json!({"section": {"type": "string", "description": "Only this section (optional; default the whole song)."}, "semitones": {"type": "integer", "description": "How far to move, -12 to 12 (negative is down)."}, "key": {"type": "string", "description": "Or the key to move to, e.g. \"E minor\" or \"A major\"."}}), &[]),
        },
        ToolDef {
            name: "remove_from_song",
            description: "Removes a part from a section (`part`: drums, bass, guitar, keys or lead), a recorded take (`take`: its id), or the whole section (neither), which also takes it out of the order.",
            schema: schema(json!({"section": sec, "part": {"type": "string"}, "take": {"type": "string"}}), &["section"]),
        },
        ToolDef {
            name: "undo_song",
            description: "Goes back to the song before the last change (every version is kept). Give `rev` to go to a particular version; get_song shows the current one.",
            schema: schema(json!({"rev": {"type": "integer"}}), &[]),
        },
        ToolDef {
            name: "accept_song",
            description: "Marks the current song version as accepted. A song change by an agent is a draft until then: it plays at once, and the version the human last accepted is remembered (get_song shows a pending draft and what changed). Normally the human decides this by listening: call it yourself only when the human asked you to, or when your instructions say to accept on your own.",
            schema: schema(json!({}), &[]),
        },
        ToolDef {
            name: "reject_song",
            description: "Throws away the pending song draft: the song goes back to the version the human last accepted, saved as a new version (undo_song brings the draft back).",
            schema: schema(json!({}), &[]),
        },
        ToolDef {
            name: "render_song",
            description: "Plays the band straight through the song (or only `sections`) through the session's block chains and the master. Returns measurements per section with the level of each part as heard (after its blocks and mixer level), one picture (the spectrogram with section borders, a lane per part showing where it plays, and loudness per section) and writes the WAV to the session's renders folder. Also the balance: octave bands against pink noise, bass against kick below 120 Hz, loudness jumps between sections (judged against what is normal for the song's style). With free tracks: each track's and bus's peak and LUFS per section, the curves that played and how far each moved, how deep each duck pushed, and how much the safety limiter took off.",
            schema: schema(
                json!({"sections": {"description": "Only these sections, in song order (a list or a string separated by spaces).", "anyOf": [{"type": "string"}, {"type": "array", "items": {"type": "string"}}]}, "name": {"type": "string", "description": "A name for the WAV file."}, "stems": {"type": "boolean", "description": "Also write each free track and bus as its own WAV next to the mix (paths in the answer)."}, "reference": {"type": "string", "description": "A finished record to compare the mix with (absolute path; WAV, FLAC, MP3, M4A, AIFF): octave balance, loudness, punch, width and how much the loudness moves, yours against it, instead of against pink noise. For a remix, the original song."}}),
                &[],
            ),
        },
        ToolDef {
            name: "set_song_loop",
            description: "Makes one section of the song the loop that blocks are built, measured and checked against (instead of the standard loop). Give '' to go back to the standard loop; set_loop does that too.",
            schema: schema(json!({"section": sec}), &["section"]),
        },
        ToolDef {
            name: "get_song_events",
            description: "Every note and drum hit the band will play, as data, without rendering audio (fast; for drawing a timeline or checking the arrangement). Sections in play order with start times; per lane (kick, snare, hats, cymbals, toms, bass, guitar, keys, lead) the events with time, length, key and velocity. Give `since` (a song version) to learn which sections changed after it. The events are in the answer's data: on the command line run `sj call --json get_song_events '{}'` to print them; get_song with `grid` shows a section as text.",
            schema: schema(json!({"since": {"type": "integer", "description": "A song version to compare with."}}), &[]),
        },
        ToolDef {
            name: "export_song_wav",
            description: "Renders the song through the session's chains and writes it (or the part from `start_s` lasting `len_s` seconds) to a WAV, in the session's renders folder or at `path`. Returns the path. `bypass` leaves some blocks out (a list of block ids, or true for all) without changing the session. Brings the song to -16 LUFS unless `loudness` says otherwise, and reports the balance against pink, bass against kick and loudness per section. Use render_song to also get measurements and the picture.",
            schema: schema(json!({"start_s": {"type": "number"}, "len_s": {"type": "number"}, "name": {"type": "string"}, "path": {"type": "string", "description": "Where to write the WAV. Use an absolute path: a relative one is inside the project folder, not the folder you run from. Folders are made. Default exports/<name>.wav in the project."}, "bypass": crate::tools::bypass_schema(), "loudness": {"description": "Target loudness in LUFS over the whole song (default -16; the peak stays under -1 dBFS), or \"as is\" to keep the level.", "anyOf": [{"type": "number"}, {"type": "string"}]}, "gain_db": {"type": "number", "description": "Use this gain (dB) instead of a loudness target, e.g. to match an export made before."}, "everything": {"type": "boolean", "description": "Leave nothing out: muted parts, tracks and buses play and solo is ignored, for this file only (like the window's export of everything)."}, "track": {"type": "string", "description": "Write only this free track (name), after its own fx, level and pan, without loudness change: a stem."}}), &[]),
        },
        ToolDef {
            name: "part_for_playing",
            description: "A part the band plays (bass, guitar, keys or lead) in one section, written out for the person to play it themselves: a chord chart (one cell per bar), tab on a sixteenth grid (bass tab for bass; guitar tab in standard tuning for guitar, lead and keys) and a one-line summary. Uses what the band really plays the first time through the section, so a bass style or a comping pattern comes out as notes too. Read-only; hand the text to the person as it is (it is fixed-width).",
            schema: schema(json!({"section": sec, "lane": {"type": "string", "description": "bass, guitar, keys or lead."}}), &["section", "lane"]),
        },
        ToolDef {
            name: "get_song_options",
            description: "Lists the instruments, comping patterns and bass styles a song can use.",
            schema: schema(json!({}), &[]),
        },
    ]
}

/// A song tool run for the caller named in `as` (or "agent").
pub fn call(ctx: &mut Ctx, name: &str, a: &Value) -> Result<Out> {
    let who = s(a, "as").unwrap_or_else(|| "agent".to_string());
    call_by(ctx, name, a, &who)
}

/// A song tool run for `who` ("human" changes move the accepted version along).
pub fn call_by(ctx: &mut Ctx, name: &str, a: &Value, who: &str) -> Result<Out> {
    let old = store::load(&ctx.session.dir).ok().flatten();
    let before = old.as_ref().map(|s| s.rev).unwrap_or(0);
    let mut out = match name {
        "accept_song" => return accept_song(ctx, who),
        "reject_song" => {
            let out = reject_song(ctx)?;
            if let (Some(o), Some(n)) = (&old, store::load(&ctx.session.dir).ok().flatten()) {
                sync_idea_keys(&ctx.session.dir, o, &n);
            }
            return Ok(out);
        }
        _ => call_inner(ctx, name, a)?,
    };
    let new = store::load(&ctx.session.dir).ok().flatten();
    let after = new.as_ref().map(|s| s.rev).unwrap_or(0);
    // An idea's key follows its section (set_key, and an undo of one).
    if let (Some(o), Some(n)) = (&old, &new) {
        if after != before {
            sync_idea_keys(&ctx.session.dir, o, n);
        }
    }
    if after != before {
        song::draft::after_change(&ctx.session.dir, before, after, who)?;
    }
    if after != before || matches!(name, "get_song" | "render_song") {
        if let Some((d, _)) = song::draft::pending(&ctx.session.dir)? {
            if !out.text.contains("Song draft pending") {
                out.text.push_str(&format!("\n{}", song::draft::line(&d)));
            }
        }
    }
    Ok(out)
}

fn accept_song(ctx: &mut Ctx, who: &str) -> Result<Out> {
    let pend = song::draft::pending(&ctx.session.dir)?;
    let (old, now) = song::draft::accept(&ctx.session.dir)?;
    let what = pend.and_then(|(d, _)| d["changes"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).collect::<Vec<_>>().join("; "))).unwrap_or_default();
    let text = if old == now {
        format!("Song version {now} was already the accepted one.")
    } else {
        format!("Song version {now} is accepted (it was {old}){}.{}", if who == "human" { "" } else { " — accepted by an agent" }, if what.is_empty() { String::new() } else { format!("\nKept: {what}") })
    };
    Ok(Out { text, data: Some(json!({"accepted_rev": now, "was": old})), ..Default::default() })
}

fn reject_song(ctx: &mut Ctx) -> Result<Out> {
    let pend = song::draft::pending(&ctx.session.dir)?;
    let (draft, song) = song::draft::reject(&ctx.session.dir)?;
    let ch = pend.map(|(d, _)| d["changes"].clone()).unwrap_or(Value::Null);
    Ok(Out {
        text: format!("The draft (version {draft}) is rejected: the song is back to the accepted version, saved as version {}. undo_song brings the draft back.\n{}", song.rev, song_line(&song)),
        data: Some(json!({"rev": song.rev, "rejected_rev": draft, "undone": ch})),
        ..Default::default()
    })
}

fn call_inner(ctx: &mut Ctx, name: &str, a: &Value) -> Result<Out> {
    match name {
        "get_song" => get(ctx, a),
        "get_song_events" => events(ctx, a),
        "part_for_playing" => part_for_playing(ctx, a),
        "export_song_wav" => export(ctx, a),
        "get_song_options" => Ok(ok(options())),
        "find_grooves" => find(a),
        "undo_song" => undo(ctx, a),
        "render_song" => render(ctx, a),
        "set_song_loop" => set_loop(ctx, a),
        _ => change(ctx, name, a),
    }
}

/// A WAV path the caller asked for: absolute, or relative to the session folder; its
/// folder is made and ".wav" is added when missing.
/// Keeps the newest `keep` WAVs that this tool named itself (`<prefix><rev>-<ms>.wav`)
/// and deletes older ones; a file with any other name (one the caller chose) is never touched.
fn prune_renders(dir: &std::path::Path, prefix: &str, just_wrote: &std::path::Path, keep: usize) -> usize {
    let mut files: Vec<(std::time::SystemTime, std::path::PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            let rest = n.strip_prefix(prefix)?.strip_suffix(".wav")?;
            let mut parts = rest.split('-');
            let ok = parts.next()?.chars().all(|c| c.is_ascii_digit()) && parts.next()?.chars().all(|c| c.is_ascii_digit()) && parts.next().is_none();
            ok.then(|| (e.metadata().and_then(|m| m.modified()).ok().unwrap_or(std::time::UNIX_EPOCH), e.path()))
        })
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    let mut n = 0;
    for (_, f) in files.into_iter().skip(keep) {
        if f != just_wrote && std::fs::remove_file(&f).is_ok() {
            let _ = std::fs::remove_dir_all(stems_dir(&f));
            n += 1;
        }
    }
    n
}

/// The folder a render's stems go in, beside it.
fn stems_dir(wav: &std::path::Path) -> std::path::PathBuf {
    wav.with_file_name(format!("{}-stems", wav.file_stem().and_then(|s| s.to_str()).unwrap_or("render")))
}

/// Keeps the newest `keep` renders an agent named (and their stems) in the cache's renders folder; the
/// automatic ones ("song-<rev>-<time>") and instrument checks are left to `prune_renders`.
fn prune_named_renders(dir: &std::path::Path, just_wrote: &std::path::Path, keep: usize) -> usize {
    let auto = |n: &str| {
        n.strip_prefix("song-").and_then(|r| r.strip_suffix(".wav")).is_some_and(|r| r.split('-').count() == 2 && r.split('-').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit())))
    };
    let mut files: Vec<(std::time::SystemTime, std::path::PathBuf)> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| {
            let n = e.file_name().to_string_lossy().to_string();
            (n.ends_with(".wav") && !auto(&n) && !n.starts_with("instrument-")).then(|| (e.metadata().and_then(|m| m.modified()).ok().unwrap_or(std::time::UNIX_EPOCH), e.path()))
        })
        .collect();
    files.sort_by(|a, b| b.0.cmp(&a.0));
    let mut n = 0;
    for (_, f) in files.into_iter().skip(keep) {
        if f != just_wrote && std::fs::remove_file(&f).is_ok() {
            let _ = std::fs::remove_dir_all(stems_dir(&f));
            n += 1;
        }
    }
    n
}

pub fn out_path(session: &std::path::Path, p: &str) -> Result<std::path::PathBuf> {
    let p: std::path::PathBuf = match p.strip_prefix("~/") {
        Some(rest) => std::env::var_os("HOME").map(|h| std::path::PathBuf::from(h).join(rest)).unwrap_or_else(|| p.into()),
        None => p.into(),
    };
    let mut path = if p.is_absolute() { p } else { session.join(p) };
    if path.extension().is_none() {
        path.set_extension("wav");
    }
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d).with_context(|| format!("cannot make the folder {}", d.display()))?;
    }
    Ok(path)
}

fn check_level(a: &Value) -> Result<()> {
    if let Some(v) = a.get("level_db").filter(|v| !v.is_null()) {
        let d = v.as_f64().ok_or_else(|| anyhow!("level_db is a number of dB, e.g. -3"))?;
        if !(-40.0..=12.0).contains(&d) {
            bail!("level_db runs from -40 to +12 dB (got {d})");
        }
    }
    Ok(())
}

fn ok(text: impl Into<String>) -> Out {
    Out { text: text.into(), ..Default::default() }
}

fn s(a: &Value, k: &str) -> Option<String> {
    a.get(k).and_then(|v| v.as_str()).map(|x| x.trim().to_string())
}

fn list(a: &Value, k: &str) -> Option<Vec<String>> {
    match a.get(k)? {
        Value::String(t) => Some(t.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()).map(String::from).collect()),
        Value::Array(v) => Some(v.iter().filter_map(|x| x.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect()),
        _ => None,
    }
}

fn load(ctx: &Ctx) -> Result<Option<Song>> {
    store::load(&ctx.session.dir)
}

fn need(ctx: &Ctx) -> Result<Song> {
    load(ctx)?.ok_or_else(|| anyhow!("there is no song yet. Start with set_song (title, key, style) and set_section for each section"))
}

fn new_song() -> Song {
    Song { title: "Untitled".into(), key: "E".into(), key_set: false, style: "rock".into(), seed: 1, sections: vec![], order: vec![], ending: "ring".into(), rev: 0, parent: 0, note: String::new(), dir: None, tracks: vec![], buses: vec![], lane_names: Default::default(), format: song::model::FORMAT }
}

fn sec_mut<'a>(song: &'a mut Song, id: &str) -> Result<&'a mut Section> {
    let ids: Vec<String> = song.sections.iter().map(|s| s.id.clone()).collect();
    song.section_mut(id).ok_or_else(|| anyhow!("no section '{id}'. Sections: {}. Create it with set_section first", if ids.is_empty() { "none yet".into() } else { ids.join(", ") }))
}

/// Lays the given keys of `a` over a part's JSON, so only what is given changes.
fn overlay<T: serde::Serialize + serde::de::DeserializeOwned>(old: Option<&T>, a: &Value, keys: &[&str], what: &str) -> Result<T> {
    let mut v = match old {
        Some(o) => serde_json::to_value(o)?,
        None => Value::Object(Map::new()),
    };
    for k in keys {
        if let Some(x) = a.get(*k) {
            if x.is_null() {
                v.as_object_mut().unwrap().remove(*k);
            } else {
                v[*k] = x.clone();
            }
        }
    }
    serde_json::from_value(v).map_err(|e| anyhow!("the {what} settings do not fit: {e}"))
}

fn change(ctx: &mut Ctx, name: &str, a: &Value) -> Result<Out> {
    let mut song = match load(ctx)? {
        Some(s) => s,
        None if matches!(name, "set_song" | "set_section") => new_song(),
        None => return Err(need(ctx).unwrap_err()),
    };
    let id = s(a, "section").unwrap_or_default();
    if !matches!(name, "set_song" | "set_tempo" | "set_key") && id.is_empty() {
        bail!("give `section`, the name of the section to make or change (for example \"verse\")");
    }
    check_level(a)?;
    let (note, next) = match name {
        "set_song" => set_song(&mut song, a)?,
        "set_section" => set_section(&mut song, &id, a)?,
        "set_tempo" => set_tempo(&mut song, a)?,
        "set_key" => set_key(&mut song, a, &ctx.session.dir)?,
        "set_drums" => set_drums(&mut song, &id, a)?,
        "set_bass" => set_bass(&mut song, &id, a)?,
        "set_part" => set_part(&mut song, &id, a)?,
        "set_take" => set_take(&mut song, &id, a, &ctx.session.dir)?,
        "remove_from_song" => remove(&mut song, &id, a)?,
        other => bail!("no song tool named '{other}'"),
    };
    let song = store::save(&ctx.session.dir, song, &note)?;
    // A renamed section takes its idea (in ideas.json) and the loop with it.
    if name == "set_section" {
        if let Some(r) = s(a, "rename").filter(|r| *r != id) {
            let mut ideas = jam::load_ideas(&ctx.session.dir);
            if ideas.iter().any(|i| i.section == id) {
                for i in &mut ideas {
                    if i.section == id {
                        i.section = r.clone();
                    }
                }
                let _ = jam::save_ideas(&ctx.session.dir, &ideas);
            }
            let _ = ctx.session.update(|st| {
                if st.loop_cfg.section.as_deref() == Some(id.as_str()) {
                    st.loop_cfg.section = Some(r.clone());
                }
                Ok(())
            });
        }
    }
    // Only what changed: the section that was touched, or the song line.
    let shown = s(a, "rename").filter(|r| !r.is_empty() && name == "set_section").unwrap_or(id.clone());
    let body = match song.section(&shown) {
        Some(sec) if !matches!(name, "set_song" | "set_tempo") => section_text(sec, song.dir.as_deref()),
        _ => song_line(&song),
    };
    let mut text = format!("{note} (song version {}).\n{body}", song.rev);
    if matches!(name, "set_section" | "set_song" | "set_tempo" | "set_key") {
        text.push_str(&check_text(&song));
    }
    if !next.is_empty() {
        text.push_str(&format!("\nNext: {next}"));
    }
    Ok(ok(text))
}

fn set_tempo(song: &mut Song, a: &Value) -> Result<(String, String)> {
    let t = a.get("bpm").and_then(|v| v.as_f64()).ok_or_else(|| anyhow!("give `bpm`, the new tempo (40 to 260)"))?;
    let only = s(a, "section").filter(|x| !x.is_empty());
    let did = song.set_tempo(t, only.as_deref())?;
    if did.is_empty() {
        bail!("the tempo is already {} bpm; nothing changed", bpm(t));
    }
    let takes: usize = did.iter().filter_map(|(id, _, _)| song.section(id)).map(|x| x.takes.len()).sum();
    let list: Vec<String> = did.iter().map(|(id, a, b)| format!("'{id}' {} to {} bpm", bpm(*a), bpm(*b))).collect();
    let stretched = if takes > 0 { format!("; {takes} recorded take{} stretched to fit, pitch unchanged", if takes == 1 { "" } else { "s" }) } else { String::new() };
    Ok((format!("Tempo changed: {}{stretched}", list.join(", ")), "render_song to hear it; undo_song or set_tempo back gives back exactly what was there".into()))
}

/// A section's key signature (`theory::key_sig`) and its name: the key its idea was heard in,
/// else the key its chords fit best, else the song's key.
fn section_key(sec: &Section, song: &Song, ideas: &[jam::Idea]) -> Option<(u8, String)> {
    use song::theory::{chords_sig, key_sig, note_name, sig_flats};
    if let Some(i) = ideas.iter().find(|i| i.section == sec.id) {
        if let Some(s) = key_sig(&i.take.key) {
            return Some((s, i.take.key.clone()));
        }
    }
    if let Some(s) = chords_sig(&sec.chords) {
        // Named minor when the first chord is the minor home chord of that signature.
        let first = sec.chords.split(|c: char| c.is_whitespace() || c == '|').find_map(|w| song::theory::parse_chord(w).ok());
        let minor = first.is_some_and(|c| c.third() == Some(3) && c.root == (s + 9) % 12);
        let name = if minor { format!("{} minor", note_name((s + 9) % 12, sig_flats(s))) } else { format!("{} major", note_name(s, sig_flats(s))) };
        return Some((s, name));
    }
    key_sig(&song.key).map(|s| (s, key_words(&song.key)))
}

/// "Em" as "E minor", "A" as "A major"; names already in words are kept.
fn key_words(k: &str) -> String {
    let k = k.trim();
    match (song::theory::key_tonic(k), song::theory::pitch_class(k)) {
        (Some((_, minor)), Some((_, used))) if !k.contains(' ') => format!("{} {}", &k[..used], if minor { "minor" } else { "major" }),
        _ => k.to_string(),
    }
}

fn set_key(song: &mut Song, a: &Value, dir: &std::path::Path) -> Result<(String, String)> {
    use song::theory::{key_sig, key_tonic, move_key_name, shift_between, sig_flats};
    let only = s(a, "section").filter(|x| !x.is_empty());
    let ideas = jam::load_ideas(dir);
    let want = s(a, "key").filter(|x| !x.is_empty());
    let semis_arg = a.get("semitones").filter(|v| !v.is_null());
    if want.is_some() && semis_arg.is_some() {
        bail!("give `semitones` or `key`, not both");
    }
    let whom = only.as_deref().map(|x| format!("\"{x}\"")).unwrap_or_else(|| "the song".into());
    // The key the part is in now, and the sections that move.
    let (from_sig, from_name, moved): (Option<u8>, String, Vec<String>) = match &only {
        Some(id) => {
            let sec = song.section(id).ok_or_else(|| anyhow!("there is no section '{id}'. Sections: {}", ids(song)))?;
            let k = section_key(sec, song, &ideas);
            (k.as_ref().map(|x| x.0), k.map(|x| x.1).unwrap_or_default(), vec![id.clone()])
        }
        None => {
            if song.sections.is_empty() {
                bail!("the song has no sections yet; nothing to move");
            }
            // A key the person chose says where the song should be, not where its parts are: read the parts.
            let parts = song.lead_section().and_then(|x| section_key(x, song, &ideas));
            let k = if song.key_set && want.is_some() { parts.clone() } else { None }
                .or_else(|| key_sig(&song.key).map(|s| (s, key_words(&song.key))))
                .or(parts);
            (k.as_ref().map(|x| x.0), k.map(|x| x.1).unwrap_or_default(), song.sections.iter().map(|x| x.id.clone()).collect())
        }
    };
    let semis: i32 = match (&want, semis_arg) {
        (Some(k), _) => {
            let to = key_sig(k).filter(|_| key_tonic(k).is_some()).ok_or_else(|| anyhow!("'{k}' is not a key; write it like E minor, G major, F# minor, Bb major"))?;
            let from = from_sig.ok_or_else(|| anyhow!("cannot tell what key {whom} is in now (no chords and no key); give `semitones` instead"))?;
            let d = shift_between(from, to);
            if d == 0 {
                bail!("{whom} is already in {from_name}, which has the same notes as {k}; nothing changed");
            }
            d
        }
        (None, Some(v)) => {
            let n = v.as_f64().filter(|x| x.fract() == 0.0 && (-12.0..=12.0).contains(x)).ok_or_else(|| anyhow!("`semitones` is a whole number from -12 to 12 (2 is a whole step up)"))? as i32;
            if n == 0 {
                bail!("`semitones` is 0; nothing to move");
            }
            n
        }
        (None, None) => bail!("give `semitones` (-12 to 12) or `key` (like \"E minor\")"),
    };
    let mut takes = 0usize;
    for id in &moved {
        let sig = section_key(song.section(id).unwrap(), song, &ideas).map(|k| k.0).or(from_sig).unwrap_or(0);
        let flats = sig_flats((sig as i32 + semis).rem_euclid(12) as u8);
        let sec = song.section_mut(id).unwrap();
        sec.move_key(semis, flats)?;
        takes += sec.takes.len();
    }
    let free = move_tracks_key(song, &moved, semis);
    if only.is_none() {
        song.key = match (&want, song.key_set) {
            (Some(k), true) => k.clone(),
            _ => move_key_name(&song.key, semis),
        };
    }
    let what = match &only {
        Some(id) => format!("Moved \"{id}\""),
        None => "Moved the whole song".to_string(),
    };
    let by = format!("{} semitone{} {}", semis.abs(), if semis.abs() == 1 { "" } else { "s" }, if semis > 0 { "up" } else { "down" });
    let keys = if from_name.is_empty() { String::new() } else { format!(", from {from_name} to {}", move_key_name(&from_name, semis)) };
    let rec = match takes {
        0 => String::new(),
        1 => ". The recorded playing was pitch-shifted to match, its timing unchanged".to_string(),
        n => format!(". The {n} recorded takes were pitch-shifted to match, their timing unchanged"),
    };
    let rec = match free {
        0 => rec,
        1 => format!("{rec}. 1 track moved with it (notes and audio; kit hits stay)"),
        n => format!("{rec}. {n} tracks moved with it (notes and audio; kit hits and drum tracks stay)"),
    };
    Ok((format!("{what} {by}{keys}{rec}"), "render_song to hear it; set_key back (or undo_song) gives back exactly what was there".into()))
}

/// Moves the free tracks with the key in these sections: notes by pitch and audio clips (pitch-shifted, timing
/// unchanged). Kit hits, and tracks whose role is drums, percussion or fx, stay. Returns the tracks moved.
pub fn move_tracks_key(song: &mut Song, sections: &[String], semis: i32) -> usize {
    use song::tracks::{Clip, Key};
    let mut moved = 0;
    for t in song.tracks.iter_mut() {
        if matches!(t.role.trim().to_ascii_lowercase().as_str(), "drums" | "percussion" | "fx") {
            continue;
        }
        let mut any = false;
        for id in sections {
            let Some(clips) = t.parts.get_mut(id) else { continue };
            for c in clips.iter_mut() {
                match c {
                    Clip::Notes(n) => {
                        let sound = if n.sound.trim().is_empty() { t.sound.as_str() } else { n.sound.as_str() };
                        if sound.trim().starts_with("kit:") {
                            continue;
                        }
                        for x in n.notes.iter_mut() {
                            if let Key::Pitch(p) = &mut x.key {
                                *p = (*p as i32 + semis).clamp(0, 127) as u8;
                                any = true;
                            }
                        }
                    }
                    Clip::Audio(a) => {
                        a.semitones += semis as f32;
                        any = true;
                    }
                }
            }
        }
        moved += any as usize;
    }
    moved
}

/// Keeps each idea's key (in ideas.json) in step with its section after a song change: when the
/// section's recorded take was moved by some semitones (set_key, or an undo of one), the idea's
/// key and chords move by as much.
fn sync_idea_keys(dir: &std::path::Path, before: &Song, after: &Song) {
    use song::theory::{key_sig, move_chords, move_key_name, move_name, sig_flats};
    let mut ideas = jam::load_ideas(dir);
    let mut changed = false;
    for i in &mut ideas {
        let (Some(b), Some(a)) = (before.section(&i.section), after.section(&i.section)) else { continue };
        let Some(d) = a.takes.iter().find_map(|t| b.takes.iter().find(|x| x.id == t.id).map(|x| t.semitones - x.semitones)) else { continue };
        if d == 0.0 || d.fract() != 0.0 {
            continue;
        }
        let d = d as i32;
        let flats = key_sig(&i.take.key).map(|s| sig_flats((s as i32 + d).rem_euclid(12) as u8)).unwrap_or(false);
        for t in std::iter::once(&mut i.take).chain(i.layers.iter_mut()) {
            t.key = move_key_name(&t.key, d);
            t.chords = move_chords(&t.chords, d, flats);
            for bar in &mut t.chord_bars {
                for (_, c) in &mut bar.chords {
                    *c = move_name(c, d, flats);
                }
            }
        }
        changed = true;
    }
    if changed {
        let _ = jam::save_ideas(dir, &ideas);
    }
}

fn set_song(song: &mut Song, a: &Value) -> Result<(String, String)> {
    let mut did = vec![];
    if let Some(t) = s(a, "title") {
        song.title = t;
        did.push("title");
    }
    if let Some(k) = s(a, "key") {
        let tonic = k.split_whitespace().next().unwrap_or("");
        song::theory::parse_chord(tonic).map_err(|_| anyhow!("'{k}' is not a key; write E, A minor, Bb, F# major"))?;
        song.key = k;
        song.key_set = true;
        did.push("key");
    }
    if let Some(t) = s(a, "style") {
        song.style = t.to_lowercase();
        did.push("style");
    }
    if let Some(n) = a.get("seed").and_then(|v| v.as_u64()) {
        song.seed = n;
        did.push("seed");
    }
    if let Some(e) = s(a, "ending") {
        if !["ring", "stop", "fade"].contains(&e.as_str()) {
            bail!("ending is ring, stop or fade");
        }
        song.ending = e;
        did.push("ending");
    }
    if let Some(o) = list(a, "order") {
        for id in &o {
            if song.section(id).is_none() {
                bail!("the order names '{id}' but there is no such section. Create it with set_section, or use one of: {}", ids(song));
            }
        }
        song.order = o;
        did.push("order");
    }
    if did.is_empty() {
        bail!("nothing to set: give title, key, style, seed, order or ending");
    }
    let next = if song.sections.is_empty() { "create the sections with set_section (bars, tempo, chords)" } else { "render_song to hear the change" };
    Ok((format!("Set the song's {}", did.join(", ")), next.into()))
}

fn ids(song: &Song) -> String {
    song.sections.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(", ")
}

/// What a section holds, in words ("chords, drums, bass, guitar, levels").
fn copied_text(sec: Option<&Section>) -> String {
    let Some(sec) = sec else { return String::new() };
    let mut w: Vec<String> = vec![];
    if !sec.chords.is_empty() {
        w.push("chords".into());
    }
    if sec.drums.is_some() {
        w.push("drums".into());
    }
    if sec.bass.is_some() {
        w.push("bass".into());
    }
    for k in sec.parts.keys() {
        w.push(k.clone());
    }
    if !sec.takes.is_empty() {
        w.push("takes".into());
    }
    let lv = sec.drums.as_ref().map(|d| d.level_db != 0.0).unwrap_or(false) || sec.bass.as_ref().map(|b| b.level_db != 0.0).unwrap_or(false) || sec.parts.values().any(|p| p.level_db != 0.0) || sec.takes.iter().any(|t| t.gain_db != 0.0);
    if lv {
        w.push("part levels (level_db and take gain: the copy starts with the same boosts and cuts)".into());
    }
    if w.is_empty() { String::new() } else { format!(": {}", w.join(", ")) }
}

/// A tempo for text: at most one decimal ("117.1", "120").
pub fn bpm(t: f64) -> String {
    let r = (t * 10.0).round() / 10.0;
    if (r - r.round()).abs() < 1e-9 { format!("{}", r as i64) } else { format!("{r:.1}") }
}

/// The tempo most sections of the order have (ties: the first one).
fn common_tempo(song: &Song) -> Option<f64> {
    let mut counts: Vec<(f64, usize)> = vec![];
    for id in &song.order {
        if let Some(sec) = song.section(id) {
            match counts.iter_mut().find(|(t, _)| (*t - sec.tempo).abs() < 0.01) {
                Some(c) => c.1 += 1,
                None => counts.push((sec.tempo, 1)),
            }
        }
    }
    counts.iter().fold(None, |best: Option<(f64, usize)>, c| if best.map(|b| c.1 > b.1).unwrap_or(true) { Some(*c) } else { best }).map(|b| b.0)
}

/// Things worth a look in the order, one plain line each: parts with nothing in them, and tempos
/// that jump by more than 15% from both neighbours.
pub fn check_lines(song: &Song) -> Vec<String> {
    let mut out = vec![];
    let mut seen = std::collections::BTreeSet::new();
    for (i, id) in song.order.iter().enumerate() {
        let Some(sec) = song.section(id) else { continue };
        if !seen.insert(id.clone()) {
            continue;
        }
        // The song's own tracks count too: one with the role drums (or bass) playing here is the drums (or bass).
        let tracks_here: Vec<&song::tracks::Track> = song.tracks.iter().filter(|t| !t.mute && t.parts.get(id).is_some_and(|c| !c.is_empty())).collect();
        let track_role = |r: &str| tracks_here.iter().any(|t| track_plays_role(t, r));
        // Dance styles leave the drums or bass out of intros, breaks, builds and outros on purpose.
        let thin_ok = dance_style(&song.style) && thin_section(id);
        let has_parts = !sec.parts.is_empty() || !sec.takes.is_empty() || !tracks_here.is_empty();
        let band_plays = sec.bass.is_some() || !sec.parts.is_empty();
        let mut missing = vec![];
        // Chords only matter to the band's parts; a section made of tracks plays its own notes.
        if sec.chords.trim().is_empty() && (band_plays || tracks_here.is_empty()) {
            missing.push("chords");
        }
        if sec.drums.is_none() && !sec.takes.iter().any(|t| t.lane == "drums") && !track_role("drums") && !thin_ok {
            missing.push("drums");
        }
        if sec.bass.is_none() && !sec.takes.iter().any(|t| t.lane == "bass") && !track_role("bass") && !thin_ok {
            missing.push("bass");
        }
        if sec.chords.trim().is_empty() {
            let silent: Vec<&str> = [("bass", sec.bass.as_ref().map(|b| b.notes.is_empty()).unwrap_or(false)), ("guitar", sec.parts.get("guitar").map(|p| p.notes.is_empty()).unwrap_or(false)), ("keys", sec.parts.get("keys").map(|p| p.notes.is_empty()).unwrap_or(false)), ("lead", sec.parts.get("lead").map(|p| p.notes.is_empty()).unwrap_or(false))].into_iter().filter(|x| x.1).map(|x| x.0).collect();
            if !silent.is_empty() {
                out.push(format!("'{id}': the {} will be silent until the section has chords (set_section chords) or the part has written notes.", silent.join(" and the ")));
            }
        }
        if missing.len() == 3 && !has_parts {
            out.push(format!("'{id}' has nothing in it yet (no chords, drums, bass or other parts)."));
        } else if !missing.is_empty() {
            out.push(format!("'{id}' has no {}.", missing.join(", no ")));
        }
        let near = |j: Option<usize>| j.and_then(|j| song.order.get(j)).and_then(|o| song.section(o)).map(|o| o.tempo);
        let (p, n) = (near(i.checked_sub(1)), near(Some(i + 1)));
        let far = |o: Option<f64>| o.map(|t| (sec.tempo - t).abs() / t > 0.15);
        let nb: Vec<bool> = [far(p), far(n)].into_iter().flatten().collect();
        if !nb.is_empty() && nb.iter().all(|x| *x) {
            let side: Vec<String> = [p, n].iter().flatten().map(|t| format!("{t} bpm")).collect();
            out.push(format!("'{id}' is at {} bpm but its neighbours are at {}: more than 15% apart. Set tempo if that is not meant.", bpm(sec.tempo), side.join(" and ")));
        }
    }
    out
}

/// Whether a free track does the job of `role` ("drums" or "bass"): its role says so, or, with no
/// role set, its sound or name does (a kit is drums; sub, reese, wobble or a name with "bass" is bass).
pub fn track_plays_role(t: &song::tracks::Track, role: &str) -> bool {
    if !t.role.is_empty() {
        return t.role == role;
    }
    let (sound, name) = (t.sound.to_lowercase(), t.name.to_lowercase());
    match role {
        "drums" => sound.starts_with("kit:") || ["kick", "drum", "snare", "hat", "perc", "clap"].iter().any(|w| name.contains(w)),
        "bass" => ["sub", "reese", "wobble", "growl"].contains(&sound.as_str()) || sound.contains("bass") || name.contains("bass") || name.contains("sub"),
        _ => false,
    }
}

/// Styles where a section without drums or bass is normal.
pub fn dance_style(style: &str) -> bool {
    let s = style.to_lowercase();
    ["club", "house", "edm", "dubstep", "techno", "trap", "dance", "trance", "dnb", "drum and bass", "garage"].iter().any(|w| s.contains(w))
}

/// Sections that are thin on purpose in dance music, judged by their name.
fn thin_section(id: &str) -> bool {
    let s = id.to_lowercase();
    ["intro", "break", "outro", "build", "riser", "breakdown", "bridge"].iter().any(|w| s.contains(w))
}

/// What a finished mix in this style reads against pink noise, per octave band (same bands and
/// reference as `song::balance::pink`), and the word for it. Rough figures from published
/// spectral averages of commercial releases: dance music sits higher below 125 Hz.
fn style_reference(style: &str) -> (&'static str, [f32; 9]) {
    let s = style.to_lowercase();
    if ["dubstep", "trap", "dnb", "drum and bass"].iter().any(|w| s.contains(w)) {
        ("bass-heavy dance music", [8.0, 7.0, 3.0, 0.0, -1.0, -1.0, -1.0, -2.0, -5.0])
    } else if dance_style(&s) {
        ("club music", [5.0, 6.0, 3.0, 0.0, -1.0, -1.0, -1.0, -2.0, -5.0])
    } else if ["hip", "rap", "r&b", "rnb"].iter().any(|w| s.contains(w)) {
        ("hip hop", [5.0, 5.0, 2.0, 0.0, -1.0, -1.0, -1.0, -2.0, -5.0])
    } else {
        ("most records", [0.0; 9])
    }
}

fn check_text(song: &Song) -> String {
    let l = check_lines(song);
    if l.is_empty() { String::new() } else { format!("\nCheck:\n{}", l.iter().map(|x| format!("  - {x}")).collect::<Vec<_>>().join("\n")) }
}

fn set_section(song: &mut Song, id: &str, a: &Value) -> Result<(String, String)> {
    let mut did = vec![];
    if song.section(id).is_none() {
        let mut sec = match s(a, "copy_from") {
            Some(from) => song.section(&from).cloned().ok_or_else(|| anyhow!("no section '{from}' to copy. Sections: {}", ids(song)))?,
            None => {
                // A new section sits next to the last part of the order: it takes that tempo and meter,
                // else the most common tempo of the order. The answer says which.
                let mut n = Section::new(id);
                if a.get("tempo").is_none() {
                    let neighbour = song.order.last().and_then(|o| song.section(o)).or(song.sections.last());
                    if let Some(last) = neighbour {
                        n.tempo = last.tempo;
                        n.meter = last.meter;
                        did.push(format!("took {} bpm from '{}', the part it sits next to", bpm(last.tempo), last.id));
                    } else if let Some(t) = common_tempo(song) {
                        n.tempo = t;
                        did.push(format!("took {} bpm, the most common tempo in the song", bpm(t)));
                    }
                }
                n
            }
        };
        sec.id = id.to_string();
        // A thinner copy (an intro): only its drums and bass.
        if a.get("thin").and_then(|v| v.as_bool()).unwrap_or(false) {
            sec.parts.clear();
            sec.takes.clear();
            if let Some(d) = sec.drums.as_mut() {
                d.intensity = 0.3;
                d.crash = false;
                d.fill = "none".into();
            }
            if let Some(b) = sec.bass.as_mut() {
                b.simpler = true;
                b.busier = false;
                b.octave_jumps = false;
            }
            did.push("kept only its drums and bass, played quietly".to_string());
        }
        // An outro whose last bars change: recorded playing stops before them.
        if let Some(n) = a.get("takes_bars").and_then(|v| v.as_f64()).filter(|n| *n > 0.0) {
            let n = n.min(sec.bars as f64);
            for t in sec.takes.iter_mut().filter(|t| t.at_bar < n) {
                let len = t.len_bars.unwrap_or(sec.bars as f64 - t.at_bar);
                t.len_bars = Some(len.min(n - t.at_bar));
            }
            sec.takes.retain(|t| t.at_bar < n);
            if !sec.takes.is_empty() {
                did.push(format!("recorded playing plays only its first {n} bars"));
            }
        }
        let copied = if s(a, "copy_from").is_some() { format!("; copied from '{}' ({}; tempo {} bpm kept, set tempo to change it)", s(a, "copy_from").unwrap_or_default(), copied_text(Some(&sec)).trim_start_matches(": "), bpm(sec.tempo)) } else { String::new() };
        song.sections.push(sec);
        let at = a.get("at").and_then(|v| v.as_u64()).map(|n| (n.max(1) as usize - 1).min(song.order.len()));
        match at {
            Some(i) => {
                song.order.insert(i, id.to_string());
                did.insert(0, format!("created section '{id}' and put it at place {} of the order{copied}", i + 1));
            }
            None => {
                // A new part goes in before an outro or ending, not after it (pass "at" to put it there anyway).
                let closing = jam::closing_from(&song.order);
                let is_closing = jam::closing_from(&[id.to_string()]) == 0;
                if closing < song.order.len() && !is_closing {
                    song.order.insert(closing, id.to_string());
                    did.insert(0, format!("created section '{id}' and put it before '{}', the song's ending part (place {} of the order){copied}", song.order[closing + 1], closing + 1));
                } else {
                    song.order.push(id.to_string());
                    did.insert(0, format!("created section '{id}' and added it to the end of the order{copied}"));
                }
            }
        }
    } else if let Some(from) = s(a, "copy_from") {
        let src = song.section(&from).cloned().ok_or_else(|| anyhow!("no section '{from}' to copy. Sections: {}", ids(song)))?;
        let sec = sec_mut(song, id)?;
        *sec = Section { id: id.to_string(), ..src };
        did.push(format!("copied '{from}' into '{id}'{}", copied_text(song.section(id))));
    }
    let sec = sec_mut(song, id)?;
    if let Some(n) = a.get("bars").and_then(|v| v.as_u64()) {
        if !(1..=64).contains(&n) {
            bail!("bars runs from 1 to 64");
        }
        sec.bars = n as u32;
        did.push(format!("{n} bars"));
    }
    if let Some(t) = a.get("tempo").and_then(|v| v.as_f64()) {
        if !(40.0..=260.0).contains(&t) {
            bail!("tempo runs from 40 to 260 bpm");
        }
        sec.tempo = t;
        did.push(format!("{t} bpm"));
    }
    if let Some(m) = s(a, "meter") {
        let (n, d) = m.split_once('/').ok_or_else(|| anyhow!("meter is written like 4/4, 3/4 or 6/8"))?;
        let (n, d): (u8, u8) = (n.trim().parse().map_err(|_| anyhow!("meter is written like 4/4"))?, d.trim().parse().map_err(|_| anyhow!("meter is written like 4/4"))?);
        if !(1..=15).contains(&n) || ![2, 4, 8, 16].contains(&d) {
            bail!("meter: 1 to 15 beats over 2, 4, 8 or 16");
        }
        sec.meter = [n, d];
        did.push(format!("meter {m}"));
    }
    if let Some(c) = s(a, "chords") {
        model::parse_chord_bars(&c).context("the chords cannot be read; write one bar per '|', e.g. 'E | C#m | A B | %'")?;
        sec.chords = c;
        did.push("chords".into());
    }
    if let Some(r) = s(a, "rename") {
        if r != id {
            if r.trim().is_empty() || r.chars().any(|c| c.is_whitespace() || c == '|') {
                bail!("a section id is one word, like verse, chorus or chorus-2");
            }
            if song.section(&r).is_some() {
                bail!("there is already a section '{r}'");
            }
            sec_mut(song, id)?.id = r.clone();
            for o in &mut song.order {
                if o == id {
                    *o = r.clone();
                }
            }
            did.push(format!("renamed from '{id}' (its old name)"));
        }
    }
    if did.is_empty() {
        bail!("nothing to set: give bars, tempo, meter, chords, copy_from or rename");
    }
    let sec = song.section(&s(a, "rename").unwrap_or(id.to_string())).unwrap();
    let mut next = vec![];
    if sec.chords.is_empty() {
        next.push("give it chords");
    }
    if sec.drums.is_none() {
        next.push("set_drums");
    }
    if sec.bass.is_none() {
        next.push("set_bass");
    }
    if sec.parts.is_empty() {
        next.push("set_part for guitar or keys");
    }
    let next = if next.is_empty() { "render_song".to_string() } else { next.join(", ") };
    Ok((format!("Section '{}': {}", sec.id, did.join(", ")), next))
}

fn set_drums(song: &mut Song, id: &str, a: &Value) -> Result<(String, String)> {
    let mut a = a.clone();
    let edits = match a.get("edits") {
        Some(Value::String(t)) => Some(t.split([',', ';']).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).collect::<Vec<_>>()),
        _ => list(&a, "edits"),
    };
    if let Some(e) = edits {
        a["edits"] = json!(e);
    }
    // A new source replaces the others.
    let sec = sec_mut(song, id)?;
    let mut old = sec.drums.clone();
    if let Some(o) = &mut old {
        if a.get("groove").is_some() || a.get("words").is_some() {
            o.tab = None;
            if a.get("groove").is_none() {
                o.groove = None;
                o.start_bar = None;
            } else if a.get("words").is_none() {
                o.words.clear();
            }
        }
        if a.get("tab").is_some() {
            o.groove = None;
            o.words.clear();
        }
    }
    // Words with no id: the best-matching recorded groove in the section's meter is picked.
    let mut picked: Option<String> = None;
    if a.get("groove").is_none() && a.get("tab").is_none() {
        if let Some(w) = s(&a, "words").filter(|w| !w.trim().is_empty()) {
            let (meter, tempo) = {
                let sec = song.section(id).ok_or_else(|| anyhow!("no section '{id}'"))?;
                ((sec.meter[0], sec.meter[1]), sec.tempo)
            };
            let has_tempo = w.split_whitespace().any(|x| x.parse::<f64>().is_ok());
            let q = if has_tempo { w.clone() } else { format!("{w} {tempo:.0}") };
            let found = find(&json!({"words": q, "n": 12}))?;
            let ix = song::perform::index()?;
            let ids: Vec<String> = found.data.as_ref().and_then(|d| d.as_array()).map(|v| v.iter().filter_map(|c| c["id"].as_str().map(String::from)).collect()).unwrap_or_default();
            let best = ids.into_iter().find(|g| ix.find(g).map(|f| (f.meter.0, f.meter.1) == meter).unwrap_or(false));
            match best {
                Some(g) => {
                    a["groove"] = json!(g);
                    picked = Some(format!("Picked groove '{g}' for the words '{w}' (find_grooves lists others)."));
                }
                None => bail!("no recorded groove in {}/{} matches '{w}'. Try plainer words (a style and a feel), or write a `tab`", meter.0, meter.1),
            }
        }
    }
    if let Some(t) = s(&a, "tab") {
        band::tab::from_tab(&t).context("the tab cannot be read; start with a header like 'tempo 120 meter 4/4 grid 4 bars 1' and rows like 'BD|X-------X-------|'")?;
    }
    if let Some(g) = s(&a, "groove") {
        let ix = song::perform::index()?;
        if ix.find(&g).is_none() {
            bail!("no groove with id '{g}'. Find one with find_grooves");
        }
    }
    let part: DrumPart = overlay(old.as_ref(), &a, &["groove", "words", "start_bar", "tab", "edits", "fill", "crash", "intensity", "tightness", "dynamics", "feel", "level_db"], "drum")?;
    if part.groove.is_none() && part.words.is_empty() && part.tab.is_none() {
        bail!("the drums need a groove id, words to find one, or a tab");
    }
    let sec = sec_mut(song, id)?;
    sec.drums = Some(part);
    // Show what the drummer will play.
    let sec = song.section(id).unwrap();
    let (p, notes) = song::perform::section_drums(song, sec, sec.drums.as_ref().unwrap(), 0, false, false, song.seed).context("these drums cannot be played")?;
    let mut note = format!("Drums for '{id}' set");
    if let Some(p) = &picked {
        note = format!("{p} {note}");
    }
    if !notes.is_empty() {
        note.push_str(&format!(" ({})", notes.join("; ")));
    }
    let _ = p;
    Ok((note, "get_song with this section shows the drums as a tab; set_bass so the bass locks to the kick".into()))
}

/// Optional `chords` given with a part: the part's chords change in the same step.
fn chords_with(sec: &mut song::Section, a: &Value) -> Result<()> {
    if let Some(c) = s(a, "chords") {
        for w in c.split(|ch: char| ch.is_whitespace() || ch == '|') {
            if !w.is_empty() && !matches!(w, "%" | "-" | "." | "/") && song::theory::parse_chord(w).is_err() {
                bail!("'{w}' in chords is not a chord name");
            }
        }
        sec.chords = c;
    }
    Ok(())
}

fn set_bass(song: &mut Song, id: &str, a: &Value) -> Result<(String, String)> {
    let sec = sec_mut(song, id)?;
    chords_with(sec, a)?;
    let mut a = a.clone();
    if let Some(st) = s(&a, "style") {
        let styles = band::bass::builtin_styles();
        if !st.is_empty() && !styles.iter().any(|x| x.name == st) {
            bail!("no bass style '{st}'. Styles: {}", styles.iter().map(|x| x.name.as_str()).collect::<Vec<_>>().join(", "));
        }
        a["style"] = if st.is_empty() { Value::Null } else { json!(st) };
    }
    if let Some(t) = s(&a, "notes") {
        a["notes"] = json!(model::parse_notes(&t, sec)?);
    }
    let part: BassPart = overlay(sec.bass.as_ref(), &a, &["style", "notes", "follow_kick", "busier", "simpler", "octave_jumps", "octave", "vel", "level_db"], "bass")?;
    let mut what = if !part.notes.is_empty() { format!("{} written notes{}", part.notes.len(), notes_echo(&part.notes, sec, "bass")) } else { format!("style {}", part.style.as_deref().unwrap_or("root8")) };
    if part.notes.is_empty() && sec.chords.trim().is_empty() {
        what.push_str(&format!(". Saved, but the bass is silent in '{id}' until the section has chords (set_section chords) or the bass has written notes"));
    }
    sec.bass = Some(part);
    Ok((format!("Bass for '{id}': {what}"), "render_song, or set_part for guitar and keys".into()))
}

/// The section as text: per bar, a sixteenth grid with a row per lane, from the
/// performance itself (the first time the section plays), so it shows exactly what will sound.
fn grid_text(song: &Song, id: &str, bars: Option<&str>) -> Result<String> {
    let sec = song.section(id).ok_or_else(|| anyhow!("no section '{id}'. Sections: {}", ids(song)))?;
    let perf = song::perform::perform(song)?;
    let Some(p) = perf.placed.iter().find(|p| p.id == id) else {
        bail!("section '{id}' is not in the order, so it never plays; add it with set_song {{\"order\": ...}}");
    };
    let (b0, b1) = match bars {
        None => (1, sec.bars.min(8)),
        Some(r) => {
            let r = r.trim();
            let (x, y) = r.split_once('-').unwrap_or((r, r));
            let x: u32 = x.trim().parse().map_err(|_| anyhow!("bars is like \"1-4\" or \"5\""))?;
            let y: u32 = y.trim().parse().map_err(|_| anyhow!("bars is like \"1-4\" or \"5\""))?;
            (x.max(1), y.min(sec.bars).max(x.max(1)))
        }
    };
    let six = (sec.beat_ticks() / (TPQ / 4)).max(1) as usize; // sixteenths per beat
    let per_bar = six * sec.meter[0] as usize;
    let n = per_bar * sec.bars as usize;
    let slot = |t: f64| -> Option<usize> {
        let x = ((t - p.start_s) / sec.tick_s() / (TPQ / 4) as f64).round();
        (x >= 0.0 && (x as usize) < n).then_some(x as usize)
    };
    const ROWS: [&str; 11] = ["kick", "snare", "hats", "cymbals", "toms", "bass", "guitar", "keys", "lead", "voice", "takes"];
    let mut grid: BTreeMap<&str, Vec<char>> = ROWS.iter().map(|r| (*r, vec!['.'; n])).collect();
    let mut used: std::collections::BTreeSet<&str> = Default::default();
    for (h, d) in perf.drums.iter().zip(&perf.drum_beats) {
        if d.0 != p.index {
            continue;
        }
        let lane = drum_lane(h.key);
        let Some(row) = grid.get_mut(lane) else { continue };
        if let Some(i) = slot(h.time_s) {
            let c = if h.vel >= 100 { 'X' } else if h.vel >= 55 { 'x' } else { 'o' };
            let old = row[i];
            if old == '.' || (old == 'o') || (old == 'x' && c == 'X') {
                row[i] = c;
            }
            used.insert(lane);
        }
    }
    let letter = |k: u8| -> char {
        const L: [char; 12] = ['C', 'c', 'D', 'd', 'E', 'F', 'f', 'G', 'g', 'A', 'a', 'B'];
        L[(k % 12) as usize]
    };
    let t1 = p.start_s + p.len_s;
    for (voice, (_, notes)) in &perf.notes {
        let lane = song::perform::lane_of(voice);
        let Some(lane) = ROWS.iter().find(|r| **r == lane).copied() else { continue };
        let row = grid.get_mut(lane).unwrap();
        // Lowest note first so a chord shows its bottom note.
        let mut ns: Vec<&inst::Note> = notes.iter().filter(|x| x.start_s >= p.start_s - 0.08 && x.start_s < t1).collect();
        ns.sort_by(|a, b| b.key.cmp(&a.key));
        for x in ns {
            let Some(i) = slot(x.start_s) else { continue };
            let end = slot(x.start_s + x.dur_s).unwrap_or(n).max(i + 1);
            for j in i + 1..end.min(n) {
                if row[j] == '.' {
                    row[j] = '=';
                }
            }
            row[i] = letter(x.key);
            used.insert(lane);
        }
    }
    for k in perf.takes.iter().filter(|k| k.start_s < t1 && k.start_s + k.dur_s > p.start_s) {
        let row = grid.get_mut("takes").unwrap();
        let i = slot(k.start_s.max(p.start_s)).unwrap_or(0);
        let e = slot(k.start_s + k.dur_s).unwrap_or(n);
        for j in i..e.min(n) {
            row[j] = if j == i || (k.start_s + k.dur_s - p.start_s) < 0.0 { '[' } else { '~' };
        }
        used.insert("takes");
    }
    let track = sec.chord_track()?;
    let mut t = format!(
        "\n--- {id} as a grid (bars {b0}-{b1} of {}; one column per sixteenth, the first time it plays) ---\n\
         Drums: X loud, x normal, o ghost. Notes: the letter of the note's pitch (lower case = sharp: c is C#, f is F#), \
         '=' while it holds; a chord shows its lowest note. takes: [ start, ~ playing.\n",
        sec.bars
    );
    let head: String = (0..per_bar).map(|i| if i % six == 0 { char::from_digit((i / six + 1) as u32 % 10, 10).unwrap() } else { ' ' }).collect();
    for bar in b0..=b1 {
        let at = (bar as u64 - 1) * sec.bar_ticks();
        let chords: Vec<String> = track.iter().filter(|(t, _)| *t >= at && *t < at + sec.bar_ticks()).map(|(_, c)| c.name.clone()).collect();
        let chord = if chords.is_empty() { model::chord_at(&track, at).map(|c| c.name.clone()).unwrap_or_default() } else { chords.join(" ") };
        t.push_str(&format!("bar {bar}  {chord}\n  {:<7} {head}\n", ""));
        let a = (bar as usize - 1) * per_bar;
        for r in ROWS {
            if used.contains(r) {
                let row: String = grid[r][a..a + per_bar].iter().collect();
                t.push_str(&format!("  {r:<7} {row}\n"));
            }
        }
    }
    Ok(t)
}

/// The first few written notes as understood, and the ones the instrument cannot play.
fn notes_echo(notes: &[model::WNote], sec: &Section, instrument: &str) -> String {
    if notes.is_empty() {
        return String::new();
    }
    let text = model::notes_text(notes, sec);
    let items: Vec<&str> = text.split(", ").collect();
    let mut t = format!("; read as: {}{}", items[..items.len().min(4)].join(", "), if items.len() > 4 { ", ...".to_string() } else { String::new() });
    if let Ok(i) = inst::load(instrument) {
        let (lo, hi) = i.range();
        let bad: Vec<String> = notes
            .iter()
            .filter(|n| n.key < lo || n.key > hi)
            .take(6)
            .map(|n| format!("{} {}", model::pos_text(n.at, sec), song::theory::key_name(n.key)))
            .collect();
        if !bad.is_empty() {
            t.push_str(&format!(
                ". WARNING: outside the {instrument}'s range {}-{} (they will sound thin or wrong; move them by an octave): {}",
                song::theory::key_name(lo),
                song::theory::key_name(hi),
                bad.join(", ")
            ));
        }
    }
    t
}

fn set_part(song: &mut Song, id: &str, a: &Value) -> Result<(String, String)> {
    let name = s(a, "part").unwrap_or_default();
    if !NOTE_PARTS.contains(&name.as_str()) {
        bail!("part is guitar, keys or lead (drums and bass have their own tools)");
    }
    let sec = sec_mut(song, id)?;
    chords_with(sec, a)?;
    let mut a = a.clone();
    if let Some(i) = s(&a, "instrument") {
        if i.trim().to_lowercase().starts_with(inst::faust::PREFIX) {
            if let Err(e) = inst::load(&i) {
                bail!("{e:#}");
            }
        } else if !inst::list().iter().any(|(n, _)| *n == i) && inst::load(&i).is_err() {
            bail!("no instrument '{i}'. Instruments: {}", inst::list().iter().map(|(n, _)| n.as_str()).collect::<Vec<_>>().join(", "));
        }
    }
    if let Some(c) = s(&a, "comp") {
        if !c.is_empty() && !COMPS.iter().any(|(n, _)| *n == c) {
            bail!("no pattern '{c}'. Patterns: {}", COMPS.iter().map(|(n, _)| *n).collect::<Vec<_>>().join(", "));
        }
        a["comp"] = if c.is_empty() { Value::Null } else { json!(c) };
    }
    if let Some(t) = s(&a, "notes") {
        a["notes"] = json!(model::parse_notes(&t, sec)?);
    }
    let mut old = sec.parts.get(&name).cloned();
    if old.is_none() && a.get("instrument").is_none() {
        a["instrument"] = json!(song::perform::default_instrument(&name));
    }
    if let Some(o) = &mut old {
        if a.get("instrument").is_none() {
            a["instrument"] = json!(o.instrument);
        }
    }
    let part: NotePart = overlay(old.as_ref(), &a, &["instrument", "comp", "notes", "vel", "octave", "level_db"], &name)?;
    if part.comp.is_none() && part.notes.is_empty() {
        bail!("the {name} part needs a comping pattern (`comp`) or `notes`; to take it out use remove_from_song");
    }
    let what = format!("{}{}{}", part.instrument, part.comp.as_ref().map(|c| format!(", comping {c}")).unwrap_or_default(), if part.notes.is_empty() { String::new() } else { format!(", {} written notes{}", part.notes.len(), notes_echo(&part.notes, sec, &part.instrument)) });
    sec.parts.insert(name.clone(), part);
    Ok((format!("{name} for '{id}': {what}"), "render_song and look at the part lanes".into()))
}

fn set_take(song: &mut Song, id: &str, a: &Value, dir: &std::path::Path) -> Result<(String, String)> {
    let tid = s(a, "take").filter(|t| !t.is_empty()).ok_or_else(|| anyhow!("give `take`, an id for the take (e.g. gtr1)"))?;
    // A copy of a recording keeps the tempo the recording was played at.
    let file = s(a, "file");
    let same_file = song.sections.iter().flat_map(|x| &x.takes).find(|t| Some(&t.file) == file.as_ref()).and_then(|t| t.played_bpm);
    let sec = sec_mut(song, id)?;
    let old = sec.takes.iter().find(|t| t.id == tid).cloned();
    if old.is_none() && (s(a, "file").is_none() || s(a, "lane").is_none()) {
        bail!("take '{tid}' is new in '{id}': give `file` (a WAV in the session folder, e.g. takes/t3.wav) and `lane` (guitar, lead, bass, keys or voice)");
    }
    let mut a = a.clone();
    a["id"] = json!(tid);
    let t: Take = overlay(old.as_ref(), &a, &["id", "lane", "file", "at_bar", "src_start_s", "len_bars", "looped", "loop_bars", "gain_db", "name", "played_bpm"], "take")?;
    let mut t = t;
    if t.played_bpm.is_none() {
        t.played_bpm = Some(old.as_ref().and_then(|o| o.played_bpm).or(same_file).unwrap_or(sec.tempo));
    }
    let k = song::takes::stretch_of(&t, sec);
    let file_len = song::takes::check(&t, Some(dir)).map_err(|e| anyhow!("{e:#}. Files are found relative to the session folder {}", dir.display()))?;
    let bar_s = sec.bar_ticks() as f64 * sec.tick_s();
    let mut warn = String::new();
    if t.at_bar >= sec.bars as f64 {
        bail!("take '{tid}': at_bar {} is past the section's {} bars", t.at_bar, sec.bars);
    }
    let bars_in_file = (file_len - t.src_start_s) * k / bar_s;
    if t.looped && t.loop_bars.is_none() && (bars_in_file - bars_in_file.round()).abs() > 0.15 {
        warn = format!(" The file is {bars_in_file:.2} bars at {} bpm, so the loop is taken as {} bars; if it drifts, check the tempo it was played at.", bpm(sec.tempo), bars_in_file.round().max(1.0));
    }
    let cover = take_cover(sec, &t, Some(dir)).map(|c| format!(": {c}")).unwrap_or_default();
    let what = format!("take '{tid}' ({}) in the {} lane from bar {:.2}, {:.1} s of audio{}{}{}{}", t.file, t.lane, t.at_bar + 1.0, file_len - t.src_start_s, if t.looped { ", looped" } else { "" }, if k != 1.0 { format!(", played at {} bpm and stretched to the section's {} bpm (pitch unchanged)", bpm(t.played_bpm.unwrap_or(sec.tempo)), bpm(sec.tempo)) } else { String::new() }, cover, warn);
    match sec.takes.iter_mut().find(|x| x.id == tid) {
        Some(x) => *x = t,
        None => sec.takes.push(t),
    }
    Ok((format!("Placed {what} in '{id}'"), "render_song and check the take's lane and the section's loudness".into()))
}

fn remove(song: &mut Song, id: &str, a: &Value) -> Result<(String, String)> {
    if let Some(t) = s(a, "take").filter(|t| !t.is_empty()) {
        let sec = sec_mut(song, id)?;
        let n = sec.takes.len();
        sec.takes.retain(|x| x.id != t);
        if sec.takes.len() == n {
            bail!("section '{id}' has no take '{t}'. Takes: {}", sec.takes.iter().map(|x| x.id.as_str()).collect::<Vec<_>>().join(", "));
        }
        return Ok((format!("Removed take '{t}' from '{id}'"), "render_song; undo_song brings it back".into()));
    }
    match s(a, "part") {
        Some(p) if !p.is_empty() => {
            let sec = sec_mut(song, id)?;
            let gone = match p.as_str() {
                "drums" => sec.drums.take().is_some(),
                "bass" => sec.bass.take().is_some(),
                other => sec.parts.remove(other).is_some(),
            };
            if !gone {
                bail!("section '{id}' has no {p} part");
            }
            Ok((format!("Removed the {p} from '{id}'"), "render_song; undo_song brings it back".into()))
        }
        _ => {
            sec_mut(song, id)?;
            song.sections.retain(|s| s.id != id);
            song.order.retain(|o| o != id);
            Ok((format!("Removed section '{id}' and took it out of the order"), "undo_song brings it back".into()))
        }
    }
}

fn undo(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let song = match a.get("rev").and_then(|v| v.as_u64()) {
        Some(r) => store::restore(&ctx.session.dir, r)?,
        None => store::undo(&ctx.session.dir)?,
    };
    Ok(ok(format!("Back to song version {}{}.\n\n{}\nNext: render_song to hear it.", song.rev, if song.note.is_empty() { String::new() } else { format!(" ({})", song.note) }, overview(&song))))
}

fn bars_text(sec: &Section) -> String {
    format!("{} bars of {}/{} at {} bpm, {:.1} s", sec.bars, sec.meter[0], sec.meter[1], bpm(sec.tempo), sec.seconds())
}

fn song_line(song: &Song) -> String {
    let mut at = 0.0;
    let mut order = vec![];
    for id in &song.order {
        order.push(format!("{id} {}:{:04.1}", (at / 60.0) as u32, at % 60.0));
        at += song.section(id).map(|s| s.seconds()).unwrap_or(0.0);
    }
    format!(
        "'{}' in {}, style {}, seed {}, ending {}, version {}.\nOrder: {} (about {}:{:02}).\n{}",
        song.title,
        song.key,
        song.style,
        song.seed,
        song.ending,
        song.rev,
        if order.is_empty() { "empty".into() } else { order.join(", ") },
        (at / 60.0) as u32,
        (at % 60.0) as u32,
        lane_names_line(song)
    )
}

/// "Band lanes named: drums is "Beat", bass is "Low end".", or nothing when none was renamed.
pub fn lane_names_line(song: &Song) -> String {
    let named: Vec<String> = song::model::BAND_LANES
        .iter()
        .filter(|l| song.lane_name(l) != **l)
        .map(|l| format!("{l} is \"{}\"", song.lane_name(l)))
        .collect();
    if named.is_empty() { String::new() } else { format!("Band lanes named: {}.\n", named.join(", ")) }
}

fn db_text(db: f32) -> String {
    if db == 0.0 { String::new() } else { format!(", level {db:+.1} dB") }
}

/// One section as text: length, chords, and every part with every setting that is set.
/// What a take covers: the bars it sounds in, and whether it loops, from the
/// section's tempo and the file's length (None when the file cannot be read).
pub fn take_cover(sec: &Section, k: &model::Take, dir: Option<&std::path::Path>) -> Option<String> {
    let file_len = song::takes::check(k, dir).ok()?;
    let bar_s = sec.bar_ticks() as f64 * sec.tick_s();
    // At the section's tempo: a take played at another tempo is stretched to fit.
    let avail = (file_len - k.src_start_s).max(0.0) * song::takes::stretch_of(k, sec);
    let file_bars = avail / bar_s;
    let from = k.at_bar;
    let to = match k.len_bars {
        Some(l) => from + l,
        None if k.looped => sec.bars as f64,
        None => from + file_bars,
    }
    .min(sec.bars as f64);
    let turn = k.loop_bars.unwrap_or(file_bars.round().max(1.0));
    let loops = if k.looped { format!("loops every {} bar{} to the section's end", (turn * 100.0).round() / 100.0, if turn == 1.0 { "" } else { "s" }) } else if k.len_bars.map(|l| l > file_bars + 0.05).unwrap_or(false) { "does NOT loop (set looped: true to fill the bars)".to_string() } else { "plays once, no loop".to_string() };
    let tail = if !k.looped && to < sec.bars as f64 - 0.01 { format!("; silent from bar {:.2} to the end (bar {})", to + 1.0, sec.bars) } else { String::new() };
    Some(format!("covers bars {:.2} to {:.2} of {} ({:.2} bars of audio at {} bpm), {loops}{tail}", from + 1.0, to + 1.0, sec.bars, file_bars, bpm(sec.tempo)))
}

fn section_text(sec: &Section, dir: Option<&std::path::Path>) -> String {
    let mut t = format!("[{}] {}\n  chords: {}\n", sec.id, bars_text(sec), if sec.chords.is_empty() { "none" } else { &sec.chords });
    match &sec.drums {
        Some(d) => {
            let src = if let Some(g) = &d.groove {
                format!("groove {g}{}", d.start_bar.map(|b| format!(" from bar {b}")).unwrap_or_default())
            } else if d.tab.is_some() {
                "a written tab".into()
            } else {
                format!("groove found by '{}'", d.words)
            };
            let mut extra = vec![format!("fill {}", d.fill), format!("intensity {}", d.intensity)];
            if !d.edits.is_empty() {
                extra.push(format!("edits {}", d.edits.join(", ")));
            }
            if !d.crash {
                extra.push("no crash".into());
            }
            for (n, v) in [("tightness", d.tightness), ("dynamics", d.dynamics), ("feel", d.feel)] {
                if let Some(v) = v {
                    extra.push(format!("{n} {v}"));
                }
            }
            if d.level_db != 0.0 {
                extra.push(format!("level {:+.1} dB", d.level_db));
            }
            t.push_str(&format!("  drums: {src}; {}\n", extra.join(", ")));
        }
        None => t.push_str("  drums: none\n"),
    }
    match &sec.bass {
        Some(b) => {
            let what = if !b.notes.is_empty() { format!("{} written notes (vel {} scales them by vel/90)", b.notes.len(), b.vel) } else { format!("style {}, vel {}", b.style.as_deref().unwrap_or("root8"), b.vel) };
            t.push_str(&format!(
                "  bass: {what}, follow_kick {}, busier {}, simpler {}, octave_jumps {}{}{}\n",
                b.follow_kick,
                b.busier,
                b.simpler,
                b.octave_jumps,
                if b.octave != 0 { format!(", octave {:+}", b.octave) } else { String::new() },
                db_text(b.level_db)
            ));
        }
        None => t.push_str("  bass: none\n"),
    }
    for (n, p) in &sec.parts {
        t.push_str(&format!(
            "  {n}: {}{}{}, vel {}{}{}{}\n",
            p.instrument,
            p.comp.as_ref().map(|c| format!(", comping {c}")).unwrap_or_default(),
            if p.notes.is_empty() { String::new() } else { format!(", {} written notes", p.notes.len()) },
            p.vel,
            if p.notes.is_empty() { "" } else { " (scales the written notes by vel/90)" },
            if p.octave != 0 { format!(", octave {:+}", p.octave) } else { String::new() },
            db_text(p.level_db)
        ));
    }
    for k in &sec.takes {
        t.push_str(&format!(
            "  take {}: {} lane, {} from bar {:.2}{}{}{}{}{}\n",
            k.id,
            k.lane,
            k.file,
            k.at_bar + 1.0,
            k.len_bars.map(|l| format!(", {l} bars")).unwrap_or_default(),
            if k.looped { ", looped" } else { "" },
            if k.gain_db != 0.0 { format!(", gain {:+.1} dB", k.gain_db) } else { String::new() },
            if k.name.is_empty() { String::new() } else { format!(" ({})", k.name) },
            take_cover(sec, k, dir).map(|c| format!(" - {c}")).unwrap_or_else(|| " - file not readable".into())
        ));
    }
    t
}

fn overview(song: &Song) -> String {
    let mut t = song_line(song);
    for sec in &song.sections {
        t.push('\n');
        t.push_str(&section_text(sec, song.dir.as_deref()));
    }
    t
}

fn get(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let Some(song) = load(ctx)? else {
        return Ok(ok(format!(
            "There is no song yet.\n\nTo write one: set_song (title, key, style), then set_section for each section (bars, tempo, chords), \
             find_grooves and set_drums, set_bass, set_part for guitar and keys (and a lead melody), set_song with the order, then render_song. \
             get_guide with topic Songs explains how to make it sound like a band.\n\n{}",
            options()
        )));
    };
    let one = s(a, "section").filter(|x| !x.is_empty());
    // With a section: the song line and that section only, then its detail.
    let mut t = match &one {
        Some(id) => {
            let sec = song.section(id).ok_or_else(|| anyhow!("no section '{id}'. Sections: {}", ids(&song)))?;
            format!("{}\n{}", song_line(&song), section_text(sec, song.dir.as_deref()))
        }
        None => overview(&song),
    };
    if let Some(id) = one {
        let sec = song.section(&id).ok_or_else(|| anyhow!("no section '{id}'. Sections: {}", ids(&song)))?;
        t.push_str(&format!("\n--- {id} in detail ---\n"));
        if let Some(d) = &sec.drums {
            let (p, notes) = song::perform::section_drums(&song, sec, d, 0, false, false, song.seed)?;
            t.push_str(&format!("Drums as played the first time (on the grid; the real timing is kept when it plays):\n{}\n", band::tab::to_tab(&p, false)));
            for n in notes {
                t.push_str(&format!("  {n}\n"));
            }
        }
        if let Some(b) = &sec.bass {
            if !b.notes.is_empty() {
                t.push_str(&format!("Bass notes: {}\n", model::notes_text(&b.notes, sec)));
            }
        }
        for (n, p) in &sec.parts {
            if !p.notes.is_empty() {
                t.push_str(&format!("{n} notes: {}\n", model::notes_text(&p.notes, sec)));
            }
        }
    }
    if a.get("grid").and_then(Value::as_bool).unwrap_or(false) {
        let id = s(a, "section").ok_or_else(|| anyhow!("grid needs a section: get_song {{\"section\": \"verse\", \"grid\": true}}"))?;
        t.push_str(&grid_text(&song, &id, s(a, "bars").as_deref())?);
    }
    t.push_str("\nNext: change a section with set_section / set_drums / set_bass / set_part, or render_song.");
    let mut data = serde_json::to_value(&song)?;
    data["draft"] = song::draft::pending(&ctx.session.dir)?.map(|(d, _)| d).unwrap_or(Value::Null);
    Ok(Out { text: t, data: Some(data), ..Default::default() })
}

fn options() -> String {
    let mut t = String::from("Instruments:\n");
    for (n, d) in inst::list() {
        t.push_str(&format!("  {n}: {d}\n"));
    }
    t.push_str("Comping patterns (set_part comp):\n");
    for (n, d) in COMPS {
        t.push_str(&format!("  {n}: {d}\n"));
    }
    t.push_str("Bass styles (set_bass style):\n");
    for b in band::bass::builtin_styles() {
        t.push_str(&format!("  {}: {} ({}, {:.0} to {:.0} bpm)\n", b.name, b.label, b.genres.join(", "), b.tempo[0], b.tempo[1]));
    }
    t.push_str("Drum edits (set_drums edits): half time, double time, ride, simpler, busier, swing, swing 16, softer.\n");
    t
}

/// Feel words the groove index does not know by name, scored from what it measures:
/// the kick, snare and hat step profiles, swing, density and loudness.
const FEEL_WORDS: [&str; 10] = ["syncopated", "driving", "laidback", "backbeat", "steady", "relaxed", "pushing", "four", "straight8", "halftime"];

/// Words about the song rather than the groove: dropped from the search, said back as ignored.
const SONG_WORDS: [&str; 16] = ["chorus", "verse", "intro", "outro", "bridge", "big", "crash", "crashes", "open", "hats", "hat", "beat", "groove", "drums", "song", "section"];

fn feel_score(f: &band::index::FileInfo, w: &str) -> f32 {
    let steps = f.kick_p.len().max(1);
    let per_beat = ((steps as f64 / f.beats_per_bar.max(1.0)).round() as usize).max(1);
    let at = |v: &Vec<f32>, i: usize| v.get(i).copied().unwrap_or(0.0);
    let ks: Vec<f32> = (0..steps).map(|i| at(&f.kick_p, i) + at(&f.snare_p, i)).collect();
    let total = ks.iter().sum::<f32>().max(1e-3);
    // Off the eighths (the "e" and "a"), and off the beat.
    let off16: f32 = ks.iter().enumerate().filter(|(i, _)| per_beat == 4 && i % 2 == 1).map(|(_, v)| v).sum();
    let off8: f32 = ks.iter().enumerate().filter(|(i, _)| i % per_beat != 0).map(|(_, v)| v).sum();
    let sync = (off16 * 1.5 + off8 * 0.5) / total;
    let back = if f.beats_per_bar >= 4.0 { (at(&f.snare_p, per_beat) + at(&f.snare_p, 3 * per_beat)) / 2.0 } else { at(&f.snare_p, per_beat) };
    let eighths: Vec<f32> = (0..steps).filter(|i| per_beat % 2 == 0 && i % (per_beat / 2) == 0).map(|i| at(&f.hat_p, i)).collect();
    let hat8 = if eighths.is_empty() { 0.0 } else { eighths.iter().sum::<f32>() / eighths.len() as f32 };
    let straight = (1.0 - f.swing.clamp(0.0, 1.0) * 2.0).max(0.1);
    let four = (0..f.beats_per_bar as usize).map(|b| at(&f.kick_p, b * per_beat)).sum::<f32>() / f.beats_per_bar.max(1.0) as f32;
    match w {
        "syncopated" => 0.2 + 4.0 * sync,
        "driving" => straight * (0.3 + hat8) * (0.3 + back) * (f.vel_mean / 80.0).clamp(0.5, 1.5) * if (2.0..5.0).contains(&f.density) { 1.2 } else { 0.7 },
        "laidback" | "relaxed" => (2.8 / f.density.max(0.5)).clamp(0.3, 1.6) * (80.0 / f.vel_mean.max(30.0)).clamp(0.6, 1.4) * (1.0 - sync).max(0.3),
        "backbeat" | "steady" => (0.2 + back) * (0.5 + hat8) * (1.2 - sync).max(0.2) * if f.entry.fill { 0.3 } else { 1.0 },
        "pushing" => (0.5 + sync) * (f.density / 3.0).clamp(0.5, 1.5) * (f.vel_mean / 80.0).clamp(0.6, 1.4),
        "four" => 0.2 + 2.0 * four,
        "straight8" => straight * (0.3 + hat8),
        // Snare on 3 and not on 2 and 4.
        "halftime" => 0.05 + 4.0 * f.half_time_share * (1.2 - back).max(0.2),
        _ => 1.0,
    }
}

fn find(a: &Value) -> Result<Out> {
    let words = s(a, "words").ok_or_else(|| anyhow!("give `words`, e.g. 'rock 120 driving'"))?;
    let n = a.get("n").and_then(|v| v.as_u64()).unwrap_or(8).clamp(1, 30) as usize;
    let ix = song::perform::index()?;
    // Pull out the feel words the index does not know; the rest go to the word search.
    let low = words.to_lowercase().replace("laid back", "laidback").replace("laid-back", "laidback").replace("four on the floor", "four").replace("four-on-the-floor", "four").replace("syncopation", "syncopated").replace("half time", "halftime").replace("half-time", "halftime").replace("2 and 4", "backbeat");
    let mut feel: Vec<String> = vec![];
    let mut rest: Vec<String> = vec![];
    let mut ignored: Vec<String> = vec![];
    for w in low.split(|c: char| c.is_whitespace() || c == ',').filter(|w| !w.is_empty()) {
        let w = match w {
            "drive" => "driving",
            "funky" => "syncopated",
            "behind" | "lazy" => "laidback",
            "solid" | "simple-backbeat" => "steady",
            "eighths" | "8ths" => "straight8",
            other => other,
        };
        if SONG_WORDS.contains(&w) {
            ignored.push(w.to_string());
        } else if FEEL_WORDS.contains(&w) {
            feel.push(w.to_string());
        } else {
            rest.push(w.to_string());
        }
    }
    if rest.iter().all(|w| w.parse::<f64>().is_ok()) {
        rest.push("groove".into());
    }
    let pool = if feel.is_empty() { n } else { (n * 8).max(60) };
    let (mut cands, unknown) = band::follow::search_words(ix, &rest.join(" "), pool);
    if !feel.is_empty() {
        let mut sc: Vec<(f32, band::follow::Candidate)> = cands
            .into_iter()
            .map(|c| {
                let f = &ix.files[c.file];
                let k: f32 = feel.iter().map(|w| feel_score(f, w)).product();
                (c.score * k, c)
            })
            .collect();
        sc.sort_by(|x, y| y.0.total_cmp(&x.0));
        cands = sc.into_iter().take(n).map(|(s, mut c)| {
            c.score = s;
            c
        }).collect();
    }
    let mut t = format!("Grooves for '{words}':\n");
    for c in &cands {
        let bars = ix.files.get(c.file).map(|f| f.bars.len()).unwrap_or(0);
        t.push_str(&format!("  {}  {} at {:.0} bpm, {bars} bars ({})\n", c.id, c.style, c.bpm, c.why));
    }
    if cands.is_empty() {
        t.push_str("  none. Try fewer or plainer words: a style (rock, funk, jazz, bossa, shuffle, ...) and a tempo.\n");
    }
    if !feel.is_empty() {
        t.push_str(&format!("Feel words ranked from the measured patterns: {}.", feel.join(", ")));
        if feel.iter().any(|w| w == "laidback" || w == "relaxed") {
            t.push_str(" (Laid back is ranked as relaxed and unhurried; to sit behind the beat as well, give set_drums feel 0.5.)");
        }
        t.push('\n');
    }
    if !ignored.is_empty() {
        t.push_str(&format!("Ignored (about the song, not the groove's feel): {}. Crashes and fills come from set_drums (crash, fill); open hats come with the groove.\n", ignored.join(", ")));
    }
    if !unknown.is_empty() {
        t.push_str(&format!(
            "Words not understood: {}. Known: styles (rock, funk, jazz, bossa, samba, shuffle, blues, soul, pop, reggae, ...), a tempo, a meter (3/4, 6/8), \
             busy, sparse, swung, shuffle, straight, half time (snare on 3), ride, ghost, toms, soft, loud, fills, and the feels syncopated, driving, laid back, backbeat (2 and 4), pushing, four on the floor.\n",
            unknown.join(", ")
        ));
    }
    t.push_str("\nNext: set_drums with `groove` set to an id. A groove recorded near the section's tempo sounds most natural (it is played at the section's tempo either way).");
    Ok(Out { text: t, data: Some(json!(cands.iter().map(|c| json!({"id": c.id, "style": c.style, "bpm": c.bpm, "why": c.why})).collect::<Vec<_>>())), ..Default::default() })
}

fn set_loop(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let id = s(a, "section").unwrap_or_default();
    let mut st = ctx.session.load()?;
    st.loop_cfg.section = if id.is_empty() { None } else { Some(id.clone()) };
    if !id.is_empty() {
        let song = need(ctx)?;
        if song.section(&id).is_none() {
            bail!("no section '{id}'. Sections: {}", ids(&song));
        }
    }
    let loops = ctx.loops(&st)?;
    let cfg = st.loop_cfg.clone();
    ctx.session.update(|s| {
        s.loop_cfg = cfg;
        Ok(())
    })?;
    Ok(ok(format!(
        "The loop is now: {}. Blocks are measured and checked against it{}.\nNext: get_state, then build or tune blocks.",
        loops.about,
        if id.is_empty() { " (the standard loop again)" } else { "; it follows the song as the song changes" }
    )))
}

fn render(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let mut song = need(ctx)?;
    if song.order.is_empty() {
        bail!("the order is empty. Set it with set_song order");
    }
    if let Some(only) = list(a, "sections") {
        for id in &only {
            if song.section(id).is_none() {
                bail!("no section '{id}'. Sections: {}", ids(&song));
            }
        }
        let mut o: Vec<String> = song.order.iter().filter(|x| only.contains(x)).cloned().collect();
        for id in &only {
            if !o.contains(id) {
                o.push(id.clone());
            }
        }
        // Each asked section once, in song order, unless the order repeats it on purpose.
        let mut seen = std::collections::BTreeSet::new();
        o.retain(|x| seen.insert(x.clone()));
        song.order = o;
    }
    let lap = song::track_render::Lap::new("render_song tool");
    let st = ctx.session.load()?;
    let setup = ctx.setup(&st)?;
    let dir = ctx.session.renders_dir();
    std::fs::create_dir_all(&dir)?;
    let name = s(a, "name").filter(|n| !n.is_empty()).unwrap_or_else(|| format!("song-{}-{}", song.rev, now_ms() as u64));
    let name: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    let path = dir.join(format!("{name}.wav"));
    // Stems are written as each track is made, so they are never all in memory at once.
    let want_stems = a.get("stems").and_then(|v| v.as_bool()).unwrap_or(false);
    let sd = stems_dir(&path);
    if want_stems {
        let _ = std::fs::remove_dir_all(&sd);
        std::fs::create_dir_all(&sd)?;
    }
    let stems = StemWriter::new(&song, &sd, &name, None);
    let r = if want_stems { render_with_tracks_each(ctx, &song, &setup, Some(&|t, st, _| stems.track(t, st)), Some(&|b, st| stems.bus(b, st)))? } else { render_with_tracks(ctx, &song, &setup)? };
    lap.at("render");
    let heard = song::render::heard(&r.loops, &setup)?;
    lap.at("heard");
    let rate = RATE;
    let ms = song::picture::section_measures(&r.audio, rate, &r.perf.placed);
    let loud: Vec<f32> = ms.iter().map(|m| m.get("lufs").copied().unwrap_or(-70.0)).collect();
    let png = song::picture::song_png(&r.audio, rate, &r.perf.placed, &r.lanes, &loud, &song.title);
    lap.at("measures + picture");
    let dur = r.audio.l.len() as f64 / rate as f64;
    let peak = r.audio.l.iter().chain(r.audio.r.iter()).fold(0f32, |m, x| m.max(x.abs()));
    let whole = render::measure::measures(&r.audio, rate);
    let g = |m: &render::measure::Measures, k: &str| m.get(k).copied().unwrap_or(f32::NAN);
    let (lim_text, lim_data) = crate::render_notes::limiter_text(&r.audio, rate);
    let mut t = format!(
        "Rendered '{}' (version {}): {}:{:02} in {:.1} s. Whole song: {:.1} LUFS, peak {:.1} dBFS, crest {:.1} dB, brightness {:.0} Hz, width {:.2}{}.\n\nPer section (at, loudness, peak, brightness, low end, width; then each part's loudness in LUFS as heard: after its own blocks and level, before groups, buses and the master; 'silent (no notes)' = the part plays nothing here, the level would only be another section's tail):\n",
        song.title,
        song.rev,
        (dur / 60.0) as u32,
        (dur % 60.0) as u32,
        r.seconds_to_render,
        g(&whole, "lufs"),
        20.0 * peak.max(1e-9).log10(),
        g(&whole, "crest_db"),
        g(&whole, "centroid_hz"),
        g(&whole, "width"),
        lim_text
    );
    let mut rows = vec![];
    for (p, m) in r.perf.placed.iter().zip(&ms) {
        let a0 = (p.start_s * rate as f64).round() as usize;
        let a1 = ((p.start_s + p.len_s) * rate as f64).round() as usize;
        let mut parts = vec![];
        let mut levels = Map::new();
        for (i, src) in render::sources::SOURCES.iter().enumerate() {
            let db = heard.lufs_in(i, rate, a0, a1);
            let plays = plays_in(&r.perf, p, src);
            let word = if muted(&setup, src) {
                "muted".to_string()
            } else if plays == Plays::NoDrums {
                continue;
            } else if plays == Plays::NotInGroove {
                "not used by this groove".to_string()
            } else if plays == Plays::Silent {
                if lane_used(&song, src) { "silent (no notes)".into() } else { continue }
            } else {
                format!("{db:.0}")
            };
            levels.insert(src.to_string(), if word.parse::<f64>().is_ok() { json!(db) } else { json!(word) });
            parts.push(format!("{src} {word}"));
        }
        // The song's own tracks, by name, measured the same way (after their own fx, level and pan).
        for tm in &r.track_meters {
            let tid = &tm.id;
            let Some(trk) = song.tracks.iter().find(|x| &x.id == tid) else { continue };
            let name = if trk.name.is_empty() { trk.id.clone() } else { trk.name.clone() };
            // The render already measured each track per section (the same numbers as the Tracks block below).
            let metered = r.track_meters.iter().find(|m| &m.id == tid).and_then(|m| m.sections.iter().find(|x| x.0 == p.id && x.1 == p.nth)).map(|x| x.2 as f64);
            let l = metered.unwrap_or(-120.0);
            let plays = trk.parts.get(&p.id).is_some_and(|c| !c.is_empty());
            // Sound with nothing starting here is the tail of the section before (a reverb, a long note).
            let tail = !plays && l > -69.9;
            let word = if trk.mute {
                "muted".to_string()
            } else if l > -69.9 {
                format!("{l:.0}")
            } else if plays {
                "silent".to_string()
            } else {
                continue;
            };
            levels.insert(if tail { format!("{name} (tail)") } else { name.clone() }, if word.parse::<f64>().is_ok() { json!(l) } else { json!(word) });
            parts.push(if tail { format!("{name} (tail) {word}") } else { format!("{name} {word}") });
        }
        t.push_str(&format!(
            "  {:<16} {}:{:04.1}  {:6.1} LUFS  peak {:5.1}  {:5.0} Hz  low {:5.1} dB  width {:.2}  | {}\n",
            song::picture::repeat_label(&p.id, p.nth),
            (p.start_s / 60.0) as u32,
            p.start_s % 60.0,
            g(m, "lufs"),
            g(m, "peak_db"),
            g(m, "centroid_hz"),
            g(m, "bass_db"),
            g(m, "width"),
            parts.join(", ")
        ));
        rows.push(json!({"section": p.id, "start_s": p.start_s, "len_s": p.len_s, "measures": m, "heard_lufs": levels}));
    }
    let secs_at: Vec<(String, f64, f64)> = r.perf.placed.iter().map(|p| (song::picture::repeat_label(&p.id, p.nth), p.start_s, p.len_s)).collect();
    lap.at("rows");
    let (ct, cd) = crate::render_notes::contrast(&r.audio, rate, &secs_at);
    t.push_str(&ct);
    let (tt, td) = track_text(&r);
    t.push_str(&tt);
    let free = !song.tracks.is_empty();
    let mut extra = Map::new();
    if free {
        let (cl, cd) = crate::render_notes::curve_lines(&song, &r.perf);
        if !cl.is_empty() {
            t.push_str("\nCurves that played (first->last value in each section):\n");
            for l in &cl {
                t.push_str(&format!("  {l}\n"));
            }
        }
        extra.insert("curves".into(), cd);
        let m = crate::render_notes::measure(&song, &r.perf, rate, &r.bus_meters, &r.track_ducks, &r.track_meters);
        t.push_str(&m.text);
        extra.insert("measured".into(), m.data);
    }
    t.push_str(&check_text(&song));
    if !r.perf.notes_for_agent.is_empty() {
        t.push_str("\nNotes:\n");
        for n in &r.perf.notes_for_agent {
            t.push_str(&format!("  {n}\n"));
        }
    }
    if !r.faults.is_empty() {
        t.push_str(&format!("\nBlock faults: {}\n", r.faults.join("; ")));
    }
    lap.at("contrast + measure");
    let refr = match s(a, "reference").filter(|p| !p.is_empty()) {
        Some(p) => Some(reference(&p)?),
        None => None,
    };
    let (bt, bd) = balance(&r.audio, &heard, &r.perf.placed, &song.style, refr.as_ref());
    t.push_str(&bt);
    render::sources::write_wav(&path, &r.audio, rate)?;
    // Renders live in the cache, outside the project: the newest 3 automatic ones and 5 named ones stay
    // (an export is the way to keep one).
    prune_renders(&dir, "song-", &path, 3);
    prune_named_renders(&dir, &path, 5);
    song::cache::prune();
    t.push_str(&format!("\nWAV: {}\n", path.display()));
    if want_stems {
        let stems = stems.done()?;
        if stems.is_empty() {
            t.push_str("Stems: the song has no free tracks to write one by one.\n");
        } else {
            t.push_str(&format!("Stems (each track after its own fx, level and pan; each bus as it adds to the mix):\n{}\n", stems.iter().map(|(n, p)| format!("  {n}: {p}")).collect::<Vec<_>>().join("\n")));
        }
        extra.insert("stems".into(), json!(stems.iter().map(|(n, p)| json!({"name": n, "wav": p})).collect::<Vec<_>>()));
    }
    let (check, next) = if free {
        let secs: Vec<(String, f32)> = r.perf.placed.iter().zip(&loud).map(|(p, l)| (song::picture::repeat_label(&p.id, p.nth), *l)).collect();
        let loudest = secs.iter().cloned().fold(None::<(String, f32)>, |m, x| if m.as_ref().is_none_or(|m| x.1 > m.1) { Some(x) } else { m });
        let quietest = secs.iter().cloned().fold(None::<(String, f32)>, |m, x| if m.as_ref().is_none_or(|m| x.1 < m.1) { Some(x) } else { m });
        let spread = match (&loudest, &quietest) {
            (Some(l), Some(q)) if secs.len() > 1 => format!("The loudest section is {} ({:.1} LUFS), the quietest {} ({:.1}), {:.1} LU apart. ", l.0, l.1, q.0, q.1, l.1 - q.1),
            _ => String::new(),
        };
        (
            format!("Check: {spread}The section meant to hit hardest should be the loudest, each track should sound where its section needs it, the low end steady, and the curves and ducks above should move as you meant."),
            "Next: change the numbers in your script and run it again (or set_track / set_clip / set_curve for one thing), then render again; undo_song steps back. To look closer: measure_tracks with by \"bar\" (loudness per bar) or bands \"low\" (which tracks share the low end).".to_string(),
        )
    } else {
        (
            "Check: choruses louder than verses (2 to 4 LU), no part missing where it should play, the low end steady, no section that is a flat copy of another.".to_string(),
            "Next: fix what the numbers show with set_drums / set_bass / set_part / set_section, then render again; undo_song steps back.".to_string(),
        )
    };
    t.push_str(&format!(
        "\nThe picture: the spectrogram over time with a border and name at each section, one lane per part showing where it plays, and a loudness bar per section. {check}\n{next}"
    ));
    let mut data = json!({"rev": song.rev, "seconds": dur, "render_s": r.seconds_to_render, "wav": path.display().to_string(), "sections": rows, "tracks": td, "balance": bd, "limiter": lim_data, "contrast": cd});
    for (k, v) in extra {
        data[k] = v;
    }
    Ok(Out { text: t, data: Some(data), pictures: vec![("song.png".into(), png)], is_error: false })
}

/// Writes each free track (or only `only`) and each bus to `<dir>/<name>-<track>.wav` as the render makes them
/// (`track` and `bus` are the render's callbacks); `done` gives (name, path) in track order, then the buses.
struct StemWriter<'a> {
    song: &'a Song,
    dir: &'a std::path::Path,
    name: &'a str,
    only: Option<&'a str>,
    out: Mutex<Vec<(usize, String, String)>>,
    err: Mutex<Option<String>>,
}

impl<'a> StemWriter<'a> {
    fn new(song: &'a Song, dir: &'a std::path::Path, name: &'a str, only: Option<&'a str>) -> Self {
        StemWriter { song, dir, name, only, out: Mutex::new(vec![]), err: Mutex::new(None) }
    }
    fn safe(s: &str) -> String {
        s.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect()
    }
    fn track(&self, t: &song::tracks::Track, st: &kit::Stem) {
        let n = if t.name.is_empty() { t.id.clone() } else { t.name.clone() };
        if self.only.is_some_and(|o| !o.eq_ignore_ascii_case(&n) && o != t.id) {
            return;
        }
        let i = self.song.tracks.iter().position(|x| x.id == t.id).unwrap_or(usize::MAX);
        self.write(i, n.clone(), &format!("{}-{}.wav", self.name, Self::safe(&n)), st);
    }
    fn bus(&self, b: &song::tracks::Bus, st: &kit::Stem) {
        if self.only.is_some() {
            return;
        }
        let i = self.song.tracks.len() + self.song.buses.iter().position(|x| x.name == b.name).unwrap_or(0);
        self.write(i, format!("bus {}", b.name), &format!("{}-bus-{}.wav", self.name, Self::safe(&b.name)), st);
    }
    fn write(&self, i: usize, n: String, file: &str, st: &kit::Stem) {
        let p = self.dir.join(file);
        match render::sources::write_wav(&p, st, RATE) {
            Ok(()) => self.out.lock().unwrap().push((i, n, p.display().to_string())),
            Err(e) => {
                self.err.lock().unwrap().get_or_insert(format!("writing {}: {e}", p.display()));
            }
        }
    }
    fn done(self) -> Result<Vec<(String, String)>> {
        if let Some(e) = self.err.into_inner().unwrap() {
            bail!(e);
        }
        let mut v = self.out.into_inner().unwrap();
        v.sort_by_key(|x| x.0);
        Ok(v.into_iter().map(|(_, n, p)| (n, p)).collect())
    }
}

/// The whole mix against pink noise, bass against kick below 120 Hz, and loudness per
/// section: a text block (with a plain line for each thing far off) and the same as data.
fn balance(mix: &kit::Stem, heard: &song::render::Heard, placed: &[song::perform::Placed], style: &str, refr: Option<&Reference>) -> (String, Value) {
    use song::balance as b;
    let dev = b::pink(mix, RATE);
    let bands: Vec<String> = b::OCTAVES.iter().zip(&dev).map(|(f, d)| format!("{} {:+.1}", b::band_name(*f), d)).collect();
    let (kind, refv) = style_reference(style);
    let mut t = String::new();
    let mut against = Value::Null;
    let words = if let Some(rf) = refr {
        let (txt, words, data) = against_reference(mix, rf);
        t.push_str(&txt);
        against = data;
        words
    } else if refv.iter().all(|x| *x == 0.0) {
        t.push_str(&format!("\nBalance against pink noise (octave bands, dB from the 63 Hz-4 kHz mean): {}\n", bands.join(", ")));
        t.push_str("  (Finished records differ from pink by several dB, so read these as a rough guide. To compare with a real record, pass `reference`: a finished song in the style, or for a remix the original.)\n");
        b::pink_words(&dev, 8.0)
    } else {
        t.push_str(&format!("\nBalance against pink noise (octave bands, dB from the 63 Hz-4 kHz mean): {}\n", bands.join(", ")));
        let normal: Vec<String> = b::OCTAVES.iter().zip(&refv).map(|(f, d)| format!("{} {:+.0}", b::band_name(*f), d)).collect();
        t.push_str(&format!("  Normal for {kind} (style '{style}'): {}. The lines below compare with that; pass `reference` to compare with a real record.\n", normal.join(", ")));
        let mut off = [0.0f32; 9];
        for i in 0..9 {
            off[i] = dev[i] - refv[i];
        }
        b::pink_words(&off, 6.0).into_iter().map(|w| w.replace("against pink", &format!("from normal for {kind}"))).collect()
    };
    for w in &words {
        t.push_str(&format!("  The mix is {w}.\n"));
    }
    let ix = |n: &str| render::sources::source_index(n);
    let gap = match (ix("kick"), ix("bass")) {
        (Some(k), Some(bs)) if k < heard.len() && bs < heard.len() => b::bass_under_kick(&heard.stem(k), &heard.stem(bs), RATE),
        _ => None,
    };
    if let Some(g) = gap {
        if g > 6.0 {
            t.push_str(&format!("  The bass is under the kick by {g:.0} dB below 120 Hz.\n"));
        } else if g < -6.0 {
            t.push_str(&format!("  The bass is over the kick by {:.0} dB below 120 Hz.\n", -g));
        } else {
            t.push_str(&format!("  Below 120 Hz the bass is {:.1} dB {} the kick (about level).\n", g.abs(), if g >= 0.0 { "under" } else { "over" }));
        }
    }
    let mut secs = vec![];
    let mut jumps = vec![];
    let mut prev: Option<(String, f32)> = None;
    for p in placed {
        let a0 = (p.start_s * RATE as f64).round() as usize;
        let a1 = ((p.start_s + p.len_s) * RATE as f64).round() as usize;
        let l = b::lufs_of(mix, RATE, a0, a1);
        if let Some((id, pl)) = &prev {
            if pl.is_finite() && l.is_finite() && pl > &-60.0 && l > -60.0 && (l - pl).abs() > 4.0 {
                t.push_str(&format!("  From {id} to {} the loudness jumps {:+.1} LU.\n", p.id, l - pl));
                jumps.push(json!({"from": id, "to": p.id, "lu": l - pl}));
            }
        }
        secs.push(json!({"section": p.id, "start_s": p.start_s, "lufs": l}));
        prev = Some((p.id.clone(), l));
    }
    let per: Vec<String> = secs.iter().map(|v| format!("{} {:.1}", v["section"].as_str().unwrap_or(""), v["lufs"].as_f64().unwrap_or(f64::NAN))).collect();
    t.push_str(&format!("  Loudness per section (LUFS): {}\n", per.join(", ")));
    let pink: Map<String, Value> = b::OCTAVES.iter().zip(&dev).map(|(f, d)| (b::band_name(*f), json!(d))).collect();
    (t, json!({"pink_db": pink, "pink_words": words, "bass_under_kick_db": gap, "section_lufs": secs, "jumps": jumps, "reference": against}))
}

/// A finished record to compare a mix with.
pub struct Reference {
    name: String,
    stem: kit::Stem,
    rate: u32,
}

/// Reads the record at `path`. WAV and FLAC are read as they are; anything else is turned into a WAV once with
/// afconvert, kept in the cache folder by path, size and time.
fn reference(path: &str) -> Result<Reference> {
    let p = std::path::PathBuf::from(path);
    if !p.exists() {
        bail!("no reference file at {path} (give an absolute path)");
    }
    let name = p.file_stem().map(|x| x.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string());
    let e = p.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
    let file = if e == "wav" || e == "flac" {
        p.clone()
    } else {
        let m = std::fs::metadata(&p)?;
        let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map_or(0, |d| d.as_secs());
        use std::hash::{Hash, Hasher};
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (path, m.len(), t).hash(&mut h);
        let dir = song::cache::root().join("references");
        std::fs::create_dir_all(&dir)?;
        let out = dir.join(format!("{:016x}.wav", h.finish()));
        if !out.exists() {
            let tmp = dir.join(format!("{:016x}.tmp.wav", h.finish()));
            let res = std::process::Command::new("/usr/bin/afconvert").arg("-f").arg("WAVE").arg("-d").arg("LEF32").arg(&p).arg(&tmp).output()?;
            if !res.status.success() {
                let _ = std::fs::remove_file(&tmp);
                bail!("could not read {path} as sound ({}). Give a WAV, FLAC, MP3, M4A or AIFF", String::from_utf8_lossy(&res.stderr).trim());
            }
            std::fs::rename(&tmp, &out)?;
        }
        out
    };
    let snd = kit::sound_file::read(&file)?;
    let (l, r) = snd.stereo();
    Ok(Reference { name, stem: kit::Stem { l, r }, rate: snd.rate })
}

/// Punch (peak over loudness of the mid, dB), width (side against mid, dB) and how much the loudness moves (the
/// spread between the loud and quiet 3-second stretches, LU) of a stereo sound.
fn shape_of(s: &kit::Stem, rate: u32) -> (f32, f32, f32, f32) {
    use song::balance as b;
    let lufs = render::measure::lufs(s, rate);
    let m = render::measure::mid(s);
    let side: Vec<f32> = s.l.iter().zip(&s.r).map(|(a, c)| 0.5 * (a - c)).collect();
    let crest = render::measure::db(render::measure::peak(&m)) - render::measure::db(render::measure::rms(&m));
    let width = render::measure::db(render::measure::rms(&side)) - render::measure::db(render::measure::rms(&m));
    let w = (3 * rate) as usize;
    let mut st: Vec<f32> = (0..s.l.len() / w.max(1)).map(|i| b::lufs_of(s, rate, i * w, (i + 1) * w)).filter(|x| x.is_finite() && *x > -50.0).collect();
    st.sort_by(|a, c| a.total_cmp(c));
    let moves = if st.len() >= 4 { st[st.len() * 9 / 10] - st[st.len() / 10] } else { 0.0 };
    (lufs, crest, width, moves)
}

/// The mix against a reference record: octave balance (yours minus its, once both are levelled), loudness, punch,
/// width and how much the loudness moves. Text, plain words for anything far off, and data.
fn against_reference(mix: &kit::Stem, rf: &Reference) -> (String, Vec<String>, Value) {
    use song::balance as b;
    let (dm, dr) = (b::pink(mix, RATE), b::pink(&rf.stem, rf.rate));
    let mut off = [0.0f32; 9];
    for i in 0..9 {
        off[i] = dm[i] - dr[i];
    }
    let bands: Vec<String> = b::OCTAVES.iter().zip(&off).map(|(f, d)| format!("{} {:+.1}", b::band_name(*f), d)).collect();
    let (ml, mc, mw, mm) = shape_of(mix, RATE);
    let (rl, rc, rw, rm) = shape_of(&rf.stem, rf.rate);
    let mut t = format!("\nAgainst '{}' (the reference), yours minus its:\n", rf.name);
    t.push_str(&format!("  Octave balance (dB, both levelled): {}\n", bands.join(", ")));
    t.push_str(&format!("  Loudness {ml:.1} vs {rl:.1} LUFS; punch (peak over level) {mc:.1} vs {rc:.1} dB; width {mw:.1} vs {rw:.1} dB; the loudness moves {mm:.1} vs {rm:.1} LU between quiet and loud stretches.\n"));
    let mut words: Vec<String> = b::pink_words(&off, 3.0).into_iter().map(|w| w.replace("against pink", "against the reference")).collect();
    if mc < rc - 2.0 {
        words.push(format!("more squashed than the reference (punch {mc:.1} vs {rc:.1} dB): less limiting or compression, or louder hits against the rest"));
    }
    if mm < rm - 1.0 {
        words.push(format!("flatter than the reference (the loudness moves {mm:.1} vs {rm:.1} LU): make the quiet parts quieter or the big parts bigger"));
    }
    if mw < rw - 4.0 {
        words.push(format!("narrower than the reference (width {mw:.1} vs {rw:.1} dB)"));
    } else if mw > rw + 4.0 {
        words.push(format!("wider than the reference (width {mw:.1} vs {rw:.1} dB): check the low end and the lead are in the middle"));
    }
    let data = json!({"name": rf.name, "bands_db": b::OCTAVES.iter().zip(&off).map(|(f, d)| (b::band_name(*f), json!(d))).collect::<Map<String, Value>>(),
        "lufs": [ml, rl], "punch_db": [mc, rc], "width_db": [mw, rw], "moves_lu": [mm, rm]});
    (t, words, data)
}

#[derive(PartialEq)]
enum Plays {
    Yes,
    Silent,
    NotInGroove,
    NoDrums,
}

/// Whether a source plays anything in one placed section.
fn plays_in(perf: &song::Performance, p: &song::perform::Placed, src: &str) -> Plays {
    let (t0, t1) = (p.start_s, p.start_s + p.len_s);
    if render::sources::DRUM_BUSES.contains(&src) {
        let keys: Vec<u8> = perf.drum_beats.iter().filter(|d| d.0 == p.index).map(|d| d.2).collect();
        if keys.is_empty() {
            return Plays::NoDrums;
        }
        let used = match src {
            "kick" | "snare" | "hats" | "toms" => keys.iter().any(|k| drum_lane(*k) == src),
            _ => true,
        };
        return if used { Plays::Yes } else { Plays::NotInGroove };
    }
    let notes = perf.notes.iter().filter(|(v, _)| song::perform::lane_of(v) == src).any(|(_, (_, n))| n.iter().any(|n| n.start_s >= t0 - 0.05 && n.start_s < t1));
    let takes = perf.takes.iter().any(|k| k.lane == src && k.start_s < t1 && k.start_s + k.dur_s > t0);
    if notes || takes { Plays::Yes } else { Plays::Silent }
}

/// Whether the song uses a lane anywhere (a lane the song never uses is left out of the rows).
fn lane_used(song: &Song, src: &str) -> bool {
    song.sections.iter().any(|sec| sec.takes.iter().any(|t| t.lane == src) || if src == "bass" { sec.bass.is_some() } else { sec.parts.contains_key(src) })
}

fn muted(setup: &render::mix::Setup, src: &str) -> bool {
    setup.mute.contains(src) || (render::sources::DRUM_BUSES.contains(&src) && setup.mute.contains("drums"))
}

/// The mixer lane a drum key sounds on.
fn drum_lane(key: u8) -> &'static str {
    match key {
        35 | 36 => "kick",
        37 | 38 | 39 | 40 => "snare",
        42 | 44 | 46 => "hats",
        49 | 51 | 52 | 53 | 55 | 57 | 59 => "cymbals",
        41 | 43 | 45 | 47 | 48 | 50 => "toms",
        _ => "other",
    }
}

/// A part written out as chart, tab and summary for the person to play.
fn part_for_playing(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let song = need(ctx)?;
    let id = s(a, "section").filter(|x| !x.is_empty()).ok_or_else(|| anyhow!("give `section`, the section the part is in"))?;
    let lane = s(a, "lane").or_else(|| s(a, "part")).map(|l| l.to_lowercase()).filter(|x| !x.is_empty()).ok_or_else(|| anyhow!("give `lane`: bass, guitar, keys or lead"))?;
    if song.section(&id).is_none() {
        bail!("no section '{id}'. Sections: {}", song.sections.iter().map(|s| s.id.as_str()).collect::<Vec<_>>().join(", "));
    }
    let t = song::playtab::part_for_playing(&song, &id, &lane)?;
    Ok(Out { text: t.text(), data: Some(json!({"section": id, "lane": lane, "notes": t.notes, "header": t.header, "summary": t.summary, "chart": t.chart, "tab": t.tab})), ..Default::default() })
}

fn events(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let t0 = std::time::Instant::now();
    // An earlier version (the window shows it while it plays the song from before an agent's changes).
    let song = match a.get("version").and_then(|v| v.as_u64()) {
        Some(rev) => {
            let dir = ctx.session.dir.clone();
            let text = song::store::read_version_text(&dir, rev).with_context(|| format!("no song version {rev}"))?;
            let mut s: song::Song = serde_json::from_str(&text)?;
            s.upgrade();
            s.dir = Some(dir);
            s.fill_played_bpm();
            s
        }
        None => need(ctx)?,
    };
    if song.order.is_empty() {
        bail!("the order is empty. Set it with set_song order");
    }
    let perf = song::perform(&song)?;
    let mut bar = 0u32;
    let placed: Vec<Value> = perf
        .placed
        .iter()
        .map(|p| {
            let v = json!({"id": p.id, "name": p.id, "nth": p.nth, "start_s": p.start_s, "dur_s": p.len_s, "start_bar": bar, "bars": p.bars, "tempo": p.tempo, "meter": format!("{}/{}", p.meter[0], p.meter[1])});
            bar += p.bars;
            v
        })
        .collect();
    let mut lanes: std::collections::BTreeMap<String, Vec<Value>> = ["kick", "snare", "hats", "cymbals", "toms", "bass", "guitar", "keys", "lead", "voice"].iter().map(|l| (l.to_string(), vec![])).collect();
    for h in &perf.drums {
        lanes.entry(drum_lane(h.key).into()).or_default().push(json!({"t_s": h.time_s, "dur_s": 0.0, "key": h.key, "vel": h.vel}));
    }
    let mut instruments = Map::new();
    for (voice, (inst, notes)) in &perf.notes {
        // A lane that switches instrument has voices "keys" and "keys/organ"; events carry
        // their instrument and stay in the lane.
        let lane = song::perform::lane_of(voice).to_string();
        match instruments.get_mut(&lane) {
            Some(Value::String(s)) if s != inst => *s = format!("{s}, {inst}"),
            Some(_) => {}
            None => {
                instruments.insert(lane.clone(), json!(inst));
            }
        }
        let l = lanes.entry(lane).or_default();
        for n in notes {
            l.push(json!({"t_s": n.start_s, "dur_s": n.dur_s, "key": n.key, "vel": n.vel, "inst": inst}));
        }
    }
    for l in lanes.values_mut() {
        l.sort_by(|a, b| a["t_s"].as_f64().partial_cmp(&b["t_s"].as_f64()).unwrap_or(std::cmp::Ordering::Equal));
    }
    let mut changed = Value::Null;
    if let Some(since) = a.get("since").and_then(|v| v.as_u64()) {
        let old: Song = store::read_version(&ctx.session.dir, since).with_context(|| format!("there is no song version {since}"))?;
        let ch: Vec<&str> = song
            .sections
            .iter()
            .filter(|s| old.section(&s.id).map(|o| serde_json::to_value(o).ok() != serde_json::to_value(*s).ok()).unwrap_or(true))
            .map(|s| s.id.as_str())
            .collect();
        let gone: Vec<&str> = old.sections.iter().filter(|o| song.section(&o.id).is_none()).map(|o| o.id.as_str()).collect();
        changed = json!({"since": since, "sections": ch, "removed": gone, "order": old.order != song.order, "song": old.title != song.title || old.key != song.key || old.style != song.style || old.seed != song.seed || old.ending != song.ending});
    }
    let counts: Vec<String> = lanes.iter().filter(|(_, v)| !v.is_empty()).map(|(k, v)| format!("{k} {}", v.len())).collect();
    let text = format!(
        "Song version {}: {} sections placed, {:.1} s of music ({:.1} s with the tail). Events per lane: {}. Worked out in {:.0} ms. The events are in the data, not this text: on the command line add --json (`sj call --json get_song_events '{{}}'`); get_song with section and grid: true shows a section as text. Two cymbals at the same moment are real: the ring ending hits two crashes together.",
        song.rev,
        placed.len(),
        perf.end_s,
        perf.total_s,
        counts.join(", "),
        t0.elapsed().as_secs_f64() * 1000.0
    );
    Ok(Out {
        text,
        data: Some(json!({"rev": song.rev, "title": song.title, "end_s": perf.end_s, "total_s": perf.total_s, "sections": placed, "lanes": lanes, "instruments": instruments, "takes": perf.takes.iter().map(|k| json!({"id": k.id, "lane": k.lane, "section": k.section, "nth": k.nth, "name": k.name, "start_s": k.start_s, "dur_s": k.dur_s, "looped": k.loop_s.is_some()})).collect::<Vec<_>>(), "changed": changed, "notes": perf.notes_for_agent})),
        ..Default::default()
    })
}

fn export(ctx: &mut Ctx, a: &Value) -> Result<Out> {
    let song = need(ctx)?;
    if song.order.is_empty() {
        bail!("the order is empty. Set it with set_song order");
    }
    let mut st = ctx.session.load()?;
    let mut song = song;
    // `everything`: like the window's "everything" export, no muted or un-soloed part is left out.
    let everything = a.get("everything").and_then(|v| v.as_bool()).unwrap_or(false);
    let mut unmuted = vec![];
    if everything {
        unmuted.extend(st.mute.iter().cloned());
        if let Some(s) = &st.solo {
            unmuted.push(format!("solo on {s}"));
        }
        st.mute.clear();
        st.solo = None;
        for t in &mut song.tracks {
            if t.mute || t.solo {
                unmuted.push(t.name.clone());
            }
            t.mute = false;
            t.solo = false;
        }
        for b in &mut song.buses {
            if b.mute {
                unmuted.push(format!("bus {}", b.name));
            }
            b.mute = false;
        }
    }
    let (st, gone) = crate::tools::bypassed(&st, a)?;
    let setup = ctx.setup(&st)?;
    if let Some(want) = s(a, "track").filter(|t| !t.is_empty()) {
        let names = || song.tracks.iter().map(|t| t.name.clone()).collect::<Vec<_>>().join(", ");
        let t = song.tracks.iter().find(|t| t.name.eq_ignore_ascii_case(&want) || t.id == want).ok_or_else(|| anyhow!("no track '{want}'. Tracks: {}", names()))?;
        let id = t.id.clone();
        // Only that track is kept as the render makes it.
        let kept: Mutex<Option<kit::Stem>> = Mutex::new(None);
        let keep = |tr: &song::tracks::Track, st: &kit::Stem, w: &[(usize, usize)]| {
            if tr.id == id && !w.is_empty() {
                *kept.lock().unwrap() = Some(st.clone());
            }
        };
        let _r = render_with_tracks_each(ctx, &song, &setup, Some(&keep), None)?;
        let stem = kept.into_inner().unwrap();
        return export_track(ctx, &song, t, stem, a);
    }
    let r = render_with_tracks(ctx, &song, &setup)?;
    let n = r.audio.l.len();
    let start = a.get("start_s").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0);
    let a0 = ((start * RATE as f64).round() as usize).min(n);
    let a1 = match a.get("len_s").and_then(|v| v.as_f64()) {
        Some(l) if l > 0.0 => (a0 + (l * RATE as f64).round() as usize).min(n),
        _ => n,
    };
    if a1 <= a0 {
        bail!("start_s is past the end of the song ({:.1} s)", n as f64 / RATE as f64);
    }
    // Loudness: taken over the whole song (not the cut), so parts of one song keep their levels;
    // a look-ahead limiter holds the true peak at -1 dBTP. `gain_db` sets the gain outright (for
    // stems or stages that must match a mix made earlier); the limiter still guards the peak.
    let (full, loud_text, loud_data) = match (a.get("gain_db").and_then(|v| v.as_f64()), a.get("loudness")) {
        (Some(g), _) => {
            let k = 10f32.powf(g as f32 / 20.0);
            let mut x = kit::Stem { l: r.audio.l.iter().map(|v| v * k).collect(), r: r.audio.r.iter().map(|v| v * k).collect() };
            let red = song::balance::limit(&mut x, RATE, -1.0);
            let after = render::measure::lufs(&x, RATE);
            let lim = if red > 0.05 { format!(", the limiter took up to {red:.1} dB off peaks") } else { String::new() };
            (x, format!(" Gain {g:+.1} dB as asked: {after:.1} LUFS{lim}."), json!({"gain_db": g, "after_lufs": after, "limited_db": red}))
        }
        (None, Some(Value::String(w))) if w.trim() == "as is" => (r.audio.clone(), " Level as is (no loudness change).".to_string(), json!("as is")),
        (None, l) => {
            let target = match l {
                None | Some(Value::Null) => -16.0,
                Some(v) => v.as_f64().ok_or_else(|| anyhow::anyhow!("loudness is a number (LUFS, e.g. -16) or \"as is\""))? as f32,
            };
            let (x, g, now, after, red) = song::balance::to_loudness(&r.audio, RATE, target, -1.0);
            let tp = song::balance::true_peak_db(&x);
            let lim = if red > 0.05 { format!("; the limiter held the true peak at {tp:.1} dBTP (ceiling -1), taking up to {red:.1} dB off the loudest peaks") } else { format!("; the true peak is {tp:.1} dBTP (ceiling -1)") };
            let txt = format!(" Loudness: the song was {now:.1} LUFS; gain {g:+.1} dB brought it to {after:.1} LUFS (target {target:.0}, measured over the whole song){lim}.");
            (x, txt, json!({"target_lufs": target, "before_lufs": now, "gain_db": g, "after_lufs": after, "limited_db": red, "true_peak_db": tp}))
        }
    };
    let cut = kit::Stem { l: full.l[a0..a1].to_vec(), r: full.r[a0..a1].to_vec() };
    let heard = song::render::heard(&r.loops, &setup)?;
    let (bt, bd) = balance(&r.audio, &heard, &r.perf.placed, &song.style, None);
    let path = match s(a, "path").filter(|p| !p.is_empty()) {
        Some(p) => out_path(&ctx.session.dir, &p)?,
        None => {
            let dir = ctx.session.exports_dir();
            let name = s(a, "name").filter(|n| !n.is_empty()).unwrap_or_else(|| format!("export-{}-{}", song.rev, now_ms() as u64));
            let name: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
            dir.join(format!("{name}.wav"))
        }
    };
    render::sources::write_wav(&path, &cut, RATE)?;
    if s(a, "path").filter(|p| !p.is_empty()).is_none() && s(a, "name").filter(|n| !n.is_empty()).is_none() && a.get("start_s").is_none() && a.get("len_s").is_none() {
        prune_renders(&ctx.session.exports_dir(), "export-", &path, 3);
    }
    let (s0, s1) = (a0 as f64 / RATE as f64, a1 as f64 / RATE as f64);
    Ok(Out {
        text: format!(
            "Wrote {} ({:.1} s to {:.1} s of song version {}{}, rendered in {:.1} s).{}\n{}",
            path.display(),
            s0,
            s1,
            song.rev,
            if gone.is_empty() { String::new() } else { format!(", with {} off", gone.join(", ")) },
            r.seconds_to_render,
            if unmuted.is_empty() { loud_text } else { format!("{loud_text} Everything plays: {} back in for this file only.", unmuted.join(", ")) },
            bt
        ),
        data: Some(json!({"path": path.display().to_string(), "rev": song.rev, "start_s": s0, "len_s": s1 - s0, "rate": RATE, "bypassed": gone, "everything": everything, "unmuted": unmuted, "loudness": loud_data, "balance": bd})),
        ..Default::default()
    })
}

/// export_song_wav with `track`: one free track as it leaves its own fx, level and pan, no
/// loudness change, so the stems of one render add up to the tracks' share of the mix.
fn export_track(ctx: &Ctx, song: &Song, t: &song::tracks::Track, stem: Option<kit::Stem>, a: &Value) -> Result<Out> {
    let stem = stem.ok_or_else(|| anyhow!("'{}' made no sound in this render (muted, or no clips). Unmute it or pass everything: true", t.name))?;
    let n = stem.l.len();
    let start = a.get("start_s").and_then(|v| v.as_f64()).unwrap_or(0.0).max(0.0);
    let a0 = ((start * RATE as f64).round() as usize).min(n);
    let a1 = match a.get("len_s").and_then(|v| v.as_f64()) {
        Some(l) if l > 0.0 => (a0 + (l * RATE as f64).round() as usize).min(n),
        _ => n,
    };
    if a1 <= a0 {
        bail!("start_s is past the end of the song ({:.1} s)", n as f64 / RATE as f64);
    }
    let cut = kit::Stem { l: stem.l[a0..a1].to_vec(), r: stem.r[a0..a1].to_vec() };
    let safe: String = t.name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
    let path = match s(a, "path").filter(|p| !p.is_empty()) {
        Some(p) => out_path(&ctx.session.dir, &p)?,
        None => {
            let dir = ctx.session.exports_dir();
            let name = s(a, "name").filter(|n| !n.is_empty()).unwrap_or_else(|| format!("stem-{}", song.rev));
            let name: String = name.chars().map(|c| if c.is_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
            dir.join(format!("{name}-{safe}.wav"))
        }
    };
    render::sources::write_wav(&path, &cut, RATE)?;
    let peak = cut.l.iter().chain(&cut.r).fold(0f32, |m, x| m.max(x.abs()));
    let peak_db = if peak > 0.0 { 20.0 * peak.log10() } else { -120.0 };
    let lufs = song::balance::lufs_of(&cut, RATE, 0, cut.l.len());
    let (s0, s1) = (a0 as f64 / RATE as f64, a1 as f64 / RATE as f64);
    Ok(Out {
        text: format!(
            "Wrote {} ('{}' alone, {:.1} s to {:.1} s of song version {}, after its own fx, level and pan, before buses and the master; no loudness change): {:.1} LUFS, peak {:.1} dBFS.",
            path.display(),
            t.name,
            s0,
            s1,
            song.rev,
            lufs,
            peak_db
        ),
        data: Some(json!({"path": path.display().to_string(), "track": t.name, "rev": song.rev, "start_s": s0, "len_s": s1 - s0, "rate": RATE, "lufs": lufs, "peak_db": peak_db})),
        ..Default::default()
    })
}

/// Finds the block a track's fx names, for the track renderer: the project's own block (its newest version),
/// else a recipe, compiled once into the data folder and kept there.
pub fn track_block(project: &std::path::Path, id: &str) -> Result<(pedal::block::BlockDef, String)> {
    use std::hash::{Hash, Hasher};
    use std::sync::{Mutex, OnceLock};
    if project.join("blocks").join(id).is_dir() {
        return song::track_render::project_block(project, id);
    }
    let r = crate::guide::recipe(id).ok_or_else(|| anyhow!("no block '{id}' in the project and no recipe by that name"))?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    (r.code, r.manifest).hash(&mut h);
    let stamp = format!("recipe:{id}:{:016x}", h.finish());
    static MEMO: OnceLock<Mutex<BTreeMap<String, pedal::block::BlockDef>>> = OnceLock::new();
    let memo = MEMO.get_or_init(Default::default);
    if let Some(d) = memo.lock().unwrap().get(&stamp) {
        return Ok((d.clone(), stamp));
    }
    let dir = render::sources::data_dir().join("recipe-blocks").join(format!("{id}-{:016x}", h.finish()));
    if !dir.join("block.wasm").is_file() || !dir.join("manifest.json").is_file() {
        let tmp = dir.with_extension(format!("tmp{}", std::process::id()));
        let c = pedal::faust::compile(r.code, "block", &tmp).map_err(|e| anyhow!("the recipe '{id}' did not compile: {}", e.message.trim()))?;
        std::fs::write(tmp.join("block.wasm"), &c.wasm)?;
        std::fs::write(tmp.join("block.json"), &c.json)?;
        std::fs::write(tmp.join("manifest.json"), r.manifest)?;
        let _ = std::fs::remove_dir_all(&dir);
        if std::fs::rename(&tmp, &dir).is_err() {
            // Another process put it there first.
            let _ = std::fs::remove_dir_all(&tmp);
        }
    }
    let def = pedal::block::BlockDef::load_dir(&dir).with_context(|| format!("the recipe '{id}' cannot be loaded"))?;
    memo.lock().unwrap().insert(stamp.clone(), def.clone());
    Ok((def, stamp))
}

/// `song::render_song` with the song's tracks finding their blocks in this project and the recipes.
pub fn render_with_tracks(ctx: &Ctx, song: &Song, setup: &render::mix::Setup) -> Result<song::SongRender> {
    render_with_tracks_each(ctx, song, setup, None, None)
}

/// `render_with_tracks` that also hands each track and bus to the callbacks as it is made (see `render_song_each`).
pub fn render_with_tracks_each(ctx: &Ctx, song: &Song, setup: &render::mix::Setup, each: Option<song::track_render::Each>, each_bus: Option<song::track_render::EachBus>) -> Result<song::SongRender> {
    let dir = ctx.session.dir.clone();
    let resolve = move |id: &str| track_block(&dir, id);
    let r = song::render::render_song_each(song, setup, Some(&resolve), each, each_bus)?;
    // Kept so that the window, opening this song next, can play it at once while it makes the tracks.
    if let Ok(st) = ctx.session.load() {
        let k = song::saved_mix::key(song, setup, &mix_extra(&st));
        if !song::saved_mix::exists(&ctx.session.dir, &[song::saved_mix::Kind::Song], k) {
            let _ = song::saved_mix::save(&ctx.session.dir, song::saved_mix::Kind::Song, k, RATE, &r.audio);
        }
    }
    Ok(r)
}

/// What besides the song and the mixer setup a saved mix is made from: the blocks in each chain and their
/// versions. The window keys its saved mixes the same way.
pub fn mix_extra(st: &crate::session::State) -> String {
    let mut k = String::new();
    for (t, slots) in &st.chains {
        for s in slots {
            k.push_str(&format!("|{t}:{}@{}", s.block, s.version));
        }
    }
    k
}

/// The song's own tracks as measured in a render: each one's peak and loudness in every section it sounds in.
fn track_text(r: &song::SongRender) -> (String, Value) {
    if r.track_meters.is_empty() && r.track_notes.is_empty() {
        return (String::new(), json!([]));
    }
    let mut t = String::from("\nTracks (each after its own fx, level and pan; peak in dBFS before the buses and the master, so above 0 is not yet clipping; then loudness per section in LUFS, '-' = silent there):\n");
    let mut data = vec![];
    for m in &r.track_meters {
        let secs: Vec<String> = m.sections.iter().map(|(id, nth, l)| format!("{} {}", song::picture::repeat_label(id, *nth), if *l <= -69.9 { "-".to_string() } else { format!("{l:.1}") })).collect();
        let name = if m.name.is_empty() || m.name == m.id { m.id.clone() } else { format!("{} ({})", m.name, m.id) };
        t.push_str(&format!("  {name}: peak {:.1} | {}\n", m.peak_db, secs.join(", ")));
        data.push(json!({"id": m.id, "name": m.name, "peak_db": m.peak_db, "sections": m.sections.iter().map(|(id, nth, l)| json!({"section": id, "nth": nth, "lufs": l})).collect::<Vec<_>>()}));
    }
    for n in &r.track_notes {
        t.push_str(&format!("  Note: {n}\n"));
    }
    (t, json!(data))
}
