//! How an agent presses Play in the person's window.
//!
//! Two small files in the project folder carry it. An agent's `transport`
//! tool writes a request to `transport.json`; the open window watches that
//! file and does what it says. The window keeps `window.json` up to date
//! about itself, so a tool can tell whether the window is open, what it is
//! playing and where the playhead is. Neither file is part of the project's
//! saved state: a request only means something while a window is open.

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

/// What an agent asks the window to do.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Request {
    /// Goes up by one with each request, so the window does each one once.
    pub seq: u64,
    /// Start or stop.
    #[serde(default)]
    pub play: Option<bool>,
    /// Jump to this many seconds from the start of what plays.
    #[serde(default)]
    pub at_s: Option<f64>,
    /// Jump to this bar of what plays. 1 is the first bar.
    #[serde(default)]
    pub bar: Option<f64>,
    /// What Play plays: "song" for the whole song, "loop" for the looped part.
    #[serde(default)]
    pub what: Option<String>,
    #[serde(default)]
    pub by: String,
    /// When it was asked, in milliseconds since 1970. Old requests are ignored.
    #[serde(default)]
    pub t_ms: u64,
}

/// What the window says about itself.
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Window {
    /// When this was written, in milliseconds since 1970.
    #[serde(default)]
    pub t_ms: u64,
    #[serde(default)]
    pub playing: bool,
    /// "practice loop", "song", or the id of the looped part.
    #[serde(default)]
    pub what: String,
    /// The playhead, in seconds from the start of what plays.
    #[serde(default)]
    pub pos_s: f64,
    #[serde(default)]
    pub len_s: f64,
    /// The playhead as a bar. 1.0 is the start of the first bar.
    #[serde(default)]
    pub bar: f64,
    #[serde(default)]
    pub bars: f64,
    /// The person has Listen on, so they may be playing.
    #[serde(default)]
    pub listening: bool,
    /// The newest request the window has carried out.
    #[serde(default)]
    pub seq_done: u64,
    /// The whole song is being prepared and will start by itself.
    #[serde(default)]
    pub getting_ready: bool,
}

/// A window that has not written for this long counts as closed.
pub const STALE_MS: u64 = 3000;

pub fn now_ms() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

pub fn request_path(dir: &Path) -> PathBuf {
    dir.join("transport.json")
}

pub fn window_path(dir: &Path) -> PathBuf {
    dir.join("window.json")
}

fn read<T: for<'a> Deserialize<'a>>(path: &Path) -> Option<T> {
    serde_json::from_slice(&std::fs::read(path).ok()?).ok()
}

/// Writes through a temporary file, so a reader never sees half a file.
fn write<T: Serialize>(path: &Path, v: &T) -> std::io::Result<()> {
    let tmp = path.with_extension(format!("tmp-{}", std::process::id()));
    std::fs::write(&tmp, serde_json::to_vec(v).map_err(std::io::Error::other)?)?;
    std::fs::rename(&tmp, path)
}

pub fn read_request(dir: &Path) -> Option<Request> {
    read(&request_path(dir))
}

pub fn write_request(dir: &Path, r: &Request) -> std::io::Result<()> {
    write(&request_path(dir), r)
}

/// The window's last word about itself, however old.
pub fn read_window(dir: &Path) -> Option<Window> {
    read(&window_path(dir))
}

/// The window's state, when a window is open on this project right now.
pub fn window_open(dir: &Path) -> Option<Window> {
    read_window(dir).filter(|w| now_ms().saturating_sub(w.t_ms) < STALE_MS)
}

pub fn write_window(dir: &Path, w: &Window) -> std::io::Result<()> {
    write(&window_path(dir), w)
}

fn clock(s: f64) -> String {
    let s = s.max(0.0) as u64;
    format!("{}:{:02}", s / 60, s % 60)
}

/// One plain sentence about what the window is doing.
/// What the window has in front of it, in words.
pub fn what_name(w: &Window) -> String {
    match w.what.as_str() {
        "song" => "the whole song".to_string(),
        "practice loop" | "" => "the practice loop".to_string(),
        id => format!("the part \"{id}\""),
    }
}

/// True while the window has not finished opening its project: it knows nothing yet about what plays.
pub fn opening(w: &Window) -> bool {
    w.what.is_empty() && w.len_s <= 0.0
}

pub fn describe(w: &Window) -> String {
    if opening(w) {
        return "The window is still opening this project. Ask again in a moment.".to_string();
    }
    let what = what_name(w);
    let mut s = if w.getting_ready {
        format!("The window is getting {what} ready and starts it by itself in a few seconds.")
    } else {
        let place = if w.bars >= 1.0 {
            format!("bar {} of {} ({} of {})", ((w.bar + 0.01).floor() as i64).clamp(1, w.bars.ceil() as i64), w.bars.round() as i64, clock(w.pos_s), clock(w.len_s))
        } else {
            format!("{} of {}", clock(w.pos_s), clock(w.len_s))
        };
        if w.playing { format!("The window is playing {what}, now at {place}.") } else { format!("The window is stopped on {what}, at {place}.") }
    };
    if w.listening {
        s.push_str(" The person has Listen on, so they may be playing along.");
    }
    s
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_request_and_the_windows_answer_survive_the_files() {
        let dir = std::env::temp_dir().join(format!("sj-transport-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(read_request(&dir).is_none());
        assert!(window_open(&dir).is_none());
        let r = Request { seq: 3, play: Some(true), bar: Some(5.0), by: "agent".into(), t_ms: now_ms(), ..Default::default() };
        write_request(&dir, &r).unwrap();
        assert_eq!(read_request(&dir), Some(r));
        let mut w = Window { t_ms: now_ms(), playing: true, what: "verse".into(), pos_s: 4.0, len_s: 16.0, bar: 3.0, bars: 8.0, seq_done: 3, ..Default::default() };
        write_window(&dir, &w).unwrap();
        assert_eq!(window_open(&dir), Some(w.clone()));
        assert_eq!(describe(&w), "The window is playing the part \"verse\", now at bar 3 of 8 (0:04 of 0:16).");
        // An old file means the window has gone.
        w.t_ms = now_ms() - STALE_MS - 1;
        write_window(&dir, &w).unwrap();
        assert!(window_open(&dir).is_none());
        assert!(read_window(&dir).is_some());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
