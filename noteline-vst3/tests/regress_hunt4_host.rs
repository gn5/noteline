//! Bug hunt 4: the plugin's timing with its host (a fake host driving the VST3 ABI).
#![allow(non_snake_case, non_upper_case_globals, dead_code)]
use std::ffi::{c_char, c_void};
use noteline_core::model::Song;

type TResult = i32;
const kResultOk: TResult = 0;
#[repr(C)] struct FUnknownVtbl { queryInterface: unsafe extern "C" fn(*mut c_void, *const u8, *mut *mut c_void) -> TResult, addRef: unsafe extern "C" fn(*mut c_void) -> u32, release: unsafe extern "C" fn(*mut c_void) -> u32 }
#[repr(C)] struct IPluginFactory2Vtbl { unknown: FUnknownVtbl, getFactoryInfo: *const c_void, countClasses: *const c_void, getClassInfo: *const c_void,
    createInstance: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char, *mut *mut c_void) -> TResult, getClassInfo2: *const c_void }
#[repr(C)] struct IComponentVtbl { unknown: FUnknownVtbl, initialize: *const c_void, terminate: *const c_void, getControllerClassId: *const c_void, setIoMode: *const c_void,
    getBusCount: *const c_void, getBusInfo: *const c_void, getRoutingInfo: *const c_void, activateBus: *const c_void,
    setActive: unsafe extern "C" fn(*mut c_void, u8) -> TResult, setState: unsafe extern "C" fn(*mut c_void, *mut IBStream) -> TResult, getState: *const c_void }
#[repr(C)] struct ProcessSetup { processMode: i32, symbolicSampleSize: i32, maxSamplesPerBlock: i32, sampleRate: f64 }
#[repr(C)] struct AudioBusBuffers { numChannels: i32, silenceFlags: u64, channelBuffers: *mut *mut c_void }
#[repr(C)] struct ProcessData { processMode: i32, symbolicSampleSize: i32, numSamples: i32, numInputs: i32, numOutputs: i32,
    inputs: *mut AudioBusBuffers, outputs: *mut AudioBusBuffers, inputParameterChanges: *mut c_void, outputParameterChanges: *mut c_void,
    inputEvents: *mut c_void, outputEvents: *mut c_void, processContext: *mut ProcessContext }
#[repr(C)] #[derive(Clone, Copy, Default)] struct ProcessContext { state: u32, sampleRate: f64, projectTimeSamples: i64, systemTime: i64, continousTimeSamples: i64,
    projectTimeMusic: f64, barPositionMusic: f64, cycleStartMusic: f64, cycleEndMusic: f64, tempo: f64, timeSigNumerator: i32, timeSigDenominator: i32, pad: [u64; 8] }
const kPlaying: u32 = 1 << 1;
const kProjectTimeMusicValid: u32 = 1 << 9;
const kTempoValid: u32 = 1 << 10;
#[repr(C)] struct IAudioProcessorVtbl { unknown: FUnknownVtbl, setBusArrangements: *const c_void, getBusArrangement: *const c_void, canProcessSampleSize: *const c_void,
    getLatencySamples: *const c_void, setupProcessing: unsafe extern "C" fn(*mut c_void, *mut ProcessSetup) -> TResult,
    setProcessing: unsafe extern "C" fn(*mut c_void, u8) -> TResult, process: unsafe extern "C" fn(*mut c_void, *mut ProcessData) -> TResult, getTailSamples: *const c_void }
const kNoteOnEvent: u16 = 0;
const kNoteOffEvent: u16 = 1;
const kCC: u16 = 65535;
#[repr(C)] #[derive(Clone, Copy)] struct Event { busIndex: i32, sampleOffset: i32, ppqPosition: f64, flags: u16, type_: u16, body: [u64; 3] }
impl Event {
    fn b(&self) -> [u8; 8] { self.body[0].to_ne_bytes() }
    fn ch(&self) -> i16 { let b = self.b(); i16::from_ne_bytes([b[0], b[1]]) }
    fn pitch(&self) -> i16 { let b = self.b(); i16::from_ne_bytes([b[2], b[3]]) }
}
#[repr(C)] struct IEventListVtbl { unknown: FUnknownVtbl, getEventCount: unsafe extern "C" fn(*mut c_void) -> i32, getEvent: unsafe extern "C" fn(*mut c_void, i32, *mut Event) -> TResult, addEvent: unsafe extern "C" fn(*mut c_void, *mut Event) -> TResult }
#[repr(C)] struct EvList { vtbl: *const IEventListVtbl, events: Vec<Event> }
unsafe extern "C" fn el_query(_t: *mut c_void, _i: *const u8, _o: *mut *mut c_void) -> TResult { -1 }
unsafe extern "C" fn el_ref(_t: *mut c_void) -> u32 { 1 }
unsafe extern "C" fn el_count(t: *mut c_void) -> i32 { (*(t as *mut EvList)).events.len() as i32 }
unsafe extern "C" fn el_get(_t: *mut c_void, _i: i32, _e: *mut Event) -> TResult { 2 }
unsafe extern "C" fn el_add(t: *mut c_void, e: *mut Event) -> TResult { (*(t as *mut EvList)).events.push(*e); kResultOk }
static EL_VTBL: IEventListVtbl = IEventListVtbl { unknown: FUnknownVtbl { queryInterface: el_query, addRef: el_ref, release: el_ref }, getEventCount: el_count, getEvent: el_get, addEvent: el_add };
#[repr(C)] struct IBStreamVtbl { unknown: FUnknownVtbl, read: unsafe extern "C" fn(*mut c_void, *mut c_void, i32, *mut i32) -> TResult, write: *const c_void, seek: *const c_void, tell: *const c_void }
#[repr(C)] struct IBStream { vtbl: *const IBStreamVtbl, data: Vec<u8>, pos: usize }
unsafe extern "C" fn bs_read(t: *mut c_void, buf: *mut c_void, n: i32, got: *mut i32) -> TResult {
    let s = &mut *(t as *mut IBStream);
    let k = (n as usize).min(s.data.len() - s.pos);
    std::ptr::copy_nonoverlapping(s.data[s.pos..].as_ptr(), buf as *mut u8, k);
    s.pos += k; *got = k as i32; kResultOk
}
unsafe impl Sync for IBStreamVtbl {}
static BS_VTBL: IBStreamVtbl = IBStreamVtbl { unknown: FUnknownVtbl { queryInterface: el_query, addRef: el_ref, release: el_ref }, read: bs_read, write: std::ptr::null(), seek: std::ptr::null(), tell: std::ptr::null() };

const CLASS_ID: [u8; 16] = { let (a, b, c, d) = (0x7C1E5A10u32, 0x3B9D4F62u32, 0x9A41C8D5u32, 0x2E6F0B37u32); let mut u = [0u8; 16]; let mut i = 0;
    while i < 4 { u[i] = (a >> (24 - 8 * i)) as u8; u[4 + i] = (b >> (24 - 8 * i)) as u8; u[8 + i] = (c >> (24 - 8 * i)) as u8; u[12 + i] = (d >> (24 - 8 * i)) as u8; i += 1; } u };
const IID_IComponent: [u8; 16] = { let (a, b, c, d) = (0xE831FF31u32, 0xF2D54301u32, 0x928EBBEEu32, 0x25697802u32); let mut u = [0u8; 16]; let mut i = 0;
    while i < 4 { u[i] = (a >> (24 - 8 * i)) as u8; u[4 + i] = (b >> (24 - 8 * i)) as u8; u[8 + i] = (c >> (24 - 8 * i)) as u8; u[12 + i] = (d >> (24 - 8 * i)) as u8; i += 1; } u };
const IID_IAudioProcessor: [u8; 16] = { let (a, b, c, d) = (0x42043F99u32, 0xB7DA453Cu32, 0xA569E79Du32, 0x9AAEC33Du32); let mut u = [0u8; 16]; let mut i = 0;
    while i < 4 { u[i] = (a >> (24 - 8 * i)) as u8; u[4 + i] = (b >> (24 - 8 * i)) as u8; u[8 + i] = (c >> (24 - 8 * i)) as u8; u[12 + i] = (d >> (24 - 8 * i)) as u8; i += 1; } u };

/// One plugin instance driven like a host would.
struct H { comp: *mut c_void, proc_: *mut c_void, sr: f64, el: Box<EvList>, l: Vec<f32>, r: Vec<f32>, done: u64, cycle: Option<(f64, f64)> }
impl H {
    fn new(sr: f64, max_block: usize, song: Song) -> H {
        unsafe {
            let f = noteline_vst3::GetPluginFactory();
            let vt = &*(*(f as *const *const IPluginFactory2Vtbl));
            let mut comp = std::ptr::null_mut();
            assert_eq!((vt.createInstance)(f, CLASS_ID.as_ptr() as _, IID_IComponent.as_ptr() as _, &mut comp), kResultOk);
            let cvt = &**(comp as *const *const IComponentVtbl);
            let mut proc_ = std::ptr::null_mut();
            assert_eq!((cvt.unknown.queryInterface)(comp, IID_IAudioProcessor.as_ptr(), &mut proc_), kResultOk);
            let pvt = &**(proc_ as *const *const IAudioProcessorVtbl);
            let mut setup = ProcessSetup { processMode: 0, symbolicSampleSize: 0, maxSamplesPerBlock: max_block as i32, sampleRate: sr };
            (pvt.setupProcessing)(proc_, &mut setup);
            (cvt.setActive)(comp, 1);
            (pvt.setProcessing)(proc_, 1);
            let h = H { comp, proc_, sr, el: Box::new(EvList { vtbl: &EL_VTBL, events: vec![] }), l: vec![0.0; max_block], r: vec![0.0; max_block], done: 0, cycle: None };
            h.set_song(song);
            h
        }
    }
    /// The plugin's shared state (Plugin is repr(C): three vtable pointers, the ref count, then the Arc).
    fn shared(&self) -> noteline_vst3::Shared { unsafe { (*((self.comp as *const u8).add(32) as *const noteline_vst3::Shared)).clone() } }
    fn set_song(&self, song: Song) {
        let sh = self.shared(); noteline_vst3::lock(&sh).app.load_song(song, 0.0);
    }
    fn set_state(&self, song: &Song) {
        unsafe {
            let mut bs = IBStream { vtbl: &BS_VTBL, data: song.to_text().into_bytes(), pos: 0 };
            let cvt = &**(self.comp as *const *const IComponentVtbl);
            (cvt.setState)(self.comp, &mut bs);
        }
    }
    /// One block of `n` samples with this transport; returns (absolute sample, event).
    fn block(&mut self, n: usize, playing: bool, ppq: f64, tempo: f64) -> Vec<(u64, Event)> {
        unsafe {
            let mut chans = [self.l.as_mut_ptr() as *mut c_void, self.r.as_mut_ptr() as *mut c_void];
            let mut out = AudioBusBuffers { numChannels: 2, silenceFlags: 0, channelBuffers: chans.as_mut_ptr() };
            let mut ctx = ProcessContext { state: kTempoValid | kProjectTimeMusicValid | if playing { kPlaying } else { 0 }, tempo, projectTimeMusic: ppq, sampleRate: self.sr, ..Default::default() };
            if let Some((a, b)) = self.cycle { ctx.state |= 1 << 2; ctx.cycleStartMusic = a; ctx.cycleEndMusic = b; }   // kCycleActive: the host loops
            let mut data = ProcessData { processMode: 0, symbolicSampleSize: 0, numSamples: n as i32, numInputs: 0, numOutputs: 1, inputs: std::ptr::null_mut(),
                outputs: &mut out, inputParameterChanges: std::ptr::null_mut(), outputParameterChanges: std::ptr::null_mut(), inputEvents: std::ptr::null_mut(),
                outputEvents: &mut *self.el as *mut EvList as *mut c_void, processContext: &mut ctx };
            let pvt = &**(self.proc_ as *const *const IAudioProcessorVtbl);
            assert_eq!((pvt.process)(self.proc_, &mut data), kResultOk);
            let at = self.done;
            self.done += n as u64;
            self.el.events.drain(..).map(|e| { assert!((e.sampleOffset as usize) < n.max(1)); (at + e.sampleOffset as u64, e) }).collect()
        }
    }
}
impl Drop for H {
    fn drop(&mut self) { unsafe {
        let pvt = &**(self.proc_ as *const *const IAudioProcessorVtbl); (pvt.unknown.release)(self.proc_);
        let cvt = &**(self.comp as *const *const IComponentVtbl); (cvt.unknown.release)(self.comp);
    } }
}

fn ons(evs: &[(u64, Event)]) -> Vec<(u64, i16, i16)> { evs.iter().filter(|(_, e)| e.type_ == kNoteOnEvent).map(|(t, e)| (*t, e.ch(), e.pitch())).collect() }
fn offs(evs: &[(u64, Event)]) -> Vec<(u64, i16, i16)> { evs.iter().filter(|(_, e)| e.type_ == kNoteOffEvent).map(|(t, e)| (*t, e.ch(), e.pitch())).collect() }

/// The demo song with only column 2 (channel 1): a note at step 0 lasting 8 16ths.
fn one_long_note() -> Song {
    let mut s = Song::demo();
    for t in s.tracks.iter_mut() { t.mute = true; }
    s.tracks[1].mute = false;
    s
}

/// Plays `blocks` blocks of `n` at 120 bpm from ppq 0; `f` may change a block (lock it, etc.).
fn play(h: &mut H, n: usize, blocks: usize, mut f: impl FnMut(&mut H, usize) -> bool) -> Vec<(u64, Event)> {
    let mut all = vec![];
    for b in 0..blocks {
        let ppq = b as f64 * n as f64 / h.sr * 2.0;
        if f(h, b) { // block run while the editor holds the lock
            let sh = h.shared(); let g = noteline_vst3::lock(&sh);
            let e = h.block(n, true, ppq, 120.0);
            drop(g);
            all.extend(e);
        } else { all.extend(h.block(n, true, ppq, 120.0)); }
    }
    all
}

/// A block the editor held the lock through (it draws a frame, ~1.5 ms): the next block sees the host one block further
/// than it expected, takes it for a jump, stops and starts again: the long note is cut there.
#[test]
fn busy_lock_block_is_not_a_jump() {
    let mut h = H::new(48000.0, 512, one_long_note());
    let all = play(&mut h, 512, 120, |_, b| b == 20);
    let o = offs(&all);
    assert_eq!(o.first().map(|x| x.0), Some(48000), "the 8-16th note (ends at sample 48000) ended at {o:?} after one busy block at sample 10240");
}

/// The host loads the project state (setState: Reaper's undo, a preset) while its transport plays: the song is
/// loaded, the player stopped, and it never starts again while the host keeps playing.
#[test]
fn set_state_while_host_plays_keeps_playing() {
    let mut h = H::new(48000.0, 512, one_long_note());
    let mut all = vec![];
    for b in 0..400 {
        if b == 50 { h.set_state(&one_long_note()); }
        let ppq = b as f64 * 512.0 / 48000.0 * 2.0;
        let e = h.block(512, true, ppq, 120.0);
        if b > 50 { all.extend(e); }
    }
    assert!(!ons(&all).is_empty(), "no note in the 3.7 s after setState while the host kept playing");
}

/// An offline bounce with large blocks (16384 at 48 kHz = 0.34 s, more than the 0.15 s look-ahead): notes due in
/// the block's later part are not queued yet and come out at the start of the next block, late.
#[test]
fn large_blocks_keep_sample_offsets() {
    let mut a = H::new(48000.0, 512, Song::demo());
    let small = ons(&play(&mut a, 512, 94 * 4, |_, _| false));
    let mut b = H::new(48000.0, 16384, Song::demo());
    let big = ons(&play(&mut b, 16384, 11, |_, _| false));
    let small: Vec<_> = small.into_iter().filter(|x| x.0 < 11 * 16384).collect();
    let late: Vec<_> = big.iter().zip(&small).filter(|(x, y)| x.0.abs_diff(y.0) > 1).map(|(x, y)| (y.0, x.0)).collect();
    assert!(late.is_empty() && big.len() == small.len(), "{} of {} note-ons moved (due sample, sent sample): {:?}", late.len(), small.len(), &late[..late.len().min(8)]);
}

/// The host counts in (Cubase / Reaper pre-roll: the transport plays from ppq -4): every block of the count-in is
/// taken for a jump to 0 and strikes the song's first notes again.
#[test]
fn count_in_negative_ppq_plays_nothing_before_zero() {
    let mut h = H::new(48000.0, 512, one_long_note());
    let mut before = vec![];
    let mut b = 0u64;
    loop {
        let ppq = -4.0 + b as f64 * 512.0 / 48000.0 * 2.0;
        if ppq >= -0.05 { break; }
        before.extend(h.block(512, true, ppq, 120.0));
        b += 1;
    }
    let o = ons(&before);
    assert!(o.is_empty(), "{} note-ons during the 2 s count-in (ppq < 0), e.g. {:?}", o.len(), &o[..o.len().min(5)]);
}

/// The host loops one bar (ppq 0..4) and wraps in the middle of a block (it doesn't split blocks at the loop end):
/// the plugin restarts at the next block a little past 0, so the loop's downbeat (step 0) is never played again.
#[test]
fn host_loop_wrap_mid_block_keeps_downbeat() {
    let mut h = H::new(48000.0, 512, one_long_note());
    let qn = 512.0 / 48000.0 * 2.0;
    h.cycle = Some((0.0, 4.0));                               // the host says it loops (kCycleActive)
    let mut all = vec![];
    for b in 0..600u64 {
        let ppq = (b as f64 * qn) % 4.0;                         // 4 bars of audio, looping bar 1
        all.extend(h.block(512, true, ppq, 120.0));
    }
    let o = ons(&all);
    let downbeats = [0u64, 96000, 192000, 288000].iter().filter(|w| o.iter().any(|x| x.2 == 64 && x.0 >= **w && x.0 < **w + 1024)).count();
    // pass 1 at 0, wraps at 96000, 192000 (block 375, sample 0: exact), 288000: 4 passes; each should strike E4 (64)
    assert!(downbeats == 4, "the looped bar's downbeat note (E4 at step 0) was struck in {downbeats} of 4 passes (wraps at 0, 96000, 192000, 288000): {o:?}");
}

/// A host rendering slower than real time (an offline bounce with heavy plugins): the plugin's clock jumps ahead to
/// the wall clock (`gap`), while the host's position does not, so the notes come early and stay ahead of the host.
#[test]
fn slow_render_keeps_host_time() {
    let mut fast = H::new(48000.0, 512, Song::demo());
    let want = ons(&play(&mut fast, 512, 188, |_, _| false));
    let mut slow = H::new(48000.0, 512, Song::demo());
    let got = ons(&play(&mut slow, 512, 188, |_, b| { if b == 30 { std::thread::sleep(std::time::Duration::from_millis(400)); } false }));
    let moved: Vec<_> = want.iter().zip(&got).filter(|(a, b)| a.0.abs_diff(b.0) > 1).map(|(a, b)| (a.0, b.0)).collect();
    assert!(moved.is_empty() && want.len() == got.len(), "{} of {} note-ons moved (due, sent) when the host took 0.4 s over one block: {:?}", moved.len(), want.len(), &moved[..moved.len().min(6)]);
}

