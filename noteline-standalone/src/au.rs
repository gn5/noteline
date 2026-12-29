//! Audio Units in the standalone app (macOS): a channel's instrument (Pianoteq, Vital…) and effects
//! (a reverb…) played from the song, through AudioToolbox called directly (a system framework, no crate).
//!
//! `list` names what is installed. A `Rack` holds a `Chain` per channel; the audio callback sends a channel's
//! MIDI to its instrument and adds the chain's output to the mix (`Rack::render`). Units are made on the
//! manager thread (`watch`, a plugin can take a second to load), never in the callback: it builds a new
//! chain when a channel's plugins change, then swaps it in under the rack's lock, and changed presets /
//! settings are set on the units already there.

use std::collections::BTreeMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use noteline_core::aufx;
use noteline_core::rig::{rig_ch, rig_of, Gains, RigIn, StepBack, KINDS, RIGS};
use noteline_core::model::Plug;
use noteline_core::sound::{AuInfo, AuLive, AuParam, AU_SLOTS};
use noteline_core::App;

#[repr(C)]
#[derive(Default, Clone, Copy)]
struct Desc { ty: u32, sub: u32, manu: u32, flags: u32, mask: u32 }
#[repr(C)]
struct Asbd { sample_rate: f64, format_id: u32, format_flags: u32, bytes_per_packet: u32, frames_per_packet: u32, bytes_per_frame: u32, channels_per_frame: u32, bits_per_channel: u32, reserved: u32 }
#[repr(C)]
#[derive(Clone, Copy)]
struct Buffer { channels: u32, bytes: u32, data: *mut c_void }
#[repr(C)]
struct BufferList { count: u32, buffers: [Buffer; 2] }
#[repr(C)]
#[derive(Default)]
struct TimeStamp { sample_time: f64, host_time: u64, rate_scalar: f64, word_clock: u64, smpte: [u8; 24], flags: u32, reserved: u32 }
type RenderProc = unsafe extern "C" fn(*mut c_void, *mut u32, *const TimeStamp, u32, u32, *mut BufferList) -> i32;
#[repr(C)]
struct RenderCallback { proc_: RenderProc, refcon: *mut c_void }
#[repr(C)]
struct ParamInfo { name: [u8; 52], unit_name: *const c_void, clump: u32, cf_name: *const c_void, unit: u32, min: f32, max: f32, default: f32, flags: u32 }
#[repr(C)]
struct Preset { number: i32, name: *const c_void }

#[link(name = "AudioToolbox", kind = "framework")]
extern "C" {
    fn AudioComponentFindNext(c: *mut c_void, d: *const Desc) -> *mut c_void;
    fn AudioComponentCopyName(c: *mut c_void, name: *mut *const c_void) -> i32;
    fn AudioComponentGetDescription(c: *mut c_void, d: *mut Desc) -> i32;
    fn AudioComponentInstanceNew(c: *mut c_void, out: *mut *mut c_void) -> i32;
    fn AudioComponentInstanceDispose(u: *mut c_void) -> i32;
    fn AudioUnitSetProperty(u: *mut c_void, id: u32, scope: u32, el: u32, data: *const c_void, size: u32) -> i32;
    fn AudioUnitGetProperty(u: *mut c_void, id: u32, scope: u32, el: u32, data: *mut c_void, size: *mut u32) -> i32;
    fn AudioUnitGetPropertyInfo(u: *mut c_void, id: u32, scope: u32, el: u32, size: *mut u32, writable: *mut u8) -> i32;
    fn AudioUnitInitialize(u: *mut c_void) -> i32;
    fn AudioUnitUninitialize(u: *mut c_void) -> i32;
    fn AudioUnitRender(u: *mut c_void, flags: *mut u32, ts: *const TimeStamp, bus: u32, frames: u32, io: *mut BufferList) -> i32;
    fn AudioUnitSetParameter(u: *mut c_void, id: u32, scope: u32, el: u32, v: f32, offset: u32) -> i32;
    fn AudioUnitGetParameter(u: *mut c_void, id: u32, scope: u32, el: u32, v: *mut f32) -> i32;
    fn MusicDeviceMIDIEvent(u: *mut c_void, status: u32, d1: u32, d2: u32, offset: u32) -> i32;
}
extern "C" {
    static _dispatch_main_q: c_void;
    fn dispatch_async_f(q: *const c_void, ctx: *mut c_void, f: extern "C" fn(*mut c_void));
}

/// Run `f` on the main thread and wait for it (giving up when `run` is cleared: the app may be waiting for
/// this thread then). Units are made there: some plugins (Pianoteq) show their window only on the thread
/// that made them, and windows are the main thread's.
fn on_main<T: Send + 'static>(run: &AtomicBool, f: impl FnOnce() -> T + Send + 'static) -> Option<T> {
    type Job = Box<dyn FnOnce() + Send>;
    extern "C" fn call(ctx: *mut c_void) { let j = unsafe { Box::from_raw(ctx as *mut Job) }; j(); }
    let (tx, rx) = std::sync::mpsc::channel();
    let job: Box<Job> = Box::new(Box::new(move || { let _ = tx.send(f()); }));
    unsafe { dispatch_async_f(&_dispatch_main_q, Box::into_raw(job) as *mut c_void, call) };
    loop {
        match rx.recv_timeout(Duration::from_millis(50)) {
            Ok(v) => return Some(v),
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) if run.load(Ordering::Relaxed) => {}
            Err(_) => return None,
        }
    }
}

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFStringGetCString(s: *const c_void, buf: *mut u8, size: isize, enc: u32) -> bool;
    fn CFRelease(x: *const c_void);
    fn CFArrayGetCount(a: *const c_void) -> isize;
    fn CFArrayGetValueAtIndex(a: *const c_void, i: isize) -> *const c_void;
    fn CFDataCreate(alloc: *const c_void, bytes: *const u8, len: isize) -> *const c_void;
    fn CFDataGetLength(d: *const c_void) -> isize;
    fn CFDataGetBytePtr(d: *const c_void) -> *const u8;
    fn CFPropertyListCreateData(alloc: *const c_void, plist: *const c_void, format: isize, options: usize, err: *mut *const c_void) -> *const c_void;
    fn CFPropertyListCreateWithData(alloc: *const c_void, data: *const c_void, options: usize, format: *mut isize, err: *mut *const c_void) -> *const c_void;
}

const UTF8: u32 = 0x0800_0100;
const PROP_STREAM_FORMAT: u32 = 8;
const PROP_MAX_FRAMES: u32 = 14;
const PROP_RENDER_CALLBACK: u32 = 23;
const PROP_PARAM_LIST: u32 = 3;
const PROP_PARAM_INFO: u32 = 4;
const PROP_VALUE_STRINGS: u32 = 16;
const PROP_STRING_FROM_VALUE: u32 = 33;
const PROP_FACTORY_PRESETS: u32 = 24;
const PROP_PRESENT_PRESET: u32 = 36;
const PROP_CLASS_INFO: u32 = 0;
pub(crate) const PROP_COCOA_UI: u32 = 31;
const GLOBAL: u32 = 0;
const INPUT: u32 = 1;
const OUTPUT: u32 = 2;
/// The most frames a render asks for (the callback's buffer is far smaller).
const MAX_FRAMES: u32 = 4096;

fn fourcc(s: &str) -> u32 { s.bytes().chain(std::iter::repeat(b' ')).take(4).fold(0, |a, b| (a << 8) | b as u32) }
fn code(v: u32) -> String { v.to_be_bytes().iter().map(|b| *b as char).collect() }

/// The Audio Unit shown in its own window (0: none): `Unit::drop` leaves that one alive (parked here) until
/// the window has closed, so a chain rebuilt meanwhile never frees what the window draws.
pub(crate) static SHOWN: Mutex<(usize, Vec<Parked>)> = Mutex::new((0, vec![]));
pub(crate) struct Parked { au: usize, _src: Box<Src> }
unsafe impl Send for Parked {}   // a unit nothing plays any more, freed on the main thread
impl Parked { pub(crate) fn dispose(self) { unsafe { AudioUnitUninitialize(self.au as *mut c_void); AudioComponentInstanceDispose(self.au as *mut c_void); } } }

/// Where a unit's own view lives (its Cocoa UI): the bundle's URL and the view factory's class name, both
/// for the caller to release; None when it has none.
pub(crate) unsafe fn cocoa_ui(au: *mut c_void) -> Option<(*const c_void, *const c_void)> {
    let (mut size, mut w) = (0u32, 0u8);
    if AudioUnitGetPropertyInfo(au, PROP_COCOA_UI, GLOBAL, 0, &mut size, &mut w) != 0 || (size as usize) < 2 * std::mem::size_of::<usize>() { return None; }
    let mut buf = vec![0usize; size as usize / std::mem::size_of::<usize>()];
    if AudioUnitGetProperty(au, PROP_COCOA_UI, GLOBAL, 0, buf.as_mut_ptr() as *mut c_void, &mut size) != 0 || buf[0] == 0 || buf[1] == 0 { return None; }
    for c in &buf[2..] { if *c != 0 { CFRelease(*c as *const c_void); } }   // other view classes: not used
    Some((buf[0] as *const c_void, buf[1] as *const c_void))
}

pub(crate) unsafe fn cf_release(x: *const c_void) { if !x.is_null() { CFRelease(x); } }

/// Where plugin states go: one file each, named by a hash of what is in it (the song names it, `Plug::state`),
/// beside the songs. A state is far too big for the song's text (Pianoteq's is about 760 KB).
fn states_dir() -> std::path::PathBuf { noteline_core::library::default_root().join(".plugstates") }

fn hash(b: &[u8]) -> String { format!("{:016x}", b.iter().fold(0xcbf2_9ce4_8422_2325u64, |h, x| (h ^ *x as u64).wrapping_mul(0x100_0000_01b3))) }

/// Everything an Audio Unit keeps (its ClassInfo: what a host saves in a project), as a binary plist.
unsafe fn state_bytes(au: *mut c_void) -> Vec<u8> {
    let mut plist: *const c_void = std::ptr::null();
    let mut size = std::mem::size_of::<*const c_void>() as u32;
    if AudioUnitGetProperty(au, PROP_CLASS_INFO, GLOBAL, 0, &mut plist as *mut _ as *mut c_void, &mut size) != 0 || plist.is_null() { return vec![]; }
    let data = CFPropertyListCreateData(std::ptr::null(), plist, 200, 0, std::ptr::null_mut());   // binary
    CFRelease(plist);
    if data.is_null() { return vec![]; }
    let out = std::slice::from_raw_parts(CFDataGetBytePtr(data), CFDataGetLength(data) as usize).to_vec();
    CFRelease(data);
    out
}

/// The unit's state written to its file (once: the name is its hash); the name, or "" if it has none.
pub(crate) unsafe fn save_state(au: *mut c_void) -> String {
    let b = state_bytes(au);
    if b.is_empty() { return String::new(); }
    let key = hash(&b);
    let (dir, path) = (states_dir(), states_dir().join(&key));
    if !path.exists() {
        let _ = std::fs::create_dir_all(&dir);
        let tmp = path.with_extension("tmp");
        if std::fs::write(&tmp, &b).is_err() || std::fs::rename(&tmp, &path).is_err() { return String::new(); }
    }
    key
}

unsafe fn set_state(au: *mut c_void, key: &str) {
    let Ok(bytes) = std::fs::read(states_dir().join(key)) else { eprintln!("plugin state {key}: not in {}", states_dir().display()); return };
    let data = CFDataCreate(std::ptr::null(), bytes.as_ptr(), bytes.len() as isize);
    if data.is_null() { return; }
    let plist = CFPropertyListCreateWithData(std::ptr::null(), data, 0, std::ptr::null_mut(), std::ptr::null_mut());
    CFRelease(data);
    if plist.is_null() { return; }
    AudioUnitSetProperty(au, PROP_CLASS_INFO, GLOBAL, 0, &plist as *const _ as *const c_void, std::mem::size_of::<*const c_void>() as u32);
    CFRelease(plist);
}

pub(crate) unsafe fn cf_string(s: *const c_void) -> String {
    if s.is_null() { return String::new(); }
    let mut buf = [0u8; 512];
    if !CFStringGetCString(s, buf.as_mut_ptr(), buf.len() as isize, UTF8) { return String::new(); }
    let end = buf.iter().position(|b| *b == 0).unwrap_or(0);
    String::from_utf8_lossy(&buf[..end]).into_owned()
}

/// What is installed of one type ("aumu" instruments, "aufx" effects): (id "aumu:Pt9q:Mdrt", name without
/// its maker, "Pianoteq 9"), by name. Apple's own effects are left out (they need setting up to sound right).
pub fn list(ty: &str) -> Vec<(String, String)> {
    let want = Desc { ty: fourcc(ty), ..Desc::default() };
    let mut out = vec![];
    unsafe {
        let mut c = AudioComponentFindNext(std::ptr::null_mut(), &want);
        while !c.is_null() {
            let mut d = Desc::default();
            let mut name: *const c_void = std::ptr::null();
            if AudioComponentGetDescription(c, &mut d) == 0 && AudioComponentCopyName(c, &mut name) == 0 {
                let full = cf_string(name);
                CFRelease(name);
                let short = full.split_once(": ").map_or(full.clone(), |(_, n)| n.to_string());
                if code(d.manu) != "appl" { out.push((format!("{}:{}:{}", code(d.ty), code(d.sub), code(d.manu)), short)); }
            }
            c = AudioComponentFindNext(c, &want);
        }
    }
    out.sort_by_key(|(_, n)| n.to_lowercase());
    out.dedup();
    out
}

/// Where an effect reads its input: the stage before it; and the song's tempo and beat (f64 bits), for a unit that asks
/// (`tempo`: a delay timed in notes).
pub(crate) struct Src { l: *const f32, r: *const f32, bpm: AtomicU64, beat: AtomicU64 }
impl Src {
    fn new() -> Src { Src { l: std::ptr::null(), r: std::ptr::null(), bpm: AtomicU64::new(120f64.to_bits()), beat: AtomicU64::new(0) } }
}

/// What `AudioUnitSetProperty(kAudioUnitProperty_HostCallbacks)` takes: who to ask for the beat and the tempo (the bar and
/// the transport aren't told).
#[repr(C)]
struct HostCallbacks { user: *mut c_void, beat: unsafe extern "C" fn(*mut c_void, *mut f64, *mut f64) -> i32, bar: *const c_void, transport: *const c_void, transport2: *const c_void }
const PROP_HOST_CALLBACKS: u32 = 27;
unsafe extern "C" fn tempo(user: *mut c_void, beat: *mut f64, bpm: *mut f64) -> i32 {
    let Some(s) = (user as *const Src).as_ref() else { return -1 };
    if !beat.is_null() { *beat = f64::from_bits(s.beat.load(Ordering::Relaxed)); }
    if !bpm.is_null() { *bpm = f64::from_bits(s.bpm.load(Ordering::Relaxed)); }
    0
}

/// A setting: its name, id and range.
struct Param { name: String, id: u32, min: f32, max: f32, default: f32,
    /// AudioUnitParameterUnit (0 generic, 1 indexed, 2 boolean, 3 percent, 4 seconds, 8 Hz, 13 dB, 24 ms …), its
    /// flags (bit 22 log, bit 18 values have strings), its group (clump) id and name, and named choices of an indexed one
    unit: u32, flags: u32, clump: u32, names: Vec<String> }

/// What `AudioUnitGetProperty(kAudioUnitProperty_ParameterStringFromValue)` fills.
#[repr(C)]
struct StringFromValue { id: u32, value: *const f32, out: *const c_void }

/// One Audio Unit, made and set up for this rate and stereo float.
struct Unit { r: Remote, src: Box<Src> }

/// What setting a unit's preset and settings needs (its handle and its settings' list): the manager thread does it
/// with this, after letting the rack's lock go (the audio callback needs that lock every block). Only the manager
/// drops units, so the unit outlives what it does with this.
#[derive(Clone)]
pub(crate) struct Remote { pub(crate) au: *mut c_void, params: std::sync::Arc<Vec<Param>> }
unsafe impl Send for Remote {}

impl std::ops::Deref for Unit {
    type Target = Remote;
    fn deref(&self) -> &Remote { &self.r }
}

impl Unit {
    unsafe fn new(id: &str, sr: f64) -> Result<Unit, String> {
        let parts: Vec<&str> = id.split(':').collect();
        if parts.len() != 3 { return Err(format!("{id}: not an Audio Unit id")); }
        let want = Desc { ty: fourcc(parts[0]), sub: fourcc(parts[1]), manu: fourcc(parts[2]), ..Desc::default() };
        let c = AudioComponentFindNext(std::ptr::null_mut(), &want);
        if c.is_null() { return Err(format!("{id}: not installed")); }
        let mut au = std::ptr::null_mut();
        if AudioComponentInstanceNew(c, &mut au) != 0 || au.is_null() { return Err(format!("{id}: would not open")); }
        let instrument = parts[0] == "aumu";
        let mut u = Unit { r: Remote { au, params: Default::default() }, src: Box::new(Src::new()) };
        let fmt = Asbd { sample_rate: sr, format_id: fourcc("lpcm"), format_flags: 1 | 8 | 32, bytes_per_packet: 4, frames_per_packet: 1, bytes_per_frame: 4, channels_per_frame: 2, bits_per_channel: 32, reserved: 0 };
        let size = std::mem::size_of::<Asbd>() as u32;
        if AudioUnitSetProperty(au, PROP_STREAM_FORMAT, OUTPUT, 0, &fmt as *const _ as *const c_void, size) != 0 { return Err(format!("{id}: no stereo float output")); }
        if !instrument {
            if AudioUnitSetProperty(au, PROP_STREAM_FORMAT, INPUT, 0, &fmt as *const _ as *const c_void, size) != 0 { return Err(format!("{id}: no stereo float input")); }
            let cb = RenderCallback { proc_: feed, refcon: &*u.src as *const Src as *mut c_void };
            AudioUnitSetProperty(au, PROP_RENDER_CALLBACK, INPUT, 0, &cb as *const _ as *const c_void, std::mem::size_of::<RenderCallback>() as u32);
        }
        AudioUnitSetProperty(au, PROP_MAX_FRAMES, GLOBAL, 0, &MAX_FRAMES as *const u32 as *const c_void, 4);
        // (it was never told: a delay in notes went at the plugin's own tempo)
        let host = HostCallbacks { user: &*u.src as *const Src as *mut c_void, beat: tempo, bar: std::ptr::null(), transport: std::ptr::null(), transport2: std::ptr::null() };
        AudioUnitSetProperty(au, PROP_HOST_CALLBACKS, GLOBAL, 0, &host as *const _ as *const c_void, std::mem::size_of::<HostCallbacks>() as u32);
        if AudioUnitInitialize(au) != 0 { return Err(format!("{id}: would not start")); }
        u.r.params = std::sync::Arc::new(u.param_names());
        Ok(u)
    }
}

impl Remote {
    /// Its settings by name, for `Plug::params`.
    unsafe fn param_names(&self) -> Vec<Param> {
        let (mut size, mut w) = (0u32, 0u8);
        if AudioUnitGetPropertyInfo(self.au, PROP_PARAM_LIST, GLOBAL, 0, &mut size, &mut w) != 0 || size == 0 { return vec![]; }
        let mut ids = vec![0u32; size as usize / 4];
        if AudioUnitGetProperty(self.au, PROP_PARAM_LIST, GLOBAL, 0, ids.as_mut_ptr() as *mut c_void, &mut size) != 0 { return vec![]; }
        ids.into_iter().filter_map(|id| {
            let mut info: ParamInfo = std::mem::zeroed();
            let mut s = std::mem::size_of::<ParamInfo>() as u32;
            if AudioUnitGetProperty(self.au, PROP_PARAM_INFO, GLOBAL, id, &mut info as *mut _ as *mut c_void, &mut s) != 0 { return None; }
            let name = if !info.cf_name.is_null() { cf_string(info.cf_name) } else {
                let end = info.name.iter().position(|b| *b == 0).unwrap_or(52);
                String::from_utf8_lossy(&info.name[..end]).into_owned()
            };
            if info.flags & 0x0800_0000 != 0 && !info.cf_name.is_null() { CFRelease(info.cf_name); }   // kAudioUnitParameterFlag_CFNameRelease
            let names = if info.unit == 1 { self.value_strings(id) } else { vec![] };
            Some(Param { name, id, min: info.min, max: info.max, default: info.default, unit: info.unit, flags: info.flags, clump: info.clump, names })
        }).collect()
    }

    /// The names of an indexed setting's choices (kAudioUnitProperty_ParameterValueStrings), if it gives them.
    unsafe fn value_strings(&self, id: u32) -> Vec<String> {
        let mut arr: *const c_void = std::ptr::null();
        let mut size = std::mem::size_of::<*const c_void>() as u32;
        if AudioUnitGetProperty(self.au, PROP_VALUE_STRINGS, GLOBAL, id, &mut arr as *mut _ as *mut c_void, &mut size) != 0 || arr.is_null() { return vec![]; }
        let out = (0..CFArrayGetCount(arr)).map(|i| cf_string(CFArrayGetValueAtIndex(arr, i))).collect();
        CFRelease(arr);
        out
    }

    /// A setting's value as the plugin itself writes it ("300.0 ms", "Gemini"), if it says (not on the audio thread).
    unsafe fn text(&self, id: u32, v: f32) -> Option<String> {
        let mut q = StringFromValue { id, value: &v, out: std::ptr::null() };
        let mut size = std::mem::size_of::<StringFromValue>() as u32;
        if AudioUnitGetProperty(self.au, PROP_STRING_FROM_VALUE, GLOBAL, 0, &mut q as *mut _ as *mut c_void, &mut size) != 0 || q.out.is_null() { return None; }
        let t = cf_string(q.out);
        CFRelease(q.out);
        Some(t)
    }

    /// Its factory presets: (number, name).
    unsafe fn presets(&self) -> Vec<(i32, String)> {
        let mut arr: *const c_void = std::ptr::null();
        let mut size = std::mem::size_of::<*const c_void>() as u32;
        if AudioUnitGetProperty(self.au, PROP_FACTORY_PRESETS, GLOBAL, 0, &mut arr as *mut _ as *mut c_void, &mut size) != 0 || arr.is_null() { return vec![]; }
        let n = CFArrayGetCount(arr);
        let out = (0..n).map(|i| { let p = &*(CFArrayGetValueAtIndex(arr, i) as *const Preset); (p.number, cf_string(p.name)) }).collect();
        CFRelease(arr);
        out
    }

    /// The song's preset, then its settings over it.
    unsafe fn apply(&self, p: &Plug) {
        if !p.state.is_empty() { set_state(self.au, &p.state); }
        if let Some(n) = p.preset {
            if self.presets().iter().any(|(k, _)| *k == n) {
                let pr = Preset { number: n, name: std::ptr::null() };
                AudioUnitSetProperty(self.au, PROP_PRESENT_PRESET, GLOBAL, 0, &pr as *const _ as *const c_void, std::mem::size_of::<Preset>() as u32);
            }
        }
        for (k, v) in &p.params { self.set(k, *v); }
    }

    unsafe fn set(&self, name: &str, v: f32) {
        if let Some(q) = self.params.iter().find(|q| q.name.eq_ignore_ascii_case(name)) { AudioUnitSetParameter(self.au, q.id, GLOBAL, 0, v, 0); }
    }

    /// From what it plays to what the song now wants: another preset (or a setting given back) sets the
    /// preset (or the saved state) again and the settings over it; without either a setting given back goes to its default;
    /// else only the settings that changed.
    unsafe fn apply_diff(&self, old: &Plug, new: &Plug) {
        let gone: Vec<&String> = old.params.iter().map(|(k, _)| k).filter(|k| !new.params.iter().any(|(n, _)| n == *k)).collect();
        // a saved state the unit doesn't have already (its window saved it from the unit itself: nothing to do)
        if old.state != new.state && !new.state.is_empty() && hash(&state_bytes(self.au)) != new.state { return self.apply(new); }
        if (old.preset != new.preset && new.preset.is_some()) || (!gone.is_empty() && (new.preset.is_some() || !new.state.is_empty())) { return self.apply(new); }
        for k in gone { if let Some(q) = self.params.iter().find(|q| q.name == *k) { AudioUnitSetParameter(self.au, q.id, GLOBAL, 0, q.default, 0); } }
        for (k, v) in &new.params {
            if !old.params.iter().any(|(n, w)| n == k && w == v) { self.set(k, *v); }
        }
    }

    /// Its settings and presets, for the SOUNDS page.
    unsafe fn info(&self) -> AuInfo {
        AuInfo { params: self.params.iter().map(|q| AuParam { name: q.name.clone(), min: q.min, max: q.max, default: q.default, unit: q.unit,
            names: q.names.clone(), log: q.flags & (1 << 22) != 0 }).collect(), presets: self.presets() }
    }

    /// Each setting's value now as the plugin writes it (empty where it says nothing).
    unsafe fn texts(&self, vals: &[f32]) -> Vec<String> {
        self.params.iter().zip(vals).map(|(q, v)| self.text(q.id, *v).unwrap_or_default()).collect()
    }

    /// Its settings' names and what they are now (its window changed them).
    pub(crate) fn named_values(&self) -> (Vec<String>, Vec<f32>) { (self.params.iter().map(|q| q.name.clone()).collect(), unsafe { self.values() }) }

    /// What each setting is now.
    unsafe fn values(&self) -> Vec<f32> {
        self.params.iter().map(|q| { let mut v = q.default; AudioUnitGetParameter(self.au, q.id, GLOBAL, 0, &mut v); v }).collect()
    }
}

impl Drop for Unit {
    fn drop(&mut self) {
        let mut shown = SHOWN.lock().unwrap_or_else(|e| e.into_inner());
        if shown.0 == self.au as usize {
            let src = std::mem::replace(&mut self.src, Box::new(Src::new()));
            shown.1.push(Parked { au: self.au as usize, _src: src });
            return;
        }
        drop(shown);
        unsafe { AudioUnitUninitialize(self.au); AudioComponentInstanceDispose(self.au); }
    }
}

/// An effect asks for its input: the stage before it, copied (or pointed at).
unsafe extern "C" fn feed(refcon: *mut c_void, _f: *mut u32, _ts: *const TimeStamp, _bus: u32, frames: u32, io: *mut BufferList) -> i32 {
    if refcon.is_null() || io.is_null() { return 0; }
    noteline_core::guard(0, || feed_from(&*(refcon as *const Src), frames, &mut *io))
}
unsafe fn feed_from(src: &Src, frames: u32, io: &mut BufferList) -> i32 {
    let list = io;
    let n = frames as usize;
    for (k, from) in [src.l, src.r].into_iter().enumerate().take(list.count.min(2) as usize) {
        let b = &mut list.buffers[k];
        if from.is_null() { continue; }
        if b.data.is_null() { b.data = from as *mut c_void; } else { std::ptr::copy_nonoverlapping(from, b.data as *mut f32, n); }
        b.bytes = (n * 4) as u32;
    }
    0
}

/// A block's peak, both sides.
unsafe fn level(l: *const f32, r: *const f32, n: usize) -> f32 { (0..n).fold(0.0f32, |a, k| a.max((*l.add(k)).abs()).max((*r.add(k)).abs())) }
/// Every sample a number.
fn sound(l: &[f32], r: &[f32]) -> bool { l.iter().chain(r).fold(0.0f32, |a, v| a + v * 0.0) == 0.0 }
/// An effect's meters after a block: its levels falling, the time since its input's last hit, for the page that draws it.
#[allow(clippy::too_many_arguments)]
fn meter_fx(s: &mut ([f32; 2], u64), pin: f32, pout: f32, fall: f32, n: usize, sr: f64, live: Option<&AuLive>, ch: u8, i: usize) {
    s.0 = [pin.max(s.0[0] * fall), pout.max(s.0[1] * fall)];
    s.1 = if pin > 0.01 { 0 } else { s.1.saturating_add(n as u64) };
    if let Some(lv) = live { lv.set(ch, i, [s.0[0], s.0[1], s.1 as f32 / sr as f32]); }
}

/// A channel's instrument and effects, with the buffers they play through.
pub struct Chain { units: Vec<Unit>, spec: Vec<Plug>, bufs: [Vec<f32>; 4], time: f64,
    /// Effects only (2026-11-27): on a built-in sound or the master, played in place (`run`), not an instrument's chain
    insert: bool,
    /// per effect: its input's and output's peaks as the meters hold them, samples since its input's last hit
    live: [([f32; 2], u64); AU_SLOTS], sr: f64,
    /// into the effects, left, right as the last block left them then how much goes through the main mixer and into its reverb, as the
    /// last block left them (a rig: they glide to a new value over a block)
    gain: Option<Gains>,
    /// the app's own sound played in the instrument's place, the last block
    past: bool,
    /// FX STEP BACK: from the notes, over the piece being played; per plugin its MIX (a setting's id, `aufx::dry_at`) and how much dry
    /// sound that let through last
    step: StepBack, down: Vec<f32>, mix: Vec<Option<(u32, f32)>> }
unsafe impl Send for Chain {}

impl Chain {
    /// Every plugin of the chain made, the instrument first; an error names the one that failed.
    fn build(spec: &[Plug], sr: f64) -> Result<Chain, String> {
        if spec.is_empty() { return Err("nothing in it".into()); }
        if spec.iter().skip(1).any(|p| p.is_instrument()) { return Err("an instrument after the first".into()); }
        let mut units = vec![];
        for p in spec {
            let u = unsafe { Unit::new(&p.id, sr)? };
            unsafe { u.apply(p) };
            units.push(u);
        }
        let b = || vec![0.0f32; MAX_FRAMES as usize];
        let mix = units.iter().zip(spec).map(|(u, p)| { let d = aufx::dry_at(&p.id, 0.0)?; u.params.iter().find(|q| q.name.eq_ignore_ascii_case("mix")).map(|q| (q.id, d)) }).collect();
        Ok(Chain { units, spec: spec.to_vec(), bufs: [b(), b(), b(), b()], time: 0.0, insert: !spec[0].is_instrument(), live: [([0.0; 2], u64::MAX / 2); AU_SLOTS], sr, gain: None, past: false, step: StepBack::default(), down: b(), mix })
    }
    /// No plugins at all: what the app's own sound goes through on a rig without effects.
    fn bare(sr: f64) -> Chain {
        let b = || vec![0.0f32; MAX_FRAMES as usize];
        Chain { units: vec![], spec: vec![], bufs: [b(), b(), b(), b()], time: 0.0, insert: true, live: [([0.0; 2], u64::MAX / 2); AU_SLOTS], sr, gain: None, past: false, step: StepBack::default(), down: b(), mix: vec![] }
    }

    /// One block: the MIDI into the instrument (each at its frame), the chain played, added into l / r.
    /// `evs`: every channel's messages of the block; this chain takes `ch`'s (no allocation: the audio thread).
    /// Adds the chain's sound into l, r; returns its peak (the MIXER meter).
    /// `base`: where l / r start in the block (a block longer than MAX_FRAMES goes in pieces): only the events in this piece.
    /// `rig`: a rig's gains, and where its sound goes (None: a song's channel, added into l / r as its plugins play it).
    /// `live`: the app's readings of each effect's levels (`as_ch`: the channel they go by there).
    /// `own`: the app's own sound of this piece, in the instrument's place (it gets no messages then).
    #[allow(clippy::too_many_arguments)]
    unsafe fn render(&mut self, ch: u8, evs: &[(usize, [u8; 3])], base: usize, l: &mut [f32], r: &mut [f32], rig: Option<(Gains, [&mut [f32]; 4])>, live: Option<&AuLive>, as_ch: u8, own: Option<(&[f32], &[f32])>) -> f32 {
        let n = l.len().min(MAX_FRAMES as usize);
        let (gain, out) = match rig { Some((g, o)) => (Some(g), Some(o)), None => (None, None) };
        let from = self.gain.or(gain);
        self.gain = gain;
        // from the last block's to this one's, sample by sample: no click
        let ramp = |k: usize, i: usize| match (from, gain) { (Some(f), Some(g)) => f[k] + (g[k] - f[k]) * ((i + 1) as f32 / n as f32), _ => 1.0 };
        let inst = !self.insert;                             // (its first is an instrument)
        // its keys come up as the app's own sound takes its place: none waits there for the way back
        if own.is_some() && !self.past && inst { for k in 0..128 { MusicDeviceMIDIEvent(self.units[0].au, 0x80 | ch as u32, k, 0, 0); } }
        self.past = own.is_some();
        if own.is_none() { for (at, m) in evs.iter().filter(|(at, m)| m[0] & 15 == ch && *at >= base && *at < base + n) { MusicDeviceMIDIEvent(self.units[0].au, m[0] as u32, m[1] as u32, m[2] as u32, (*at - base) as u32); } }
        let ts = TimeStamp { sample_time: self.time, flags: 1, ..TimeStamp::default() };
        self.time += n as f64;
        let [a_l, a_r, b_l, b_r] = &mut self.bufs;
        let (mut cur_l, mut cur_r, mut nxt_l, mut nxt_r) = (a_l.as_mut_ptr(), a_r.as_mut_ptr(), b_l.as_mut_ptr(), b_r.as_mut_ptr());
        let (fall, rate) = (10f32.powf(-(n as f32 / self.sr as f32)), self.sr);
        if let Some((ol, or)) = own {
            for k in 0..n { let g = ramp(0, k); *cur_l.add(k) = ol[k] * g; *cur_r.add(k) = or[k] * g; }
        }
        if gain.is_some() { self.step.run(evs, base, &mut self.down[..n], self.sr as f32); }
        let duck = gain.map_or(0.0, |g| g[5]).max(from.map_or(0.0, |g| g[5]));
        for (i, u) in self.units.iter_mut().enumerate() {
            let fx = i > 0 || !inst;
            if !fx && own.is_some() { continue; }
            if fx && self.spec.get(i).is_some_and(|p| p.bypass) {            // switched off: the sound goes past it
                if let Some(s) = self.live.get_mut(i) { s.0 = [0.0; 2]; if let Some(lv) = live { lv.set(as_ch, i, [0.0, 0.0, s.1 as f32 / rate as f32]); } }
                continue;
            }
            let pin = if fx { level(cur_l, cur_r, n) } else { 0.0 };
            let (out_l, out_r) = if fx { (nxt_l, nxt_r) } else { (cur_l, cur_r) };
            if fx { u.src.l = cur_l; u.src.r = cur_r; }
            let mut list = BufferList { count: 2, buffers: [
                Buffer { channels: 1, bytes: (n * 4) as u32, data: out_l as *mut c_void },
                Buffer { channels: 1, bytes: (n * 4) as u32, data: out_r as *mut c_void } ] };
            let mut flags = 0u32;
            if AudioUnitRender(u.au, &mut flags, &ts, 0, n as u32, &mut list) != 0 {
                if !fx { return 0.0; }                      // the instrument failed: nothing this block
                continue;                                   // an effect failed: past it
            }
            // the unit may hand back its own buffers
            let (pl, pr) = (list.buffers[0].data as *const f32, list.buffers[1].data as *const f32);
            if !std::ptr::eq(pl, out_l) { std::ptr::copy_nonoverlapping(pl, out_l, n); }
            if !std::ptr::eq(pr, out_r) { std::ptr::copy_nonoverlapping(pr, out_r, n); }
            if fx {
                std::mem::swap(&mut cur_l, &mut nxt_l); std::mem::swap(&mut cur_r, &mut nxt_r);
                // FX STEP BACK: what isn't the note as it went in, turned down
                if let (Some(Some((id, was))), true) = (self.mix.get_mut(i), duck > 0.0) {
                    let mut m = 0.0f32;
                    AudioUnitGetParameter(u.au, *id, GLOBAL, 0, &mut m);
                    let (a, b) = (*was, aufx::dry_at(&self.spec[i].id, m).unwrap_or(1.0));
                    *was = b;
                    for (k, down) in self.down[..n].iter().enumerate() {
                        let (d, g) = (a + (b - a) * ((k + 1) as f32 / n as f32), down * ramp(5, k));
                        for (y, x) in [(cur_l, nxt_l), (cur_r, nxt_r)] { let (y, x) = (y.add(k), *x.add(k)); *y -= g * (*y - d * x); }
                    }
                }
                if let Some(s) = self.live.get_mut(i) { meter_fx(s, pin, level(cur_l, cur_r, n), fall, n, rate, live, as_ch, i); }
            }
            else if gain.is_some() { for k in 0..n { let g = ramp(0, k); *cur_l.add(k) *= g; *cur_r.add(k) *= g; } }
        }
        let (ol, or) = (std::slice::from_raw_parts(cur_l, n), std::slice::from_raw_parts(cur_r, n));
        // a plugin gone wrong (not a number): silence this block, or the master's filters would keep it for good
        if !sound(ol, or) { return 0.0; }
        let mut peak = 0.0f32;
        match out {
            None => for i in 0..n { l[i] += ol[i]; r[i] += or[i]; peak = peak.max(ol[i].abs()).max(or[i].abs()); },
            Some([sl, sr, pl, pr]) => for i in 0..n {
                let (a, b, main, send) = (ol[i] * ramp(1, i), or[i] * ramp(2, i), ramp(3, i), ramp(4, i));
                l[i] += a * main; r[i] += b * main;
                sl[i] += a * send; sr[i] += b * send;
                pl[i] += a * (1.0 - main); pr[i] += b * (1.0 - main);
                peak = peak.max(a.abs()).max(b.abs());
            },
        }
        peak
    }

    /// Effects only (on a built-in sound or the master): `l` / `r` (at most MAX_FRAMES) played through them in place,
    /// each one's levels into `live` (the SOUNDS page draws them). No allocation: the audio thread.
    unsafe fn run(&mut self, l: &mut [f32], r: &mut [f32], live: Option<&AuLive>, ch: u8) {
        let n = l.len().min(r.len()).min(MAX_FRAMES as usize);
        let ts = TimeStamp { sample_time: self.time, flags: 1, ..TimeStamp::default() };
        self.time += n as f64;
        let [a_l, a_r, b_l, b_r] = &mut self.bufs;
        a_l[..n].copy_from_slice(&l[..n]);
        a_r[..n].copy_from_slice(&r[..n]);
        let (mut cur_l, mut cur_r, mut nxt_l, mut nxt_r) = (a_l.as_mut_ptr(), a_r.as_mut_ptr(), b_l.as_mut_ptr(), b_r.as_mut_ptr());
        let fall = 10f32.powf(-(n as f32 / self.sr as f32) * 20.0 / 20.0);
        for (i, u) in self.units.iter_mut().enumerate() {
            let pin = level(cur_l, cur_r, n);
            if self.spec.get(i).is_some_and(|p| p.bypass) {
                if let Some(s) = self.live.get_mut(i) { s.0 = [s.0[0] * fall, s.0[1] * fall]; }
                continue;
            }
            u.src.l = cur_l; u.src.r = cur_r;
            let mut list = BufferList { count: 2, buffers: [
                Buffer { channels: 1, bytes: (n * 4) as u32, data: nxt_l as *mut c_void },
                Buffer { channels: 1, bytes: (n * 4) as u32, data: nxt_r as *mut c_void } ] };
            let mut flags = 0u32;
            if AudioUnitRender(u.au, &mut flags, &ts, 0, n as u32, &mut list) != 0 { continue; }   // failed: past it
            let (pl, pr) = (list.buffers[0].data as *const f32, list.buffers[1].data as *const f32);
            if !std::ptr::eq(pl, nxt_l) { std::ptr::copy_nonoverlapping(pl, nxt_l, n); }
            if !std::ptr::eq(pr, nxt_r) { std::ptr::copy_nonoverlapping(pr, nxt_r, n); }
            std::mem::swap(&mut cur_l, &mut nxt_l); std::mem::swap(&mut cur_r, &mut nxt_r);
            if let Some(s) = self.live.get_mut(i) { meter_fx(s, pin, level(cur_l, cur_r, n), fall, n, self.sr, live, ch, i); }
        }
        if !sound(std::slice::from_raw_parts(cur_l, n), std::slice::from_raw_parts(cur_r, n)) { return; }      // not a number: the sound as it came
        std::ptr::copy_nonoverlapping(cur_l, l.as_mut_ptr(), n);
        std::ptr::copy_nonoverlapping(cur_r, r.as_mut_ptr(), n);
    }
}

/// The chains by channel. `chs`: a bit per channel that has one (the callback routes those channels' MIDI here).
#[derive(Default)]
pub struct Rack { chains: BTreeMap<u8, Chain>, pub chs: Arc<AtomicU16>,
    /// A bit per channel whose chain is effects only (16: the master): the synth plays them through it (`Inserts`)
    ins_mask: u32,
    /// The app's meters: each effect's levels go to `Readings::au`
    pub meters: Option<noteline_core::sound::Meters>,
    /// The rigs' levels as their meters hold them
    rig_peak: [f32; RIGS],
    /// What the app's own sound goes through while a rig has no plugins loaded
    bare: Option<Chain>,
    /// Bumped each time a chain is put in or taken out (a plugin window checks it without looking further).
    pub gen: Arc<AtomicU64> }

impl Rack {
    /// The unit playing a channel's plugin (its slot in the chain) and its id, for its window.
    pub(crate) fn unit(&self, ch: u8, slot: usize) -> Option<(*mut c_void, String)> {
        let c = self.chains.get(&ch)?;
        Some((c.units.get(slot)?.au, c.spec.get(slot)?.id.clone()))
    }
    /// The same, to ask it things once the rack's lock is let go (its window closing).
    pub(crate) fn remote(&self, ch: u8, slot: usize) -> Option<(Remote, String)> {
        let c = self.chains.get(&ch)?;
        Some((c.units.get(slot)?.r.clone(), c.spec.get(slot)?.id.clone()))
    }

    /// Ready for the app's own sound on a rig with nothing else (nothing is allocated later).
    pub fn room(&mut self, sr: f64) { self.bare = Some(Chain::bare(sr)); }

    /// The tempo and the beat of the block to come, for the units that ask.
    pub fn at(&self, bpm: f64, beat: f64) {
        for u in self.chains.values().flat_map(|c| &c.units) {
            u.src.bpm.store(bpm.to_bits(), Ordering::Relaxed);
            u.src.beat.store(beat.to_bits(), Ordering::Relaxed);
        }
    }

    /// Count a block (the SOUNDS page animates an effect's drawing only while blocks come).
    pub fn tick(&self) { if let Some(m) = &self.meters { m.au.blocks.fetch_add(1, Ordering::Relaxed); } }

    /// Each chain gets its channel's messages of this block (frame, message) and plays into l / r.
    pub fn render(&mut self, evs: &[(usize, [u8; 3])], l: &mut [f32], r: &mut [f32]) -> [f32; 16] {
        let mut peaks = [0.0f32; 16];
        let (n, step) = (l.len().min(r.len()), MAX_FRAMES as usize);
        let live = self.meters.as_ref().map(|m| &m.au);
        for (ch, chain) in self.chains.iter_mut().filter(|(ch, c)| !c.insert && **ch < 16) {
            let p = &mut peaks[(*ch & 15) as usize];
            for base in (0..n).step_by(step) {               // a block longer than the units take: in pieces
                let e = (base + step).min(n);
                *p = p.max(unsafe { chain.render(*ch, evs, base, &mut l[base..e], &mut r[base..e], None, live, *ch, None) });
            }
        }
        peaks
    }

    /// Rig `k` plays its messages (all on channel 1) with its own gains, into l / r (the main mix), `bus` (the main reverb's
    /// left and right, then past it), and its meter shows it. `own`: the app's own sound in the instrument's place
    /// (`noteline_synth::Blown`). No allocation: the audio thread.
    #[allow(clippy::too_many_arguments)]
    pub fn render_rig(&mut self, k: usize, evs: &[(usize, [u8; 3])], gain: Gains, l: &mut [f32], r: &mut [f32], bus: &mut [Vec<f32>; 4], own: Option<(&[f32], &[f32])>) {
        let (n, step) = (l.len().min(r.len()), MAX_FRAMES as usize);
        let mut peak = 0.0f32;
        let live = self.meters.as_ref().map(|m| &m.au);
        let held = &mut self.rig_peak[k];
        let chain = match self.chains.get_mut(&rig_ch(k)) { Some(c) if own.is_some() || !c.insert => Some(c), _ => self.bare.as_mut().filter(|_| own.is_some()) };
        if let Some(chain) = chain {
            for base in (0..n).step_by(step) {
                let e = (base + step).min(n);
                let out = bus.each_mut().map(|b| &mut b[base..e]);
                peak = peak.max(unsafe { chain.render(0, evs, base, &mut l[base..e], &mut r[base..e], Some((gain, out)), live, rig_ch(k), own.map(|(a, b)| (&a[base..e], &b[base..e]))) });
            }
            *held *= 10f32.powf(-(n as f32 / chain.sr as f32));          // falls 20 dB a second, as the engine's meters
        } else { *held = 0.0; }
        *held = if peak.is_finite() { held.max(peak) } else { 0.0 };
        if let Some(m) = &self.meters { m.peaks[rig_ch(k) as usize].store(held.to_bits(), Ordering::Relaxed); }
    }
}

impl noteline_synth::Inserts for Rack {
    fn mask(&self) -> u32 { self.ins_mask }
    fn run(&mut self, ch: usize, l: &mut [f32], r: &mut [f32]) {
        let live = self.meters.as_ref().map(|m| &m.au);
        if let Some(c) = self.chains.get_mut(&(ch as u8)).filter(|c| c.insert) { unsafe { c.run(l, r, live, ch as u8) }; }
    }
}

/// The manager: every 10 ms (a setting is heard as its key goes down), the song's plugins against what plays; a changed chain is built here and swapped
/// in; changed presets / settings go to the units already there. Runs until `run` is cleared.
pub fn watch(app: Arc<Mutex<App>>, rack: Arc<Mutex<Rack>>, sr: f64, run: Arc<AtomicBool>) {
    let mut failed: BTreeMap<u8, Vec<Plug>> = BTreeMap::new();     // tried and failed: not again until it changes
    let mut known: Vec<String> = vec![];                          // ids whose settings the app has
    let mut info: Vec<(String, AuInfo)> = vec![];
    let mut values: Vec<((u8, usize), Vec<f32>)> = vec![];
    let mut texts: Vec<((u8, usize), Vec<String>)> = vec![];
    // what the rack holds: this thread is the only one that changes it, so it keeps its own copy (the rack's lock,
    // which the audio callback needs every block, is taken only to change something)
    let mut have: BTreeMap<u8, Vec<Plug>> = BTreeMap::new();
    // read once more a moment after a change: some (Surge) say what a setting is only once they have played a block
    let mut again: Option<std::time::Instant> = None;
    while run.load(Ordering::Relaxed) {
        let want = {
            let a = app.lock().unwrap_or_else(|e| e.into_inner());
            // the song's, and the rigs beside them; copied only when there is something to do (it looks 100 times a second)
            let rigs = || (0..RIGS).filter_map(|k| Some((rig_ch(k), a.rig_chain(k)?)));
            let same = a.song.plugins.len() + rigs().count() == have.len()
                && a.song.plugins.iter().all(|(c, p)| have.get(c) == Some(p)) && rigs().all(|(c, p)| have.get(&c).is_some_and(|h| h == p));
            if same && !again.is_some_and(|t| t <= std::time::Instant::now()) { None }
            else { let mut w = a.song.plugins.clone(); for (c, p) in rigs() { w.insert(c, p.clone()); } Some((w, !same)) }
        };
        if let Some((want, changed)) = want {
            again = changed.then(|| std::time::Instant::now() + Duration::from_millis(100));
            let mut built: Vec<(u8, Option<Chain>)> = vec![];
            for (ch, spec) in &want {
                let same_units = have.get(ch).is_some_and(|h| h.len() == spec.len() && h.iter().zip(spec).all(|(a, b)| a.id == b.id));
                if same_units || failed.get(ch) == Some(spec) { continue; }
                let s = spec.clone();
                let Some(made) = on_main(&run, move || Chain::build(&s, sr)) else { break };
                match made {
                    Ok(c) => { failed.remove(ch); built.push((*ch, Some(c))); }
                    Err(e) => { eprintln!("Audio Unit on {}: {e}", rig_of(*ch).map_or_else(|| format!("channel {}", ch + 1), |k| KINDS[k].page.to_string())); failed.insert(*ch, spec.clone()); built.push((*ch, None)); }
                }
            }
            let mut old = vec![];
            // what to set on units already playing, and whom to ask what they offer: done after the lock is let go
            let mut changes: Vec<(Remote, Plug, Plug)> = vec![];
            let mut ask: Vec<(u8, usize, Remote, String)> = vec![];
            {
                let mut r = rack.lock().unwrap_or_else(|e| e.into_inner());
                if !built.is_empty() { r.gen.fetch_add(1, Ordering::Relaxed); }
                for (ch, c) in built { if let Some(o) = match c { Some(c) => r.chains.insert(ch, c), None => r.chains.remove(&ch) } { old.push(o); } }
                let gone: Vec<u8> = r.chains.keys().copied().filter(|c| !want.contains_key(c)).collect();
                if !gone.is_empty() { r.gen.fetch_add(1, Ordering::Relaxed); }
                for ch in gone { if let Some(o) = r.chains.remove(&ch) { old.push(o); } }
                // the same plugins with another preset or settings: set on them
                for (ch, chain) in r.chains.iter_mut() {
                    if let Some(spec) = want.get(ch) {
                        if chain.spec != *spec {
                            for ((u, o), p) in chain.units.iter().zip(&chain.spec).zip(spec) { changes.push((u.r.clone(), o.clone(), p.clone())); }
                            chain.spec = spec.clone();
                        }
                    }
                }
                have = r.chains.iter().map(|(c, ch)| (*c, ch.spec.clone())).collect();
                // a chain that failed counts as had until the song changes it (not tried every time)
                for (ch, spec) in &failed { if want.get(ch) == Some(spec) { have.insert(*ch, spec.clone()); } }
                // the channels whose MIDI the rack plays (an instrument first), and those the synth plays through effects
                let bits = r.chains.iter().filter(|(c, ch)| !ch.insert && **c < 16).fold(0u16, |b, (c, _)| b | 1 << c);
                r.chs.store(bits, Ordering::Relaxed);
                r.ins_mask = r.chains.iter().filter(|(_, ch)| ch.insert).fold(0u32, |b, (c, _)| b | 1 << c);
                for (ch, chain) in &r.chains {
                    for (i, (u, p)) in chain.units.iter().zip(&chain.spec).enumerate() { ask.push((*ch, i, u.r.clone(), p.id.clone())); }
                }
            }
            // the lock let go: a preset or a state can take a while to set (the callback goes on playing meanwhile)
            for (u, o, p) in &changes { unsafe { u.apply_diff(o, p) }; }
            // what the units offer and what they are set to now, for the SOUNDS page
            for (ch, i, u, id) in ask {
                if !known.contains(&id) { info.push((id.clone(), unsafe { u.info() })); known.push(id); }
                let v = unsafe { u.values() };
                texts.push(((ch, i), unsafe { u.texts(&v) }));
                values.push(((ch, i), v));
            }
            drop(old);                                          // the old units go here, not in the callback
            let mut a = app.lock().unwrap_or_else(|e| e.into_inner());
            for (id, i) in info.drain(..) { a.shell.au_info.insert(id, i); }
            a.shell.au_values = values.drain(..).collect();
            a.shell.au_texts = texts.drain(..).collect();
            a.shell.redraw.set(true);
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// For a look at what a plugin offers (NOTELINE_AU=list): every instrument and effect with its settings and presets.
pub fn print_all() {
    for ty in ["aumu", "aufx"] {
        for (id, name) in list(ty) {
            println!("{id}  {name}");
            if std::env::var("NOTELINE_AU_DETAIL").is_ok_and(|w| name.contains(&w)) {
                if let Ok(u) = unsafe { Unit::new(&id, 48000.0) } {
                    for q in u.params.iter() {
                        let t = |v: f32| unsafe { u.text(q.id, v) }.unwrap_or("-".into());
                        let mid = q.min + (q.max - q.min) * 0.5;
                        println!("    {:>10} {:<24} {}..{} def {}  unit {} flags {:08x} clump {}  [{} | {} | {} | {}]{}", q.id, q.name, q.min, q.max, q.default, q.unit, q.flags, q.clump,
                            t(q.min), t(mid), t(q.max), t(q.default), if q.names.is_empty() { String::new() } else { format!("  names: {}", q.names.join(", ")) });
                    }
                    for (n, p) in unsafe { u.presets() } { println!("    preset {n}: {p}"); }
                }
            }
        }
    }
}

/// The plugins' own windows drawn to PNGs (NOTELINE_AU=shot, NOTELINE_AU_SHOT=a part of their names, NOTELINE_AU_OUT=a
/// folder, default target/au-shots): to see what a plugin looks like without opening it.
pub fn shot_all() {
    let want = std::env::var("NOTELINE_AU_SHOT").unwrap_or_default();
    let out = std::env::var("NOTELINE_AU_OUT").unwrap_or("target/au-shots".into());
    let _ = std::fs::create_dir_all(&out);
    unsafe { noteline_mac::msg![noteline_mac::Id; noteline_mac::class(b"NSApplication\0"), b"sharedApplication\0"]; }
    for (id, name) in list("aufx").into_iter().chain(list("aumu")) {
        if !name.contains(&want) { continue; }
        let Ok(u) = (unsafe { Unit::new(&id, 48000.0) }) else { eprintln!("{name}: would not open"); continue };
        let path = format!("{out}/{}.png", name.replace(['/', ' '], "_"));
        let ok = unsafe { crate::auwin::shot(u.au, &path) };
        println!("{name}: {}", if ok { path.as_str() } else { "no picture" });
    }
}

/// How a plugin writes each setting's value, read from its own window (NOTELINE_AU=sweep NOTELINE_AU_SHOT=name;
/// NOTELINE_AU_STEPS=n points, default 21): each setting from its minimum to its maximum, the others at their
/// defaults, and the text that changed in the window printed: `param <id> <name> <value> | text | text`.
pub fn sweep() {
    let want = std::env::var("NOTELINE_AU_SHOT").unwrap_or_default();
    let steps: usize = std::env::var("NOTELINE_AU_STEPS").ok().and_then(|s| s.parse().ok()).unwrap_or(21);
    let only = std::env::var("NOTELINE_AU_PARAM").ok();
    unsafe { noteline_mac::msg![noteline_mac::Id; noteline_mac::class(b"NSApplication\0"), b"sharedApplication\0"]; }
    let Some((id, name)) = list("aufx").into_iter().find(|(_, n)| n.contains(&want)) else { eprintln!("no {want}"); return };
    let Ok(u) = (unsafe { Unit::new(&id, 48000.0) }) else { eprintln!("{name}: would not open"); return };
    let Some(look) = (unsafe { crate::auwin::Looker::new(u.au) }) else { eprintln!("{name}: no view"); return };
    let key = |t: &(String, f32, f32, f32, f32)| (t.0.clone(), (t.1 * 200.0) as i32, (t.2 * 200.0) as i32);
    println!("plugin {id} {name}");
    for q in u.params.iter() {
        if only.as_ref().is_some_and(|o| !q.name.eq_ignore_ascii_case(o)) { continue; }
        unsafe {
            for p in u.params.iter() { AudioUnitSetParameter(u.au, p.id, GLOBAL, 0, p.default, 0); }
            look.wait(0.3);
            let shown = look.read();
            println!("base {} | {}", q.name, shown.iter().map(|t| format!("{} @{:.2},{:.2}", t.0, t.1, t.2)).collect::<Vec<_>>().join(" | "));
            let base: Vec<_> = shown.iter().map(key).collect();
            for k in 0..steps {
                let v = q.min + (q.max - q.min) * k as f32 / (steps - 1) as f32;
                AudioUnitSetParameter(u.au, q.id, GLOBAL, 0, v, 0);
                look.wait(0.2);
                let now = look.read();
                let changed: Vec<String> = now.iter().filter(|t| !base.contains(&key(t))).map(|t| format!("{} @{:.2},{:.2}", t.0, t.1, t.2)).collect();
                println!("param {} {} {v:.5} | {}", q.id, q.name, changed.join(" | "));
            }
        }
    }
}

/// A check without the audio device (NOTELINE_AU=render): the piano demo four times round through its plugins into
/// target/frames/piano_demo.wav (or $NOTELINE_AU_WAV), with its level.
/// A check of Audio Unit effects on the built-in sounds (NOTELINE_AU=insert, NOTELINE_AU_SHOT=a part of the effect's
/// name, default Supermassive): the metal demo's lead through it on its channel, then on the master; levels printed.
pub fn insert_check() {
    use noteline_core::model::{Song, MASTER_CH};
    use noteline_synth::Synth;
    let want = std::env::var("NOTELINE_AU_SHOT").unwrap_or("Supermassive".into());
    let Some((id, name)) = list("aufx").into_iter().find(|(_, n)| n.contains(&want)) else { eprintln!("no {want}"); return };
    let sr = 48000.0;
    for at in [None, Some(2u8), Some(MASTER_CH)] {
        let mut song = Song::metal_demo();
        let mut rack = Rack { meters: Some(noteline_core::sound::new_meters()), ..Default::default() };
        if let Some(ch) = at {
            let spec = vec![Plug::new(&id, &name)];
            match Chain::build(&spec, sr) { Ok(c) => { rack.chains.insert(ch, c); } Err(e) => { eprintln!("{e}"); return; } }
            rack.ins_mask = 1 << ch;
            song.plugins.insert(ch, spec);
        }
        let mut synth = Synth::new(sr as f32);
        synth.follow(&song);
        let (mut l, mut r) = (vec![0.0f32; 512], vec![0.0f32; 512]);
        // a note on the lead (channel 3), held a quarter second, then four seconds of tail
        let (mut held, mut tail) = (0.0f32, 0.0f32);
        for b in 0..(4.5 * sr / 512.0) as usize {
            let evs: Vec<(usize, [u8; 3])> = match b { 0 => vec![(0, [0x92, 64, 110])], 23 => vec![(0, [0x82, 64, 0])], _ => vec![] };
            synth.render_events_ins(&mut l, &mut r, &evs, None, Some(&mut rack));
            let p = l.iter().chain(&r).fold(0.0f32, |a, x| a.max(x.abs()));
            if b < 23 { held = held.max(p) } else if b > (2.0 * sr / 512.0) as usize { tail = tail.max(p) }
        }
        let live = rack.meters.as_ref().map(|m| m.au.get(at.unwrap_or(0), 0)).unwrap_or_default();
        println!("{:<12} held {:6.1} dB, after 2 s {:6.1} dB   live {:?}", match at { None => "dry".into(), Some(16) => format!("{name} on master").chars().take(12).collect(), Some(c) => format!("on ch {}", c + 1) },
            20.0 * held.max(1e-9).log10(), 20.0 * tail.max(1e-9).log10(), live);
    }
}

pub fn render_check() {
    use noteline_core::model::Song;
    use noteline_core::player::Player;
    // the states it saves go to a test library, never yours
    if std::env::var_os("NOTELINE_LIBRARY").is_none() { std::env::set_var("NOTELINE_LIBRARY", "target/test-songs/au"); }
    let (sr, song, bars) = (48000.0, Song::piano_demo(), 4);
    let mut rack = Rack::default();
    for (ch, spec) in &song.plugins {
        let mut spec = if std::env::var("NOTELINE_AU_DRY").is_ok() { spec[..1].to_vec() } else { spec.clone() };   // the instrument alone
        if std::env::var("NOTELINE_AU_OFF").is_ok() { for p in spec.iter_mut().skip(1) { p.bypass = true; } }    // the effects switched off
        let spec = &spec;
        match Chain::build(spec, sr) { Ok(c) => { rack.chains.insert(*ch, c); } Err(e) => { eprintln!("{e}"); return; } }
    }
    for (ch, c) in &rack.chains {
        for (u, spec) in c.units.iter().zip(&c.spec) {
            let (i, v) = unsafe { (u.info(), u.values()) };
            match unsafe { cocoa_ui(u.au) } {
                Some((url, cls)) => unsafe {
                    use noteline_mac::{class, msg, Id};
                    let path = msg![Id; url as Id, b"path\0"];
                    let bundle = msg![Id; class(b"NSBundle\0"), b"bundleWithURL:\0", url as Id => Id];
                    let found = !bundle.is_null() && !msg![Id; bundle, b"classNamed:\0", cls as Id => Id].is_null();
                    println!("  own view: {} in {} ({})", cf_string(cls), cf_string(path), if found { "found" } else { "class not found" });
                    let c = noteline_mac::class(format!("{}\0", cf_string(cls)).as_bytes());
                    if !c.is_null() {
                        let f = msg![Id; msg![Id; c, b"alloc\0"], b"init\0"];
                        let v = msg![Id; f, b"uiViewForAudioUnit:withSize:\0", u.au => *mut c_void, noteline_mac::Pt { x: 640.0, y: 480.0 } => noteline_mac::Pt];
                        println!("  view: {}", if v.is_null() { "nil".to_string() } else { let r = noteline_mac::bounds(v); format!("{}x{}", r.w, r.h) });
                    }
                },
                None => println!("  own view: none (kAudioUnitProperty_CocoaUI)"),
            }
            // its state, saved and set back: the same again
            let st = unsafe { save_state(u.au) };
            unsafe { set_state(u.au, &st) };
            println!("  state {st} ({} bytes), set back: {}", std::fs::metadata(states_dir().join(&st)).map_or(0, |m| m.len()), if unsafe { hash(&state_bytes(u.au)) } == st { "the same" } else { "differs" });
            println!("channel {} {}: {} settings, {} presets{}", ch + 1, spec.name, i.params.len(), i.presets.len(),
                spec.params.iter().map(|(k, w)| format!(", {k} {w} → {:.2}", i.params.iter().position(|q| q.name == *k).map_or(f32::NAN, |n| v[n]))).collect::<String>());
        }
    }
    let mut p = Player::default();
    let t0 = 0.1;
    p.start_at(&song, 0, 0.0, t0);
    let total = ((t0 + bars as f64 * song.bar_dur() + 4.0) * sr) as usize;
    let block: usize = std::env::var("NOTELINE_AU_BLOCK").ok().and_then(|b| b.parse().ok()).unwrap_or(512);
    let mut times = vec![];
    let (mut l, mut r) = (vec![0.0f32; total], vec![0.0f32; total]);
    let mut at = 0;
    let (mut spent, mut worst) = (0.0f64, 0.0f64);
    while at < total {
        let n = block.min(total - at);
        let (start, end) = (at as f64 / sr, (at + n) as f64 / sr);
        let stop = start >= t0 + bars as f64 * song.bar_dur();
        if stop && p.playing { p.stop(start); }
        if !stop { p.schedule(&song, end); }
        let evs: Vec<(usize, [u8; 3])> = p.drain(end).into_iter().map(|e| ((((e.t - start) * sr).round().max(0.0) as usize).min(n - 1), e.msg)).collect();
        let t = std::time::Instant::now();
        rack.render(&evs, &mut l[at..at + n], &mut r[at..at + n]);
        let dt = t.elapsed().as_secs_f64();
        (spent, worst) = (spent + dt, worst.max(dt));
        times.push(dt);
        at += n;
    }
    let block_s = block as f64 / sr;
    println!("plugins' CPU: {:.1} % of one core on average, worst block {:.2} ms of its {:.1} ms ({:.0} %)",
        100.0 * spent / (total as f64 / sr), worst * 1e3, block_s * 1e3, 100.0 * worst / block_s);
    let first = times[0];
    times.sort_by(|a, b| a.total_cmp(b));
    let pct = |q: f64| times[((times.len() - 1) as f64 * q) as usize] * 1e3;
    println!("  first block {:.2} ms; 99 % of blocks under {:.2} ms, 99.9 % under {:.2} ms; {} of {} blocks over half their time",
        first * 1e3, pct(0.99), pct(0.999), times.iter().filter(|t| **t > block_s / 2.0).count(), times.len());
    let peak = l.iter().chain(&r).fold(0.0f32, |m, v| m.max(v.abs()));
    let rms = (l.iter().chain(&r).map(|v| v * v).sum::<f32>() / (2 * l.len()) as f32).sqrt();
    let tail = (total - (2.0 * sr) as usize)..total;
    let tail_rms = (l[tail.clone()].iter().chain(&r[tail]).map(|v| v * v).sum::<f32>() / (4.0 * sr as f32)).sqrt();
    println!("last 2 s (after the notes): rms {:.1} dBFS", 20.0 * tail_rms.max(1e-9).log10());
    println!("piano demo through its plugins: peak {:.1} dBFS, rms {:.1} dBFS", 20.0 * peak.max(1e-9).log10(), 20.0 * rms.max(1e-9).log10());
    let path = std::env::var("NOTELINE_AU_WAV").unwrap_or_else(|_| "target/frames/piano_demo.wav".into());
    write_wav(&path, &l, &r, sr);
}

fn write_wav(path: &str, l: &[f32], r: &[f32], sr: f64) {
    let mut wav = Vec::with_capacity(44 + l.len() * 4);
    let pcm: Vec<i16> = l.iter().zip(r).flat_map(|(a, b)| [*a, *b]).map(|v| (v.clamp(-1.0, 1.0) * 32767.0) as i16).collect();
    let len = (pcm.len() * 2) as u32;
    wav.extend_from_slice(b"RIFF"); wav.extend_from_slice(&(36 + len).to_le_bytes()); wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    for v in [1u16, 2] { wav.extend_from_slice(&v.to_le_bytes()); }
    for v in [sr as u32, sr as u32 * 4] { wav.extend_from_slice(&v.to_le_bytes()); }
    for v in [4u16, 16] { wav.extend_from_slice(&v.to_le_bytes()); }
    wav.extend_from_slice(b"data"); wav.extend_from_slice(&len.to_le_bytes());
    for s in pcm { wav.extend_from_slice(&s.to_le_bytes()); }
    let _ = std::fs::write(path, wav);
    println!("wrote {path}");
}

/// A rig as the app has it (NOTELINE_AU=rig, NOTELINE_AU_SHOT=EWI or SL88), without the instrument: its plugins loaded, then
/// a phrase (with breath, CC 2, for the EWI; chords with the pedal for the SL88) into target/frames/rig.wav, with levels.
pub fn rig_check() {
    let want = std::env::var("NOTELINE_AU_SHOT").unwrap_or_default();
    let Some(kind) = KINDS.iter().find(|k| k.name.eq_ignore_ascii_case(&want)).or(KINDS.first()) else { return };
    let k = KINDS.iter().position(|x| x.name == kind.name).unwrap_or(0);
    let text = std::fs::read_to_string(noteline_core::library::default_root().join(kind.file)).unwrap_or_default();
    let Some(mut rig) = noteline_core::rig::Rig::from_text(&text).filter(|r| r.has_instrument()) else { eprintln!("no instrument on {}", kind.page); return };
    if std::env::var("NOTELINE_AU_DRY").is_ok() { rig.chain.truncate(1); }     // the instrument alone
    // NOTELINE_AU_DUCK=80: FX STEP BACK
    if let Some(v) = std::env::var("NOTELINE_AU_DUCK").ok().and_then(|v| v.parse().ok()) { rig.set("duck", v); }
    // NOTELINE_AU_SET="Mix=0.2 LowCut=0.1": settings of the last effect tried on top
    if let (Ok(set), Some(p)) = (std::env::var("NOTELINE_AU_SET"), rig.chain.last_mut()) {
        for (k, v) in set.split_whitespace().filter_map(|x| x.split_once('=')) { if let Ok(v) = v.parse() { p.params.retain(|q| q.0 != k); p.params.push((k.into(), v)); } }
    }
    let (sr, block) = (48000.0, 256usize);
    let chain = match Chain::build(&rig.chain, sr) { Ok(c) => c, Err(e) => { eprintln!("{e}"); return } };
    for (u, p) in chain.units.iter().zip(&chain.spec) {
        println!("{}: {} settings, state {}", p.name, u.params.len(), if p.state.is_empty() { "none" } else if unsafe { hash(&state_bytes(u.au)) } == p.state { "read back the same" } else { "taken" });
        for (n, name) in unsafe { u.presets() } { if Some(n) == p.preset { println!("  preset {n}: {name}"); } }
        if !p.is_instrument() { for (q, v) in u.params.iter().zip(unsafe { u.values() }) { println!("  {:<16} {v:.4}", q.name); } }
    }
    let said: Vec<Vec<f32>> = chain.units.iter().map(|u| unsafe { u.values() }).collect();
    // NOTELINE_AU_OWN=<a sound's name>: one of the app's own in the instrument's place, through the same effects
    let mut own = noteline_synth::Blown::new(sr as f32, block);
    if let Ok(name) = std::env::var("NOTELINE_AU_OWN") {
        let mut a = noteline_core::app::App::new(noteline_core::model::Song::demo());
        a.shell.sound_params = noteline_synth::params;
        rig.own.on = true;
        a.set_rigs([rig.clone(), Default::default()]);
        let Some(at) = a.own_columns().into_iter().flat_map(|c| c.1).find(|i| { a.rigs[0].own.preset = *i; a.own_name().trim_end_matches(" *").eq_ignore_ascii_case(&name) }) else { eprintln!("no sound called {name}"); return };
        a.rigs[0].own.preset = at;
        // NOTELINE_AU_ECHO=<a delay patch's name>: that one on it, all of it
        if let Some(m) = std::env::var("NOTELINE_AU_ECHO").ok().and_then(|n| noteline_core::delays::PATCHES.iter().position(|p| p.name == n)) {
            a.rigs[0].own.set.extend([("d_mode".to_string(), (noteline_core::delays::PLAIN + m) as f32), ("d_mix".to_string(), 100.0)]);
        }
        // NOTELINE_AU_OWNSET="d_duck=0": the sound's settings
        if let Ok(set) = std::env::var("NOTELINE_AU_OWNSET") { for (k, v) in set.split_whitespace().filter_map(|x| x.split_once('=')) { if let Ok(v) = v.parse() { a.rigs[0].own.set.insert(k.into(), v); } } }
        a.rigs_changed();
        own.follow(a.own_playing());
        println!("{}: {name}", noteline_core::rig::OWN_NAME);
    }
    let ins = RigIn::new(&rig);
    let mut rack = Rack::default();
    rack.chains.insert(rig_ch(k), chain);
    rack.room(sr);
    // NOTELINE_AU_STEPS=1 (the EWI's): one note held while the breath goes up in steps of a second (16, 32 … 112, 127), then the
    // lower thumb plate (CC 11) a second at 64 and at 127: what a sound does with them, to set another one beside it
    let steps = kind.wind && std::env::var("NOTELINE_AU_STEPS").is_ok();
    // NOTELINE_AU_OCTAVES=1: the A of each octave, A1 to A6 as heard, a second and a half each at 80 (breath 100): how bright
    // and how loud an instrument is over its range
    let octs = std::env::var("NOTELINE_AU_OCTAVES").is_ok();
    let low: [[u8; 1]; 6] = std::array::from_fn(|i| [(33 + 12 * i as i32 - rig.transpose) as u8]);
    let octaves: Vec<(f64, f64, &[u8])> = low.iter().enumerate().map(|(i, n)| (1.5 * i as f64, 1.5 * i as f64 + 1.3, &n[..])).collect();
    // NOTELINE_AU_SLURS=1: two notes a tritone apart in turn, slurred, three a second, 14 in each of five octaves (A1 .. A5): how far
    // the note left behind lies under the one playing (wind_check's CLEAR, through the effects)
    let slurs = std::env::var("NOTELINE_AU_SLURS").is_ok();
    let pair: Vec<[u8; 1]> = (0..70).map(|i| [(33 + 12 * (i / 14) + 6 * (i % 2) - rig.transpose) as u8]).collect();
    let pairs: Vec<(f64, f64, &[u8])> = pair.iter().enumerate().map(|(i, n)| (0.32 * i as f64, 0.32 * (i + 1) as f64, &n[..])).collect();
    let octs = octs || slurs;
    let total = (if slurs { 22.4 } else if steps { 12.0 } else { 9.0 } * sr) as usize;
    let (mut l, mut r, mut evs) = (vec![0.0f32; total], vec![0.0f32; total], Vec::with_capacity(1024));
    let mut bus: [Vec<f32>; 4] = std::array::from_fn(|_| vec![0.0; block]);
    // (at, until, fingered)
    let notes: &[(f64, f64, &[u8])] = if slurs { &pairs } else if octs { &octaves } else if steps { &[(0.02, 10.0, &[81])] } else if kind.wind { &[(0.5, 1.2, &[72]), (1.2, 1.9, &[74]), (1.9, 2.6, &[76]), (2.6, 5.0, &[79])] } else { &[(0.5, 1.2, &[48, 60, 64, 67, 71]), (1.4, 2.4, &[45, 60, 64, 67]), (2.6, 5.0, &[41, 57, 60, 64, 67])] };
    let mut on: &[u8] = &[];
    let (mut spent, mut worst) = (0.0f64, 0.0f64);
    for at in (0..total).step_by(block) {
        let (t, n) = (at as f64 / sr, block.min(total - at));
        let now = notes.iter().find(|x| t >= x.0 && t < x.1).map_or(&[][..], |x| x.2);
        if steps {
            let k = t as usize;
            ins.play([0xB0, 2, if k < 8 { ((k + 1) * 16).min(127) as u8 } else if k < 10 { 127 } else { 0 }]);
            ins.play([0xB0, 11, match k { 8 => 64, 9 => 127, _ => 0 }]);
        } else if kind.wind && octs {
            ins.play([0xB0, 2, 100]);
        } else if kind.wind {
            let breath = if !(0.5..5.0).contains(&t) { 0.0 } else if t < 2.6 { ((t - 0.5) * 3.0).min(1.0) * 0.7 } else { 0.4 + 0.55 * ((t - 2.6) * std::f64::consts::PI / 2.4).sin() };
            ins.play([0xB0, 2, (breath * 127.0) as u8]);
        }
        if now != on {
            for x in now { ins.play([0x90, *x, if kind.wind { 100 } else { 80 }]); }
            for o in on { ins.play([0x80, *o, 0]); }
            on = now;
        }
        evs.clear();
        ins.take(&mut evs);
        for b in &mut bus { b.fill(0.0); }
        let s = std::time::Instant::now();
        rack.render_rig(k, &evs, ins.gains(), &mut l[at..at + n], &mut r[at..at + n], &mut bus, own.play(&evs, n));
        let dt = s.elapsed().as_secs_f64();
        for i in 0..n { l[at + i] += bus[2][i]; r[at + i] += bus[3][i]; }
        (spent, worst) = (spent + dt, worst.max(dt));
    }
    let db = |a: f64, b: f64| { let w = (a * sr) as usize..(b * sr) as usize; 10.0 * ((l[w.clone()].iter().chain(&r[w]).map(|v| (v * v) as f64).sum::<f64>() / ((b - a) * sr * 2.0)).max(1e-12)).log10() };
    println!("before the first note {:.1} dBFS · the phrase {:.1} · the last notes {:.1} · just after {:.1} · 3 s after {:.1}", db(0.0, 0.5), db(0.7, 2.5), db(3.2, 4.5), db(5.0, 5.5), db(8.0, 9.0));
    println!("peak {:.1} dBFS (before the master) · {:.1} % of a core, worst block {:.2} of {:.1} ms", 20.0 * l.iter().chain(&r).fold(1e-9f32, |m, v| m.max(v.abs())).log10(), 100.0 * spent / 9.0, worst * 1e3, 1e3 * block as f64 / sr);
    // (louder than full scale before the master: the file turned down by whole 6 dB steps, not clipped)
    let top = l.iter().chain(&r).fold(0.0f32, |m, v| m.max(v.abs()));
    let mut down = 1.0f32;
    while top * down > 1.0 { down *= 0.5; }
    if down < 1.0 { println!("the file is {:.0} dB down", 20.0 * down.log10()); for v in l.iter_mut().chain(&mut r) { *v *= down; } }
    write_wav(&std::env::var("NOTELINE_AU_WAV").unwrap_or_else(|_| "target/frames/rig.wav".into()), &l, &r, sr);
    // what each said its settings were when just loaded, against now; and one changed, then given back (BKSP on the page)
    let apart = |a: &[f32], b: &[f32]| a.iter().zip(b).filter(|(x, y)| (*x - *y).abs() > 1e-3 * x.abs().max(1.0)).count();
    let Some(chain) = rack.chains.get(&rig_ch(k)) else { return };
    let units: Vec<Remote> = chain.units.iter().map(|u| u.r.clone()).collect();
    for ((u, p), said) in units.iter().zip(&rig.chain).zip(&said) {
        let now = unsafe { u.values() };
        let Some((i, q)) = u.params.iter().enumerate().find(|(i, q)| (now[*i] - q.default).abs() > 0.05 * (q.max - q.min).abs()) else { continue };
        let mut other = p.clone();
        other.params.push((q.name.clone(), if now[i] > (q.min + q.max) / 2.0 { q.min } else { q.max }));
        // (a block played after each: some say what a setting is only then)
        let mut set = |from: &Plug, to: &Plug| { unsafe { u.apply_diff(from, to) }; rack.render_rig(k, &[], ins.gains(), &mut l[..block], &mut r[..block], &mut bus, None); let v = unsafe { u.values() }; v[i] };
        let (changed, back) = (set(p, &other), set(&other, p));
        println!("{}: {} of {} settings read otherwise after playing than when just loaded · {} {:.3} → {changed:.3} → given back {back:.3} (its default {:.3})", p.name, apart(said, &now), now.len(), q.name, now[i], q.default);
    }
}


/// The SAMPLE page's renderer (`Shell.capture`): channels `chs` played together as they play here, each its Audio Unit
/// instrument and effects (made on the main thread, its saved state restored: a Kontakt patch comes back as it was) or
/// its built-in sound through its effects, their sounds mixed, with the master's (its effects too) or dry. Off the audio
/// thread: a rack and a synth of its own.
pub fn capture_render(song: &noteline_core::model::Song, chs: &[u8], rate: u32, master: bool) -> Result<Box<dyn noteline_core::capture::Render>, String> {
    use noteline_core::model::MASTER_CH;
    static RUN: AtomicBool = AtomicBool::new(true);
    let song = noteline_synth::capture_song(song, master);
    let mut rack = Rack::default();
    for &c in chs.iter().chain(master.then_some(&MASTER_CH)) {
        let Some(spec) = song.plugins.get(&c).filter(|s| !s.is_empty()).cloned() else { continue };
        let s = spec.clone();
        let chain = on_main(&RUN, move || Chain::build(&s, rate as f64)).ok_or("the app is closing")?
            .map_err(|e| format!("{}: {e}", spec[0].name))?;
        if chain.insert { rack.ins_mask |= 1 << c; }
        rack.chains.insert(c, chain);
    }
    // the channels an Audio Unit instrument plays (their notes go to the rack, not the synth)
    let au: u16 = chs.iter().filter(|c| rack.chains.get(c).is_some_and(|ch| !ch.insert)).fold(0, |m, c| m | 1 << c);
    let patches = noteline_synth::patches(&song);
    if let Some(c) = chs.iter().find(|c| au & (1 << **c) == 0 && patches.get(**c as usize).is_none_or(|p| *p == noteline_synth::Patch::Off)) {
        return Err(format!("channel {} plays nothing here", c + 1));
    }
    let mut synth = noteline_synth::Synth::new(rate as f32);
    synth.follow(&song);
    let multis = chs.iter().filter(|c| au & (1 << **c) == 0 && patches[**c as usize] == noteline_synth::Patch::Multi).filter_map(|c| song.multis.get(c).cloned()).collect();
    let n = MAX_FRAMES as usize;
    Ok(Box::new(Capture { rack, synth, song, au, multis, al: vec![0.0; n], ar: vec![0.0; n], warm: 0, beat: 0.0 }))
}

struct Capture { rack: Rack, synth: noteline_synth::Synth, song: noteline_core::model::Song,
    /// a bit per channel an Audio Unit instrument plays
    au: u16,
    multis: Vec<String>, al: Vec<f32>, ar: Vec<f32>,
    /// frames played while getting ready (a plugin loading its samples is given a moment)
    warm: usize,
    /// quarters played so far, for the units in time with the song
    beat: f64 }

impl noteline_core::capture::Render for Capture {
    fn render(&mut self, evs: &[(usize, [u8; 3])], l: &mut [f32], r: &mut [f32]) {
        l.fill(0.0);
        r.fill(0.0);
        self.rack.at(self.song.bpm, self.beat);
        self.beat += l.len() as f64 / self.synth.sample_rate() as f64 * self.song.bpm / 60.0;
        let n = l.len().min(self.al.len());
        let (al, ar) = (&mut self.al[..n], &mut self.ar[..n]);
        al.fill(0.0);
        ar.fill(0.0);
        // the Audio Unit instruments into al / ar, mixed in by the synth before the master with its own channels' sound
        let peaks = if self.au != 0 { self.rack.render(evs, al, ar) } else { [0.0; 16] };
        let au = self.au;
        let own: Vec<(usize, [u8; 3])> = evs.iter().filter(|(_, m)| au & (1 << (m[0] & 15)) == 0).copied().collect();
        let ins: Option<&mut (dyn noteline_synth::Inserts + 'static)> = if self.rack.ins_mask != 0 { Some(&mut self.rack) } else { None };
        let ext = if au != 0 { Some((&al[..], &ar[..], peaks)) } else { None };
        self.synth.render_events_ins(&mut l[..n], &mut r[..n], &own, ext, ins);
    }
    fn ready(&mut self) -> bool {
        self.synth.follow(&self.song);
        if !self.multis.iter().all(|p| noteline_synth::multi::bank::get(p).is_some()) { return false; }
        // an Audio Unit: a second of silence first (sample players load on their own threads)
        self.warm += 256;
        self.au == 0 || self.warm >= 48_000
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_block_with_one_bad_sample_is_not_sound() {
        let good = [0.5f32, -1.0, 0.0, 1e30];
        assert!(super::sound(&good, &good));
        for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] { assert!(!super::sound(&good, &[0.0, bad, 0.0]), "{bad}"); }
    }
}

/// How much of the dry sound each installed effect lets through at each Mix (NOTELINE_AU=mixlaw): its own answer to a burst of
/// noise before anything of the reverb comes, and how much is left of it with that taken out.
pub fn mix_law() {
    let (sr, n) = (48000.0, 256usize);
    let mut seed = 1u32;
    let x: Vec<f32> = (0..n).map(|_| { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed as f32 / u32::MAX as f32 - 0.5) * 0.4 }).collect();
    for (id, name) in list("aufx").into_iter().filter(|(_, n)| ["Valhalla", "BigSky", "Blackhole"].iter().any(|w| n.contains(w))) {
        let Ok(u) = (unsafe { Unit::new(&id, sr) }) else { continue };
        let Some(q) = u.params.iter().find(|q| { let m = q.name.to_lowercase(); m == "mix" || m == "dry/wet" || m == "blend" || m.contains("mix") }) else { println!("{name} ({id}): no mix: {:?}", u.params.iter().map(|q| &q.name).take(12).collect::<Vec<_>>()); continue };
        let mut lat = 0f64;
        let mut size = 8u32;
        unsafe { AudioUnitGetProperty(u.au, 12, GLOBAL, 0, &mut lat as *mut _ as *mut c_void, &mut size); }
        println!("{name} ({id}): \"{}\" {}..{} latency {lat}", q.name, q.min, q.max);
        for m in [0.0, 0.1, 0.153, 0.25, 0.4, 0.5, 0.6, 0.75, 0.9, 1.0] {
            let Ok(c) = Chain::build(&[Plug::new(&id, &name)], sr) else { continue };
            let mut c = c;
            unsafe { AudioUnitSetParameter(c.units[0].au, q.id, GLOBAL, 0, q.min + (q.max - q.min) * m, 0); }
            let (mut l, mut r);
            for _ in 0..200 { l = vec![0.0; n]; r = vec![0.0; n]; unsafe { c.run(&mut l, &mut r, None, 0) }; }
            l = x.clone(); r = x.iter().map(|v| -v * 0.5).collect::<Vec<_>>();
            unsafe { c.run(&mut l, &mut r, None, 0) };
            let fit = |y: &[f32], x: &[f32], w: usize| { let xx: f32 = x[..w].iter().map(|v| v * v).sum(); let k = x[..w].iter().zip(y).map(|(a, b)| a * b).sum::<f32>() / xx; let e: f32 = x[..w].iter().zip(y).map(|(a, b)| (b - k * a).powi(2)).sum::<f32>(); (k, 10.0 * (e / xx).max(1e-12).log10()) };
            let rx: Vec<f32> = x.iter().map(|v| -v * 0.5).collect();
            let (a, b, c2) = (fit(&l, &x, 24), fit(&l, &x, 128), fit(&r, &rx, 24));
            println!("  mix {m:.3}: dry {:.4} (left out {:.0} dB; over 128: {:.4}, {:.0} dB) right {:.4} ({:.0} dB)   sin law {:.4}", a.0, a.1, b.0, b.1, c2.0, c2.1, (m * std::f32::consts::FRAC_PI_2).cos());
        }
    }
}

#[cfg(test)]
mod tempo_tests {
    use super::*;
    /// A unit that asks for the tempo gets the song's: Valhalla Supermassive's first echo, set to a note, comes at that note
    /// (needs the plugin: run with `--ignored`).
    #[test]
    #[ignore]
    fn a_synced_delay_follows_the_songs_tempo() {
        let echo = |bpm: f64| unsafe {
            let u = Unit::new("aufx:sMas:oDin", 48000.0).expect("Supermassive installed");
            for (k, v) in [("DelaySync", 0.5f32), ("Mix", 1.0), ("Feedback", 0.0), ("DelayWarp", 0.0), ("Density", 0.0), ("ModDepth", 0.0)] { u.set(k, v); }
            let mut c = Chain::bare(48000.0);
            c.units = vec![u];
            c.spec = vec![Plug { id: "aufx:sMas:oDin".into(), ..Plug::default() }];
            let mut rack = Rack::default();
            rack.chains.insert(0, c);
            let mut out = vec![];
            for b in 0..1100 {
                let (mut l, mut r) = (vec![0.0f32; 256], vec![0.0f32; 256]);
                if b == 600 { l[..48].fill(0.9); r[..48].fill(0.9); }           // (some silence first: the settings glide)
                rack.at(bpm, b as f64 * 256.0 / 48000.0 * bpm / 60.0);
                rack.chains.get_mut(&0).unwrap().run(&mut l, &mut r, None, 0);
                if b >= 600 { out.extend(l); }
            }
            out.iter().enumerate().skip(2400).max_by(|a, b| a.1.abs().total_cmp(&b.1.abs())).unwrap().0 as f64 / 48000.0
        };
        let (slow, fast) = (echo(60.0), echo(120.0));
        assert!((slow / fast - 2.0).abs() < 0.02, "the echo at {slow} s at 60 bpm, {fast} at 120");
    }
    /// What it is told: the block's tempo and beat.
    #[test]
    fn a_unit_asks_for_the_tempo() {
        let s = Src { l: std::ptr::null(), r: std::ptr::null(), bpm: AtomicU64::new(92f64.to_bits()), beat: AtomicU64::new(3.5f64.to_bits()) };
        let (mut b, mut t) = (0.0, 0.0);
        assert_eq!(unsafe { tempo(&s as *const Src as *mut c_void, &mut b, &mut t) }, 0);
        assert_eq!((b, t), (3.5, 92.0));
        assert_eq!(unsafe { tempo(&s as *const Src as *mut c_void, std::ptr::null_mut(), std::ptr::null_mut()) }, 0);
    }
}
