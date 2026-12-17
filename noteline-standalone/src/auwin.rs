//! An Audio Unit's own window: the one place the mouse is used. D tapped on the SOUNDS page opens the
//! plugin under the cursor in a floating panel (its Cocoa view, else Apple's generic sliders); D again, or
//! the panel's close button, closes it, and then everything the plugin keeps (its state, as a host saves it
//! in a project) goes into the song, so the session keeps it. The panel never takes the keyboard (it
//! becomes key only for a text field), so the tracker's keys go on working while it is open.
//!
//! Main thread only. The unit shown is never freed under the window: `au::SHOWN` parks it if its chain is
//! rebuilt meanwhile, and the window then closes without saving (the song no longer has that plugin there).

use crate::au::{self, Rack, SHOWN};
use std::cell::RefCell;
use std::ffi::c_void;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use noteline_core::App;
use noteline_mac::{bounds, class, msg, nsstring, Bool, CGRect, Id, Pt, NO, YES};

#[link(name = "CoreAudioKit", kind = "framework")]
extern "C" {}
#[link(name = "Vision", kind = "framework")]
extern "C" {}

/// `rack`: the rack's own count of chains swapped, asked every frame without its lock (the audio needs that one).
struct Win { panel: Id, ch: u8, slot: usize, au: usize, gen: u64, rack: Arc<AtomicU64> }
thread_local! { static WIN: RefCell<Option<Win>> = const { RefCell::new(None) }; }

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }

/// After a key: D asked for a window (or to close the one open).
pub fn after_key(app: &Arc<Mutex<App>>, rack: Option<Arc<Mutex<Rack>>>) {
    let Some((ch, slot)) = lock(app).shell.au_window.take() else { return };
    let was = WIN.with(|w| w.borrow().as_ref().map(|w| (w.ch, w.slot)));
    if was.is_some() { close(app, rack.as_ref(), true); }
    if was != Some((ch, slot)) { if let Some(r) = rack { open(app, &r, ch, slot); } }
}

/// Every frame: the panel closed by its button (save), or its plugin gone from the rack (don't).
pub fn tick(app: &Arc<Mutex<App>>, rack: Option<Arc<Mutex<Rack>>>) -> bool {
    let Some((panel, ch, slot, au)) = WIN.with(|w| w.borrow().as_ref().map(|w| (w.panel, w.ch, w.slot, w.au))) else { return false };
    // the rack's chains as they were when it opened (no lock): alive; else look (rarely: a chain was swapped)
    let same = WIN.with(|w| w.borrow().as_ref().is_some_and(|w| w.rack.load(Relaxed) == w.gen));
    let alive = rack.as_ref().is_some_and(|r| {
        same || lock(r).unit(ch, slot).is_some_and(|(u, _)| u as usize == au)
    });
    let visible = unsafe { msg![Bool; panel, b"isVisible\0"] } != NO;
    if alive && visible { return false; }
    close(app, rack.as_ref(), alive);
    true
}

fn open(app: &Arc<Mutex<App>>, rack: &Arc<Mutex<Rack>>, ch: u8, slot: usize) {
    // the unit, kept from being freed from here on
    let (au, gen, count) = {
        let mut shown = lock(&SHOWN);
        let r = lock(rack);
        let Some((u, _)) = r.unit(ch, slot) else { return };
        shown.0 = u as usize;
        (u, r.gen.load(Relaxed), r.gen.clone())
    };
    let name = lock(app).chain(ch).and_then(|c| c.get(slot)).map(|p| p.name.clone()).unwrap_or_default();
    unsafe {
        let Some((view, owned)) = view_of(au) else {
            lock(&SHOWN).0 = 0;
            return;
        };
        let r = bounds(view);
        let (w, h) = (r.w.max(200.0), r.h.max(100.0));
        let style: u64 = 1 | 2 | (1 << 7);   // titled, closable, non-activating: the tracker keeps the keyboard
        let panel = msg![Id; msg![Id; class(b"NSPanel\0"), b"alloc\0"], b"initWithContentRect:styleMask:backing:defer:\0",
                         CGRect { x: 0.0, y: 0.0, w, h } => CGRect, style => u64, 2u64 => u64, NO => Bool];
        if panel.is_null() { if owned { msg![(); view, b"release\0"]; } lock(&SHOWN).0 = 0; return; }
        msg![(); panel, b"setReleasedWhenClosed:\0", NO => Bool];
        msg![(); panel, b"setTitle:\0", nsstring(&match noteline_core::rig::rig_of(ch) { Some(k) => format!("{name} · {}", noteline_core::rig::KINDS[k].name), None => format!("{name} · channel {}", ch + 1) }) => Id];
        msg![(); panel, b"setFloatingPanel:\0", YES => Bool];
        msg![(); panel, b"setBecomesKeyOnlyIfNeeded:\0", YES => Bool];
        msg![(); panel, b"setHidesOnDeactivate:\0", NO => Bool];
        let behaviour: u64 = 1 | (1 << 8);   // every Space, and over a full-screen window
        msg![(); panel, b"setCollectionBehavior:\0", behaviour => u64];
        msg![(); panel, b"setContentView:\0", view => Id];
        if owned { msg![(); view, b"release\0"]; }          // the panel keeps it now
        msg![(); panel, b"center\0"];
        msg![(); panel, b"orderFrontRegardless\0"];
        WIN.with(|wn| *wn.borrow_mut() = Some(Win { panel, ch, slot, au: au as usize, gen, rack: count }));
    }
    lock(app).shell.au_open = Some((ch, slot));
}

/// The plugin's own view (its Cocoa UI), else Apple's generic one (a slider per setting); `true` when it is ours
/// to release (made by alloc / init here).
pub(crate) unsafe fn view_of(au: *mut c_void) -> Option<(Id, bool)> {
    if let Some((url, cls_name)) = au::cocoa_ui(au) {
        // the class by name (JUCE plugins make theirs at run time), else from its bundle (loaded by asking)
        let name = au::cf_string(cls_name);
        let mut cls = class(format!("{name}\0").as_bytes());
        if cls.is_null() {
            let bundle = msg![Id; class(b"NSBundle\0"), b"bundleWithURL:\0", url as Id => Id];
            if !bundle.is_null() { cls = msg![Id; bundle, b"classNamed:\0", cls_name as Id => Id]; }
        }
        au::cf_release(url);
        au::cf_release(cls_name);
        if !cls.is_null() {
            let factory = msg![Id; msg![Id; cls, b"alloc\0"], b"init\0"];
            let v = msg![Id; factory, b"uiViewForAudioUnit:withSize:\0", au => *mut c_void, Pt { x: 640.0, y: 480.0 } => Pt];
            if !factory.is_null() { msg![(); factory, b"release\0"]; }   // made here, done with (the view is autoreleased)
            if !v.is_null() { return Some((v, false)); }
            eprintln!("Audio Unit window: {name} gave no view; the generic one instead");
        } else { eprintln!("Audio Unit window: no class {name}; the generic one instead"); }
    }
    let g = class(b"AUGenericView\0");
    if g.is_null() { return None; }
    let v = msg![Id; msg![Id; g, b"alloc\0"], b"initWithAudioUnit:\0", au => *mut c_void];
    (!v.is_null()).then_some((v, true))
}

/// Close the window; with `save`, the plugin's state (and its settings as they are now) into the song first.
pub fn close(app: &Arc<Mutex<App>>, rack: Option<&Arc<Mutex<Rack>>>, save: bool) {
    let Some(w) = WIN.with(|wn| wn.borrow_mut().take()) else { return };
    let mut saved = None;
    let parked = {
        let mut shown = lock(&SHOWN);
        if save {
            if let Some(r) = rack {
                // the rack let go before the unit is asked (Pianoteq takes 4 ms to write its state): it can't go
                // meanwhile, `SHOWN` is held
                let unit = lock(r).remote(w.ch, w.slot).filter(|(u, _)| u.au as usize == w.au);
                if let Some((u, id)) = unit { saved = Some((id, unsafe { au::save_state(u.au) }, u.named_values())); }
            }
        }
        unsafe {
            msg![(); w.panel, b"close\0"];
            msg![(); w.panel, b"release\0"];
        }
        shown.0 = 0;
        std::mem::take(&mut shown.1)
    };
    let mut a = lock(app);
    let before = a.shell.au_values.get(&(w.ch, w.slot)).cloned();
    if let Some((id, state, values)) = saved {
        if let Some(p) = a.window_closed(w.ch, &id) {
            // (a preset brought over keeps its name, marked once the window changed it)
            // (some plugins save their state a little differently each time: only a setting that moved marks it)
            let moved = match (&before, &values) { (Some(b), (_, v)) => b.len() != v.len() || b.iter().zip(v).any(|(a, b)| (a - b).abs() > 1e-4 * a.abs().max(1.0)), _ => true };
            if !state.is_empty() { if moved && p.state != state && !p.called.is_empty() && !p.called.ends_with(" *") { p.called += " *"; } p.state = state; p.preset = None; }
            // settings the song sets: as the window left them (the state has them too)
            {
                let (names, vals) = &values;
                for (k, v) in p.params.iter_mut() {
                    if let Some(i) = names.iter().position(|n| n == k) { *v = vals[i]; }
                }
            }
        }
        a.shell.au_values.insert((w.ch, w.slot), values.1);
    }
    a.shell.au_open = None;
    drop(a);
    for p in parked { p.dispose(); }
}

/// A look at a plugin's own window without showing it (NOTELINE_AU=shot NOTELINE_AU_SHOT=Supermassive, a developer's
/// tool): its view drawn offscreen into a PNG at `path`, after a second of the run loop (plugins paint late).
pub(crate) unsafe fn shot(au: *mut c_void, path: &str) -> bool {
    let Some((view, owned)) = view_of(au) else { return false };
    let r = bounds(view);
    let win = msg![Id; msg![Id; class(b"NSWindow\0"), b"alloc\0"], b"initWithContentRect:styleMask:backing:defer:\0",
                   CGRect { x: -20000.0, y: -20000.0, w: r.w, h: r.h } => CGRect, 0u64 => u64, 2u64 => u64, NO => Bool];
    msg![(); win, b"setReleasedWhenClosed:\0", NO => Bool];
    msg![(); win, b"setContentView:\0", view => Id];
    if owned { msg![(); view, b"release\0"]; }
    msg![(); win, b"orderFrontRegardless\0"];
    let until = msg![Id; class(b"NSDate\0"), b"dateWithTimeIntervalSinceNow:\0", 1.5f64 => f64];
    msg![(); msg![Id; class(b"NSRunLoop\0"), b"currentRunLoop\0"], b"runUntilDate:\0", until => Id];
    msg![(); view, b"displayIfNeeded\0"];
    let b = bounds(view);
    let rep = msg![Id; view, b"bitmapImageRepForCachingDisplayInRect:\0", b => CGRect];
    if rep.is_null() { return false; }
    msg![(); view, b"cacheDisplayInRect:toBitmapImageRep:\0", b => CGRect, rep => Id];
    let props = msg![Id; class(b"NSDictionary\0"), b"dictionary\0"];
    let data = msg![Id; rep, b"representationUsingType:properties:\0", 4u64 => u64, props => Id];
    let ok = !data.is_null() && msg![Bool; data, b"writeToFile:atomically:\0", nsstring(path) => Id, YES => Bool] != NO;
    msg![(); win, b"orderOut:\0", std::ptr::null_mut::<c_void>() as Id => Id];
    ok
}

/// The text a plugin's view shows, read by Vision (each line and where it is, 0..1 from the bottom left): for
/// `NOTELINE_AU=sweep`, which learns how a plugin writes its values from its own window.
pub(crate) struct Looker { win: Id, view: Id }

impl Looker {
    pub(crate) unsafe fn new(au: *mut c_void) -> Option<Looker> {
        let (view, owned) = view_of(au)?;
        let r = bounds(view);
        let win = msg![Id; msg![Id; class(b"NSWindow\0"), b"alloc\0"], b"initWithContentRect:styleMask:backing:defer:\0",
                       CGRect { x: -20000.0, y: -20000.0, w: r.w, h: r.h } => CGRect, 0u64 => u64, 2u64 => u64, NO => Bool];
        msg![(); win, b"setReleasedWhenClosed:\0", NO => Bool];
        msg![(); win, b"setContentView:\0", view => Id];
        if owned { msg![(); view, b"release\0"]; }
        msg![(); win, b"orderFrontRegardless\0"];
        let l = Looker { win, view };
        l.wait(1.5);
        Some(l)
    }
    pub(crate) unsafe fn wait(&self, secs: f64) {
        let until = msg![Id; class(b"NSDate\0"), b"dateWithTimeIntervalSinceNow:\0", secs => f64];
        msg![(); msg![Id; class(b"NSRunLoop\0"), b"currentRunLoop\0"], b"runUntilDate:\0", until => Id];
    }
    /// What it shows now: (text, x, y, w, h), the box 0..1 from the bottom left.
    pub(crate) unsafe fn read(&self) -> Vec<(String, f32, f32, f32, f32)> {
        msg![(); self.view, b"displayIfNeeded\0"];
        let b = bounds(self.view);
        let rep = msg![Id; self.view, b"bitmapImageRepForCachingDisplayInRect:\0", b => CGRect];
        if rep.is_null() { return vec![]; }
        msg![(); self.view, b"cacheDisplayInRect:toBitmapImageRep:\0", b => CGRect, rep => Id];
        let cg = msg![Id; rep, b"CGImage\0"];
        let opts = msg![Id; class(b"NSDictionary\0"), b"dictionary\0"];
        let handler = msg![Id; msg![Id; class(b"VNImageRequestHandler\0"), b"alloc\0"], b"initWithCGImage:options:\0", cg => Id, opts => Id];
        let req = msg![Id; msg![Id; class(b"VNRecognizeTextRequest\0"), b"alloc\0"], b"init\0"];
        msg![(); req, b"setRecognitionLevel:\0", 0i64 => i64];
        msg![(); req, b"setUsesLanguageCorrection:\0", NO => Bool];
        let arr = msg![Id; class(b"NSArray\0"), b"arrayWithObject:\0", req => Id];
        msg![Bool; handler, b"performRequests:error:\0", arr => Id, std::ptr::null_mut::<c_void>() as Id => Id];
        let res = msg![Id; req, b"results\0"];
        let n = if res.is_null() { 0 } else { msg![u64; res, b"count\0"] };
        let mut out = vec![];
        for i in 0..n {
            let obs = msg![Id; res, b"objectAtIndex:\0", i => u64];
            let top = msg![Id; obs, b"topCandidates:\0", 1u64 => u64];
            if top.is_null() || msg![u64; top, b"count\0"] == 0 { continue; }
            let cand = msg![Id; top, b"objectAtIndex:\0", 0u64 => u64];
            let s = msg![*const std::ffi::c_char; msg![Id; cand, b"string\0"], b"UTF8String\0"];
            let bb = msg![CGRect; obs, b"boundingBox\0"];
            out.push((std::ffi::CStr::from_ptr(s).to_string_lossy().into_owned(), bb.x as f32, bb.y as f32, bb.w as f32, bb.h as f32));
        }
        msg![(); req, b"release\0"];
        msg![(); handler, b"release\0"];
        out
    }
}

impl Drop for Looker {
    fn drop(&mut self) { unsafe { msg![(); self.win, b"orderOut:\0", std::ptr::null_mut::<c_void>() as Id => Id]; msg![(); self.win, b"release\0"]; } }
}
