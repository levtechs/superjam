//! `sj`: the command line and MCP server for SuperJam.

use anyhow::{Result, bail};
use serde_json::{Value, json};
use sj::ctx::Ctx;
use sj::session::{Session, now_ms};
use std::path::PathBuf;

const HELP: &str = "sj: SuperJam's agent side

  sj mcp [--session DIR] [--as NAME]      run the MCP server on standard input and output
  sj call TOOL ['{json arguments}']       call one tool and print its answer (pictures go to the renders folder)
          --json                          print one JSON object instead: ok, text, data, pictures (caption, path)
  sj tools [NAME]                         list the tools (or the ones whose name holds NAME)
  sj guide [TOPIC]                        print the block-writing guide
  sj path                                 print the session folder
  sj run SCRIPT.py [ARGS...]              run a song script that uses the `superjam` Python package on the session
          --python PY                     the Python to use (default $SJ_PYTHON, else python3)
          --dry                           a test run: changes are checked and summed up, nothing is saved (or SJ_DRY=1)
  sj package                              print the folder holding the `superjam` Python package (for PYTHONPATH)
  sj check                                say whether everything SuperJam needs is on this computer

The session folder is --session, or $SJ_SESSION, or the project open in the SuperJam window
(before any project was opened: ~/Library/Application Support/superjam/session).";

/// The folder holding the `superjam` Python package: Contents/Resources/python inside SuperJam.app, else the repo's.
fn package_dir() -> PathBuf {
    if let Ok(p) = std::env::var("SJ_PACKAGE_DIR") {
        return PathBuf::from(p);
    }
    if let Some(bundled) = std::env::current_exe().ok().and_then(|exe| exe.parent().map(|d| d.join("../Resources/python")))
        && bundled.join("superjam/__init__.py").is_file()
    {
        return bundled.canonicalize().unwrap_or(bundled);
    }
    let dev = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../python");
    dev.canonicalize().unwrap_or(dev)
}

/// Prints a line; a closed pipe (`sj call ... | head`) ends the program quietly.
macro_rules! say {
    ($($t:tt)*) => {{
        use std::io::Write;
        if let Err(e) = writeln!(std::io::stdout(), $($t)*) {
            if e.kind() == std::io::ErrorKind::BrokenPipe {
                std::process::exit(0);
            }
            return Err(e.into());
        }
    }};
}

fn main() -> Result<()> {
    // One sj may use at most a third of the Mac's memory: past that it stops instead of pushing the Mac into swap.
    song::guard::watch(0.33);
    // Renders here start warm from the piece files on disk, so small memory caches are enough.
    if std::env::var_os("SJ_FULL_CACHES").is_none() {
        song::track_render::lean();
        kit::player::lean();
    }
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut session_dir: Option<PathBuf> = None;
    let mut who: Option<String> = std::env::var("SJ_AS").ok();
    let mut as_json = false;
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--session" && i + 1 < args.len() {
            session_dir = Some(PathBuf::from(args.remove(i + 1)));
            args.remove(i);
        } else if args[i] == "--as" && i + 1 < args.len() {
            who = Some(args.remove(i + 1));
            args.remove(i);
        } else if args[i] == "--json" {
            as_json = true;
            args.remove(i);
        } else {
            i += 1;
        }
    }
    let cmd = args.first().map(String::as_str).unwrap_or("help");
    match cmd {
        "mcp" => {
            // A running server asks this before switching to a newly installed SuperJam.
            if args.get(1).is_some_and(|a| a == "--probe") {
                println!("{}", sj::handoff::PROBE_ANSWER);
                return Ok(());
            }
            let mut ctx = Ctx::new(Session::open(session_dir)?);
            sj::mcp::serve(&mut ctx, who)
        }
        "call" => {
            let Some(tool) = args.get(1) else { bail!("which tool? `sj tools` lists them") };
            let a: Value = match args.get(2) {
                Some(s) => serde_json::from_str(s).map_err(|e| anyhow::anyhow!("the arguments are not JSON: {e}"))?,
                None => json!({}),
            };
            let mut ctx = Ctx::new(Session::open(session_dir)?);
            let out = sj::tools::call(&mut ctx, tool, &a, who);
            let stamp = now_ms();
            let mut saved = Vec::new();
            for (n, (caption, png)) in out.pictures.iter().enumerate() {
                let p = ctx.session.renders_dir().join(format!("{tool}-{stamp}-{n}.png"));
                std::fs::write(&p, png)?;
                saved.push((caption.clone(), p));
            }
            if as_json {
                let pictures: Vec<Value> = saved.iter().map(|(c, p)| json!({ "caption": c, "path": p })).collect();
                say!("{}", json!({ "ok": !out.is_error, "text": out.text, "data": out.data, "pictures": pictures }));
            } else {
                say!("{}", out.text);
                for (caption, p) in &saved {
                    say!("[picture] {caption}: {}", p.display());
                }
            }
            sj::convert::wait_for_background();
            if out.is_error {
                std::process::exit(1);
            }
            Ok(())
        }
        "tools" => {
            // `sj tools NAME...` shows only those tools (a word matches any tool whose name holds it).
            let want: Vec<String> = args[1..].iter().map(|a| a.to_lowercase()).collect();
            let defs: Vec<_> = sj::tools::defs().into_iter().filter(|d| want.is_empty() || want.iter().any(|w| d.name == *w || d.name.contains(w.as_str()))).collect();
            if defs.is_empty() {
                let names: Vec<String> = sj::tools::defs().into_iter().map(|d| d.name.to_string()).collect();
                say!("No tool matches {}. The tools: {}", want.join(" "), names.join(", "));
            }
            for d in defs {
                say!("{}\n    {}\n    {}\n", d.name, d.description, d.schema["properties"]);
            }
            Ok(())
        }
        "guide" => {
            match args.get(1) {
                Some(t) => say!("{}", sj::guide::topic(t).unwrap_or_else(|| format!("No such section. Sections: {}", sj::guide::topics().iter().map(|(t, _)| t.as_str()).collect::<Vec<_>>().join(", ")))),
                None => say!("{}", sj::guide::GUIDE),
            }
            Ok(())
        }
        "path" => {
            say!("{}", Session::open(session_dir)?.dir.display());
            Ok(())
        }
        "package" => {
            say!("{}", package_dir().display());
            Ok(())
        }
        "library" => {
            say!("{}", sj::library_tools::cli(&args[1..])?);
            Ok(())
        }
        "run" => {
            // A song script: the `superjam` package on PYTHONPATH, this program as SJ_BIN, the session as SJ_SESSION.
            let mut rest: Vec<String> = args[1..].to_vec();
            let mut python = std::env::var("SJ_PYTHON").unwrap_or_else(|_| "python3".into());
            if let Some(i) = rest.iter().position(|a| a == "--python") {
                if i + 1 >= rest.len() {
                    bail!("--python needs a program, e.g. --python ~/.venvs/music/bin/python");
                }
                python = rest.remove(i + 1);
                rest.remove(i);
            }
            // --dry: a test run. The script reads the song and every change is checked, but nothing is saved.
            let dry = match rest.iter().position(|a| a == "--dry") {
                Some(i) => {
                    rest.remove(i);
                    true
                }
                None => std::env::var("SJ_DRY").map(|v| v == "1").unwrap_or(false),
            };
            if rest.is_empty() {
                bail!("which script? `sj run song.py` (it starts with `import superjam as sj`)");
            }
            let session = Session::open(session_dir)?;
            let pkg = package_dir();
            let path = match std::env::var("PYTHONPATH") {
                Ok(p) if !p.is_empty() => format!("{}:{p}", pkg.display()),
                _ => pkg.display().to_string(),
            };
            let mut cmd = std::process::Command::new(&python);
            cmd.args(&rest)
                .env("PYTHONPATH", path)
                .env("SJ_SESSION", &session.dir)
                .env("SJ_BIN", std::env::current_exe()?)
                .env("SJ_DRY", if dry { "1" } else { "0" });
            if dry {
                eprintln!("(test run: the song is read and every change is checked, but nothing is saved)");
            }
            if let Some(w) = &who {
                cmd.env("SJ_AS", w);
            }
            drop(session);
            let status = cmd.status().map_err(|e| anyhow::anyhow!("could not start {python}: {e}"))?;
            std::process::exit(status.code().unwrap_or(1));
        }
        "check" => {
            // What SuperJam needs on this computer, one line each, with what to do when something is missing.
            let data = render::sources::data_dir();
            let faust = pedal::faust::faust_dir();
            let node = std::process::Command::new(pedal::faust::node()).arg("--version").output().ok().filter(|o| o.status.success()).map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string());
            let kit = data.join("kits/naked-drums/Wilkinson Audio/Naked Drums");
            let grooves = render::sources::groove_dir();
            let rows: Vec<(&str, bool, String, &str)> = vec![
                ("Node (runs the Faust compiler)", node.is_some(), node.clone().unwrap_or_default(), "install Node 20 or newer"),
                ("Faust compiler", faust.join("node_modules/@grame/faustwasm").exists(), faust.display().to_string(), "run `npm install` in tools/faust"),
                ("Faust libraries", faust.join("libs/stdfaust.lib").exists(), faust.join("libs").display().to_string(), "run `node compile.mjs libs libs` in tools/faust"),
                ("Drum kit (Naked Drums)", kit.join("Multi").exists(), kit.display().to_string(), "download github.com/sfzinstruments/WilkinsonAudio.NakedDrums and unpack it there"),
                ("Drum grooves", grooves.join("info.csv").exists(), grooves.display().to_string(), "unpack the Groove MIDI Dataset (the `groove` folder with info.csv) there"),
                ("Bass samples (Growlybass)", data.join("instruments/growlybass").exists(), data.join("instruments/growlybass").display().to_string(), "clone github.com/sfzinstruments/karoryfer.growlybass there; without it the bass is a synth"),
            ];
            let mut missing = 0;
            for (name, ok, at, fix) in &rows {
                if *ok {
                    say!("ok       {name}: {at}");
                } else {
                    missing += 1;
                    say!("MISSING  {name}: expected at {at}\n         To fix: {fix}.");
                }
            }
            let sess = Session::open(session_dir)?;
            match sj::session::current() {
                Some(p) => say!("ok       Open project: {} ({})", sj::session::project_name(&p), p.display()),
                None => say!("note     No project has been opened yet. The window makes one called \"First jam\" the first time it starts. Until then tools work in {}", sess.dir.display()),
            }
            if missing == 0 {
                say!("Everything SuperJam needs is here.");
                Ok(())
            } else {
                std::process::exit(1);
            }
        }
        _ => {
            say!("{HELP}");
            Ok(())
        }
    }
}
