//! Drives the real SuperJam window from a script, with no screen, no sound
//! card and no sound: for trying the app the way a person would, by clicking
//! what is on screen and looking at pictures of the result.
//!
//!   cargo run -q -p app --example drive -- SCRIPT [--session DIR | --projects DIR] [--out DIR]
//!
//! One command per line (# starts a comment):
//!   look                      list what is on screen: every control with its place
//!   shot NAME                 save a picture of the window as OUT/NAME.png
//!   click LABEL               click the control with this text (exact, else containing)
//!   click-at X Y              click at a point (in the units `look` prints)
//!   rclick-at X Y             right-click at a point (opens context menus)
//!   drag X1 Y1 X2 Y2          press at one point, release at another
//!   hover LABEL               rest the pointer on a control (shows its hint)
//!   key K                     press a key: K, Space, Enter, Escape, Tab, or a letter
//!   type TEXT                 type into the field that was clicked last
//!   wait SECONDS              let time pass (the loop plays on, work finishes)
//!   play STYLE BPM BARS [WOBBLE_MS] [WRONG]
//!                             the stand-in guitarist plays: STYLE is strum, quarters,
//!                             arpeggio, riff, line or sparse. Needs Listen switched on.
//!                             Waits for a loop's bar line first when a loop is playing.
//!   agent TOOL {json}         an agent calls a tool on the same session
//!   drop PATH                 drops a WAV sound file on the window (it is kept as an idea)
//!   drop-at X Y PATH          drops a sound file at that place (on a track row or the editor it goes into the track)
//!   tab NAME                  clicks a tab: jam, song, editor, loop, blocks, mixer, agents
//!   status                    print the status line and what is playing

use analyze::key::{Key, Mode};
use analyze::sim::{Rng, Style, Timing, make_score, progressions, render};
use egui_kittest::Harness;
use egui_kittest::kittest::{By, NodeT, Queryable};
use std::path::PathBuf;
use std::time::{Duration, Instant};
use superjam_app::{App, Options};

type H = Harness<'static, Option<App>>;

fn app(h: &H) -> &App {
    h.state().as_ref().unwrap()
}

fn settle(h: &mut H, seconds: f32) {
    let steps = ((seconds * 30.0).ceil() as usize).max(2);
    // Real time passes too (up to 2.5 s), so that work in the background is noticed and shown.
    let per = Duration::from_secs_f32(seconds.clamp(0.35, 2.5) / steps as f32);
    for _ in 0..steps {
        h.step();
        std::thread::sleep(per);
    }
    // Let background work that was started finish (at most 30 s more).
    for _ in 0..1200 {
        if !app(h).st.busy() && !app(h).st.jam.keeping {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
        h.step();
    }
    h.step();
}

fn look(h: &H) -> Vec<String> {
    let mut out = Vec::new();
    for n in h.query_all(By::new().predicate(|_| true)) {
        let a = n.accesskit_node();
        let label = a.label().unwrap_or_default();
        let value = a.value().unwrap_or_default();
        if label.trim().is_empty() && value.trim().is_empty() {
            continue;
        }
        let role = format!("{:?}", a.role());
        if role == "Window" || role == "GenericContainer" || role == "TextRun" {
            continue;
        }
        let r = n.rect();
        let kind = match role.as_str() {
            "Label" => "text",
            "Button" => "button",
            "CheckBox" => "checkbox",
            "Slider" => "slider",
            "TextInput" | "MultilineTextInput" => "field",
            "ComboBox" => "menu",
            other => other,
        };
        let v = if value.is_empty() { String::new() } else { format!(" = {value}") };
        out.push(format!("  {kind:9} {:>5.0},{:<4.0} {}{v}", r.center().x, r.center().y, label.replace('\n', " / ")));
    }
    out
}

fn click_at(h: &mut H, x: f32, y: f32) {
    let p = egui::pos2(x, y);
    h.hover_at(p);
    h.step();
    h.drag_at(p);
    h.step();
    h.drop_at(p);
    h.step();
}

fn find(h: &H, label: &str) -> Result<egui::Rect, String> {
    let exact: Vec<_> = h.query_all_by_label(label).collect();
    if let Some(n) = exact.first() {
        return Ok(n.rect());
    }
    let near: Vec<_> = h.query_all_by_label_contains(label).collect();
    match near.len() {
        0 => Err(format!("nothing on screen says '{label}'")),
        _ => Ok(near[0].rect()),
    }
}

fn phrase(style: &str, bpm: f64, bars: usize, wobble: f64, wrong: f64, seed: u64) -> Result<Vec<f32>, String> {
    let style = match style {
        "strum" => Style::StrumEighths,
        "quarters" => Style::StrumQuarters,
        "arpeggio" => Style::Arpeggio,
        "riff" => Style::PowerRiff,
        "line" => Style::SingleLine,
        "sparse" => Style::Sparse,
        other => return Err(format!("no such style '{other}': strum, quarters, arpeggio, riff, line, sparse")),
    };
    let key = Key { tonic: 4, mode: Mode::Minor };
    let progs = progressions(key);
    let (_, prog) = &progs[seed as usize % progs.len()];
    let mut rng = Rng::new(seed);
    let score = make_score(style, key, prog, bpm, bars, &mut rng);
    let mut t = Timing::human(seed, wobble);
    t.wrong_note_prob = wrong;
    let (mut audio, _) = render(&score, &t, 48000, 1.0);
    audio.extend(std::iter::repeat(0.0).take(48000 * 2));
    Ok(audio)
}

fn main() {
    let mut args = std::env::args().skip(1);
    let (mut script, mut session, mut out, mut projects) = (None, None, None, None);
    let mut home = false;
    let mut size = egui::vec2(1280.0, 800.0);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--session" => session = args.next().map(PathBuf::from),
            "--projects" => projects = args.next().map(PathBuf::from),
            "--out" => out = args.next().map(PathBuf::from),
            "--home" => home = true,
            "--size" => size = args.next().and_then(|s| s.split_once('x').and_then(|(w, h)| Some(egui::vec2(w.parse().ok()?, h.parse().ok()?)))).unwrap_or(size),
            _ => script = Some(PathBuf::from(a)),
        }
    }
    let Some(script) = script else {
        eprintln!("usage: drive SCRIPT [--session DIR | --projects DIR] [--out DIR]");
        std::process::exit(2);
    };
    let text = std::fs::read_to_string(&script).expect("cannot read the script");
    let out = out.unwrap_or_else(|| PathBuf::from("drive-out"));
    std::fs::create_dir_all(&out).unwrap();
    // With --projects the app starts the way it does for a person: it opens the project it had
    // open last (or makes the first one) in that folder, and the agent follows the window.
    let session: Option<PathBuf> = match projects {
        Some(home) => {
            std::fs::create_dir_all(&home).unwrap();
            unsafe { std::env::set_var("SJ_PROJECTS", &home) };
            println!("projects folder: {}\npictures go to: {}", home.display(), out.display());
            None
        }
        None => {
            let s = session.unwrap_or_else(|| std::env::temp_dir().join(format!("superjam-drive-{}", std::process::id())));
            std::fs::create_dir_all(&s).unwrap();
            // Its own data folder beside the pictures, so the person's project list and open
            // project are never touched by a run.
            if std::env::var_os("SJ_PROJECTS").is_none() {
                let home = std::path::absolute(out.join("home")).unwrap();
                std::fs::create_dir_all(&home).unwrap();
                unsafe { std::env::set_var("SJ_PROJECTS", &home) };
            }
            println!("session folder: {}\npictures go to: {}", s.display(), out.display());
            Some(s)
        }
    };

    let dir = session.clone();
    let mut h: H = Harness::builder().with_size(size).with_pixels_per_point(1.5).with_theme(egui::Theme::Dark).wgpu().build_ui_state(
        move |ui, slot: &mut Option<App>| {
            if slot.is_none() {
                *slot = Some(App::new(ui.ctx(), Options { session: dir.clone(), audio: false, input_wav: None, home }).unwrap());
            }
            slot.as_mut().unwrap().draw_step(ui, 1.0 / 30.0);
        },
        None,
    );
    for _ in 0..2400 {
        h.step();
        if app(&h).st.view.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    h.state_mut().as_mut().unwrap().st.sim_set(Vec::new());
    let mut seed = 3u64;

    // Where the mouse was last put: a real pointer stays there while keys are typed.
    let mut last_ptr: Option<egui::Pos2> = None;
    for (n, line) in text.lines().enumerate() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        println!("\n[{}] {line}", n + 1);
        let (cmd, rest) = line.split_once(' ').map(|(a, b)| (a, b.trim())).unwrap_or((line, ""));
        {
            let v: Vec<f32> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
            match (cmd, v.len()) {
                ("click-at" | "dclick-at" | "rclick-at" | "hover-at", 2) => last_ptr = Some(egui::pos2(v[0], v[1])),
                ("drag", 4) => last_ptr = Some(egui::pos2(v[2], v[3])),
                ("type" | "key", _) => {
                    if let Some(p) = last_ptr {
                        h.hover_at(p);
                        h.step();
                    }
                }
                _ => {}
            }
        }
        let r: Result<(), String> = (|| {
            match cmd {
                "look" => {
                    for l in look(&h) {
                        println!("{l}");
                    }
                }
                "shot" => {
                    h.step();
                    let p = out.join(format!("{rest}.png"));
                    h.render().map_err(|e| e.to_string())?.save(&p).map_err(|e| e.to_string())?;
                    println!("  saved {}", p.display());
                }
                "click" => {
                    let r = find(&h, rest)?;
                    click_at(&mut h, r.center().x, r.center().y);
                    settle(&mut h, 0.3);
                }
                "measure" | "measure-at" => {
                    // Clicks, then counts how long until the result is in place and sounding.
                    let at = if cmd == "measure-at" {
                        let v: Vec<f32> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                        egui::pos2(v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0))
                    } else {
                        find(&h, rest)?.center()
                    };
                    let t0 = Instant::now();
                    click_at(&mut h, at.x, at.y);
                    h.step();
                    h.step();
                    let mut last = t0;
                    let had_song = app(&h).st.view.as_ref().and_then(|v| v.song.as_ref()).map(|s| s.rev);
                    let mut shown = false;
                    while t0.elapsed() < Duration::from_secs(60) {
                        h.step();
                        let now_song = app(&h).st.view.as_ref().and_then(|v| v.song.as_ref()).map(|s| s.rev);
                        if !shown && now_song.is_some() && now_song != had_song {
                            shown = true;
                            println!("  SHOWN after {} ms", t0.elapsed().as_millis());
                        }
                        if !app(&h).st.busy() && !app(&h).st.jam.keeping {
                            last = Instant::now();
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(5));
                    }
                    println!("  TOOK {} ms", (last - t0).as_millis());
                    settle(&mut h, 0.3);
                }
                "zoom" | "swipe" => {
                    // zoom X Y FACTOR (a pinch), swipe X Y DX DY (two fingers on a trackpad).
                    let v: Vec<f32> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    // A last word "shift", "alt" or "cmd" holds that key down meanwhile.
                    let mods = match rest.split_whitespace().last() {
                        Some("shift") => egui::Modifiers::SHIFT,
                        Some("alt") => egui::Modifiers::ALT,
                        Some("cmd") => egui::Modifiers::COMMAND,
                        _ => egui::Modifiers::NONE,
                    };
                    let at = egui::pos2(v.first().copied().unwrap_or(0.0), v.get(1).copied().unwrap_or(0.0));
                    h.hover_at(at);
                    h.event(egui::Event::ModifiersChanged(mods));
                    h.step();
                    for _ in 0..4 {
                        if cmd == "zoom" {
                            h.event(egui::Event::Zoom(v.get(2).copied().unwrap_or(1.2).powf(0.25)));
                        } else {
                            h.event(egui::Event::MouseWheel { unit: egui::MouseWheelUnit::Point, delta: egui::vec2(v.get(2).copied().unwrap_or(0.0) / 4.0, v.get(3).copied().unwrap_or(0.0) / 4.0), modifiers: mods, phase: egui::TouchPhase::Move });
                        }
                        h.step();
                    }
                    h.event(egui::Event::ModifiersChanged(egui::Modifiers::NONE));
                    settle(&mut h, 0.3);
                }
                "hover" => {
                    let r = find(&h, rest)?;
                    h.hover_at(r.center());
                    for _ in 0..40 {
                        h.step();
                    }
                }
                "hover-at" => {
                    let v: Vec<f32> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    if v.len() != 2 {
                        return Err("hover-at needs X Y".into());
                    }
                    h.hover_at(egui::pos2(v[0], v[1]));
                    for _ in 0..40 {
                        h.step();
                    }
                }
                "click-at" => {
                    let v: Vec<f32> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    if v.len() != 2 {
                        return Err("click-at needs X Y".into());
                    }
                    click_at(&mut h, v[0], v[1]);
                    settle(&mut h, 0.3);
                }
                "dclick-at" => {
                    let v: Vec<f32> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    if v.len() != 2 {
                        return Err("dclick-at needs X Y".into());
                    }
                    // Both clicks inside one frame: the harness moves its clock a quarter second per step.
                    let p = egui::pos2(v[0], v[1]);
                    h.hover_at(p);
                    h.step();
                    for _ in 0..2 {
                        for down in [true, false] {
                            h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed: down, modifiers: Default::default() });
                        }
                        h.step();
                    }
                    settle(&mut h, 0.3);
                }
                "rclick-at" => {
                    let v: Vec<f32> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    if v.len() != 2 {
                        return Err("rclick-at needs X Y".into());
                    }
                    let p = egui::pos2(v[0], v[1]);
                    h.hover_at(p);
                    h.step();
                    for down in [true, false] {
                        h.event(egui::Event::PointerButton { pos: p, button: egui::PointerButton::Secondary, pressed: down, modifiers: Default::default() });
                        h.step();
                    }
                    settle(&mut h, 0.3);
                }
                "drag" => {
                    let v: Vec<f32> = rest.split_whitespace().filter_map(|x| x.parse().ok()).collect();
                    if v.len() != 4 {
                        return Err("drag needs X1 Y1 X2 Y2".into());
                    }
                    let (a, b) = (egui::pos2(v[0], v[1]), egui::pos2(v[2], v[3]));
                    h.hover_at(a);
                    h.step();
                    h.drag_at(a);
                    h.step();
                    for i in 1..=6 {
                        h.hover_at(a + (b - a) * (i as f32 / 6.0));
                        h.step();
                    }
                    h.drop_at(b);
                    settle(&mut h, 0.3);
                }
                "key" => {
                    // "Cmd+Z" holds Command (Ctrl elsewhere) with the key.
                    let (cmd, rest) = match rest.strip_prefix("Cmd+") {
                        Some(r) => (true, r),
                        None => (false, rest),
                    };
                    // "Shift+Space" holds Shift.
                    let (shift, rest) = match rest.strip_prefix("Shift+") {
                        Some(r) => (true, r),
                        None => (false, rest),
                    };
                    let k = match rest {
                        "Space" => egui::Key::Space,
                        "Enter" => egui::Key::Enter,
                        "Escape" => egui::Key::Escape,
                        "Tab" => egui::Key::Tab,
                        other => egui::Key::from_name(other).ok_or_else(|| format!("no such key '{other}'"))?,
                    };
                    if shift {
                        h.key_press_modifiers(egui::Modifiers::SHIFT, k);
                    } else if cmd {
                        h.key_press_modifiers(egui::Modifiers::COMMAND, k);
                    } else {
                        h.key_press(k);
                    }
                    settle(&mut h, 0.3);
                }
                "type" => {
                    h.event(egui::Event::Text(rest.to_string()));
                    settle(&mut h, 0.2);
                }
                "wait" => settle(&mut h, rest.parse::<f32>().map_err(|_| "wait needs a number of seconds".to_string())?),
                "tab" => {
                    // The tabs along the top of a panel group are not reachable by `click`.
                    let tab = match rest.to_lowercase().as_str() {
                        "jam" => superjam_app::Tab::Jam,
                        "song" => superjam_app::Tab::Song,
                        "editor" => superjam_app::Tab::Editor,
                        "loop" => superjam_app::Tab::Loop,
                        "blocks" => superjam_app::Tab::Blocks,
                        "mixer" => superjam_app::Tab::Mixer,
                        "agents" => superjam_app::Tab::Agents,
                        other if other.starts_with("part ") => superjam_app::Tab::Section(rest[5..].trim().to_string()),
                        other => return Err(format!("no tab called '{other}' (jam, song, editor, loop, blocks, mixer, agents, part ID)")),
                    };
                    h.state_mut().as_mut().unwrap().open_panel(tab);
                    settle(&mut h, 0.4);
                }
                "take" => {
                    // Opens a take's editor: `take PART TAKE-ID`.
                    let mut w = rest.split_whitespace();
                    let (Some(sec), Some(tk)) = (w.next(), w.next()) else { return Err("take needs a part and a take id".to_string()) };
                    let ctx = h.ctx.clone();
                    h.state_mut().as_mut().unwrap().edit_take(&ctx, sec, tk);
                    settle(&mut h, 0.4);
                }
                "drop-at" => {
                    // drop-at X Y FILE: a sound file dropped on the window at that place (through the window's own
                    // handling of dropped files, so where it lands matters).
                    let mut it = rest.splitn(3, ' ');
                    let (x, y) = (it.next().and_then(|v| v.parse::<f32>().ok()), it.next().and_then(|v| v.parse::<f32>().ok()));
                    let file = it.next().unwrap_or("").trim();
                    let (Some(x), Some(y)) = (x, y) else { return Err("drop-at X Y FILE".into()) };
                    let path = std::path::PathBuf::from(file);
                    if !path.exists() {
                        return Err(format!("no such file: {file}"));
                    }
                    h.event(egui::Event::PointerMoved(egui::pos2(x, y)));
                    settle(&mut h, 0.2);
                    h.input_mut().dropped_files.push(std::sync::Arc::new(Dropped(path)));
                    settle(&mut h, 1.0);
                }
                "drop" => {
                    // A sound file dropped on the window.
                    let path = std::path::PathBuf::from(rest);
                    if !path.exists() {
                        return Err(format!("no such file: {rest}"));
                    }
                    h.state_mut().as_mut().unwrap().st.import_file(&path);
                    settle(&mut h, 1.0);
                }
                "play" => {
                    let v: Vec<&str> = rest.split_whitespace().collect();
                    if v.len() < 3 {
                        return Err("play needs STYLE BPM BARS".into());
                    }
                    if !app(&h).st.listening() {
                        return Err("nothing hears the guitar: Listen is off".into());
                    }
                    let bpm: f64 = v[1].parse().map_err(|_| "bad BPM".to_string())?;
                    let bars: usize = v[2].parse().map_err(|_| "bad BARS".to_string())?;
                    let wobble: f64 = v.get(3).and_then(|x| x.parse().ok()).unwrap_or(15.0);
                    let wrong: f64 = v.get(4).and_then(|x| x.parse().ok()).unwrap_or(0.0);
                    seed += 1;
                    let audio = phrase(v[0], bpm, bars, wobble, wrong, seed)?;
                    // A person playing over a loop comes in on its first bar.
                    if app(&h).st.playing {
                        // The end of what loops: the looped part, else the whole loop.
                        let (lo, hi) = app(&h).st.view.as_ref().map(|v| v.range.unwrap_or((0, v.frames))).unwrap_or((0, 0));
                        let mut found = false;
                        for _ in 0..6000 {
                            h.step();
                            let pos = app(&h).st.playhead();
                            if pos >= lo && pos + 48000 <= hi && pos + 48000 + 1600 > hi {
                                found = true;
                                break;
                            }
                        }
                        if !found {
                            println!("  (could not find the loop's bar line; playing anyway)");
                        }
                    }
                    let secs = audio.len() as f32 / 48000.0;
                    h.state_mut().as_mut().unwrap().st.sim_set(audio);
                    for _ in 0..((secs * 30.0) as usize + 60) {
                        h.step();
                        if app(&h).st.sim_done() {
                            break;
                        }
                    }
                    // The last note rings out and the phrase is found on the tape.
                    for _ in 0..4 {
                        std::thread::sleep(Duration::from_millis(250));
                        for _ in 0..8 {
                            h.step();
                        }
                    }
                    println!("  played {secs:.1} s; phrases on the tape: {}", app(&h).st.jam.phrases.len());
                }
                "agent" => {
                    let (tool, json) = rest.split_once(' ').unwrap_or((rest, "{}"));
                    let args: serde_json::Value = serde_json::from_str(json).map_err(|e| format!("bad JSON: {e}"))?;
                    let (dir, tool) = (session.clone(), tool.to_string());
                    let job = std::thread::spawn(move || {
                        let mut ctx = sj::ctx::Ctx::new(sj::session::Session::open(dir).map_err(|e| e.to_string())?);
                        Ok::<_, String>(sj::tools::call(&mut ctx, &tool, &args, Some("agent".to_string())))
                    });
                    while !job.is_finished() {
                        h.step();
                        std::thread::sleep(Duration::from_millis(15));
                    }
                    let o = job.join().map_err(|_| "the tool crashed".to_string())??;
                    println!("  {}{}", if o.is_error { "FAILED: " } else { "" }, o.text.lines().take(12).collect::<Vec<_>>().join("\n  "));
                    settle(&mut h, 1.0);
                }
                "status" => {}
                "close" => {
                    h.state_mut().as_mut().unwrap().save_tape_now();
                    println!("saved the tape");
                }
                other => return Err(format!("no such command '{other}'")),
            }
            Ok(())
        })();
        if let Err(e) = r {
            println!("  COULD NOT: {e}");
        }
        let a = app(&h);
        let v = a.st.view.as_ref();
        let what = v.map(|v| {
            let at = a.st.playhead() as f64 / v.rate.max(1) as f64;
            let base = if v.whole { "the song".to_string() } else { "practice loop".to_string() };
            match (&v.section, v.range) {
                (Some(s), Some((lo, hi))) => format!("{base}, looping {s} ({:.1}-{:.1} s), playhead {at:.1} s", lo as f64 / v.rate as f64, hi as f64 / v.rate as f64),
                _ => format!("{base}, playhead {at:.1} s"),
            }
        }).unwrap_or_default();
        println!("  status line: \"{}\"{}", a.st.status, a.st.problem.as_ref().map(|p| format!("  PROBLEM: {p}")).unwrap_or_default());
        println!("  {} · {} · listening {} · ideas {} · blocks {}", if a.st.playing { "playing" } else { "stopped" }, what, a.st.listening(), v.map(|v| v.ideas.len()).unwrap_or(0), v.map(|v| v.blocks().count()).unwrap_or(0));
    }
}

/// A file "dropped" on the window by `drop-at`.
#[derive(Debug)]
struct Dropped(std::path::PathBuf);

impl egui::DroppedFile for Dropped {
    fn path(&self) -> &std::path::Path {
        &self.0
    }
    fn bytes(&self) -> Result<Vec<u8>, String> {
        std::fs::read(&self.0).map_err(|e| e.to_string())
    }
}
