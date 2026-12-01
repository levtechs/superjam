//! Opening a project from Finder: double-clicking a `.sj` project, dropping one on the Dock icon, or
//! `open "My song.sj"`. The Mac sends these as an "open documents" event, not as arguments. winit's app
//! delegate does not take that event, so the Mac answered "SuperJam cannot open files in the SuperJam
//! Project format". `install` gives the delegate `application:openURLs:` as the app finishes launching
//! (before the Mac sends the event of a cold launch), and the folders wait here until the window opens them.

use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

static PENDING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());
static WAKE: OnceLock<egui::Context> = OnceLock::new();

/// The project folders Finder asked to open since the last call, oldest first.
pub fn take() -> Vec<PathBuf> {
    std::mem::take(&mut *PENDING.lock().unwrap_or_else(|e| e.into_inner()))
}

/// Lets an open request that comes while the window is idle wake it.
pub fn set_waker(ctx: &egui::Context) {
    let _ = WAKE.set(ctx.clone());
}

fn queue(dirs: Vec<PathBuf>) {
    if dirs.is_empty() {
        return;
    }
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).extend(dirs);
    if let Some(ctx) = WAKE.get() {
        ctx.request_repaint();
    }
}

/// Call once on the main thread, before the window's event loop starts.
pub fn install() {
    #[cfg(target_os = "macos")]
    mac::install();
}

#[cfg(target_os = "macos")]
mod mac {
    use block2::RcBlock;
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use objc2::{msg_send, sel};
    use objc2_foundation::{NSArray, NSNotification, NSNotificationCenter, NSString, NSURL};
    use std::path::PathBuf;
    use std::ptr::NonNull;

    pub fn install() {
        let block = RcBlock::new(|_: NonNull<NSNotification>| add_open_method());
        let name = NSString::from_str("NSApplicationWillFinishLaunchingNotification");
        // SAFETY: called on the main thread before the app runs; the block only touches the main thread.
        let observer = unsafe { NSNotificationCenter::defaultCenter().addObserverForName_object_queue_usingBlock(Some(&name), None, None, &block) };
        // The observer lives as long as the app.
        std::mem::forget(observer);
    }

    /// Adds `application:openURLs:` to the class of whatever delegate the app has (winit's).
    fn add_open_method() {
        let Some(app_class) = AnyClass::get(c"NSApplication") else { return };
        // SAFETY: plain Objective-C messages on the main thread; class_addMethod leaves an existing method alone.
        unsafe {
            let app: *mut AnyObject = msg_send![app_class, sharedApplication];
            let Some(app) = app.as_ref() else { return };
            let delegate: *mut AnyObject = msg_send![app, delegate];
            let Some(delegate) = delegate.as_ref() else { return };
            let class = delegate.class() as *const AnyClass as *mut AnyClass;
            let f: unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject, *mut NSArray<NSURL>) = open_urls;
            let imp: Imp = std::mem::transmute(f);
            objc2::ffi::class_addMethod(class, sel!(application:openURLs:), imp, c"v@:@@".as_ptr());
        }
    }

    unsafe extern "C-unwind" fn open_urls(_this: *mut AnyObject, _sel: Sel, _app: *mut AnyObject, urls: *mut NSArray<NSURL>) {
        // SAFETY: the Mac passes an NSArray of NSURLs (or nil).
        let Some(urls) = (unsafe { urls.as_ref() }) else { return };
        let dirs = urls.iter().filter_map(|u| u.path()).map(|p| PathBuf::from(p.to_string())).filter(|p| p.is_dir()).collect();
        super::queue(dirs);
    }
}
