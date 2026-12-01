//! Reinstalling SuperJam while an agent works: the MCP server swaps itself for the new program.
//!
//! The installer swaps the whole SuperJam.app in one step, so a running `sj mcp` keeps its old
//! program and never sees a half-copied app. Between two requests (never during one) the server
//! notices that the program at its path is a different file, asks the new one whether it can take
//! over, and if so `exec`s it: same process, same pipes, so the agent's connection stays up. The
//! request that was just read is handed to the new program, which answers it first.

use serde_json::{Value, json};
use std::io::{BufReader, Read};
use std::path::PathBuf;

/// What `sj mcp --probe` prints when this program can take over a running server.
pub const PROBE_ANSWER: &str = "superjam-mcp handoff 1";
const ENV: &str = "SJ_MCP_HANDOFF";

/// Standard input with a buffer the server can see into: a swap only happens when nothing
/// after the current request has been read yet, so no message is lost.
#[cfg(unix)]
pub struct Input(std::mem::ManuallyDrop<std::fs::File>);

#[cfg(unix)]
impl Read for Input {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        (&*self.0).read(buf)
    }
}

#[cfg(unix)]
pub fn input() -> BufReader<Input> {
    use std::os::fd::FromRawFd;
    // Standard input stays open for the life of the process; ManuallyDrop never closes it.
    BufReader::with_capacity(1 << 16, Input(std::mem::ManuallyDrop::new(unsafe { std::fs::File::from_raw_fd(0) })))
}

#[cfg(not(unix))]
pub fn input() -> BufReader<std::io::Stdin> {
    BufReader::with_capacity(1 << 16, std::io::stdin())
}

/// What the earlier program passed on.
pub struct Taken {
    /// The request it read but did not answer.
    pub pending: String,
    /// Its tool list, to tell whether the agent's copy is out of date.
    pub tools: String,
}

/// Reads and removes what the earlier program left, when this one was started by a swap.
pub fn take() -> Option<Taken> {
    let file = std::env::var_os(ENV)?;
    let text = std::fs::read_to_string(&file).ok();
    let _ = std::fs::remove_file(&file);
    let v: Value = serde_json::from_str(&text?).ok()?;
    Some(Taken { pending: v["pending"].as_str()?.to_string(), tools: v["tools"].as_str().unwrap_or("").to_string() })
}

pub struct Watch {
    exe: PathBuf,
    id: (u64, u64),
    tried: Option<(u64, u64)>,
}

#[cfg(unix)]
fn file_id(path: &std::path::Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    let m = std::fs::metadata(path).ok()?;
    Some((m.dev(), m.ino()))
}

impl Watch {
    /// Notes which file this program was started from.
    #[cfg(unix)]
    pub fn new() -> Option<Self> {
        // On a Mac this is the path the program was started by, so after a reinstall it names the new file.
        let exe = std::env::current_exe().ok()?;
        let id = file_id(&exe)?;
        Some(Self { exe, id, tried: None })
    }

    #[cfg(not(unix))]
    pub fn new() -> Option<Self> {
        None
    }

    /// When a new program sits at this program's path and says it can take over, hands it the
    /// pending request and becomes it. Returns only when there is nothing to swap to or the swap
    /// failed; the old program then answers as before.
    #[cfg(unix)]
    pub fn swap_if_new(&mut self, pending: &str, tools: &str) {
        use std::os::unix::process::CommandExt;
        let Some(id) = file_id(&self.exe) else { return };
        if id == self.id || self.tried == Some(id) {
            return;
        }
        // One try per new file: a program that cannot take over is not asked again on every call.
        self.tried = Some(id);
        if !probe(&self.exe) {
            return;
        }
        let file = std::env::temp_dir().join(format!("sj-mcp-handoff-{}-{}.json", std::process::id(), crate::session::now_ms()));
        if std::fs::write(&file, json!({"pending": pending, "tools": tools}).to_string()).is_err() {
            return;
        }
        let err = std::process::Command::new(&self.exe).args(std::env::args_os().skip(1)).env(ENV, &file).exec();
        let _ = std::fs::remove_file(&file);
        eprintln!("sj mcp: could not switch to the new SuperJam ({err}); carrying on with this one");
    }

    #[cfg(not(unix))]
    pub fn swap_if_new(&mut self, _pending: &str, _tools: &str) {}
}

/// Asks the new program, with a time limit, whether it can take over a running server.
#[cfg(unix)]
fn probe(exe: &std::path::Path) -> bool {
    use std::process::{Command, Stdio};
    let Ok(mut child) = Command::new(exe).args(["mcp", "--probe"]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() else {
        return false;
    };
    let start = std::time::Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => {
                let mut out = String::new();
                if let Some(mut o) = child.stdout.take() {
                    let _ = o.read_to_string(&mut out);
                }
                return status.success() && out.trim() == PROBE_ANSWER;
            }
            Ok(None) if start.elapsed() < std::time::Duration::from_secs(10) => std::thread::sleep(std::time::Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}
