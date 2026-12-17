//! Bug hunt: host tempo outside 20..300 bpm.
use super::*;

struct Host { events: Vec<Event> }
#[repr(C)]
struct EvList { vtbl: *const IEventListVtbl, host: *mut Host }
unsafe extern "C" fn el_query(_t: *mut c_void, _i: *const u8, _o: *mut *mut c_void) -> TResult { kNoInterface }
unsafe extern "C" fn el_ref(_t: *mut c_void) -> u32 { 1 }
unsafe extern "C" fn el_count(t: *mut c_void) -> i32 { (*(*(t as *mut EvList)).host).events.len() as i32 }
unsafe extern "C" fn el_get(_t: *mut c_void, _i: i32, _e: *mut Event) -> TResult { kInvalidArgument }
unsafe extern "C" fn el_add(t: *mut c_void, e: *mut Event) -> TResult { (*(*(t as *mut EvList)).host).events.push(*e); kResultOk }
static EL_VTBL: IEventListVtbl = IEventListVtbl { unknown: FUnknownVtbl { queryInterface: el_query, addRef: el_ref, release: el_ref }, getEventCount: el_count, getEvent: el_get, addEvent: el_add };

fn run(tempo: f64) -> (usize, usize) {
    unsafe {
        let p = Plugin::new();
        let proc_ = &(*p).processor as *const _ as *mut c_void;
        let mut host = Host { events: vec![] };
        let mut el = EvList { vtbl: &EL_VTBL, host: &mut host };
        let mut l = [0f32; 512]; let mut r = [0f32; 512];
        let mut chans = [l.as_mut_ptr() as *mut c_void, r.as_mut_ptr() as *mut c_void];
        let mut out = AudioBusBuffers { numChannels: 2, silenceFlags: 0, channelBuffers: chans.as_mut_ptr() };
        let mut ctx: ProcessContext = std::mem::zeroed();
        lock(&(*p).shared).sample_rate = 48000.0;
        let bar_secs = 240.0 / tempo;
        let blocks = (bar_secs * 48000.0 / 512.0) as usize;
        let (mut ons, mut offs) = (0, 0);
        for block in 0..blocks {
            ctx.state = kPlaying | kTempoValid | kProjectTimeMusicValid;
            ctx.tempo = tempo;
            ctx.projectTimeMusic = block as f64 * 512.0 / 48000.0 * tempo / 60.0;
            let mut data = ProcessData { processMode: 0, symbolicSampleSize: 0, numSamples: 512, numInputs: 0, numOutputs: 1,
                inputs: std::ptr::null_mut(), outputs: &mut out, inputParameterChanges: std::ptr::null_mut(),
                outputParameterChanges: std::ptr::null_mut(), inputEvents: std::ptr::null_mut(),
                outputEvents: &mut el as *mut EvList as *mut IEventList, processContext: &mut ctx };
            process(proc_, &mut data);
            for e in host.events.drain(..) {
                if e.type_ == kNoteOnEvent && e.body.noteOn.channel == 0 { ons += 1; }
                if e.type_ == kNoteOffEvent { offs += 1; }
            }
        }
        Plugin::release(p);
        (ons, offs)
    }
}

#[test]
fn host_tempo_out_of_range() {
    let normal = run(120.0);
    let fast = run(400.0);   // Renoise allows up to 999 bpm
    let slow = run(10.0);
    assert_eq!((fast.0, slow.0), (normal.0, normal.0), "(note-ons ch 1, note-offs) in one bar: 120 bpm {normal:?}, 400 bpm {fast:?}, 10 bpm {slow:?}");
}

/// Host jumps back while playing: notes already queued (lookahead) from the old position still go out.
#[test]
fn host_jump_keeps_stale_lookahead_notes() {
    unsafe {
        let p = Plugin::new();
        let proc_ = &(*p).processor as *const _ as *mut c_void;
        let mut host = Host { events: vec![] };
        let mut el = EvList { vtbl: &EL_VTBL, host: &mut host };
        let mut l = [0f32; 512]; let mut r = [0f32; 512];
        let mut chans = [l.as_mut_ptr() as *mut c_void, r.as_mut_ptr() as *mut c_void];
        let mut out = AudioBusBuffers { numChannels: 2, silenceFlags: 0, channelBuffers: chans.as_mut_ptr() };
        let mut ctx: ProcessContext = std::mem::zeroed();
        lock(&(*p).shared).sample_rate = 48000.0;
        let blk = 512.0 / 48000.0 * 2.0; // quarter notes per block at 120 bpm
        let mut after = vec![];
        for block in 0..52 {
            ctx.state = kPlaying | kTempoValid | kProjectTimeMusicValid;
            ctx.tempo = 120.0;
            // blocks 0..41: from 0 (up to step 3.5); then the host jumps to step 1 (0.25 quarter notes)
            ctx.projectTimeMusic = if block < 41 { block as f64 * blk } else { 0.25 + (block - 41) as f64 * blk };
            let mut data = ProcessData { processMode: 0, symbolicSampleSize: 0, numSamples: 512, numInputs: 0, numOutputs: 1,
                inputs: std::ptr::null_mut(), outputs: &mut out, inputParameterChanges: std::ptr::null_mut(),
                outputParameterChanges: std::ptr::null_mut(), inputEvents: std::ptr::null_mut(),
                outputEvents: &mut el as *mut EvList as *mut IEventList, processContext: &mut ctx };
            process(proc_, &mut data);
            for e in host.events.drain(..) {
                if block >= 41 && e.type_ == kNoteOnEvent && e.body.noteOn.channel == 0 { after.push((block, e.sampleOffset, e.body.noteOn.pitch)); }
            }
        }
        Plugin::release(p);
        assert!(after.is_empty(), "after jumping to step 1 (next ch-1 note at step 4, 0.375 s away) these ch-1 note-ons came within 0.11 s: {after:?}");
    }
}
