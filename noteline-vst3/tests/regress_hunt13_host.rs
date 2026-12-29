//! Bug hunt 13 (2026-12-28): a block of no samples (hosts send one to flush parameters).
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

/// A held ENTER note struck while a 0-sample block goes by: is it heard afterwards? (zero = with that block)
fn loudness(zero: bool) -> f32 {
    let mut s = Song::metal_demo();
    for (i, t) in s.tracks.iter_mut().enumerate() { t.mute = i != 0; }
    let mut h = H::new(48000.0, 512, s);
    for _ in 0..10 { h.block(512, false, 0.0, 120.0); }
    {
        let sh = h.shared(); let mut g = noteline_vst3::lock(&sh); let g = &mut *g;
        let now = h.done as f64 / h.sr - 0.008;      // (pressed 8 ms before this block; a latch sounds 5 ms after its key)
        let n = g.app.song.patterns[0][0].notes.values().next().cloned().expect("a note");
        let song = g.app.song.clone();
        g.app.player.latch(&song, 0, &n, 0, None, now);
    }
    if zero { h.block(0, false, 0.0, 120.0); }
    let mut top = 0f32;
    for _ in 0..40 { h.block(512, false, 0.0, 120.0); top = h.l.iter().chain(&h.r).fold(top, |a, x| a.max(x.abs())); }
    top
}
#[test]
fn a_zero_sample_block_keeps_the_built_in_sounds_notes() {
    let (with, without) = (loudness(true), loudness(false));
    println!("peak without the empty block {without}, with it {with}");
    assert!(without > 0.01, "the test's own note is silent");
    assert!(with > without * 0.5, "the note was lost in the empty block");
}

