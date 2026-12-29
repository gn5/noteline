//! The tracker on macOS: an NSView subclass created at runtime through the Objective-C runtime (no
//! crates) that draws the software-rendered screen with CoreGraphics and gets every key as an
//! NSEvent the moment it happens (OS key repeat included), redrawing right away. The VST3 plugin
//! puts it in the host's window; the standalone app opens its own window around it (`run_app`).
//!
//! Whoever owns the `App` implements `Host`: the plugin locks its shared state, the standalone app
//! its mutex (the MIDI thread shares it).

#![allow(non_upper_case_globals)]

mod gamepad;

use std::ffi::{c_char, c_void};
use std::cell::RefCell;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Instant;
use noteline_core::{guard, view, App, Canvas, Key, Mods};

// ----- Objective-C runtime / CoreGraphics -----

pub type Id = *mut c_void;
pub type Sel = *const c_void;
#[cfg(target_arch = "aarch64")]
pub type Bool = bool;
#[cfg(not(target_arch = "aarch64"))]
pub type Bool = i8;
#[cfg(target_arch = "aarch64")]
pub const YES: Bool = true;
#[cfg(not(target_arch = "aarch64"))]
pub const YES: Bool = 1;
#[cfg(target_arch = "aarch64")]
pub const NO: Bool = false;
#[cfg(not(target_arch = "aarch64"))]
pub const NO: Bool = 0;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Pt { pub x: f64, pub y: f64 }
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct CGRect { pub x: f64, pub y: f64, pub w: f64, pub h: f64 }

#[link(name = "objc")]
extern "C" {
    fn objc_getClass(name: *const c_char) -> Id;
    fn sel_registerName(name: *const c_char) -> Sel;
    fn objc_allocateClassPair(superclass: Id, name: *const c_char, extra: usize) -> Id;
    fn objc_registerClassPair(cls: Id);
    fn class_addMethod(cls: Id, sel: Sel, imp: *const c_void, types: *const c_char) -> Bool;
    fn class_addIvar(cls: Id, name: *const c_char, size: usize, align: u8, types: *const c_char) -> Bool;
    fn class_getInstanceVariable(cls: Id, name: *const c_char) -> *const c_void;
    fn ivar_getOffset(ivar: *const c_void) -> isize;
    fn object_getClass(obj: Id) -> Id;
    pub fn objc_msgSend();
    #[cfg(target_arch = "x86_64")]
    fn objc_msgSend_stret();
}
#[link(name = "AppKit", kind = "framework")]
extern "C" {}
#[link(name = "CoreGraphics", kind = "framework")]
extern "C" {
    fn CGColorSpaceCreateDeviceRGB() -> *const c_void;
    fn CGEventSourceKeyState(state: i32, key: u16) -> bool;
    fn CGDataProviderCreateWithData(info: *mut c_void, data: *const c_void, size: usize, release: Option<extern "C" fn(*mut c_void, *const c_void, usize)>) -> *const c_void;
    fn CGColorSpaceRetain(s: *const c_void) -> *const c_void;
    fn CGImageCreate(w: usize, h: usize, bpc: usize, bpp: usize, row: usize, space: *const c_void, info: u32,
                     provider: *const c_void, decode: *const f64, interpolate: bool, intent: i32) -> *const c_void;
    fn CGContextDrawImage(ctx: *mut c_void, rect: CGRect, image: *const c_void);
    fn CGContextSetInterpolationQuality(ctx: *mut c_void, q: i32);
    fn CGContextSetRGBFillColor(ctx: *mut c_void, r: f64, g: f64, b: f64, a: f64);
    fn CGContextFillRect(ctx: *mut c_void, rect: CGRect);
    fn CGImageRelease(i: *const c_void);
    fn CGDataProviderRelease(p: *const c_void);
    fn CGColorSpaceRelease(s: *const c_void);
}
const kCGImageAlphaNoneSkipFirst: u32 = 6;
const kCGBitmapByteOrder32Little: u32 = 2 << 12;
pub const NSShift: u64 = 1 << 17;
pub const NSAlt: u64 = 1 << 19;
pub const NSCommand: u64 = 1 << 20;

pub fn sel(name: &[u8]) -> Sel { unsafe { sel_registerName(name.as_ptr() as *const c_char) } }
pub fn class(name: &[u8]) -> Id { unsafe { objc_getClass(name.as_ptr() as *const c_char) } }

/// objc_msgSend called with the right signature: `msg!(ret; obj, b"sel:\0", arg => Type, ...)`.
#[macro_export]
macro_rules! msg {
    ($ret:ty; $obj:expr, $sel:expr $(, $a:expr => $t:ty)*) => {{
        let f: unsafe extern "C" fn($crate::Id, $crate::Sel $(, $t)*) -> $ret =
            std::mem::transmute($crate::objc_msgSend as *const std::ffi::c_void);
        f($obj, $crate::sel($sel) $(, $a)*)
    }};
}

pub fn nsstring(s: &str) -> Id {
    let c = std::ffi::CString::new(s).unwrap_or_default();
    unsafe { msg![Id; class(b"NSString\0"), b"stringWithUTF8String:\0", c.as_ptr() => *const c_char] }
}

/// A view's bounds (a struct return: objc_msgSend_stret on Intel).
///
/// # Safety
/// `v` must be an NSView.
pub unsafe fn bounds(v: Id) -> CGRect {
    #[cfg(target_arch = "x86_64")]
    {
        let f: unsafe extern "C" fn(*mut CGRect, Id, Sel) = std::mem::transmute(objc_msgSend_stret as *const c_void);
        let mut r = CGRect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };
        f(&mut r, v, sel(b"bounds\0"));
        r
    }
    #[cfg(not(target_arch = "x86_64"))]
    { msg![CGRect; v, b"bounds\0"] }
}

// ----- who owns the App -----

pub trait Host: 'static {
    /// Run `f` on the app with the current time (lock whatever the app lives in).
    fn with_app(&self, f: &mut dyn FnMut(&mut App, f64));
    /// The Cmd+key shortcuts the tracker takes before the menus (other Cmd keys go to the app / host).
    fn ours_with_cmd(&self, k: Key) -> bool { matches!(k, Key::Z | Key::C | Key::V | Key::Y) }
    /// Called after every key down and up (the standalone app autosaves here).
    fn after_key(&self) {}
    /// Called by the 60 fps timer, drawn or not (the standalone app watches a plugin's window here).
    fn tick(&self) {}
    /// Whether this shell may quit itself (the standalone app: both controller sticks pressed in). A plugin never does.
    fn can_quit(&self) -> bool { false }
}

struct Ctx {
    host: Box<dyn Host>,
    canvas: Canvas,
    /// The buffers frames go out in (see `Pool`).
    pool: Pool,
    /// The view has received a real key event: keys a plugin host forwards are then ignored.
    native_keys: bool,
    /// Keys currently down (to tell repeats, and to release everything when focus goes).
    down: Vec<Key>,
    /// NOTELINE_TRACE=1: print slow frames and how long a key took to reach the screen.
    trace: bool,
    key_at: Option<Instant>,
    /// when the last frame was drawn (the timer draws only when the app says the screen moves)
    drawn_at: Instant,
    /// NOTELINE_TRACE: frames and drawing time since `stats_at` (printed every 2 s)
    stats: (u32, f64, f64, f64),
    stats_at: Instant,
    /// when the timer last looked for new game controllers
    pad_poll_at: Instant,
    /// the window was hidden at the last tick: what it shows is drawn afresh when it is back
    hidden: bool,
}

impl Ctx {
    fn key_down(&mut self, k: Key, m: Mods, repeat: bool) {
        // macOS sends no key-up for Cmd+key: those never count as held (or Cmd+Z twice would be a "repeat")
        let repeat = repeat || (!m.cmd && self.down.contains(&k));
        if !m.cmd && !self.down.contains(&k) { self.down.push(k); }
        self.host.with_app(&mut |a, now| a.key_down(k, m, repeat, now));
        self.host.after_key();
        if self.key_at.is_none() { self.key_at = Some(Instant::now()); }
    }
    fn key_up(&mut self, k: Key) {
        self.down.retain(|d| *d != k);
        self.host.with_app(&mut |a, now| a.key_up_at(k, now));
        self.host.after_key();
    }
    fn release_all(&mut self) {
        let keys: Vec<Key> = std::mem::take(&mut self.down);
        self.host.with_app(&mut |a, now| { a.came_up(now); a.release_keys(&keys); a.pad_release_all(); });
    }
}

/// macOS virtual key codes (physical positions).
pub fn mac_key(code: u16) -> Option<Key> {
    Some(match code {
        0x7E => Key::Up, 0x7D => Key::Down, 0x7B => Key::Left, 0x7C => Key::Right,
        0x07 => Key::X, 0x06 => Key::Z, 0x08 => Key::C, 0x01 => Key::S, 0x2D => Key::N, 0x11 => Key::T,
        0x0B => Key::B, 0x00 => Key::A, 0x28 => Key::K, 0x22 => Key::I, 0x1F => Key::O, 0x05 => Key::G, 0x23 => Key::P, 0x02 => Key::D, 0x25 => Key::L, 0x03 => Key::F, 0x04 => Key::H, 0x2E => Key::M, 0x26 => Key::J, 0x30 => Key::Tab,
        0x09 => Key::V, 0x0C => Key::Q, 0x0D => Key::W, 0x0E => Key::E, 0x0F => Key::R, 0x10 => Key::Y, 0x20 => Key::U,
        0x2C | 0x4B => Key::Slash, 0x29 => Key::Semicolon, 0x2B => Key::Comma, 0x2F | 0x41 => Key::Period, 0x1B | 0x4E => Key::Minus, 0x18 | 0x45 => Key::Plus,
        0x31 => Key::Space, 0x24 | 0x4C => Key::Enter, 0x35 => Key::Escape, 0x33 | 0x75 => Key::Backspace,
        0x1D | 0x52 => Key::Digit(0), 0x12 | 0x53 => Key::Digit(1), 0x13 | 0x54 => Key::Digit(2),
        0x14 | 0x55 => Key::Digit(3), 0x15 | 0x56 => Key::Digit(4), 0x17 | 0x57 => Key::Digit(5),
        0x16 | 0x58 => Key::Digit(6), 0x1A | 0x59 => Key::Digit(7), 0x1C | 0x5B => Key::Digit(8),
        0x19 | 0x5C => Key::Digit(9),
        _ => return None,
    })
}

// ----- the NSView subclass -----

const IVAR: &[u8] = b"trackerCtx\0";

/// The view's state (null once its `NotelineView` is gone).
unsafe fn ctx_ptr(this: Id) -> *mut Ctx {
    let ivar = class_getInstanceVariable(object_getClass(this), IVAR.as_ptr() as *const c_char);
    if ivar.is_null() { return std::ptr::null_mut(); }
    *((this as *mut u8).offset(ivar_getOffset(ivar)) as *mut *mut Ctx)
}

thread_local! {
    /// The views whose state a handler is using now (further up the stack), and whether every key is to go up when
    /// it is done (the keyboard went elsewhere meanwhile). AppKit calls handlers on the main thread only.
    static BUSY: RefCell<Vec<(usize, bool)>> = const { RefCell::new(Vec::new()) };
}

/// What a handler that comes in while another of the same view runs does: nothing, or let every key go once that
/// one is done (so no key stays held).
#[derive(PartialEq)]
pub(crate) enum Nested { Skip, ReleaseAfter }

/// Runs `f` on a view's state. Never twice at once: macOS calls handlers from inside others (a plugin window opened
/// in `tick` takes the keyboard, and `resignFirstResponder` comes in the middle), and a second `&mut` would be
/// undefined. Never a panic into AppKit (`guard`): the view goes on with the next event.
pub(crate) unsafe fn with_ctx<R>(p: *mut Ctx, nested: Nested, f: impl FnOnce(&mut Ctx) -> R) -> Option<R> {
    if p.is_null() { return None; }
    let key = p as usize;
    let inside = BUSY.with(|b| {
        let mut b = b.borrow_mut();
        match b.iter_mut().find(|e| e.0 == key) {
            Some(e) => { if nested == Nested::ReleaseAfter { e.1 = true; } true }
            None => { b.push((key, false)); false }
        }
    });
    if inside { return None; }
    let r = guard(None, || Some(f(&mut *p)));
    let owed = BUSY.with(|b| {
        let mut b = b.borrow_mut();
        let i = b.iter().position(|e| e.0 == key);
        i.is_some_and(|i| b.remove(i).1)
    });
    if owed { guard((), || (*p).release_all()); }
    r
}

/// The buffers frames go to CoreGraphics in. An image owns its pixels until CoreGraphics lets it go (`frame_done`
/// puts them back here): a frame it still holds is never drawn over or freed, and nothing is copied. Two buffers
/// take turns (a third while CoreGraphics holds one longer).
#[derive(Clone, Default)]
struct Pool(Arc<Mutex<Vec<Vec<u32>>>>);
impl Pool {
    /// The canvas's pixels out, a buffer of the same size in (from the pool, else a new one).
    fn swap(&self, canvas: &mut Vec<u32>) -> Vec<u32> {
        let len = canvas.len();
        let spare = { let mut p = self.0.lock().unwrap_or_else(|e| e.into_inner()); p.retain(|b| b.len() == len); p.pop() };
        std::mem::replace(canvas, spare.unwrap_or_else(|| vec![0; len]))
    }
}
struct Frame { buf: Vec<u32>, pool: Pool }
/// CoreGraphics is done with a frame (on any thread): its buffer goes back to the pool.
extern "C" fn frame_done(info: *mut c_void, _data: *const c_void, _size: usize) {
    if info.is_null() { return; }
    let Frame { buf, pool } = *unsafe { Box::from_raw(info as *mut Frame) };
    let mut p = pool.0.lock().unwrap_or_else(|e| e.into_inner());
    if p.len() < 3 { p.push(buf); }
}
unsafe fn set_ctx(this: Id, ctx: *mut Ctx) {
    let ivar = class_getInstanceVariable(object_getClass(this), IVAR.as_ptr() as *const c_char);
    if ivar.is_null() { return; }
    *((this as *mut u8).offset(ivar_getOffset(ivar)) as *mut *mut Ctx) = ctx;
}

extern "C" fn draw_rect(this: Id, _cmd: Sel, _dirty: CGRect) {
    unsafe { with_ctx(ctx_ptr(this), Nested::Skip, |ctx| draw_frame(this, ctx)); }
}

unsafe fn draw_frame(this: Id, ctx: &mut Ctx) {
    {
        let t0 = Instant::now();
        ctx.drawn_at = t0;
        // draw at the screen's own pixels: the 1280x720 screen fitted into the view, times the display's
        // backing scale (2 on Retina; 3 for a 1920x1080-looking 4K screen in full screen), so it stays sharp
        let b = bounds(this);
        let win = msg![Id; this, b"window\0"];
        let bs = if win.is_null() { 2.0 } else { msg![f64; win, b"backingScaleFactor\0"] };
        let fit = (b.w / view::W as f64).min(b.h / view::H as f64);
        let want = ((fit * bs) as f32).clamp(0.5, 6.0);
        if (ctx.canvas.scale - want).abs() > 1e-4 { ctx.canvas = Canvas::new(view::W, view::H, want); }
        // with the app locked only the drawing calls are kept (a fraction of a ms); the pixels come after
        // letting it go, so the audio thread never waits for them
        let canvas = &mut ctx.canvas;
        canvas.record();
        ctx.host.with_app(&mut |a, now| view::draw(canvas, a, now));
        let t_locked = t0.elapsed();
        canvas.replay();
        let t_draw = t0.elapsed();
        let gc = msg![Id; class(b"NSGraphicsContext\0"), b"currentContext\0"];
        if gc.is_null() { return; }
        let cg = msg![*mut c_void; gc, b"CGContext\0"];
        if cg.is_null() { return; }
        let (w, h) = (ctx.canvas.w, ctx.canvas.h);
        // the canvas's own pixels, not a copy, in the window's colour space, so nothing is converted on the way (a
        // full-screen frame was 33 MB copied and colour-matched); the image owns them (`Pool`), the canvas draws the
        // next frame into the other buffer (every frame starts by clearing it)
        let pixels = ctx.pool.swap(&mut ctx.canvas.buf);
        let bg = pixels.first().copied().unwrap_or(0);
        let frame = Box::into_raw(Box::new(Frame { buf: pixels, pool: ctx.pool.clone() }));
        let provider = CGDataProviderCreateWithData(frame as *mut c_void, (*frame).buf.as_ptr() as *const c_void, (*frame).buf.len() * 4, Some(frame_done));
        if provider.is_null() { frame_done(frame as *mut c_void, std::ptr::null(), 0); return; }
        let ws = if win.is_null() { std::ptr::null_mut() } else { msg![Id; win, b"colorSpace\0"] };
        let wcg = if ws.is_null() { std::ptr::null() } else { msg![*const c_void; ws, b"CGColorSpace\0"] };
        let space = if wcg.is_null() { CGColorSpaceCreateDeviceRGB() } else { CGColorSpaceRetain(wcg) };
        let image = CGImageCreate(w, h, 8, 32, w * 4, space, kCGImageAlphaNoneSkipFirst | kCGBitmapByteOrder32Little,
                                  provider, std::ptr::null(), false, 0);
        if !image.is_null() {
            // one canvas pixel per screen pixel, centred; around it the screen's own background (paper too)
            let (dw, dh) = (w as f64 / bs, h as f64 / bs);
            CGContextSetInterpolationQuality(cg, 1);
            let ch = |s: u32| ((bg >> s) & 255) as f64 / 255.0;
            CGContextSetRGBFillColor(cg, ch(16), ch(8), ch(0), 1.0);
            CGContextFillRect(cg, CGRect { x: 0.0, y: 0.0, w: b.w, h: b.h });
            CGContextDrawImage(cg, CGRect { x: ((b.w - dw) / 2.0 * bs).round() / bs, y: ((b.h - dh) / 2.0 * bs).round() / bs, w: dw, h: dh }, image);
            CGImageRelease(image);
        }
        CGColorSpaceRelease(space);
        CGDataProviderRelease(provider);
        if ctx.trace {
            let total = t0.elapsed();
            ctx.stats.0 += 1; ctx.stats.1 += t_draw.as_secs_f64(); ctx.stats.2 += total.as_secs_f64(); ctx.stats.3 = ctx.stats.3.max(t_locked.as_secs_f64());
            let span = ctx.stats_at.elapsed().as_secs_f64();
            if span >= 2.0 {
                let (n, d, t, l) = ctx.stats;
                eprintln!("{:.0} frames/s · screen {:.2} ms · frame {:.2} ms · app locked at most {:.2} ms · canvas {}x{}", n as f64 / span, d * 1e3 / n.max(1) as f64, t * 1e3 / n.max(1) as f64, l * 1e3, ctx.canvas.w, ctx.canvas.h);
                ctx.stats = (0, 0.0, 0.0, 0.0); ctx.stats_at = Instant::now();
            }
            if let Some(k) = ctx.key_at.take() {
                eprintln!("key → drawn {:.1} ms (screen {:.1} ms, frame {:.1} ms)", k.elapsed().as_secs_f64() * 1e3, t_draw.as_secs_f64() * 1e3, total.as_secs_f64() * 1e3);
            } else if total.as_secs_f64() > 0.008 {
                eprintln!("slow frame {:.1} ms (screen {:.1} ms)", total.as_secs_f64() * 1e3, t_draw.as_secs_f64() * 1e3);
            }
        } else { ctx.key_at = None; }
    }
}

extern "C" fn yes(_this: Id, _cmd: Sel) -> Bool { YES }

unsafe fn focus(this: Id) {
    let win = msg![Id; this, b"window\0"];
    if !win.is_null() { msg![Bool; win, b"makeFirstResponder:\0", this => Id]; }
}
extern "C" fn mouse_down(this: Id, _cmd: Sel, _ev: Id) { unsafe { focus(this) } }
extern "C" fn did_move_to_window(this: Id, _cmd: Sel) { unsafe { focus(this) } }
/// The 60 fps timer: a frame only when something on screen moves (playback, fades, meters); a still
/// screen costs nothing. Keys draw at once on their own.
extern "C" fn tick(this: Id, _cmd: Sel, _timer: Id) {
    unsafe { with_ctx(ctx_ptr(this), Nested::Skip, |ctx| tick_frame(this, ctx)); }
}
unsafe fn tick_frame(this: Id, ctx: &mut Ctx) {
    {
        ctx.host.tick();
        // game controllers: new ones get a handler (twice a second), a held D-pad repeats
        if ctx.pad_poll_at.elapsed().as_secs_f64() > 0.5 { ctx.pad_poll_at = Instant::now(); gamepad::poll(); }
        let mut rep = false;
        ctx.host.with_app(&mut |a, now| rep = a.pad_tick(now));
        if rep { ctx.host.after_key(); msg![(); this, b"setNeedsDisplay:\0", YES => Bool]; }
        // hidden (another Space, minimised, covered): nothing to draw for
        let win = msg![Id; this, b"window\0"];
        if !win.is_null() && msg![u64; win, b"occlusionState\0"] & 2 == 0 { ctx.hidden = true; return; }
        if std::mem::take(&mut ctx.hidden) { msg![(); this, b"setNeedsDisplay:\0", YES => Bool]; }
        let since = ctx.drawn_at.elapsed().as_secs_f64();
        let mut due = false;
        ctx.host.with_app(&mut |a, now| due = a.frame_due(now, since));
        if due { msg![(); this, b"setNeedsDisplay:\0", YES => Bool]; }
    }
}

unsafe fn pass_on(this: Id, ev: Id, which: &[u8]) {
    let next = msg![Id; this, b"nextResponder\0"];
    if !next.is_null() { msg![(); next, which, ev => Id]; }
}

/// Handles a key-down NSEvent if it is one of ours; returns whether it was.
unsafe fn handle_key_down(this: Id, ev: Id) -> bool {
    let flags = msg![u64; ev, b"modifierFlags\0"];
    let code = msg![u16; ev, b"keyCode\0"];
    let Some(k) = mac_key(code) else { return false };
    let cmd = flags & NSCommand != 0;
    let repeat = msg![Bool; ev, b"isARepeat\0"] == YES;
    let ours = with_ctx(ctx_ptr(this), Nested::Skip, |ctx| {
        if cmd && !ctx.host.ours_with_cmd(k) { return false; }
        ctx.native_keys = true;
        ctx.key_down(k, Mods { shift: flags & NSShift != 0, alt: flags & NSAlt != 0, cmd }, repeat);
        true
    }) == Some(true);
    if ours {
        // no mouse in this app: the pointer hides while you type (it comes back when the mouse moves)
        msg![(); class(b"NSCursor\0"), b"setHiddenUntilMouseMoves:\0", YES => Bool];
        msg![(); this, b"setNeedsDisplay:\0", YES => Bool];
    }
    ours
}

extern "C" fn key_down(this: Id, _cmd: Sel, ev: Id) {
    unsafe { if !handle_key_down(this, ev) { pass_on(this, ev, b"keyDown:\0"); } }
}

/// Cmd+key goes to the window's views before the menus: take ours (undo/redo, copy, paste, …)
/// while we have the keyboard, so the menus' own don't fire instead.
extern "C" fn perform_key_equivalent(this: Id, _cmd: Sel, ev: Id) -> Bool {
    unsafe {
        let win = msg![Id; this, b"window\0"];
        if win.is_null() || msg![Id; win, b"firstResponder\0"] != this { return NO; }
        if msg![u64; ev, b"type\0"] != 10 { return NO; } // key down only
        if handle_key_down(this, ev) { YES } else { NO }
    }
}
extern "C" fn key_up(this: Id, _cmd: Sel, ev: Id) {
    unsafe {
        let code = msg![u16; ev, b"keyCode\0"];
        let p = ctx_ptr(this);
        match mac_key(code) {
            Some(k) if !p.is_null() => {
                // (inside another handler: every key goes up when that one is done, so none stays held)
                with_ctx(p, Nested::ReleaseAfter, |ctx| { ctx.native_keys = true; ctx.key_up(k); });
                msg![(); this, b"setNeedsDisplay:\0", YES => Bool];
            }
            _ => pass_on(this, ev, b"keyUp:\0"),
        }
    }
}
/// The window loses the keyboard (Cmd+Tab, a click on another window): macOS sends its key-ups elsewhere from here on, and the
/// view stays first responder, so `resignFirstResponder` never comes. Every key and button goes up.
extern "C" fn resign_key_window(this: Id, _cmd: Sel) {
    unsafe {
        with_ctx(ctx_ptr(this), Nested::ReleaseAfter, |ctx| { ctx.release_all(); ctx.host.after_key(); });
        msg![(); this, b"setNeedsDisplay:\0", YES => Bool];
    }
}
/// Cmd came up: a key let go while it was down sent no key-up, so the ones no longer down on the keyboard go up now.
extern "C" fn flags_changed(this: Id, _cmd: Sel, ev: Id) {
    unsafe {
        if msg![u64; ev, b"modifierFlags\0"] & NSCommand == 0 {
            with_ctx(ctx_ptr(this), Nested::Skip, |ctx| {
                if !ctx.native_keys { return; }
                let gone: Vec<Key> = ctx.down.iter().copied().filter(|k| !(0..128u16).any(|c| mac_key(c) == Some(*k) && CGEventSourceKeyState(0, c))).collect();
                for k in gone { ctx.key_up(k); }
            });
            msg![(); this, b"setNeedsDisplay:\0", YES => Bool];
        }
        pass_on(this, ev, b"flagsChanged:\0");
    }
}
extern "C" fn resign_first_responder(this: Id, _cmd: Sel) -> Bool {
    unsafe { with_ctx(ctx_ptr(this), Nested::ReleaseAfter, |ctx| ctx.release_all()); }
    YES
}

fn view_class() -> Id {
    static CLASS: OnceLock<usize> = OnceLock::new();
    *CLASS.get_or_init(|| unsafe {
        // unique per loaded binary, so two different builds can be loaded side by side
        let name = format!("NotelineView_{:x}\0", view_class as *const () as usize);
        let existing = objc_getClass(name.as_ptr() as *const c_char);
        if !existing.is_null() { return existing as usize; }
        let cls = objc_allocateClassPair(class(b"NSView\0"), name.as_ptr() as *const c_char, 0);
        class_addIvar(cls, IVAR.as_ptr() as *const c_char, 8, 3, c"^v".as_ptr());
        let add = |s: &[u8], f: *const c_void, t: &[u8]| { class_addMethod(cls, sel(s), f, t.as_ptr() as *const c_char); };
        add(b"drawRect:\0", draw_rect as *const c_void, b"v@:{CGRect={CGPoint=dd}{CGSize=dd}}\0");
        add(b"isOpaque\0", yes as *const c_void, b"c@:\0");
        add(b"acceptsFirstResponder\0", yes as *const c_void, b"c@:\0");
        add(b"acceptsFirstMouse:\0", yes as *const c_void, b"c@:@\0");
        add(b"resignFirstResponder\0", resign_first_responder as *const c_void, b"c@:\0");
        add(b"resignKeyWindow\0", resign_key_window as *const c_void, b"v@:\0");
        add(b"flagsChanged:\0", flags_changed as *const c_void, b"v@:@\0");
        add(b"mouseDown:\0", mouse_down as *const c_void, b"v@:@\0");
        add(b"viewDidMoveToWindow\0", did_move_to_window as *const c_void, b"v@:\0");
        add(b"keyDown:\0", key_down as *const c_void, b"v@:@\0");
        add(b"performKeyEquivalent:\0", perform_key_equivalent as *const c_void, b"c@:@\0");
        add(b"keyUp:\0", key_up as *const c_void, b"v@:@\0");
        add(b"trackerTick:\0", tick as *const c_void, b"v@:@\0");
        objc_registerClassPair(cls);
        cls as usize
    }) as Id
}

/// The view, its 60 fps timer (playback moves without keys), and what it draws. Dropping it takes
/// it out of its window.
pub struct NotelineView { pub ns: Id, timer: Id, ctx: *mut Ctx }

impl NotelineView {
    /// # Safety
    /// Main thread only (AppKit).
    pub unsafe fn new(host: Box<dyn Host>, w: f64, h: f64) -> Option<NotelineView> {
        let trace = std::env::var_os("NOTELINE_TRACE").is_some();
        let ctx = Box::into_raw(Box::new(Ctx { host, canvas: Canvas::new(view::W, view::H, 2.0), pool: Pool::default(), native_keys: false, down: vec![], trace, key_at: None, drawn_at: Instant::now(), stats: (0, 0.0, 0.0, 0.0), stats_at: Instant::now(), pad_poll_at: Instant::now(), hidden: false }));
        let ns = msg![Id; msg![Id; view_class(), b"alloc\0"], b"initWithFrame:\0", CGRect { x: 0.0, y: 0.0, w, h } => CGRect];
        if ns.is_null() { drop(Box::from_raw(ctx)); return None; }
        set_ctx(ns, ctx);
        gamepad::add_view(ns);
        gamepad::poll();
        msg![(); ns, b"setAutoresizingMask:\0", 18u64 => u64]; // follow the parent: width + height sizable
        // a timer in the common modes keeps drawing during window resizes and menus too
        let timer = msg![Id; class(b"NSTimer\0"), b"timerWithTimeInterval:target:selector:userInfo:repeats:\0",
                         1.0 / 60.0 => f64, ns => Id, sel(b"trackerTick:\0") => Sel, std::ptr::null_mut::<c_void>() => Id, YES => Bool];
        let rl = msg![Id; class(b"NSRunLoop\0"), b"currentRunLoop\0"];
        msg![(); rl, b"addTimer:forMode:\0", timer => Id, nsstring("kCFRunLoopCommonModes") => Id];
        Some(NotelineView { ns, timer, ctx })
    }
    /// # Safety
    /// Main thread only.
    pub unsafe fn focus(&self) { focus(self.ns) }
    /// # Safety
    /// Main thread only.
    pub unsafe fn set_size(&self, w: f64, h: f64) {
        msg![(); self.ns, b"setFrame:\0", CGRect { x: 0.0, y: 0.0, w, h } => CGRect];
        msg![(); self.ns, b"setNeedsDisplay:\0", YES => Bool];
    }
    /// The view gets keys itself (so a host's forwarded ones are doubles).
    pub fn native_keys(&self) -> bool { unsafe { with_ctx(self.ctx, Nested::Skip, |c| c.native_keys) }.unwrap_or(false) }
    /// Keys forwarded by a plugin host.
    pub fn key_down(&self, k: Key, m: Mods, repeat: bool) {
        unsafe { with_ctx(self.ctx, Nested::Skip, |c| c.key_down(k, m, repeat)); msg![(); self.ns, b"setNeedsDisplay:\0", YES => Bool]; }
    }
    pub fn key_up(&self, k: Key) { unsafe { with_ctx(self.ctx, Nested::ReleaseAfter, |c| c.key_up(k)); } }
    pub fn release_all(&self) { unsafe { with_ctx(self.ctx, Nested::ReleaseAfter, |c| c.release_all()); } }
}

impl Drop for NotelineView {
    fn drop(&mut self) {
        unsafe {
            msg![(); self.timer, b"invalidate\0"];
            set_ctx(self.ns, std::ptr::null_mut());
            gamepad::remove_view(self.ns);
            msg![(); self.ns, b"removeFromSuperview\0"];
            msg![(); self.ns, b"release\0"];
            let mut ctx = Box::from_raw(self.ctx);
            guard((), || ctx.release_all());                   // keys and pad buttons: none stays held in the app
        }
    }
}

// ----- the standalone app: a window around the view -----

static ON_QUIT: Mutex<Option<Box<dyn FnOnce() + Send>>> = Mutex::new(None);

extern "C" fn should_quit_after_last_window(_this: Id, _cmd: Sel, _app: Id) -> Bool { YES }
extern "C" fn will_terminate(_this: Id, _cmd: Sel, _n: Id) {
    if let Some(f) = ON_QUIT.lock().ok().and_then(|mut q| q.take()) { f(); }
}

/// Open a window with the tracker in it and run until it is closed (or Cmd+Q); `on_quit` runs then.
/// Main thread only. Returns only if the app could not start.
pub fn run_app(host: Box<dyn Host>, title: &str, on_quit: Box<dyn FnOnce() + Send>) -> Result<(), String> {
    unsafe {
        *ON_QUIT.lock().unwrap() = Some(on_quit);
        let app = msg![Id; class(b"NSApplication\0"), b"sharedApplication\0"];
        msg![Bool; app, b"setActivationPolicy:\0", 0i64 => i64]; // a normal app: Dock icon, menu bar
        // the running app's Dock tile, handed over by the app itself: macOS 26 showed a blank placeholder there for a bundle
        // run-mac.sh had just made (Spotlight and Finder had the icon). The squircle drawn by the icon example, margins included.
        let bundle = msg![Id; class(b"NSBundle\0"), b"mainBundle\0"];
        let path = msg![Id; bundle, b"pathForResource:ofType:\0", nsstring("NotelineDock") => Id, nsstring("png") => Id];
        if !path.is_null() {
            let img = msg![Id; msg![Id; class(b"NSImage\0"), b"alloc\0"], b"initWithContentsOfFile:\0", path => Id];
            if !img.is_null() { msg![(); app, b"setApplicationIconImage:\0", img => Id]; }
        }

        // the delegate: quit when the window closes, clean up on quit
        let dcls = objc_allocateClassPair(class(b"NSObject\0"), c"NotelineAppDelegate".as_ptr(), 0);
        class_addMethod(dcls, sel(b"applicationShouldTerminateAfterLastWindowClosed:\0"), should_quit_after_last_window as *const c_void, c"c@:@".as_ptr());
        class_addMethod(dcls, sel(b"applicationWillTerminate:\0"), will_terminate as *const c_void, c"v@:@".as_ptr());
        objc_registerClassPair(dcls);
        let delegate = msg![Id; msg![Id; dcls, b"alloc\0"], b"init\0"];
        msg![(); app, b"setDelegate:\0", delegate => Id];

        // menu bar: the app menu with Quit (Cmd+Q)
        let menubar = msg![Id; msg![Id; class(b"NSMenu\0"), b"alloc\0"], b"init\0"];
        let app_item = msg![Id; msg![Id; class(b"NSMenuItem\0"), b"alloc\0"], b"init\0"];
        msg![(); menubar, b"addItem:\0", app_item => Id];
        let app_menu = msg![Id; msg![Id; class(b"NSMenu\0"), b"alloc\0"], b"init\0"];
        let quit = msg![Id; msg![Id; class(b"NSMenuItem\0"), b"alloc\0"], b"initWithTitle:action:keyEquivalent:\0",
                        nsstring("Quit Noteline") => Id, sel(b"terminate:\0") => Sel, nsstring("q") => Id];
        msg![(); app_menu, b"addItem:\0", quit => Id];
        msg![(); app_item, b"setSubmenu:\0", app_menu => Id];
        // View: Enter Full Screen (Ctrl+Cmd+F; the green button does the same), a real full screen of its own
        let view_item = msg![Id; msg![Id; class(b"NSMenuItem\0"), b"alloc\0"], b"init\0"];
        msg![(); menubar, b"addItem:\0", view_item => Id];
        let view_menu = msg![Id; msg![Id; class(b"NSMenu\0"), b"alloc\0"], b"initWithTitle:\0", nsstring("View") => Id];
        let fs = msg![Id; msg![Id; class(b"NSMenuItem\0"), b"alloc\0"], b"initWithTitle:action:keyEquivalent:\0",
                      nsstring("Enter Full Screen") => Id, sel(b"toggleFullScreen:\0") => Sel, nsstring("f") => Id];
        let ctrl_cmd: u64 = (1 << 18) | (1 << 20);
        msg![(); fs, b"setKeyEquivalentModifierMask:\0", ctrl_cmd => u64];
        msg![(); view_menu, b"addItem:\0", fs => Id];
        msg![(); view_item, b"setSubmenu:\0", view_menu => Id];
        msg![(); app, b"setMainMenu:\0", menubar => Id];

        let (w, h) = (view::W as f64, view::H as f64);
        // titled | closable | miniaturizable | resizable; buffered
        let win = msg![Id; msg![Id; class(b"NSWindow\0"), b"alloc\0"], b"initWithContentRect:styleMask:backing:defer:\0",
                       CGRect { x: 0.0, y: 0.0, w, h } => CGRect, 15u64 => u64, 2u64 => u64, NO => Bool];
        if win.is_null() { return Err("could not open a window".into()); }
        msg![(); win, b"setTitle:\0", nsstring(title) => Id];
        msg![(); win, b"setContentMinSize:\0", Pt { x: w / 2.0, y: h / 2.0 } => Pt];
        msg![(); win, b"setReleasedWhenClosed:\0", NO => Bool];
        let full_screen_primary: u64 = 1 << 7;   // full screen in a space of its own
        msg![(); win, b"setCollectionBehavior:\0", full_screen_primary => u64];
        let Some(v) = NotelineView::new(host, w, h) else { return Err("could not create the view".into()) };
        msg![(); win, b"setContentView:\0", v.ns => Id];
        msg![(); win, b"center\0"];
        msg![(); win, b"makeKeyAndOrderFront:\0", std::ptr::null_mut::<c_void>() => Id];
        v.focus();
        msg![(); app, b"activateIgnoringOtherApps:\0", YES => Bool];
        // start full screen (the green button or Ctrl+Cmd+F leaves it); NOTELINE_WINDOWED=1 starts in a window
        if std::env::var_os("NOTELINE_WINDOWED").is_none() { msg![(); win, b"toggleFullScreen:\0", std::ptr::null_mut::<c_void>() => Id]; }
        std::mem::forget(v); // lives as long as the app
        msg![(); app, b"run\0"];
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn mac_key_codes_are_physical_positions() {
        assert_eq!(mac_key(0x07), Some(Key::X));
        assert_eq!(mac_key(0x7E), Some(Key::Up));
        assert_eq!(mac_key(0x0C), Some(Key::Q));
        assert_eq!(mac_key(0x30), Some(Key::Tab));
        assert_eq!((mac_key(0x22), mac_key(0x1F), mac_key(0x00)), (Some(Key::I), Some(Key::O), Some(Key::A)));
        assert_eq!((mac_key(0x28), mac_key(0x26)), (Some(Key::K), Some(Key::J)));

    }
}
