use std::path::PathBuf;

fn main() {
    let mut opts = superjam_app::Options { session: None, audio: true, input_wav: None, home: true };
    let mut args = std::env::args().skip(1);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--session" => opts.session = args.next().map(PathBuf::from),
            "--no-audio" => opts.audio = false,
            "--help" | "-h" => {
                println!("superjam [PROJECT.sj] [--session DIR] [--no-audio]\n\n  PROJECT.sj     a project folder to open\n  --session DIR  the session folder to open (the same one `sj mcp --session DIR` uses)\n  --no-audio     do not open the sound card; everything else works");
                return;
            }
            // The Mac adds an argument of its own when an app is opened from Finder.
            other if other.starts_with("-psn") => {}
            // A project folder (`My song.sj`): open it, and let the agent follow.
            other if !other.starts_with('-') && std::path::Path::new(other).is_dir() => {
                let dir = std::path::absolute(other).unwrap_or_else(|_| PathBuf::from(other));
                opts.home = false;
                if let Err(e) = sj::session::set_current(&dir) {
                    eprintln!("superjam: could not note {} as the open project: {e:#}", dir.display());
                    opts.session = Some(dir);
                }
            }
            other => {
                eprintln!("unknown option '{other}'; try --help");
                std::process::exit(2);
            }
        }
    }
    if let Err(e) = superjam_app::run(opts) {
        eprintln!("superjam: {e:#}");
        std::process::exit(1);
    }
}
