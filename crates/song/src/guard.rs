//! Keeps SuperJam from running the Mac out of memory. Several `sj` renders running at once once took 12-30 GB
//! together on a 16 GB Mac and caused a kernel panic, so:
//! - [`heavy`]: only one whole-song render runs at a time on this machine. A second one, in any process, waits
//!   for the first and says so on stderr. The lock is a file lock, so it goes away by itself when a process dies.
//!   Nested calls on the same thread pass straight through. `SJ_NO_RENDER_LOCK` turns it off (tests).
//! - [`watch`]: a process that grows past its share of the Mac's memory stops with a clear message instead of
//!   pushing the Mac into swap. `SJ_MAX_MEM_GB` sets the limit in GB.

use std::cell::Cell;
use std::fs::{File, OpenOptions, TryLockError};
use std::path::PathBuf;
use std::time::Duration;

thread_local! {
    static DEPTH: Cell<u32> = const { Cell::new(0) };
}

/// Held while a whole-song render runs; the next render on this machine starts once it is dropped.
pub struct Heavy {
    _file: Option<File>,
}

impl Drop for Heavy {
    fn drop(&mut self) {
        DEPTH.with(|d| d.set(d.get().saturating_sub(1)));
    }
}

fn lock_path() -> PathBuf {
    crate::cache::root().join("render.lock")
}

/// Waits until no other whole-song render runs on this machine, then holds the turn until the result is dropped.
/// `what` says who holds it, for the message another process prints while it waits.
pub fn heavy(what: &str) -> Heavy {
    let nested = DEPTH.with(|d| {
        let n = d.get();
        d.set(n + 1);
        n > 0
    });
    if nested || std::env::var_os("SJ_NO_RENDER_LOCK").is_some() {
        return Heavy { _file: None };
    }
    let path = lock_path();
    if let Some(p) = path.parent() {
        let _ = std::fs::create_dir_all(p);
    }
    let Ok(file) = OpenOptions::new().create(true).truncate(false).read(true).write(true).open(&path) else {
        return Heavy { _file: None };
    };
    let who_path = path.with_extension("who");
    match file.try_lock() {
        Ok(()) => {}
        Err(TryLockError::WouldBlock) => {
            let who = std::fs::read_to_string(&who_path).unwrap_or_default();
            let who = who.trim();
            eprintln!(
                "SuperJam: another render is running on this Mac{}; this one starts when it is done (one at a time, so the Mac does not run out of memory).",
                if who.is_empty() { String::new() } else { format!(" ({who})") }
            );
            if file.lock().is_err() {
                return Heavy { _file: None };
            }
        }
        Err(TryLockError::Error(_)) => return Heavy { _file: None },
    }
    let _ = std::fs::write(&who_path, format!("process {}, {what}", std::process::id()));
    Heavy { _file: Some(file) }
}

/// This process's memory as macOS counts it (the "Memory" column of Activity Monitor), in bytes.
pub fn footprint() -> u64 {
    #[cfg(target_os = "macos")]
    unsafe {
        let mut info: libc::rusage_info_v2 = std::mem::zeroed();
        let ok = libc::proc_pid_rusage(libc::getpid(), libc::RUSAGE_INFO_V2, &mut info as *mut _ as *mut libc::rusage_info_t);
        if ok == 0 {
            return info.ri_phys_footprint;
        }
    }
    0
}

/// The Mac's memory in bytes (0 when unknown).
pub fn physical() -> u64 {
    #[cfg(target_os = "macos")]
    unsafe {
        let mut v: u64 = 0;
        let mut len = std::mem::size_of::<u64>();
        let name = c"hw.memsize";
        if libc::sysctlbyname(name.as_ptr(), &mut v as *mut u64 as *mut libc::c_void, &mut len, std::ptr::null_mut(), 0) == 0 {
            return v;
        }
    }
    0
}

/// The most memory one process may use: `share` of the Mac's memory, or `SJ_MAX_MEM_GB`.
pub fn limit(share: f64) -> u64 {
    if let Some(gb) = std::env::var("SJ_MAX_MEM_GB").ok().and_then(|v| v.parse::<f64>().ok()) {
        return (gb * (1u64 << 30) as f64) as u64;
    }
    match physical() {
        0 => 6 << 30,
        p => (p as f64 * share) as u64,
    }
}

/// Starts a watcher that stops this process, with a message on stderr, once it uses more than `share` of the
/// Mac's memory. For `sj`; the window does not use it (stopping it would lose the person's place).
pub fn watch(share: f64) {
    let max = limit(share);
    if max == 0 {
        return;
    }
    let _ = std::thread::Builder::new().name("memory-guard".into()).spawn(move || loop {
        std::thread::sleep(Duration::from_millis(150));
        let used = footprint();
        if used > max {
            eprintln!(
                "SuperJam stopped: it was using {:.1} GB of memory, over its limit of {:.1} GB, so it quit before the Mac ran out. Nothing was saved from the unfinished call. If this keeps happening, tell the person: it is a SuperJam bug. (SJ_MAX_MEM_GB sets the limit.)",
                used as f64 / (1u64 << 30) as f64,
                max as f64 / (1u64 << 30) as f64
            );
            std::process::exit(75);
        }
    });
}
