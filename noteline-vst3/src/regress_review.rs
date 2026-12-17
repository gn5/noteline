//! Review (2026-11-22): a project's state larger than MAX_STATE is refused whole (and a stream that says it read more
//! than it was asked for doesn't panic); a mono output bus gets the sounds without two `&mut` on one buffer; a
//! block allocates nothing (the synth and its lists are made in setupProcessing); a panic inside a call from the
//! host comes back as an error, not an abort.
use super::*;
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

struct Counting;
thread_local! {
    static COUNT: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { note(); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { note(); System.realloc(p, l, n) }
}
fn note() { let _ = COUNT.try_with(|c| if c.get() { ALLOCS.with(|a| a.set(a.get() + 1)) }); }
#[global_allocator]
static A: Counting = Counting;
fn allocs(f: impl FnOnce()) -> usize {
    ALLOCS.with(|a| a.set(0));
    COUNT.with(|c| c.set(true));
    f();
    COUNT.with(|c| c.set(false));
    ALLOCS.with(|a| a.get())
}

// ----- a stream: `total` bytes of song text padding, handed out `step` at a time (a host may claim more) -----

#[repr(C)]
struct Stream { vtbl: *const IBStreamVtbl, data: Vec<u8>, at: usize, claim: i32 }
unsafe extern "C" fn s_query(_t: *mut c_void, _i: *const u8, _o: *mut *mut c_void) -> TResult { kNoInterface }
unsafe extern "C" fn s_ref(_t: *mut c_void) -> u32 { 1 }
unsafe extern "C" fn s_read(t: *mut c_void, buf: *mut c_void, n: i32, got: *mut i32) -> TResult {
    let s = &mut *(t as *mut Stream);
    let k = (s.data.len() - s.at).min(n as usize);
    std::ptr::copy_nonoverlapping(s.data[s.at..].as_ptr(), buf as *mut u8, k);
    s.at += k;
    *got = if k > 0 && s.claim > 0 { s.claim } else { k as i32 };
    kResultOk
}
unsafe extern "C" fn s_write(t: *mut c_void, b: *const c_void, n: i32, w: *mut i32) -> TResult {
    (*(t as *mut Stream)).data.extend_from_slice(std::slice::from_raw_parts(b as *const u8, n as usize));
    if !w.is_null() { *w = n; }
    kResultOk
}
unsafe extern "C" fn s_seek(_t: *mut c_void, _p: i64, _m: i32, _r: *mut i64) -> TResult { kResultFalse }
unsafe extern "C" fn s_tell(_t: *mut c_void, _r: *mut i64) -> TResult { kResultFalse }
static S_VTBL: IBStreamVtbl = IBStreamVtbl { unknown: FUnknownVtbl { queryInterface: s_query, addRef: s_ref, release: s_ref }, read: s_read, write: s_write, seek: s_seek, tell: s_tell };

#[test]
fn a_state_too_large_is_refused_whole() {
    unsafe {
        let p = Plugin::new();
        let comp = &(*p).component as *const _ as *mut c_void;
        let before = lock(&(*p).shared).app.song.to_text();
        // a valid song with a comment-like tail past MAX_STATE: refused, not loaded cut short
        let mut song = Song::metal_demo().to_text().into_bytes();
        song.resize(MAX_STATE + 10, b'\n');
        let mut s = Stream { vtbl: &S_VTBL, data: song, at: 0, claim: 0 };
        assert_eq!(set_state(comp, &mut s as *mut Stream as *mut IBStream), kResultFalse);
        assert_eq!(lock(&(*p).shared).app.song.to_text(), before, "the song stays as it was");
        // a host that says it read more than the buffer holds: no panic, taken at the buffer's size
        let mut s = Stream { vtbl: &S_VTBL, data: Song::metal_demo().to_text().into_bytes(), at: 0, claim: 100_000 };
        let r = set_state(comp, &mut s as *mut Stream as *mut IBStream);
        assert!(r == kResultOk || r == kResultFalse);
        // the right size loads
        let mut s = Stream { vtbl: &S_VTBL, data: Song::metal_demo().to_text().into_bytes(), at: 0, claim: 0 };
        assert_eq!(set_state(comp, &mut s as *mut Stream as *mut IBStream), kResultOk);
        assert_eq!(lock(&(*p).shared).app.song.tracks.len(), Song::metal_demo().tracks.len());
        Plugin::release(p);
    }
}

// ----- blocks -----

struct Host { events: Vec<Event> }
#[repr(C)]
struct EvList { vtbl: *const IEventListVtbl, host: *mut Host }
unsafe extern "C" fn el_query(_t: *mut c_void, _i: *const u8, _o: *mut *mut c_void) -> TResult { kNoInterface }
unsafe extern "C" fn el_ref(_t: *mut c_void) -> u32 { 1 }
unsafe extern "C" fn el_count(t: *mut c_void) -> i32 { (*(*(t as *mut EvList)).host).events.len() as i32 }
unsafe extern "C" fn el_get(_t: *mut c_void, _i: i32, _e: *mut Event) -> TResult { kInvalidArgument }
unsafe extern "C" fn el_add(t: *mut c_void, e: *mut Event) -> TResult { (*(*(t as *mut EvList)).host).events.push(*e); kResultOk }
static EL_VTBL: IEventListVtbl = IEventListVtbl { unknown: FUnknownVtbl { queryInterface: el_query, addRef: el_ref, release: el_ref }, getEventCount: el_count, getEvent: el_get, addEvent: el_add };

/// Plays `blocks` blocks of 512 at 140 bpm from `from` into `bufs` (one buffer = a mono bus), set up as a host does.
/// Returns the peak heard and the MIDI notes out.
unsafe fn play(p: *mut Plugin, from: usize, blocks: usize, bufs: &mut [Vec<f32>], host: &mut Host, each: &mut dyn FnMut(&mut dyn FnMut())) -> f32 {
    let proc_ = &(*p).processor as *const _ as *mut c_void;
    let mut el = EvList { vtbl: &EL_VTBL, host };
    let mut chans: Vec<*mut c_void> = bufs.iter_mut().map(|b| b.as_mut_ptr() as *mut c_void).collect();
    let mut out = AudioBusBuffers { numChannels: chans.len() as i32, silenceFlags: 0, channelBuffers: chans.as_mut_ptr() };
    let mut ctx: ProcessContext = std::mem::zeroed();
    let mut peak = 0.0f32;
    for block in from..from + blocks {
        ctx.state = kPlaying | kTempoValid | kProjectTimeMusicValid;
        ctx.tempo = 140.0;
        ctx.projectTimeMusic = block as f64 * 512.0 / 48000.0 * 140.0 / 60.0;
        let mut data = ProcessData { processMode: 0, symbolicSampleSize: kSample32, numSamples: 512, numInputs: 0, numOutputs: 1,
            inputs: std::ptr::null_mut(), outputs: &mut out, inputParameterChanges: std::ptr::null_mut(),
            outputParameterChanges: std::ptr::null_mut(), inputEvents: std::ptr::null_mut(),
            outputEvents: &mut el as *mut EvList as *mut IEventList, processContext: &mut ctx };
        each(&mut || { assert_eq!(process(proc_, &mut data), kResultOk); });
        (*el.host).events.clear();
        for b in bufs.iter() { for v in b { assert!(v.is_finite()); peak = peak.max(v.abs()); } }
    }
    peak
}

unsafe fn set_up(p: *mut Plugin) {
    let proc_ = &(*p).processor as *const _ as *mut c_void;
    let mut setup = ProcessSetup { processMode: 0, symbolicSampleSize: kSample32, maxSamplesPerBlock: 512, sampleRate: 48000.0 };
    assert_eq!(setup_processing(proc_, &mut setup), kResultOk);
}

#[cfg(feature = "sound")]
#[test]
fn a_mono_bus_gets_the_sounds() {
    unsafe {
        let p = Plugin::new();
        set_up(p);
        let mut host = Host { events: Vec::with_capacity(4096) };
        let mut bufs = vec![vec![0.0f32; 512]];
        let peak = play(p, 0, 160, &mut bufs, &mut host, &mut |f| f());
        assert!(peak > 0.05, "peak {peak}");
        Plugin::release(p);
    }
}

#[test]
fn a_block_allocates_nothing() {
    unsafe {
        let p = Plugin::new();
        set_up(p);
        let mut host = Host { events: Vec::with_capacity(1 << 16) };
        let mut bufs = vec![vec![0.0f32; 512]; 2];
        // once round the song: the lists grow to what it needs; then round again counting
        let blocks = 48000 * 8 / 512;
        play(p, 0, blocks, &mut bufs, &mut host, &mut |f| f());
        let mut n = 0;
        play(p, blocks, blocks, &mut bufs, &mut host, &mut |f| n += allocs(f));
        assert_eq!(n, 0, "allocations in process");
        Plugin::release(p);
    }
}

#[test]
fn a_panic_inside_a_call_comes_back_as_an_error() {
    assert_eq!(guard(kInternalError, || -> TResult { panic!("a bug") }), kInternalError);
    assert_eq!(guard(kInternalError, || kResultOk), kResultOk);
}

/// The RHY page in the plugin (2026-12-15): saved with the project, and its chain heard beside the song (or sent as MIDI,
/// in a build without the sounds).
#[test]
fn the_rhythm_page_is_in_the_state_and_plays() {
    unsafe {
        let (p, q) = (Plugin::new(), Plugin::new());
        let comp = |p: *mut Plugin| &(*p).component as *const _ as *mut c_void;
        {
            let mut s = lock(&(*p).shared);
            for t in &mut s.app.song.tracks { t.mute = true; }
            s.app.toggle_rhythm(0.0);
        }
        let mut s = Stream { vtbl: &S_VTBL, data: vec![], at: 0, claim: 0 };
        assert_eq!(get_state(comp(p), &mut s as *mut Stream as *mut IBStream), kResultOk);
        assert_eq!(set_state(comp(q), &mut s as *mut Stream as *mut IBStream), kResultOk);
        { let (a, b) = (lock(&(*p).shared), lock(&(*q).shared)); assert!(b.app.rhythm_on() && a.app.rhythm_save() == b.app.rhythm_save()); assert!(a.app.song == b.app.song); }
        set_up(q);
        let mut host = Host { events: Vec::with_capacity(4096) };
        for n in [2, 1] {
            let mut bufs = vec![vec![0.0f32; 512]; n];
            let mut blocks = 0;
            let peak = play(q, 0, 160, &mut bufs, &mut host, &mut |f| { f(); blocks += 1; });
            assert_eq!(peak > 0.05, cfg!(feature = "sound"), "peak {peak} on {n} channels");
        }
        Plugin::release(p); Plugin::release(q);
    }
}
