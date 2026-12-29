//! The plugin window (IPlugView) on macOS: the tracker's NSView (`noteline_mac`, shared with the
//! standalone app) put inside the host's window.
//!
//! Keys arrive two ways, depending on the host: as NSEvents when our view has keyboard focus
//! (click the plugin window once; in Renoise tick "Enable Keyboard" on the plugin window), or
//! through IPlugView::onKeyDown/onKeyUp when the host forwards them. Once our view has seen a
//! native key event, host-forwarded keys are ignored so nothing is handled twice.

use crate::vst3::*;
use crate::{lock, Shared};
use std::ffi::{c_char, c_void, CStr};
use std::sync::atomic::{AtomicU32, Ordering};
use noteline_core::{guard, view, App, Key, Mods};
use noteline_mac::{class, msg, nsstring, Bool, CGRect, Id, Pt, NotelineView, NO, YES};

struct PluginHost(Shared);
impl noteline_mac::Host for PluginHost {
    fn with_app(&self, f: &mut dyn FnMut(&mut App, f64)) {
        let mut s = lock(&self.0);
        let now = s.now();
        s.app.shell.asleep = s.asleep();
        f(&mut s.app, now);
    }
    // Cmd+Z / C / V are ours; Cmd+S stays the host's (it saves the project, which holds the song)
}

/// Keys forwarded by the host: VST3 virtual key codes, or the character.
fn host_key(ch: u16, code: i16) -> Option<Key> {
    Some(match code {
        KEY_UP => Key::Up, KEY_DOWN => Key::Down, KEY_LEFT => Key::Left, KEY_RIGHT => Key::Right,
        KEY_SPACE => Key::Space, KEY_RETURN | KEY_ENTER => Key::Enter, KEY_ESCAPE => Key::Escape, KEY_TAB => Key::Tab,
        KEY_BACK | KEY_DELETE => Key::Backspace,
        _ => match char::from_u32(ch as u32)?.to_ascii_lowercase() {
            'x' => Key::X, 'z' => Key::Z, 'c' => Key::C, 's' => Key::S, 'n' => Key::N, 't' => Key::T,
            'b' => Key::B, 'a' => Key::A, 'k' => Key::K, 'i' => Key::I, 'o' => Key::O, 'g' => Key::G, 'p' => Key::P, 'd' => Key::D, 'l' => Key::L, 'f' => Key::F, 'h' => Key::H, 'm' => Key::M, 'j' => Key::J,
            'v' => Key::V, 'q' => Key::Q, 'w' => Key::W, 'e' => Key::E, 'r' => Key::R, 'y' => Key::Y, 'u' => Key::U,
            '/' => Key::Slash, ';' => Key::Semicolon, ',' => Key::Comma, '.' => Key::Period, '-' => Key::Minus, '=' | '+' => Key::Plus, ' ' => Key::Space,
            c @ '0'..='9' => Key::Digit(c as u8 - b'0'),
            _ => return None,
        },
    })
}

// ----- IPlugView -----

#[repr(C)]
pub struct View {
    vtbl: *const IPlugViewVtbl,
    refs: AtomicU32,
    shared: Shared,
    tv: Option<NotelineView>,
    size: (i32, i32),
}

impl View {
    pub fn create(shared: Shared) -> *mut c_void {
        Box::into_raw(Box::new(View {
            vtbl: &VIEW_VTBL, refs: AtomicU32::new(1), shared,
            tv: None,
            size: (view::W as i32, view::H as i32),
        })) as *mut c_void
    }
    unsafe fn detach(&mut self) { self.tv = None; }   // dropping the view takes it out of the window
}

/// The view behind the host's pointer, for the length of one call.
unsafe fn me<'a>(this: *mut c_void) -> &'a mut View { &mut *(this as *mut View) }

unsafe extern "C" fn v_query(this: *mut c_void, iid: *const u8, obj: *mut *mut c_void) -> TResult {
    if obj.is_null() { return kInvalidArgument; }
    if iid_eq(iid, &IID_FUnknown) || iid_eq(iid, &IID_IPlugView) {
        me(this).refs.fetch_add(1, Ordering::Relaxed);
        *obj = this;
        return kResultOk;
    }
    *obj = std::ptr::null_mut();
    kNoInterface
}
unsafe extern "C" fn v_add_ref(this: *mut c_void) -> u32 { me(this).refs.fetch_add(1, Ordering::Relaxed) + 1 }
unsafe extern "C" fn v_release(this: *mut c_void) -> u32 {
    let v = this as *mut View;
    let n = (*v).refs.fetch_sub(1, Ordering::AcqRel) - 1;
    if n == 0 { guard((), || Box::from_raw(v).detach()); }     // by the raw pointer: no reference is alive then
    n
}
unsafe extern "C" fn is_platform_type_supported(_this: *mut c_void, t: *const c_char) -> TResult {
    if !t.is_null() && CStr::from_ptr(t).to_bytes() == b"NSView" { kResultTrue } else { kResultFalse }
}
unsafe extern "C" fn attached(this: *mut c_void, parent: *mut c_void, t: *const c_char) -> TResult {
    if parent.is_null() || is_platform_type_supported(this, t) != kResultTrue { return kResultFalse; }
    guard(kInternalError, || {
        let v = me(this);
        v.detach();
        let Some(tv) = NotelineView::new(Box::new(PluginHost(v.shared.clone())), v.size.0 as f64, v.size.1 as f64) else { return kResultFalse };
        msg![(); parent, b"addSubview:\0", tv.ns => Id];
        tv.focus();
        v.tv = Some(tv);
        kResultOk
    })
}
unsafe extern "C" fn removed(this: *mut c_void) -> TResult { guard(kInternalError, || { me(this).detach(); kResultOk }) }
unsafe extern "C" fn on_wheel(_this: *mut c_void, _d: f32) -> TResult { kResultFalse }
unsafe extern "C" fn on_key_down(this: *mut c_void, ch: u16, code: i16, mods: i16) -> TResult {
    guard(kResultFalse, || key_down(me(this), ch, code, mods))
}
unsafe fn key_down(v: &mut View, ch: u16, code: i16, mods: i16) -> TResult {
    let Some(tv) = v.tv.as_ref() else { return kResultFalse };
    if tv.native_keys() { return kResultFalse; }
    let Some(k) = host_key(ch, code) else { return kResultFalse };
    // Cmd+key: only undo / redo (Cmd+Y too) / copy / paste are ours; the rest (Cmd+S saves the project) stays the host's
    if mods & kCommandKey != 0 && !matches!(k, Key::Z | Key::Y | Key::C | Key::V) { return kResultFalse; }
    tv.key_down(k, Mods { shift: mods & kShiftKey != 0, alt: mods & kAlternateKey != 0, cmd: mods & kCommandKey != 0 }, false);
    kResultTrue
}
unsafe extern "C" fn on_key_up(this: *mut c_void, ch: u16, code: i16, _mods: i16) -> TResult {
    guard(kResultFalse, || {
        let Some(tv) = me(this).tv.as_ref() else { return kResultFalse };
        if tv.native_keys() { return kResultFalse; }
        let Some(k) = host_key(ch, code) else { return kResultFalse };
        tv.key_up(k);
        kResultTrue
    })
}
unsafe extern "C" fn get_size(this: *mut c_void, r: *mut ViewRect) -> TResult {
    if r.is_null() { return kInvalidArgument; }
    let (w, h) = me(this).size;
    *r = ViewRect { left: 0, top: 0, right: w, bottom: h };
    kResultOk
}
/// The window can be any size from half the screen's size up; the screen is scaled to fit it
/// (same proportions, black around it).
const MIN_W: i32 = view::W as i32 / 2;
const MIN_H: i32 = view::H as i32 / 2;
fn clamp_size(r: &ViewRect) -> (i32, i32) { ((r.right - r.left).max(MIN_W), (r.bottom - r.top).max(MIN_H)) }
unsafe extern "C" fn on_size(this: *mut c_void, r: *mut ViewRect) -> TResult {
    if r.is_null() { return kInvalidArgument; }
    let size = clamp_size(&*r);
    guard(kInternalError, || {
        let v = me(this);
        v.size = size;
        if let Some(tv) = v.tv.as_ref() { tv.set_size(v.size.0 as f64, v.size.1 as f64); }
        kResultOk
    })
}
unsafe extern "C" fn on_focus(this: *mut c_void, state: TBool) -> TResult {
    guard(kInternalError, || {
        if state == 0 { if let Some(tv) = me(this).tv.as_ref() { tv.release_all(); } }
        kResultOk
    })
}
unsafe extern "C" fn set_frame(_this: *mut c_void, _f: *mut c_void) -> TResult { kResultOk }
unsafe extern "C" fn can_resize(_this: *mut c_void) -> TResult { kResultTrue }
unsafe extern "C" fn check_size_constraint(_this: *mut c_void, r: *mut ViewRect) -> TResult {
    if r.is_null() { return kInvalidArgument; }
    let (w, h) = clamp_size(&*r);
    (*r).right = (*r).left + w;
    (*r).bottom = (*r).top + h;
    kResultOk
}

static VIEW_VTBL: IPlugViewVtbl = IPlugViewVtbl {
    unknown: FUnknownVtbl { queryInterface: v_query, addRef: v_add_ref, release: v_release },
    isPlatformTypeSupported: is_platform_type_supported, attached, removed, onWheel: on_wheel,
    onKeyDown: on_key_down, onKeyUp: on_key_up, getSize: get_size, onSize: on_size, onFocus: on_focus,
    setFrame: set_frame, canResize: can_resize, checkSizeConstraint: check_size_constraint,
};

/// Opens the editor in a hidden window like a host would, types on it with real NSEvents, and
/// saves what the view drew to `png_path`. Must run on the main thread (see examples/window_check.rs).
/// Returns a description of what happened, or what went wrong.
#[doc(hidden)]
pub fn window_check(shared: Shared, png_path: &str) -> Result<String, String> {
    unsafe {
        let nsstr = nsstring;
        msg![Id; class(b"NSApplication\0"), b"sharedApplication\0"];
        let rect = CGRect { x: 0.0, y: 0.0, w: view::W as f64, h: view::H as f64 };
        let win = msg![Id; msg![Id; class(b"NSWindow\0"), b"alloc\0"], b"initWithContentRect:styleMask:backing:defer:\0",
                       rect => CGRect, 0u64 => u64, 2u64 => u64, NO => Bool];
        if win.is_null() { return Err("no NSWindow".into()); }
        let content = msg![Id; win, b"contentView\0"];

        let v = View::create(shared.clone());
        let vt = &*(*(v as *const View)).vtbl;
        if (vt.attached)(v, content, c"NSView".as_ptr()) != kResultOk { return Err("attached() failed".into()); }
        let ns = me(v).tv.as_ref().unwrap().ns;
        let first = msg![Id; win, b"firstResponder\0"];

        // type: ↓ (row 11), D (edit: adds a note), then hold D and press → twice (two scale steps up)
        let key = |down: bool, code: u16, ch: &str| {
            let ev = msg![Id; class(b"NSEvent\0"), b"keyEventWithType:location:modifierFlags:timestamp:windowNumber:context:characters:charactersIgnoringModifiers:isARepeat:keyCode:\0",
                          if down { 10u64 } else { 11u64 } => u64, Pt { x: 0.0, y: 0.0 } => Pt, 0u64 => u64, 0.0f64 => f64,
                          0i64 => i64, std::ptr::null_mut::<c_void>() => Id, nsstr(ch) => Id, nsstr(ch) => Id,
                          NO => Bool, code => u16];
            msg![(); ns, if down { b"keyDown:\0" as &[u8] } else { b"keyUp:\0" }, ev => Id];
        };
        key(true, 0x7D, ""); key(false, 0x7D, "");
        key(true, 0x02, "d"); key(false, 0x02, "d");
        let after_d = lock(&shared).app.note_at().map(|n| n.midi);
        key(true, 0x02, "d"); key(true, 0x7C, ""); key(false, 0x7C, ""); key(true, 0x7C, ""); key(false, 0x7C, ""); key(false, 0x02, "d");
        let (row, midi) = { let s = lock(&shared); (s.app.cur_s(), s.app.note_at().map(|n| n.midi)) };

        // draw through drawRect: into a bitmap and save it
        let rep = msg![Id; ns, b"bitmapImageRepForCachingDisplayInRect:\0", rect => CGRect];
        if rep.is_null() { return Err("no bitmap rep".into()); }
        msg![(); ns, b"cacheDisplayInRect:toBitmapImageRep:\0", rect => CGRect, rep => Id];
        let png = msg![Id; rep, b"representationUsingType:properties:\0", 4u64 => u64, msg![Id; class(b"NSDictionary\0"), b"dictionary\0"] => Id];
        if png.is_null() { return Err("no PNG data".into()); }
        let ok = msg![Bool; png, b"writeToFile:atomically:\0", nsstr(png_path) => Id, YES => Bool];
        let (pw, ph) = (msg![i64; rep, b"pixelsWide\0"], msg![i64; rep, b"pixelsHigh\0"]);

        (vt.removed)(v);
        (vt.unknown.release)(v);
        msg![(); win, b"close\0"];
        if ok != YES { return Err("could not write the PNG".into()); }
        Ok(format!("view is first responder: {}; after D: row {row} note {after_d:?}; after D+→→: note {midi:?}; drew {pw}x{ph} px",
                   first == ns))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn host_forwarded_keys_map_like_the_keyboard() {
        assert_eq!(host_key('X' as u16, 0), Some(Key::X));
        assert_eq!(host_key('5' as u16, 0), Some(Key::Digit(5)));
        assert_eq!(host_key(0, KEY_LEFT), Some(Key::Left));
        assert_eq!(noteline_mac::mac_key(0x07), Some(Key::X));
        assert_eq!(noteline_mac::mac_key(0x7E), Some(Key::Up));
        assert_eq!(noteline_mac::mac_key(0x0C), Some(Key::Q));
        assert_eq!((noteline_mac::mac_key(0x22), host_key('o' as u16, 0)), (Some(Key::I), Some(Key::O)));
        assert_eq!((noteline_mac::mac_key(0x26), host_key('j' as u16, 0)), (Some(Key::J), Some(Key::J)));   // J + arrows: the page map
        assert_eq!(host_key('+' as u16, 0), Some(Key::Plus));
    }
}
