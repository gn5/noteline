//! Audio out for the built-in sounds (the `sound` feature): the chosen output device (SETUP page, else
//! the system default) through CoreAudio's HAL output unit, called directly (no crate). The render callback is the clock while
//! audio runs: it schedules the player, plays the synth's channels sample-accurately and leaves the
//! other channels' messages (with their times) for the MIDI thread to send.
//!
//! Time: each block covers the moments its samples come out of the speakers, read from CoreAudio's time
//! stamp (host time of the buffer + the device's latency) and kept seamless from block to block (a
//! resync only if the device skips). An event at time t plays at t: in the block's samples, and as MIDI
//! sent for t, so the built-in sounds, Audio Units and MIDI gear all sound together.

use std::ffi::c_void;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use noteline_core::{App, MidiEvent};
use noteline_core::rig::RigIn;
use noteline_core::transport::{lock_within, BlockClock, KeyRoutes, Transport};
use noteline_synth::Synth;
use noteline_core::setup::Cpu;
use crate::devices::DeviceId;
use crate::au::Rack;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use crate::hosttime::{HostClock, Stats, Timing};

#[repr(C)]
struct AudioComponentDescription { component_type: u32, component_sub_type: u32, component_manufacturer: u32, component_flags: u32, component_flags_mask: u32 }
#[repr(C)]
#[derive(Default)]
struct AudioStreamBasicDescription { sample_rate: f64, format_id: u32, format_flags: u32, bytes_per_packet: u32, frames_per_packet: u32, bytes_per_frame: u32, channels_per_frame: u32, bits_per_channel: u32, reserved: u32 }
#[repr(C)]
struct AudioBuffer { number_channels: u32, data_byte_size: u32, data: *mut c_void }
#[repr(C)]
struct AudioBufferList { number_buffers: u32, buffers: [AudioBuffer; 2] }
type RenderProc = unsafe extern "C" fn(*mut c_void, *mut u32, *const c_void, u32, u32, *mut AudioBufferList) -> i32;
/// CoreAudio's AudioTimeStamp.
#[repr(C)]
struct AudioTimeStamp { sample_time: f64, host_time: u64, rate_scalar: f64, word_clock: u64, smpte: [u8; 24], flags: u32, reserved: u32 }
const HOST_TIME_VALID: u32 = 2;
const LATENCY: u32 = 12;     // kAudioUnitProperty_Latency (seconds)

#[repr(C)]
struct AuRenderCallbackStruct { input_proc: RenderProc, input_proc_ref_con: *mut c_void }

#[link(name = "AudioToolbox", kind = "framework")]
extern "C" {
    fn AudioComponentFindNext(component: *mut c_void, desc: *const AudioComponentDescription) -> *mut c_void;
    fn AudioComponentInstanceNew(component: *mut c_void, out: *mut *mut c_void) -> i32;
    fn AudioComponentInstanceDispose(unit: *mut c_void) -> i32;
    fn AudioUnitSetProperty(unit: *mut c_void, id: u32, scope: u32, element: u32, data: *const c_void, size: u32) -> i32;
    fn AudioUnitGetProperty(unit: *mut c_void, id: u32, scope: u32, element: u32, data: *mut c_void, size: *mut u32) -> i32;
    fn AudioUnitInitialize(unit: *mut c_void) -> i32;
    fn AudioOutputUnitStart(unit: *mut c_void) -> i32;
    fn AudioOutputUnitStop(unit: *mut c_void) -> i32;
}

const fn fourcc(s: &[u8; 4]) -> u32 { ((s[0] as u32) << 24) | ((s[1] as u32) << 16) | ((s[2] as u32) << 8) | s[3] as u32 }
const STREAM_FORMAT: u32 = 8;
const SET_RENDER_CALLBACK: u32 = 23;
const MAX_FRAMES_PER_SLICE: u32 = 14;
/// The longest block the callback takes (the unit is told so); its buffers are made this long, once.
const MAX_BLOCK: usize = 8192;
const CURRENT_DEVICE: u32 = 2000;
const SCOPE_GLOBAL: u32 = 0;
const SCOPE_INPUT: u32 = 1;
const SCOPE_OUTPUT: u32 = 2;
const FLOAT_PACKED_NONINTERLEAVED: u32 = 1 | 8 | 32;

/// Messages from MIDI in, already on the channel they play (the MIDI-in callback leaves them here).
pub type Live = Arc<Mutex<Vec<[u8; 3]>>>;

/// Where an event plays: the built-in synth, an Audio Unit, or out as MIDI.
#[derive(Clone, Copy, PartialEq)]
enum Dest { Synth, Au, Out }

struct Ctx { app: Arc<Mutex<App>>, clock: Instant, synth: Synth, outbox: Arc<Mutex<Vec<MidiEvent>>>, sr: f64, evs: Vec<(usize, [u8; 3])>, spare: Vec<f32>, cpu: Cpu, live: Live,
    /// the Audio Units' sound this block (mixed into the synth before its master)
    ext_l: Vec<f32>, ext_r: Vec<f32>,
    /// the rigs (the EWI's, the SL88's): what their MIDI-in callbacks left, this block's of one (taken only when the rack
    /// plays them), and their sound's other ways: into the main reverb (left, right), past it
    rigs: Vec<Arc<RigIn>>, rig_evs: Vec<(usize, [u8; 3])>, bus: [Vec<f32>; 4],
    rack: Arc<Mutex<Rack>>, au_evs: Vec<(usize, [u8; 3])>,
    /// The rack's channel bits (read without its lock), and whether the last block's Audio Unit messages are still
    /// to play (the rack was busy: they go at the start of the next block, never lost).
    au_chs: Arc<std::sync::atomic::AtomicU16>, au_owed: bool,
    /// Where each key's note-on went: its note-off goes the same way, even when the channel changed between them (a
    /// sound picked while playing; an Audio Unit chain landing later).
    routes: KeyRoutes<Dest>,
    /// The blocks' times, and the player's events handed out by block (noteline-core's `transport`: MIDI out drained
    /// early by MIDI OUT TIMING, the synth / Audio Unit events kept for their own blocks; allocates nothing).
    blocks: BlockClock, tr: Transport<Dest>,
    /// the RHY page's chain beside the song: its drums
    beside: noteline_synth::Beside,
    /// the app's own sound on the EWI's page
    blown: noteline_synth::Blown,
    /// the tempo heard now and the beat (quarters; on by itself while stopped), for the Audio Units
    bpm: f64, beat: f64,
    host: HostClock, lat: f64, stats: Arc<Stats>, midi_offset: Arc<AtomicI64>,
    /// MIDI out not yet handed to the MIDI thread (its queue was busy that moment: it goes with the next block), and
    /// this block's MIDI in, taken from the MIDI-in callback's queue (kept: nothing allocated or freed here).
    out_carry: Vec<MidiEvent>, live_buf: Vec<[u8; 3]> }

/// A queue another thread holds only to push or take a message: an instant's wait at most.
fn queue<T>(m: &Mutex<T>) -> Option<std::sync::MutexGuard<'_, T>> { lock_within(m, Duration::from_micros(20)) }

pub struct Audio { unit: *mut c_void, ctx: *mut Ctx, pub rate: f64, au_run: Arc<AtomicBool>, au_thread: Option<std::thread::JoinHandle<()>>,
    /// The rack, kept here too (the callback's `Ctx` is its own while it runs).
    rack: Arc<Mutex<Rack>> }
unsafe impl Send for Audio {}

impl Audio {
    /// Start a device (None: the system default). None if it can't (the app then stays MIDI only).
    pub fn start(app: Arc<Mutex<App>>, clock: Instant, outbox: Arc<Mutex<Vec<MidiEvent>>>, dev: Option<DeviceId>, cpu: Cpu, live: Live, timing: &Timing) -> Option<Audio> {
        unsafe {
            let desc = AudioComponentDescription { component_type: fourcc(b"auou"), component_sub_type: fourcc(if dev.is_some() { b"ahal" } else { b"def " }), component_manufacturer: fourcc(b"appl"), component_flags: 0, component_flags_mask: 0 };
            let comp = AudioComponentFindNext(std::ptr::null_mut(), &desc);
            if comp.is_null() { return None; }
            let mut unit = std::ptr::null_mut();
            if AudioComponentInstanceNew(comp, &mut unit) != 0 || unit.is_null() { return None; }
            if let Some(d) = dev {
                if AudioUnitSetProperty(unit, CURRENT_DEVICE, SCOPE_GLOBAL, 0, &d as *const u32 as *const c_void, 4) != 0 { AudioComponentInstanceDispose(unit); return None; }
            }
            // the device's own rate, so nothing is resampled
            let mut dfmt = AudioStreamBasicDescription::default();
            let mut size = std::mem::size_of::<AudioStreamBasicDescription>() as u32;
            AudioUnitGetProperty(unit, STREAM_FORMAT, SCOPE_OUTPUT, 0, &mut dfmt as *mut _ as *mut c_void, &mut size);
            let sr = if dfmt.sample_rate > 8000.0 { dfmt.sample_rate } else { 48000.0 };
            let fmt = AudioStreamBasicDescription {
                sample_rate: sr, format_id: fourcc(b"lpcm"), format_flags: FLOAT_PACKED_NONINTERLEAVED,
                bytes_per_packet: 4, frames_per_packet: 1, bytes_per_frame: 4, channels_per_frame: 2, bits_per_channel: 32, reserved: 0,
            };
            if AudioUnitSetProperty(unit, STREAM_FORMAT, SCOPE_INPUT, 0, &fmt as *const _ as *const c_void, std::mem::size_of_val(&fmt) as u32) != 0 {
                AudioComponentInstanceDispose(unit); return None;
            }
            // the channels' Audio Units, built and swapped in by their own thread
            let rack = Arc::new(Mutex::new(Rack::default()));
            rack.lock().unwrap_or_else(|e| e.into_inner()).room(sr);
            rack.lock().unwrap_or_else(|e| e.into_inner()).meters = Some(app.lock().unwrap_or_else(|e| e.into_inner()).shell.meters.clone());
            let au_run = Arc::new(AtomicBool::new(true));
            let au_thread = { let (app, rack, run) = (app.clone(), rack.clone(), au_run.clone()); std::thread::spawn(move || crate::au::watch(app, rack, sr, run)) };
            // from the buffer's time stamp to its sound: the device's latency and the output unit's own
            let mut id: u32 = dev.unwrap_or(0);
            if id == 0 { let mut s = 4u32; AudioUnitGetProperty(unit, CURRENT_DEVICE, SCOPE_GLOBAL, 0, &mut id as *mut u32 as *mut c_void, &mut s); }
            let mut unit_lat = 0.0f64;
            let mut s = 8u32;
            AudioUnitGetProperty(unit, LATENCY, SCOPE_GLOBAL, 0, &mut unit_lat as *mut f64 as *mut c_void, &mut s);
            let lat = crate::devices::output_latency(id) as f64 / sr + unit_lat.max(0.0);
            let au_chs = rack.lock().unwrap_or_else(|e| e.into_inner()).chs.clone();
            let rigs = app.lock().unwrap_or_else(|e| e.into_inner()).shell.rigs.clone();
            let ctx = Box::into_raw(Box::new(Ctx { app, clock, rigs, rig_evs: Vec::with_capacity(2048), bus: std::array::from_fn(|_| vec![0.0; MAX_BLOCK]), synth: Synth::new(sr as f32), outbox, sr, evs: Vec::with_capacity(256), spare: vec![0.0; MAX_BLOCK], cpu, live, ext_l: vec![0.0; MAX_BLOCK], ext_r: vec![0.0; MAX_BLOCK],
                rack: rack.clone(), au_evs: Vec::with_capacity(1024), au_chs, au_owed: false,
                routes: KeyRoutes::default(), blocks: BlockClock::default(), tr: Transport::new(), beside: noteline_synth::Beside::new(sr as f32, MAX_BLOCK), blown: noteline_synth::Blown::new(sr as f32, MAX_BLOCK),
                bpm: 120.0, beat: 0.0, host: timing.host, lat, stats: timing.stats.clone(), midi_offset: timing.midi_offset.clone(),
                out_carry: Vec::with_capacity(4096), live_buf: Vec::with_capacity(1024) }));
            let max = MAX_BLOCK as u32;
            AudioUnitSetProperty(unit, MAX_FRAMES_PER_SLICE, SCOPE_GLOBAL, 0, &max as *const u32 as *const c_void, 4);
            let cb = AuRenderCallbackStruct { input_proc: render, input_proc_ref_con: ctx as *mut c_void };
            if AudioUnitSetProperty(unit, SET_RENDER_CALLBACK, SCOPE_INPUT, 0, &cb as *const _ as *const c_void, std::mem::size_of_val(&cb) as u32) != 0
                || AudioUnitInitialize(unit) != 0 || AudioOutputUnitStart(unit) != 0 {
                AudioComponentInstanceDispose(unit); drop(Box::from_raw(ctx));
                au_run.store(false, Ordering::Relaxed); let _ = au_thread.join();
                return None;
            }
            Some(Audio { unit, ctx, rate: sr, au_run, au_thread: Some(au_thread), rack })
        }
    }
    /// The channels' Audio Units (a plugin's own window reaches its unit through it).
    pub fn rack(&self) -> Arc<Mutex<Rack>> {
        self.rack.clone()
    }
    pub fn stop(mut self) {
        // (the callback first: it would play on beside whoever drives the player next, while the manager finishes)
        unsafe { AudioOutputUnitStop(self.unit); }
        self.au_run.store(false, Ordering::Relaxed);
        if let Some(t) = self.au_thread.take() { let _ = t.join(); }
        unsafe {
            AudioComponentInstanceDispose(self.unit);
            drop(Box::from_raw(self.ctx));
        }
    }
}

unsafe extern "C" fn render(refcon: *mut c_void, _flags: *mut u32, ts: *const c_void, _bus: u32, frames: u32, io: *mut AudioBufferList) -> i32 {
    if refcon.is_null() || io.is_null() { return 0; }
    noteline_core::guard(0, || render_block(&mut *(refcon as *mut Ctx), ts, frames as usize, &mut *io))
}

/// One block. Allocates nothing, and waits on no lock but the app's and the rack's (a third of the block at most, both
/// together).
unsafe fn render_block(ctx: &mut Ctx, ts: *const c_void, n: usize, list: &mut AudioBufferList) -> i32 {
    if n == 0 || list.number_buffers < 1 || list.buffers[0].data.is_null() { return 0; }
    let l = std::slice::from_raw_parts_mut(list.buffers[0].data as *mut f32, n);
    let mono = list.number_buffers < 2 || list.buffers[1].data.is_null();
    // longer than the unit was told it may ask for: silence (making longer buffers here would allocate)
    if n > ctx.spare.len().min(ctx.ext_l.len()).min(ctx.ext_r.len()) {
        l.fill(0.0);
        if !mono { std::slice::from_raw_parts_mut(list.buffers[1].data as *mut f32, n).fill(0.0); }
        return 0;
    }
    let r: &mut [f32] = if mono { &mut ctx.spare[..n] } else { std::slice::from_raw_parts_mut(list.buffers[1].data as *mut f32, n) };
    let began = Instant::now();
    let now = ctx.clock.elapsed().as_secs_f64();
    let dur = n as f64 / ctx.sr;
    // when this block's first sample comes out: its host time + the latency (no stamp: a guess, now + a block)
    let ts = (ts as *const AudioTimeStamp).as_ref();
    let out = match ts { Some(ts) if ts.flags & HOST_TIME_VALID != 0 && ts.host_time != 0 => ctx.host.secs(ts.host_time), _ => now + dur } + ctx.lat;
    // seamless: this block starts where the last one ended, drawn gently towards the stamp; a jump starts afresh
    let resyncs = ctx.blocks.resyncs;
    let t0 = ctx.blocks.start(out, dur);
    if ctx.blocks.resyncs != resyncs { ctx.stats.resync.fetch_add(1, Ordering::Relaxed); }
    let t1 = t0 + dur;
    let half = 0.5 / ctx.sr;
    ctx.stats.blocks.fetch_add(1, Ordering::Relaxed);
    // Space starts this far ahead, so the first notes are queued before their block (MIDI sent earlier than
    // the sound by MIDI OUT TIMING too)
    let early = (-(ctx.midi_offset.load(Ordering::Relaxed) as f64) * 1e-6).max(0.0);
    let lead = (t0 - now) + dur + 0.003 + early;
    ctx.stats.lead_us.store((lead * 1e6) as u64, Ordering::Relaxed);
    ctx.evs.clear();
    // the Audio Units' messages: what the last block couldn't play goes first, at this block's start
    if ctx.au_owed { for e in &mut ctx.au_evs { e.0 = 0; } } else { ctx.au_evs.clear(); }
    // a channel with an Audio Unit plays through it (its bit set by the rack, read without its lock)
    let chs = ctx.au_chs.load(Ordering::Relaxed);
    let to_au = |m: &[u8; 3]| m[0] >= 0x80 && m[0] < 0xF0 && chs & (1 << (m[0] & 15)) != 0;
    // the app is held only briefly (a key, or a frame's drawing calls: ~0.05 ms; the pixels are made after):
    // wait for it a third of the block at most, else play this block on what the player had ready (counted as busy)
    let budget = Duration::from_secs_f64(dur / 3.0);
    let app = lock_within(&ctx.app, budget);
    let mut waited = began.elapsed();
    if app.is_none() { ctx.stats.busy.fetch_add(1, Ordering::Relaxed); }
    {
        let dest = |synth: &Synth, m: &[u8; 3]| if to_au(m) { Dest::Au } else if synth.takes(m) { Dest::Synth } else { Dest::Out };
        // (MIDI out: handed over `early`, sent earlier than the sound: MIDI OUT TIMING < 0)
        match app {
            Some(mut a) => {
                ctx.synth.set_hold(a.player.hold);                 // (CROSSFADE: "hold")
                // (the tempo heard now, a tempo column's too: echoes, LFOs and steps in time with it; the plugins ask for it)
                ctx.bpm = a.player.bpm_at(&a.song, t0);
                if let Some(b) = a.player.beat_at(t0) { ctx.beat = b; }
                ctx.synth.follow_at(&a.song, ctx.bpm);
                ctx.beside.follow(a.rhythm_song(), ctx.bpm);
                ctx.blown.follow(a.own_playing());
                ctx.synth.share_meters(&a.shell.meters);           // the MIXER page's meters
                let (routes, synth) = (&mut ctx.routes, &ctx.synth);
                ctx.tr.block(&mut a, t0, t1, half, None, Some(lead), early, |e| match routes.route(&e.msg, || dest(synth, &e.msg)) {
                    Dest::Out => None,
                    d => Some(d),
                });
            }
            None => {
                let (routes, synth) = (&mut ctx.routes, &ctx.synth);
                ctx.tr.skip(t0, t1, half, early, |e| match routes.route(&e.msg, || dest(synth, &e.msg)) {
                    Dest::Out => None,
                    d => Some(d),
                });
            }
        }
        // played on a MIDI keyboard: at the start of the block, through the synth or out (its queue busy this
        // moment: in the next block)
        ctx.live_buf.clear();
        if let Some(mut q) = queue(&ctx.live) { ctx.live_buf.extend(q.drain(..)); }
        for i in 0..ctx.live_buf.len() {
            let msg = ctx.live_buf[i];
            match ctx.routes.route(&msg, || dest(&ctx.synth, &msg)) {
                Dest::Au => ctx.au_evs.push((0, msg)),
                Dest::Synth => ctx.evs.push((0, msg)),
                // MIDI thru: at once (MIDI OUT TIMING, added as it goes out, is for the song's notes)
                Dest::Out => ctx.out_carry.push(MidiEvent { t: now - ctx.midi_offset.load(Ordering::Relaxed) as f64 * 1e-6, msg }),
            }
        }
        // MIDI out: the MIDI thread sends it on time (its queue busy this moment: handed over with the next block,
        // still ahead of its time by the lead)
        ctx.out_carry.extend(ctx.tr.out.iter().copied());
        if !ctx.out_carry.is_empty() { if let Some(mut q) = queue(&ctx.outbox) { q.extend(ctx.out_carry.drain(..)); } }
        ctx.beside.take(ctx.tr.rhythm(), t0, n);
        for (e, d) in &ctx.tr.here {
            if e.t < t0 - 1e-6 { ctx.stats.late(t0 - e.t); }
            let at = (((e.t - t0) * ctx.sr).round().max(0.0) as usize).min(n - 1);
            match d {
                Dest::Au => ctx.au_evs.push((at, e.msg)),
                _ => ctx.evs.push((at, e.msg)),
            }
        }
    }
    l.fill(0.0); r.fill(0.0);
    // the Audio Units first, into their own buffers: the synth mixes them in before its master (MIXER master volume,
    // glue, ceiling, meters). Its manager holds the rack only to swap a chain or note a setting: waited for, or every
    // plugin would fall silent for a block (a click) while a setting moves
    let (el, er) = (&mut ctx.ext_l[..n], &mut ctx.ext_r[..n]);
    el.fill(0.0); er.fill(0.0);
    let evs = std::mem::take(&mut ctx.evs);
    for b in &mut ctx.bus { b[..n].fill(0.0); }
    let asked = Instant::now();
    let rack = lock_within(&ctx.rack, budget.saturating_sub(waited));
    waited += asked.elapsed();
    match rack {
        Some(mut rack) => {
            rack.at(ctx.bpm, ctx.beat);
            let au_peaks = rack.render(&ctx.au_evs, el, er);
            ctx.au_owed = false;
            for (k, e) in ctx.rigs.iter().enumerate() {
                ctx.rig_evs.clear();
                e.take_block(&mut ctx.rig_evs, n, ctx.sr);
                let own = if k == noteline_core::rig::EWI { ctx.blown.play(&ctx.rig_evs, n) } else { None };
                rack.render_rig(k, &ctx.rig_evs, e.gains(), el, er, &mut ctx.bus, own);
            }
            let [sl, sr, pl, pr] = &mut ctx.bus;
            ctx.beside.add(&mut pl[..n], &mut pr[..n]);
            let rigs = noteline_synth::Rigs { send: [&sl[..n], &sr[..n]], past: [&pl[..n], &pr[..n]] };
            rack.tick();
            // the built-in sounds, through the Audio Unit effects on their channels and the master (the rack's lock
            // kept for the block: its manager takes it only to swap a chain)
            ctx.synth.render_events_rigs(l, r, &evs, Some((&ctx.ext_l[..n], &ctx.ext_r[..n], au_peaks)), Some(&mut *rack), Some(rigs));
        }
        // never lose a note-off: keep them for the next block (within the room already there: no allocation); this
        // block plays past the effects
        None => {
            ctx.au_owed = true; let cap = ctx.au_evs.capacity(); if ctx.au_evs.len() > cap / 2 { ctx.au_evs.retain(|(_, m)| matches!(m[0] & 0xF0, 0x80 | 0xB0 | 0xE0) || (m[0] & 0xF0 == 0x90 && m[2] == 0)); }
            ctx.synth.render_events_rigs(l, r, &evs, Some((&ctx.ext_l[..n], &ctx.ext_r[..n], [0.0; 16])), None, ctx.beside.play(n));
        }
    }
    if mono { for (a, b) in l.iter_mut().zip(r.iter()) { *a = (*a + b) * 0.5; } }
    ctx.evs = evs;
    ctx.beat += dur * ctx.bpm / 60.0;
    // the share of the block's time the work took (not the wait for the screen): up at once, down slowly
    let load = ((began.elapsed() - waited).as_secs_f64() * ctx.sr / n.max(1) as f64) as f32;
    let was = ctx.cpu.get();
    ctx.cpu.set(if load > was { load } else { was * 0.97 + load * 0.03 });
    0
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::alloc::{GlobalAlloc, Layout, System};
    use std::cell::Cell;
    struct Counting;
    thread_local! { static ON: Cell<bool> = const { Cell::new(false) }; static N_A: Cell<(usize, usize)> = const { Cell::new((0, 0)) }; }
    fn note(free: bool) {
        if !ON.try_with(|c| c.get()).unwrap_or(false) { return; }
        N_A.with(|n| { let (a, f) = n.get(); n.set(if free { (a, f + 1) } else { (a + 1, f) }); });
    }
    unsafe impl GlobalAlloc for Counting {
        unsafe fn alloc(&self, l: Layout) -> *mut u8 { note(false); System.alloc(l) }
        unsafe fn dealloc(&self, p: *mut u8, l: Layout) { note(true); System.dealloc(p, l) }
        unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { note(false); System.realloc(p, l, n) }
    }
    #[global_allocator]
    static A: Counting = Counting;

    /// The callback as `start` sets it up, with no device: each block at its own time.
    struct Rig { ctx: Box<Ctx>, t: f64, n: usize, l: Vec<f32>, r: Vec<f32> }
    impl Rig {
        fn new(app: App, n: usize) -> Rig {
            let sr = 48000.0;
            let clock = Instant::now();
            let app = Arc::new(Mutex::new(app));
            let rigs = app.lock().unwrap().shell.rigs.clone();
            let rack = Arc::new(Mutex::new(Rack::default()));
            rack.lock().unwrap().room(sr);
            rack.lock().unwrap().meters = Some(app.lock().unwrap().shell.meters.clone());
            let au_chs = rack.lock().unwrap().chs.clone();
            let ctx = Box::new(Ctx { app, clock, rigs, rig_evs: Vec::with_capacity(2048), bus: std::array::from_fn(|_| vec![0.0; MAX_BLOCK]), synth: Synth::new(sr as f32), outbox: Arc::new(Mutex::new(Vec::with_capacity(8192))), sr, evs: Vec::with_capacity(256), spare: vec![0.0; MAX_BLOCK], cpu: Cpu::default(), bpm: 120.0, beat: 0.0, live: Arc::new(Mutex::new(Vec::with_capacity(1024))), ext_l: vec![0.0; MAX_BLOCK], ext_r: vec![0.0; MAX_BLOCK],
                rack, au_evs: Vec::with_capacity(1024), au_chs, au_owed: false,
                routes: KeyRoutes::default(), blocks: BlockClock::default(), tr: Transport::new(), beside: noteline_synth::Beside::new(sr as f32, MAX_BLOCK), blown: noteline_synth::Blown::new(sr as f32, MAX_BLOCK),
                host: HostClock::new(clock), lat: 0.013, stats: Arc::new(Stats::default()), midi_offset: Arc::new(AtomicI64::new(0)),
                out_carry: Vec::with_capacity(4096), live_buf: Vec::with_capacity(1024) });
            Rig { ctx, t: 1.0, n, l: vec![0.0; n], r: vec![0.0; n] }
        }
        /// One block; what it allocated and freed.
        fn block(&mut self) -> (usize, usize) {
            self.ctx.clock = Instant::now() - Duration::from_secs_f64(self.t);
            self.t += self.n as f64 / 48000.0;
            let b = (self.n * 4) as u32;
            let mut list = AudioBufferList { number_buffers: 2, buffers: [AudioBuffer { number_channels: 1, data_byte_size: b, data: self.l.as_mut_ptr() as *mut c_void }, AudioBuffer { number_channels: 1, data_byte_size: b, data: self.r.as_mut_ptr() as *mut c_void }] };
            N_A.with(|n| n.set((0, 0)));
            ON.with(|c| c.set(true));
            unsafe { render_block(&mut self.ctx, std::ptr::null(), self.n, &mut list) };
            ON.with(|c| c.set(false));
            N_A.with(|n| n.get())
        }
    }
    fn app(song: noteline_core::model::Song) -> App {
        let mut a = App::new(song);
        a.shell.sound_on = true;
        (a.shell.sound_params, a.shell.sound_arts, a.shell.shapes) = (noteline_synth::params, noteline_synth::articulations, noteline_synth::SHAPES);
        let mut rig = noteline_core::rig::Rig::default();
        rig.own.on = true;
        a.set_rigs([rig, Default::default()]);
        a.set_library(std::path::PathBuf::from("../target/tmp/h14_lib"));
        a
    }

    /// Random keys on every page while it plays: the callback allocates and frees nothing.
    #[test]
    fn random_keys_and_the_callback_never_touches_the_heap() {
        use noteline_core::{Key, Mods, model::Song};
        let keys = [Key::Up, Key::Down, Key::Left, Key::Right, Key::Down, Key::Right, Key::D, Key::X, Key::A, Key::G, Key::Enter, Key::Backspace, Key::Escape, Key::Tab, Key::U, Key::P, Key::I, Key::O, Key::Y, Key::F, Key::H,
            Key::Z, Key::Space, Key::N, Key::M, Key::Comma, Key::Period, Key::V, Key::C, Key::S, Key::B];
        let mods = [Key::D, Key::X, Key::A, Key::F, Key::V];
        let seeds: u64 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(6);
        let mut bad = vec![];
        for seed in 1..=seeds {
            let song = [Song::drum_demo, Song::showcase, Song::two_five_one, Song::metal_demo, Song::piano_demo_built_in, Song::demo][seed as usize % 6]();
            let mut rng = seed.wrapping_mul(0x9E3779B97F4A7C15) | 1;
            let mut r = |m: usize| { rng ^= rng << 13; rng ^= rng >> 7; rng ^= rng << 17; (rng >> 20) as usize % m };
            let mut c = Rig::new(app(song), 256);
            // (the first lock of a mutex allocates on macOS: once each, at the start)
            drop((c.ctx.outbox.lock(), c.ctx.live.lock()));
            for e in &c.ctx.rigs { e.play([0xB0, 2, 90]); }
            for _ in 0..3 { c.block(); }
            let mut held: Vec<Key> = vec![];
            for step in 0..400 {
                let what;
                {
                    let arc = c.ctx.app.clone();
                    let mut a = arc.lock().unwrap();
                    let now = c.t;
                    match r(20) {
                        0..=2 => { let k = mods[r(mods.len())]; what = format!("mod {k:?}"); if let Some(at) = held.iter().position(|h| *h == k) { held.remove(at); a.key_up(k); } else { held.push(k); a.key_down(k, Mods::default(), false, now); } }
                        3..=15 => { let k = keys[r(keys.len())]; what = format!("{k:?} with {held:?}"); if !held.contains(&k) { for n in 0..1 + r(5) { a.key_down(k, Mods::default(), n > 0, now); } a.key_up(k); } }
                        16 => { what = "undo".into(); let m = Mods { cmd: true, ..Mods::default() }; a.key_down(Key::Z, m, false, now); a.key_up(Key::Z); }
                        _ => { what = "play".into(); if !a.player.playing { a.toggle_play(now); } }
                    }
                    a.update(now);
                }
                if r(4) == 0 { let (k, m) = (r(2), [[0x90, 60 + r(12) as u8, 90], [0x80, 60 + r(12) as u8, 0], [0xB0, 2, r(128) as u8], [0xE0, 0, r(128) as u8]][r(4)]); c.ctx.rigs[k].play(m); c.ctx.live.lock().unwrap().push(m); }
                // (and the app held by a long key now and then)
                let arc = c.ctx.app.clone();
                let busy = (r(12) == 0).then(|| arc.lock().unwrap());
                for b in 0..r(if busy.is_some() { 60 } else { 12 }) {
                    let (al, fr) = c.block();
                    if al + fr > 0 { bad.push(format!("seed {seed} step {step} block {b} after {what}: {al} allocations, {fr} frees")); }
                }
            }
        }
        for b in bad.iter().take(30) { println!("{b}"); }
        assert!(bad.is_empty(), "{} blocks touched the heap", bad.len());
    }

    /// Played on a MIDI keyboard, sent on to the MIDI port: at once, whatever MIDI OUT TIMING is (it is for the song's notes).
    #[test]
    fn midi_thru_goes_out_at_once_with_out_timing_later() {
        let mut c = Rig::new(app(noteline_core::model::Song::demo()), 256);
        c.ctx.midi_offset.store(20_000, Ordering::Relaxed);
        c.block();
        c.ctx.live.lock().unwrap().push([0x9F, 60, 100]);
        let now = c.t;
        c.block();
        let mut q = noteline_core::transport::OutQueue::default();
        q.extend(c.ctx.outbox.lock().unwrap().drain(..));
        let due = q.next_due(0.020).expect("sent on");
        assert!(due < now + 0.006, "the key goes out {:.1} ms after it was taken", (due - now) * 1000.0);
    }
}
