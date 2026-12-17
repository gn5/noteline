//! Game controllers (an Xbox pad over Bluetooth) through Apple's GameController framework, by hand: no crates.
//! Each connected extended gamepad gets a value-changed handler (an Objective-C block made here); it reads all the
//! buttons, and each one that went down or up goes to the tracker view that has the keyboard (else the newest) as
//! `App::pad_down` / `pad_up` — at once, like a key, so no tap goes missing. The left stick steps through the song, the right one's flicks mute / solo, the sticks pressed in undo / paste.
//! The 60 fps timer looks for newly connected controllers (`poll`).

use crate::{class, ctx_ptr, msg, with_ctx, Bool, Id, Nested, YES};
use std::cell::RefCell;
use std::ffi::c_void;
use noteline_core::pad::Button;

#[link(name = "GameController", kind = "framework")]
extern "C" {}
extern "C" {
    static _NSConcreteGlobalBlock: [usize; 0];
}

/// An Objective-C block literal with no captures (a "global" block): its isa, flags, its function, its size.
#[repr(C)]
struct Block { isa: *const c_void, flags: i32, reserved: i32, invoke: unsafe extern "C" fn(*mut Block, Id, Id), desc: *const BlockDesc }
#[repr(C)]
struct BlockDesc { reserved: usize, size: usize }
const BLOCK_IS_GLOBAL: i32 = 1 << 28;

thread_local! {
    /// The tracker views (NSView), newest last.
    static VIEWS: RefCell<Vec<Id>> = const { RefCell::new(vec![]) };
    /// The controllers with our handler (retained), and the buttons each one had down.
    static PADS: RefCell<Vec<(Id, u32)>> = const { RefCell::new(vec![]) };
    static HANDLER: RefCell<usize> = const { RefCell::new(0) };
}

pub(crate) fn add_view(v: Id) { VIEWS.with(|vs| vs.borrow_mut().push(v)); }
pub(crate) fn remove_view(v: Id) { VIEWS.with(|vs| vs.borrow_mut().retain(|x| *x != v)); }

fn handler() -> *mut Block {
    HANDLER.with(|h| {
        let mut h = h.borrow_mut();
        if *h == 0 {
            let desc = Box::leak(Box::new(BlockDesc { reserved: 0, size: std::mem::size_of::<Block>() }));
            let b = Box::leak(Box::new(Block {
                isa: unsafe { _NSConcreteGlobalBlock.as_ptr() as *const c_void }, flags: BLOCK_IS_GLOBAL, reserved: 0,
                invoke: changed, desc,
            }));
            *h = b as *mut Block as usize;
        }
        *h as *mut Block
    })
}

/// New controllers get the handler; gone ones are let go. Main thread (the view's timer).
pub(crate) fn poll() {
    unsafe {
        let list = msg![Id; class(b"GCController\0"), b"controllers\0"];
        if list.is_null() { return; }
        let n = msg![usize; list, b"count\0"];
        let now: Vec<Id> = (0..n).map(|i| msg![Id; list, b"objectAtIndex:\0", i => usize]).collect();
        PADS.with(|p| {
            let mut pads = p.borrow_mut();
            // gone: everything it held is let go
            pads.retain(|(c, held)| {
                if now.contains(c) { return true; }
                for (i, b) in Button::ALL.iter().enumerate() { if held & (1 << i) != 0 { deliver(*b, false); } }
                msg![(); *c, b"release\0"];
                false
            });
            for c in now {
                if pads.iter().any(|(x, _)| *x == c) { continue; }
                let g = msg![Id; c, b"extendedGamepad\0"];
                if g.is_null() { continue; }
                msg![Id; c, b"retain\0"];
                msg![(); g, b"setValueChangedHandler:\0", handler() as Id => Id];
                if std::env::var_os("NOTELINE_TRACE").is_some() { eprintln!("game controller connected"); }
                pads.push((c, 0));
            }
        });
    }
}

unsafe fn pressed(button: Id) -> bool { !button.is_null() && msg![Bool; button, b"isPressed\0"] == YES }
unsafe fn el(obj: Id, name: &[u8]) -> Id { if obj.is_null() { obj } else { msg![Id; obj, name] } }
/// An element only some pads have: asked for only if this one answers to it.
unsafe fn opt(obj: Id, name: &[u8]) -> Id {
    if obj.is_null() || msg![Bool; obj, b"respondsToSelector:\0", crate::sel(name) => crate::Sel] != YES { return std::ptr::null_mut(); }
    msg![Id; obj, name]
}
unsafe fn axis(stick: Id, name: &[u8]) -> f32 { let a = el(stick, name); if a.is_null() { 0.0 } else { msg![f32; a, b"value\0"] } }

/// The buttons down now, as bits in `Button::ALL` order; a stick counts as pushed past half way the way it leans
/// most (and stays so until it comes back under a third, so it does not chatter).
unsafe fn state(g: Id, before: u32) -> u32 {
    let dpad = el(g, b"dpad\0");
    let stick = el(g, b"leftThumbstick\0");
    let (sx, sy) = (axis(stick, b"xAxis\0"), axis(stick, b"yAxis\0"));
    let right = el(g, b"rightThumbstick\0");
    let (rx, ry) = (axis(right, b"xAxis\0"), axis(right, b"yAxis\0"));
    let held = |b: Button| before & (1 << Button::ALL.iter().position(|x| *x == b).unwrap()) != 0;
    let st = |v: f32, b: Button| v > 0.5 || (held(b) && v > 0.33);
    let downs = [
        pressed(el(dpad, b"up\0")),
        pressed(el(dpad, b"down\0")),
        pressed(el(dpad, b"left\0")),
        pressed(el(dpad, b"right\0")),
        pressed(el(g, b"buttonA\0")), pressed(el(g, b"buttonB\0")), pressed(el(g, b"buttonX\0")), pressed(el(g, b"buttonY\0")),
        pressed(el(g, b"leftShoulder\0")), pressed(el(g, b"rightShoulder\0")),
        pressed(el(g, b"leftTrigger\0")), pressed(el(g, b"rightTrigger\0")),
        pressed(el(g, b"buttonMenu\0")), pressed(el(g, b"buttonOptions\0")),
        // the right stick: one flick at a time, the way it leans most
        st(ry, Button::RUp) && ry.abs() >= rx.abs(), st(-ry, Button::RDown) && ry.abs() >= rx.abs(),
        st(-rx, Button::RLeft) && rx.abs() > ry.abs(), st(rx, Button::RRight) && rx.abs() > ry.abs(),
        // the left stick: the song
        st(sy, Button::LUp) && sy.abs() >= sx.abs(), st(-sy, Button::LDown) && sy.abs() >= sx.abs(),
        st(-sx, Button::LLeft) && sx.abs() > sy.abs(), st(sx, Button::LRight) && sx.abs() > sy.abs(),
        pressed(el(g, b"leftThumbstickButton\0")), pressed(el(g, b"rightThumbstickButton\0")),
        pressed(opt(g, b"buttonShare\0")),                  // Xbox pads only (GCXboxGamepad)
    ];
    downs.iter().enumerate().fold(0, |m, (i, d)| if *d { m | 1 << i } else { m })
}

/// The handler: something on the pad moved.
unsafe extern "C" fn changed(_block: *mut Block, gamepad: Id, _element: Id) {
    noteline_core::guard((), || pad_changed(gamepad));
}
unsafe fn pad_changed(gamepad: Id) {
    let c = msg![Id; gamepad, b"controller\0"];
    let Some(before) = PADS.with(|p| p.borrow().iter().find(|(x, _)| *x == c).map(|(_, h)| *h)) else { return };
    let now = state(gamepad, before);
    if now == before { return; }
    PADS.with(|p| if let Some(e) = p.borrow_mut().iter_mut().find(|(x, _)| *x == c) { e.1 = now; });
    // ups first, then downs (a quick change between two buttons stays in order)
    for down in [false, true] {
        for (i, b) in Button::ALL.iter().enumerate() {
            let bit = 1u32 << i;
            if (now & bit != 0) == down && (before & bit != 0) != down { deliver(*b, down); }
        }
    }
}

/// To the view that has the keyboard, else the newest.
fn deliver(b: Button, down: bool) {
    let target = VIEWS.with(|vs| {
        let vs = vs.borrow();
        vs.iter().rev().copied().find(|v| unsafe {
            let w = msg![Id; *v, b"window\0"];
            !w.is_null() && msg![Bool; w, b"isKeyWindow\0"] == YES
        }).or_else(|| vs.last().copied())
    });
    if std::env::var_os("NOTELINE_TRACE").is_some() { eprintln!("pad {b:?} {}", if down { "down" } else { "up" }); }
    let Some(v) = target else { return };
    unsafe {
        let done = with_ctx(ctx_ptr(v), if down { Nested::Skip } else { Nested::ReleaseAfter }, |ctx| {
            let mut quit = false;
            ctx.host.with_app(&mut |a, now| { if down { a.pad_down(b, now) } else { a.pad_up(b, now) } quit = std::mem::take(&mut a.shell.quit_asked); });
            ctx.host.after_key();
            quit && ctx.host.can_quit()
        });
        let Some(quit) = done else { return };
        if quit {                                            // both sticks pressed in: quit, as Cmd+Q does
            let app = msg![Id; class(b"NSApplication\0"), b"sharedApplication\0"];
            msg![(); app, b"terminate:\0", std::ptr::null_mut::<c_void>() as Id => Id];
            return;
        }
        msg![(); class(b"NSCursor\0"), b"setHiddenUntilMouseMoves:\0", YES => Bool];
        msg![(); v, b"setNeedsDisplay:\0", YES => Bool];
    }
}
