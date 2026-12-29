//! Bug hunt 14 (2026-12-28): the plugin against its host: speed, latency, timing.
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

/// `bars` patterns in a row, one MIDI column: a note on every 16th of bar b, pitch 36 + b.
fn pulse(bars: usize) -> Song {
    let mut t = String::from("tracker 1\ntk 63000\nbpm 120\nseq");
    for b in 0..bars { t += &format!(" {b}"); }
    t += "\ntrack 0 0 0\n";
    for b in 0..bars {
        t += "pattern\nvoice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n";
        for k in 0..16 { t += &format!("note {k} {} 80 3 0\n", 36 + b); }
    }
    let s = Song::from_text(&t).expect("song");
    assert_eq!((s.seq.len(), s.patterns[0][0].notes.len(), s.tracks[0].sound), (bars, 16, 0));
    s
}
fn ons(e: &[(u64, Event)]) -> Vec<(u64, i16)> { e.iter().filter(|(_, e)| e.type_ == kNoteOnEvent).map(|(t, e)| (*t, e.pitch())).collect() }

/// A small xorshift.
struct Rng(u64);
impl Rng { fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 } fn below(&mut self, n: u64) -> u64 { self.next() % n } }

/// Drives a host whose tempo is `tempo(ppq)` (its position integrated sample by sample, exact), blocks by `size`; returns
/// how many samples each note-on came after (+) / before (-) the host's own time for that 16th.
fn drift(sr: f64, song: Song, ppq_end: f64, tempo: impl Fn(f64) -> f64, mut size: impl FnMut() -> usize) -> Vec<i64> {
    let mut h = H::new(sr, 8192, song);
    let (mut ppq, mut k, mut got, mut want) = (0.0f64, 0u64, vec![], vec![]);
    while ppq < ppq_end {
        let n = size();
        got.extend(ons(&h.block(n, true, ppq, tempo(ppq))));
        for i in 0..n as u64 {
            if ppq * 4.0 >= want.len() as f64 - 1e-7 { want.push(h.done - n as u64 + i); }
            ppq += tempo(ppq) / 60.0 / sr;
        }
        k += 1;
    }
    let _ = k;
    let m = got.len().min(want.len());
    assert!(got.len().abs_diff(want.len()) <= 1, "{} notes for {}", got.len(), want.len());
    (0..m).map(|i| got[i].0 as i64 - want[i] as i64).collect()
}

/// The host's tempo automated (a ramp up and down): its position is what counts, and the notes must stay on it.
#[test]
fn a_tempo_ramp_keeps_the_notes_on_the_hosts_position() {
    for (name, n) in [("512", 512usize), ("1024", 1024), ("2048", 2048), ("4096", 4096)] {
        let d = drift(48000.0, pulse(16), 63.0, |p| 60.0 + p / 64.0 * 120.0, || n);
        println!("ramp 60 -> 180 bpm, blocks of {name}: last note {} samples off, worst {:?}", d.last().unwrap(), d.iter().map(|x| x.abs()).max());
    }
    let d = drift(48000.0, pulse(16), 63.0, |p| 60.0 + p / 64.0 * 120.0, || 1024);
    assert!(d.iter().all(|x| x.abs() <= 48), "off by up to {} samples", d.iter().map(|x| x.abs()).max().unwrap());
}
/// Constant tempo, blocks of every size, every rate: each note on its sample.
#[test]
fn every_block_size_and_rate_on_the_sample() {
    for sr in [44100.0, 48000.0, 88200.0, 96000.0, 192000.0] {
        let mut r = Rng(0x1234567 + sr as u64);
        let d = drift(sr, pulse(4), 15.5, |_| 133.7, || 1 + if r.below(3) == 0 { r.below(8192) } else { r.below(300) } as usize);
        println!("{sr}: worst {:?}", d.iter().map(|x| x.abs()).max());
        assert!(d.iter().all(|x| x.abs() <= 1), "{sr}: {d:?}");
    }
}
/// A host that says its tempo rounded (to 2 decimals), an hour long.
#[test]
fn a_rounded_tempo_does_not_drift() {
    let song = pulse(4);
    let (sr, real, said) = (48000.0, 133.337, 133.34);
    let mut h = H::new(sr, 8192, song);
    let mut last = 0i64;
    let mut n16 = 0u64;
    let mut worst = 0i64;
    let mut b = 0u64;
    while (b * 8192) as f64 / sr < 1800.0 {
        let ppq = (b * 8192) as f64 / sr * real / 60.0;
        for (t, _) in ons(&h.block(8192, true, ppq, said)) {
            last = t as i64 - (n16 as f64 / 4.0 * 60.0 / real * sr).round() as i64;
            worst = worst.max(last.abs());
            n16 += 1;
        }
        b += 1;
    }
    println!("half an hour, tempo said as {said} for {real}: {last} samples off at the end, worst {worst}");
    assert!(worst <= 480, "{worst} samples");
}

/// A block that couldn't have the app (held a moment by get_state, a file, a frame): are its notes heard on time?
#[test]
fn a_busy_block_keeps_its_notes_on_time() {
    let mut h = H::new(48000.0, 512, pulse(4));
    let (mut a, mut late) = (vec![], vec![]);
    for b in 0..400u64 {
        let ppq = (b * 512) as f64 / 48000.0 * 2.0;
        let sh = h.shared();
        let g = (b % 10 == 0 && b > 0).then(|| noteline_vst3::lock(&sh));
        let e = h.block(512, true, ppq, 120.0);
        drop(g);
        a.extend(ons(&e));
    }
    for (i, (t, _)) in a.iter().enumerate() { let d = *t as i64 - i as i64 * 6000; if d.abs() > 1 { late.push(d); } }
    println!("busy one block in ten: {} of {} notes late, by up to {:?} samples", late.len(), a.len(), late.iter().max());
    assert!(late.is_empty(), "{late:?}");
}
/// A host's loop shorter than a block goes round more than once in it.
#[test]
fn a_loop_shorter_than_a_block() {
    let mut h = H::new(48000.0, 8192, pulse(4));
    h.cycle = Some((0.0, 0.5));                               // two 16ths: 12000 samples at 120
    for n in [8192usize, 16384 / 2] { let _ = n; }
    let song = || { let mut s = pulse(4); for (i, n) in s.patterns[0][0].notes.values_mut().enumerate() { n.midi = 40 + i as i32; } s };
    h.set_song(song());
    let mut worst = vec![];
    for (qn, len) in [(0.5, 12000u64), (0.25, 6000)] {
        h = H::new(48000.0, 8192, song());
        h.cycle = Some((0.0, qn));
        let mut got = vec![];
        for b in 0..20u64 { let at = b * 8192; got.extend(ons(&h.block(8192, true, (at % len) as f64 / 24000.0, 120.0))); }
        let wrong = got.iter().enumerate().filter(|(i, x)| (x.0 as i64 - *i as i64 * 6000).abs() > 1 || x.1 as u64 != 40 + (*i as u64 * 6000 % len) / 6000).count();
        println!("loop of {len} samples, blocks of 8192: {wrong} of {} wrong", got.len());
        worst.push(wrong);
    }
    assert_eq!(worst, [0, 0]);
}
/// ENTER held while the host counts in.
#[test]
fn an_enter_note_during_a_count_in() {
    let mut h = H::new(48000.0, 512, pulse(4));
    for _ in 0..4 { h.block(512, false, 0.0, 120.0); }
    let mut all = vec![];
    for b in 0..100u64 {
        if b == 20 {
            let sh = h.shared(); let mut g = noteline_vst3::lock(&sh); let g = &mut *g;
            let now = h.done as f64 / h.sr; let song = g.app.song.clone(); let n = song.patterns[0][0].notes.values().next().cloned().unwrap();
            g.app.player.latch(&song, 0, &n, 0, None, now);
        }
        all.extend(h.block(512, true, -8.0 + b as f64 * 512.0 / 24000.0, 120.0));
    }
    let on = ons(&all); let off: Vec<_> = all.iter().filter(|(_, e)| e.type_ == kNoteOffEvent).map(|x| x.0).collect();
    println!("count-in, ENTER note: on {on:?} off {off:?}");
    assert!(on.len() == 1 && off.is_empty());
}
/// The host stopped calling `process` (suspended): how many frames a still editor draws.
#[test]
fn a_suspended_plugin_draws_nothing() {
    let mut h = H::new(48000.0, 512, pulse(4));
    for _ in 0..4 { h.block(512, false, 0.0, 120.0); }
    let sh = h.shared();
    { let mut g = noteline_vst3::lock(&sh); let now = g.now(); g.app.halo_at = Some(now); }
    std::thread::sleep(std::time::Duration::from_millis(2100));
    let g = noteline_vst3::lock(&sh);
    let halo = (0..60).filter(|_| g.app.frame_due(g.now(), 1.0)).count();
    drop(g);
    let mut g = noteline_vst3::lock(&sh);
    g.app.halo_at = None;
    { let g = &mut *g; let now = g.now(); let song = g.app.song.clone(); g.app.player.start_at(&song, 0, 0.0, now); }
    std::thread::sleep(std::time::Duration::from_millis(200));
    let play = (0..60).filter(|_| g.app.frame_due(g.now(), 1.0)).count();
    println!("suspended 2.1 s: frames due in 60 ticks: halo {halo}, after Space {play}");
    assert_eq!(halo, 0);
}
/// The host stopped calling `process` for two seconds while the plugin played by itself (Space): what comes out as it goes on.
#[test]
fn a_pause_of_the_host_is_not_a_burst() {
    let mut h = H::new(48000.0, 512, pulse(4));
    for _ in 0..4 { h.block(512, false, 0.0, 120.0); }
    { let sh = h.shared(); let mut g = noteline_vst3::lock(&sh); let g = &mut *g; let now = g.now(); let song = g.app.song.clone(); g.app.player.start_at(&song, 0, 0.0, now); }
    for _ in 0..20 { h.block(512, false, 0.0, 120.0); }
    std::thread::sleep(std::time::Duration::from_millis(2000));
    let e = ons(&h.block(512, false, 0.0, 120.0));
    println!("after 2 s without blocks, one block of 512 has {} note-ons", e.len());
    assert!(e.len() <= 1, "{e:?}");
}
/// A held D-pad repeats whether the host runs audio or not.
#[test]
fn a_held_pad_repeats_while_the_host_is_suspended() {
    let run = |live: bool| {
        let mut h = H::new(48000.0, 512, pulse(4));
        for _ in 0..4 { h.block(512, false, 0.0, 120.0); }
        let sh = h.shared();
        std::thread::sleep(std::time::Duration::from_millis(1100));
        { let mut g = noteline_vst3::lock(&sh); let now = g.now(); g.app.pad_down(noteline_core::pad::Button::Down, now); }
        let mut n = 0;
        for _ in 0..50 {
            std::thread::sleep(std::time::Duration::from_millis(16));
            if live { h.block(512, false, 0.0, 120.0); }
            let mut g = noteline_vst3::lock(&sh); let now = g.now(); n += g.app.pad_tick(now) as usize;
        }
        n
    };
    let (live, suspended) = (run(true), run(false));
    println!("D-pad held 0.8 s: {live} repeats with audio running, {suspended} without");
    assert!(live > 3 && suspended > 3);
}
/// Constant tempo, a start anywhere (mid bar, hours in), a loop of any length wrapping inside blocks of any size: each
/// 16th on its sample.
#[test]
fn starts_and_loops_on_the_sample() {
    let mut r = Rng(77);
    let mut worst = 0i64;
    for case in 0..60 {
        let sr = [44100.0, 48000.0, 96000.0][case % 3];
        let bpm = 60.0 + r.below(12000) as f64 / 100.0;
        let mut h = H::new(sr, 8192, pulse(4));
        let looped = case % 2 == 0;
        let c0 = r.below(12) as f64 / 4.0;
        let c1 = c0 + 2.0 + r.below(20) as f64 / 4.0;
        let p0 = if looped { c0 + r.below(100) as f64 / 101.0 } else { [0.0, 40000.0, 1e6][case / 2 % 3] + r.below(1600) as f64 / 101.0 };
        if looped { h.cycle = Some((c0, c1)); }
        let step = sr * 60.0 / bpm / 4.0;                         // samples a 16th
        let at = |k: i64| -> f64 { (((p0 * 4.0 - 1e-6).ceil() + k as f64) - p0 * 4.0) * step };
        let mut got = vec![];
        for _ in 0..300 {
            let mut ppq = p0 + h.done as f64 / sr * bpm / 60.0;
            if looped { ppq = c0 + (ppq - c0) % (c1 - c0); }
            let top = if r.below(4) == 0 { 8000 } else { 600 }; let n = 1 + r.below(top) as usize;
            got.extend(ons(&h.block(n, true, ppq, bpm)));
        }
        for (k, x) in got.iter().enumerate() {
            let d = (x.0 as f64 - at(k as i64)).abs();
            worst = worst.max(d as i64);
            assert!(d <= 1.6, "case {case} (sr {sr}, {bpm} bpm, from {p0}, loop {:?}): note {k} at {} instead of {:.1}", h.cycle, x.0, at(k as i64));
        }
    }
    println!("starts and loops: worst {worst} samples off");
}
/// Random hosts: jumps, loops, tempo, stops, busy blocks; no key struck while on, nothing left on.
#[test]
fn random_hosts_leave_nothing_on() {
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(5);
    for seed in 1..=seeds {
        let mut r = Rng(seed * 0x9E37_79B9);
        let mut song = if seed % 2 == 0 { Song::demo() } else { pulse(4) };
        for t in &mut song.tracks { t.sound = 0; }
        let mut h = H::new(48000.0, 8192, song);
        let (mut on, mut ppq, mut bpm, mut playing) = (std::collections::HashSet::new(), 0.0, 120.0, true);
        let mut end = 0;
        for b in 0..700 {
            match r.below(60) { 0 => ppq = r.below(64) as f64 / 3.0 - 2.0, 1 => bpm = 40.0 + r.below(300) as f64, 2 => playing = !playing,
                3 => { let a = r.below(8) as f64; h.cycle = Some((a, a + 0.5 + r.below(8) as f64)); } 4 => h.cycle = None, 5 => bpm += 0.5, _ => {} }
            if b >= 680 { playing = false; }
            let top = if r.below(5) == 0 { 8000 } else { 700 }; let n = 1 + r.below(top) as usize;
            let sh = h.shared(); let g = (r.below(12) == 0 && b < 680).then(|| noteline_vst3::lock(&sh));
            let ev = h.block(n, playing, ppq, bpm);
            drop(g);
            let mut last = 0;
            for (t, e) in ev {
                assert!(t >= last, "seed {seed}: out of order"); last = t;
                if e.type_ == kNoteOnEvent { assert!(on.insert((e.ch(), e.pitch())), "seed {seed} block {b}: struck while on"); }
                if e.type_ == kNoteOffEvent { on.remove(&(e.ch(), e.pitch())); }
            }
            if playing { ppq += n as f64 / 48000.0 * bpm / 60.0; if let Some((a, c)) = h.cycle { if ppq >= c { ppq = a + (ppq - c) % (c - a); } } }
            end = b;
        }
        assert!(on.is_empty(), "seed {seed}: {} notes left on after {end} blocks", on.len());
    }
}
