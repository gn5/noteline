//! The tracker as a VST3 plugin (macOS): the same screen and keys as the standalone app, MIDI out on
//! an event output bus (each column on its own MIDI channel), tempo and transport from the host.
//!
//! One class does everything (a "single component" plugin: IComponent + IAudioProcessor +
//! IEditController on one object), which every major host supports. It is an instrument with a
//! silent stereo output, so hosts put it in an instrument slot; its MIDI goes to other instruments
//! through the host's routing (Renoise: the plugin's "MIDI Routing" / instrument MIDI output).
//!
//! Threads: `process` runs on the host's audio thread, the editor on the main thread. They share
//! the `App` behind a mutex; the editor holds it only while handling a key or drawing (~1.5 ms).

mod editor;
mod vst3;

use std::ffi::{c_char, c_void};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;
use noteline_core::model::Song;
use noteline_core::{guard, App};
use noteline_core::transport::{lock_within, HostPos, Transport};
use vst3::*;

pub const CLASS_ID: Tuid = uid(0x7C1E5A10, 0x3B9D4F62, 0x9A41C8D5, 0x2E6F0B37);
const NAME: &str = "Noteline";
const VENDOR: &str = "Guillaume Noell";
const VERSION: &str = env!("CARGO_PKG_VERSION");
/// Saved songs larger than this are refused (protects against a corrupt project).
const MAX_STATE: usize = 16 << 20;

// ----- shared state -----

pub struct State {
    pub app: App,
    /// Audio time (seconds of samples processed) at the start of the last block, and when that was.
    clock_base: f64,
    clock_at: Instant,
    sample_rate: f64,
    samples: u64,
    /// Whether the host's transport was playing in the last block.
    host_playing: bool,
}

impl State {
    /// The audio clock as seen from the main thread: the last block's time plus the time since. While the host plays, its
    /// blocks lead (an offline render may be slow: no more than a second past the last one); else it goes on without them
    /// (a host that suspends a silent plugin: a held button repeats, a glow fades), and the next block jumps to it.
    pub fn now(&self) -> f64 {
        let since = self.clock_at.elapsed().as_secs_f64();
        self.clock_base + if self.host_playing { since.min(1.0) } else { since }
    }
    /// No block for a second: nothing of a playback sounds or moves.
    pub fn asleep(&self) -> bool { self.clock_at.elapsed().as_secs_f64() > 1.0 }
}

/// What a block needs even when the editor has the app: where its notes go, and which it already has for a moment ahead
/// (`Transport::skip`). Locked after `State`, never before it.
struct Play {
    /// Following the host's transport (start / stop / jumps / count-in / loops / loads: noteline-core's `transport`).
    tr: Transport<()>,
    /// When the next block starts (the audio clock), and the sample rate.
    next: f64,
    rate: f64,
}

pub type Shared = Arc<Mutex<State>>;
pub fn lock(s: &Shared) -> MutexGuard<'_, State> { s.lock().unwrap_or_else(|e| e.into_inner()) }

// ----- the plugin object -----

#[repr(C)]
struct Plugin {
    // one vtable pointer per interface; the host gets a pointer to one of these fields
    component: *const IComponentVtbl,
    processor: *const IAudioProcessorVtbl,
    controller: *const IEditControllerVtbl,
    refs: AtomicU32,
    shared: Shared,
    play: Mutex<Play>,
    /// Samples of blocks played without the app because the editor held the lock (added to the clock on the next one).
    missed: AtomicU64,
    /// The sample rate, read without the lock (how long a block may wait for it).
    rate: AtomicU32,
    /// The built-in sounds (a build with the `sound` feature), made when the host sets up processing: only the
    /// audio thread uses them then, so they render every block, even one whose MIDI waits because the editor holds
    /// the lock.
    #[cfg(feature = "sound")]
    synth: Mutex<Option<sound::Sound>>,
}

const PTR: usize = std::mem::size_of::<*const c_void>();
unsafe fn ptr_component(this: *mut c_void) -> *const Plugin { this as *const Plugin }
unsafe fn ptr_processor(this: *mut c_void) -> *const Plugin { (this as *const u8).sub(PTR) as *const Plugin }
unsafe fn ptr_controller(this: *mut c_void) -> *const Plugin { (this as *const u8).sub(2 * PTR) as *const Plugin }
/// The plugin behind an interface pointer, for the length of one call (the host holds a reference while it calls).
unsafe fn from_component<'a>(this: *mut c_void) -> &'a Plugin { &*ptr_component(this) }
unsafe fn from_processor<'a>(this: *mut c_void) -> &'a Plugin { &*ptr_processor(this) }
unsafe fn from_controller<'a>(this: *mut c_void) -> &'a Plugin { &*ptr_controller(this) }

impl Plugin {
    fn new() -> *mut Plugin {
        #[cfg(feature = "sound")]
        let mut app = { let mut a = App::new(Song::drum_demo()); a.shell.sound_on = true; a.shell.sound_params = noteline_synth::params; a.shell.sound_arts = noteline_synth::articulations; a.shell.shapes = noteline_synth::SHAPES; a.shell.capture = Some(noteline_synth::capture_render); a.shell.multis = noteline_core::multis::scan(&noteline_core::multis::root(&noteline_core::library::default_root())); a.show_drums(); a };
        #[cfg(not(feature = "sound"))]
        let mut app = App::new(Song::demo());
        app.shell.bpm_editable = false; // tempo comes from the host
        app.use_keys_file(noteline_core::library::default_root().join(".keys"));   // keys remapped on the help page, as in the app
        let shared = Arc::new(Mutex::new(State {
            app, clock_base: 0.0, clock_at: Instant::now(), sample_rate: 44100.0, samples: 0, host_playing: false,
        }));
        let play = Mutex::new(Play { tr: { let mut t = Transport::new(); t.beside_out = !cfg!(feature = "sound"); t }, next: 0.0, rate: 44100.0 });
        Box::into_raw(Box::new(Plugin {
            component: &COMPONENT_VTBL, processor: &PROCESSOR_VTBL, controller: &CONTROLLER_VTBL,
            refs: AtomicU32::new(1), shared, play, missed: AtomicU64::new(0), rate: AtomicU32::new(44100),
            #[cfg(feature = "sound")]
            synth: Mutex::new(None),
        }))
    }

    unsafe fn query(&self, iid: *const u8, obj: *mut *mut c_void) -> TResult {
        if obj.is_null() { return kInvalidArgument; }
        let p: *mut c_void = if iid_eq(iid, &IID_FUnknown) || iid_eq(iid, &IID_IPluginBase) || iid_eq(iid, &IID_IComponent) {
            &self.component as *const _ as *mut c_void
        } else if iid_eq(iid, &IID_IAudioProcessor) {
            &self.processor as *const _ as *mut c_void
        } else if iid_eq(iid, &IID_IEditController) {
            &self.controller as *const _ as *mut c_void
        } else {
            *obj = std::ptr::null_mut();
            return kNoInterface;
        };
        self.refs.fetch_add(1, Ordering::Relaxed);
        *obj = p;
        kResultOk
    }
    fn play(&self) -> MutexGuard<'_, Play> { self.play.lock().unwrap_or_else(|e| e.into_inner()) }
    fn add_ref(&self) -> u32 { self.refs.fetch_add(1, Ordering::Relaxed) + 1 }
    /// Drops a reference; the last one frees the plugin. By a raw pointer: no reference to it may be alive then.
    unsafe fn release(p: *const Plugin) -> u32 {
        let n = (*p).refs.fetch_sub(1, Ordering::AcqRel) - 1;
        if n == 0 { guard((), || drop(Box::from_raw(p as *mut Plugin))); }
        n
    }
}

// FUnknown, once per interface
macro_rules! unknown_fns {
    ($from:ident, $ptr:ident, $q:ident, $a:ident, $r:ident) => {
        unsafe extern "C" fn $q(this: *mut c_void, iid: *const u8, obj: *mut *mut c_void) -> TResult { $from(this).query(iid, obj) }
        unsafe extern "C" fn $a(this: *mut c_void) -> u32 { $from(this).add_ref() }
        unsafe extern "C" fn $r(this: *mut c_void) -> u32 { Plugin::release($ptr(this)) }
    };
}
unknown_fns!(from_component, ptr_component, c_query, c_add_ref, c_release);
unknown_fns!(from_processor, ptr_processor, p_query, p_add_ref, p_release);
unknown_fns!(from_controller, ptr_controller, e_query, e_add_ref, e_release);

// ----- IComponent -----

unsafe extern "C" fn initialize(_this: *mut c_void, _context: *mut c_void) -> TResult { kResultOk }
unsafe extern "C" fn terminate(_this: *mut c_void) -> TResult { kResultOk }
unsafe extern "C" fn get_controller_class_id(_this: *mut c_void, _cid: *mut u8) -> TResult { kNotImplemented } // single component
unsafe extern "C" fn set_io_mode(_this: *mut c_void, _mode: i32) -> TResult { kResultOk }
unsafe extern "C" fn get_bus_count(_this: *mut c_void, media: i32, dir: i32) -> i32 {
    if dir == kOutput && (media == kAudio || media == kEvent) { 1 } else { 0 }
}
unsafe extern "C" fn get_bus_info(_this: *mut c_void, media: i32, dir: i32, index: i32, info: *mut BusInfo) -> TResult {
    if info.is_null() || dir != kOutput || index != 0 || (media != kAudio && media != kEvent) { return kInvalidArgument; }
    let info = &mut *info;
    info.mediaType = media;
    info.direction = dir;
    info.channelCount = if media == kAudio { 2 } else { 16 };
    put_str16(&mut info.name, if media == kAudio { "Out (silent)" } else { "MIDI Out" });
    info.busType = kMain;
    info.flags = kDefaultActive;
    kResultOk
}
unsafe extern "C" fn get_routing_info(_this: *mut c_void, _i: *mut RoutingInfo, _o: *mut RoutingInfo) -> TResult { kNotImplemented }
unsafe extern "C" fn activate_bus(_this: *mut c_void, _m: i32, _d: i32, _i: i32, _s: TBool) -> TResult { kResultOk }
unsafe extern "C" fn set_active(this: *mut c_void, state: TBool) -> TResult {
    guard(kInternalError, || {
        if state == 0 { host_stopped(from_component(this)); }
        kResultOk
    })
}
/// The host stopped processing: what sounds is let go (the transport's own stop).
fn host_stopped(plugin: &Plugin) {
    let mut s = lock(&plugin.shared);
    let now = s.now();
    s.host_playing = false;
    plugin.play().tr.host_stopped(&mut s.app, now);
}
unsafe extern "C" fn set_state(this: *mut c_void, stream: *mut IBStream) -> TResult {
    if stream.is_null() { return kInvalidArgument; }
    guard(kInternalError, || {
        // larger than MAX_STATE: refused (the song in the project is left as it is, not loaded cut short)
        let Some(bytes) = IBStream::read_all(stream, MAX_STATE) else { return kResultFalse };
        let Ok(text) = std::str::from_utf8(&bytes) else { return kResultFalse };
        let Some(song) = Song::from_text(text) else { return kResultFalse };
        let mut s = lock(&from_component(this).shared);
        let now = s.now();
        s.app.load_host_song(song, now);
        s.app.rhythm_restore(text, now);                       // the RHY page, kept beside the song
        // tempo stays the host's (a load restarts from the host's position: `App.shell.loads`)
        kResultOk
    })
}
unsafe extern "C" fn get_state(this: *mut c_void, stream: *mut IBStream) -> TResult {
    if stream.is_null() { return kInvalidArgument; }
    guard(kInternalError, || {
        // (cheap copies under the lock: a big song's text takes a millisecond, more than a block may wait)
        let (song, rhythm) = { let s = lock(&from_component(this).shared); (s.app.song.clone(), s.app.rhythm_save()) };
        let mut text = song.to_text() + &rhythm.map_or(String::new(), |r| r.lines());
        if !text.ends_with('\n') { text.push('\n'); }
        if IBStream::write_all(stream, text.as_bytes()) { kResultOk } else { kResultFalse }
    })
}

static COMPONENT_VTBL: IComponentVtbl = IComponentVtbl {
    unknown: FUnknownVtbl { queryInterface: c_query, addRef: c_add_ref, release: c_release },
    initialize, terminate,
    getControllerClassId: get_controller_class_id, setIoMode: set_io_mode, getBusCount: get_bus_count,
    getBusInfo: get_bus_info, getRoutingInfo: get_routing_info, activateBus: activate_bus,
    setActive: set_active, setState: set_state, getState: get_state,
};

// ----- IAudioProcessor -----

unsafe extern "C" fn set_bus_arrangements(_this: *mut c_void, _ins: *mut u64, n_in: i32, outs: *mut u64, n_out: i32) -> TResult {
    if n_in == 0 && n_out == 1 && !outs.is_null() && *outs == kSpeakerStereo { kResultTrue } else { kResultFalse }
}
unsafe extern "C" fn get_bus_arrangement(_this: *mut c_void, dir: i32, index: i32, arr: *mut u64) -> TResult {
    if arr.is_null() || dir != kOutput || index != 0 { return kInvalidArgument; }
    *arr = kSpeakerStereo;
    kResultOk
}
unsafe extern "C" fn can_process_sample_size(_this: *mut c_void, size: i32) -> TResult { if size == kSample32 { kResultTrue } else { kResultFalse } }
unsafe extern "C" fn get_latency_samples(_this: *mut c_void) -> u32 { 0 }
/// The rate and the longest block: the sounds are made here (off the audio thread), at that rate.
unsafe extern "C" fn setup_processing(this: *mut c_void, setup: *mut ProcessSetup) -> TResult {
    if setup.is_null() { return kInvalidArgument; }
    let (sr, _max) = ((*setup).sampleRate, (*setup).maxSamplesPerBlock);
    guard(kInternalError, || {
        if sr > 0.0 {
            let plugin = from_processor(this);
            lock(&plugin.shared).sample_rate = sr;
            plugin.play().rate = sr;
            plugin.rate.store(sr as u32, Ordering::Relaxed);
            #[cfg(feature = "sound")]
            sound::prepare(plugin, sr, _max.max(0) as usize);
        }
        kResultOk
    })
}
unsafe extern "C" fn set_processing(this: *mut c_void, state: TBool) -> TResult {
    guard(kInternalError, || {
        if state == 0 { host_stopped(from_processor(this)); }
        kResultOk
    })
}
/// With the built-in sounds: an endless tail (reverb and delay ring on after the notes). Without: none.
unsafe extern "C" fn get_tail_samples(_this: *mut c_void) -> u32 { if cfg!(feature = "sound") { u32::MAX } else { 0 } }

unsafe extern "C" fn process(this: *mut c_void, data: *mut ProcessData) -> TResult {
    if data.is_null() { return kInvalidArgument; }
    guard(kInternalError, || process_block(from_processor(this), &mut *data))
}

/// One block: silence (or the sounds) out, the host's transport followed, this block's MIDI handed to the host.
/// Allocates nothing.
unsafe fn process_block(plugin: &Plugin, d: &mut ProcessData) -> TResult {
    let n = d.numSamples.max(0) as usize;

    // silent audio out
    if !d.outputs.is_null() {
        for b in 0..d.numOutputs.max(0) as usize {
            let bus = &mut *d.outputs.add(b);
            if bus.channelBuffers.is_null() { continue; }
            for ch in 0..bus.numChannels.max(0) as usize {
                let p = *bus.channelBuffers.add(ch) as *mut f32;
                if !p.is_null() && n > 0 { std::ptr::write_bytes(p, 0, n); }
            }
            bus.silenceFlags = (1u64 << bus.numChannels.clamp(0, 63)) - 1;
        }
    }
    // no samples (a host flushing parameters): nothing to play, and what is due stays for the next real block
    if n == 0 { return kResultOk; }

    // the editor holds the lock for an instant (a key, a frame's drawing calls: ~0.05 ms, 60 times a second while it
    // plays): waited for, a quarter of the block at most (a host rendering offline has the time: longer), else this
    // block plays what the player already had for it, and the clock keeps counting
    let rate = plugin.rate.load(Ordering::Relaxed).max(8000) as f64;
    let budget = if d.processMode == kOffline { 0.5 } else { n as f64 / rate / 4.0 };
    // the host's transport this block
    let host = d.processContext.as_ref().map(|ctx| HostPos {
        playing: ctx.state & kPlaying != 0,
        ppq: (ctx.state & kProjectTimeMusicValid != 0).then_some(ctx.projectTimeMusic),
        tempo: (ctx.state & kTempoValid != 0).then_some(ctx.tempo),
        cycle: (ctx.state & kCycleActive != 0).then_some((ctx.cycleStartMusic, ctx.cycleEndMusic)),
    });
    let mut s = match lock_within(&plugin.shared, std::time::Duration::from_secs_f64(budget)) {
        Some(g) => g,
        None => {
            plugin.missed.fetch_add(n as u64, Ordering::Relaxed);
            let mut p = plugin.play();
            let (sr, start) = (p.rate, p.next);
            let end = start + n as f64 / sr;
            p.next = end;
            #[cfg(feature = "sound")]
            let mut snd = sound::held(plugin);
            if p.tr.goes_on(host.as_ref(), n as f64 / sr) {
                p.tr.skip(start, end, 0.5 / sr, 0.0, |_e| {
                    #[cfg(feature = "sound")]
                    if snd.as_ref().is_some_and(|s| s.synth.takes(&_e.msg)) { return Some(()); }
                    None
                });
            } else { p.tr.hush(n as f64 / sr); }               // (started, stopped, jumped: its notes come in the next)
            #[cfg(feature = "sound")]
            if let Some(sn) = snd.as_mut() { sn.take(&p.tr, start, sr, n); }
            #[cfg(feature = "sound")]
            drop(snd);
            send_events(d, &p.tr.out, start, sr, n);
            drop(p);
            #[cfg(feature = "sound")]
            sound::render(plugin, d, n);
            return kResultOk;
        }
    };
    // (the transport heard of them as they were played)
    let missed = plugin.missed.swap(0, Ordering::Relaxed);
    s.samples += missed;
    let sr = s.sample_rate;

    // the audio clock: samples processed. If the host stopped calling us for a while, jump ahead
    // so the clock never runs behind what the editor has already seen.
    let mut start = s.samples as f64 / sr;
    let gap = s.clock_base + s.clock_at.elapsed().as_secs_f64();
    // (not while the host plays: its position leads then, and a slow offline render must keep the host's time)
    // (a run of our own waited meanwhile: `Player::waited`)
    if gap > start + 0.25 && !s.host_playing { s.samples = (gap * sr) as u64; start = s.samples as f64 / sr; }
    let end = start + n as f64 / sr;
    s.clock_base = start;
    s.clock_at = Instant::now();
    s.samples += n as u64;

    // follow the host, schedule ahead (a long block, e.g. an offline bounce, to its end), and take what falls inside this
    // block: the built-in sounds' channels play here, the rest goes out as MIDI
    let mut p = plugin.play();
    p.next = end;
    #[cfg(feature = "sound")]
    let mut snd = sound::follow(plugin, &s.app, start);
    // Space (the host stopped) starts in the next block, however long or short blocks are
    let lead = n as f64 / sr + 0.003;
    p.tr.block(&mut s.app, start, end, 0.5 / sr, host.as_ref(), Some(lead), 0.0, |_e| {
        #[cfg(feature = "sound")]
        if snd.as_ref().is_some_and(|s| s.synth.takes(&_e.msg)) { return Some(()); }
        None
    });
    s.host_playing = p.tr.host_playing();
    #[cfg(feature = "sound")]
    if let Some(sn) = snd.as_mut() { sn.take(&p.tr, start, sr, n); }
    #[cfg(feature = "sound")]
    drop(snd);
    drop(s);
    send_events(d, &p.tr.out, start, sr, n);
    drop(p);
    #[cfg(feature = "sound")]
    sound::render(plugin, d, n);
    kResultOk
}

/// The block's MIDI (from `start`, `n` samples long) handed to the host.
unsafe fn send_events(d: &mut ProcessData, events: &[noteline_core::player::MidiEvent], start: f64, sr: f64, n: usize) {
    if let Some(out) = d.outputEvents.as_mut() {
        let add = (*out.vtbl).addEvent;
        for e in events {
            let offset = (((e.t - start) * sr).round() as i64).clamp(0, n.saturating_sub(1) as i64) as i32;
            let (status, ch) = (e.msg[0] & 0xF0, (e.msg[0] & 15) as i16);
            let mut ev = Event { busIndex: 0, sampleOffset: offset, ppqPosition: 0.0, flags: 0, type_: 0, body: EventBody { _size: [0; 3] } };
            if status == 0x90 && e.msg[2] > 0 {
                ev.type_ = kNoteOnEvent;
                ev.body.noteOn = NoteOnEvent { channel: ch, pitch: e.msg[1] as i16, tuning: 0.0, velocity: e.msg[2] as f32 / 127.0, length: 0, noteId: -1 };
            } else if status == 0x80 || status == 0x90 {
                ev.type_ = kNoteOffEvent;
                ev.body.noteOff = NoteOffEvent { channel: ch, pitch: e.msg[1] as i16, velocity: 0.0, noteId: -1, tuning: 0.0 };
            } else if status == 0xB0 {
                ev.type_ = kLegacyMIDICCOutEvent;
                ev.body.cc = LegacyMIDICCOutEvent { controlNumber: e.msg[1], channel: ch as i8, value: e.msg[2] as i8, value2: 0 };
            } else if status == 0xE0 {
                // pitch bend: VST3 sends it as the legacy CC "kPitchBend" (129), LSB then MSB
                ev.type_ = kLegacyMIDICCOutEvent;
                ev.body.cc = LegacyMIDICCOutEvent { controlNumber: 129, channel: ch as i8, value: e.msg[1] as i8, value2: e.msg[2] as i8 };
            } else {
                continue;
            }
            add(out as *mut IEventList as *mut c_void, &mut ev);
        }
    }
}

static PROCESSOR_VTBL: IAudioProcessorVtbl = IAudioProcessorVtbl {
    unknown: FUnknownVtbl { queryInterface: p_query, addRef: p_add_ref, release: p_release },
    setBusArrangements: set_bus_arrangements, getBusArrangement: get_bus_arrangement,
    canProcessSampleSize: can_process_sample_size, getLatencySamples: get_latency_samples,
    setupProcessing: setup_processing, setProcessing: set_processing, process, getTailSamples: get_tail_samples,
};

// ----- IEditController (no parameters; only the editor) -----

unsafe extern "C" fn set_component_state(_this: *mut c_void, _s: *mut IBStream) -> TResult { kResultOk }
unsafe extern "C" fn ctrl_set_state(_this: *mut c_void, _s: *mut IBStream) -> TResult { kResultOk }
unsafe extern "C" fn ctrl_get_state(_this: *mut c_void, _s: *mut IBStream) -> TResult { kResultOk }
unsafe extern "C" fn get_parameter_count(_this: *mut c_void) -> i32 { 0 }
unsafe extern "C" fn get_parameter_info(_this: *mut c_void, _i: i32, _info: *mut c_void) -> TResult { kInvalidArgument }
unsafe extern "C" fn get_param_string_by_value(_this: *mut c_void, _id: u32, _v: f64, _s: *mut u16) -> TResult { kInvalidArgument }
unsafe extern "C" fn get_param_value_by_string(_this: *mut c_void, _id: u32, _s: *const u16, _v: *mut f64) -> TResult { kInvalidArgument }
unsafe extern "C" fn normalized_param_to_plain(_this: *mut c_void, _id: u32, v: f64) -> f64 { v }
unsafe extern "C" fn plain_param_to_normalized(_this: *mut c_void, _id: u32, v: f64) -> f64 { v }
unsafe extern "C" fn get_param_normalized(_this: *mut c_void, _id: u32) -> f64 { 0.0 }
unsafe extern "C" fn set_param_normalized(_this: *mut c_void, _id: u32, _v: f64) -> TResult { kInvalidArgument }
unsafe extern "C" fn set_component_handler(_this: *mut c_void, _h: *mut c_void) -> TResult { kResultOk }
unsafe extern "C" fn create_view(this: *mut c_void, name: *const c_char) -> *mut c_void {
    if name.is_null() || std::ffi::CStr::from_ptr(name).to_bytes() != b"editor" { return std::ptr::null_mut(); }
    guard(std::ptr::null_mut(), || editor::View::create(from_controller(this).shared.clone()))
}

static CONTROLLER_VTBL: IEditControllerVtbl = IEditControllerVtbl {
    unknown: FUnknownVtbl { queryInterface: e_query, addRef: e_add_ref, release: e_release },
    initialize, terminate,
    setComponentState: set_component_state, setState: ctrl_set_state, getState: ctrl_get_state,
    getParameterCount: get_parameter_count, getParameterInfo: get_parameter_info,
    getParamStringByValue: get_param_string_by_value, getParamValueByString: get_param_value_by_string,
    normalizedParamToPlain: normalized_param_to_plain, plainParamToNormalized: plain_param_to_normalized,
    getParamNormalized: get_param_normalized, setParamNormalized: set_param_normalized,
    setComponentHandler: set_component_handler, createView: create_view,
};

// ----- the factory (a static object, never freed) -----

#[repr(C)]
struct Factory { vtbl: *const IPluginFactory2Vtbl }
unsafe impl Sync for Factory {}

unsafe extern "C" fn f_query(this: *mut c_void, iid: *const u8, obj: *mut *mut c_void) -> TResult {
    if obj.is_null() { return kInvalidArgument; }
    if iid_eq(iid, &IID_FUnknown) || iid_eq(iid, &IID_IPluginFactory) || iid_eq(iid, &IID_IPluginFactory2) { *obj = this; return kResultOk; }
    *obj = std::ptr::null_mut();
    kNoInterface
}
unsafe extern "C" fn f_add_ref(_this: *mut c_void) -> u32 { 1 }
unsafe extern "C" fn f_release(_this: *mut c_void) -> u32 { 1 }
unsafe extern "C" fn get_factory_info(_this: *mut c_void, info: *mut PFactoryInfo) -> TResult {
    if info.is_null() { return kInvalidArgument; }
    let i = &mut *info;
    put_str(&mut i.vendor, VENDOR);
    put_str(&mut i.url, "");
    put_str(&mut i.email, "");
    i.flags = kUnicode;
    kResultOk
}
unsafe extern "C" fn count_classes(_this: *mut c_void) -> i32 { 1 }
unsafe extern "C" fn get_class_info(_this: *mut c_void, index: i32, info: *mut PClassInfo) -> TResult {
    if index != 0 || info.is_null() { return kInvalidArgument; }
    let i = &mut *info;
    i.cid = CLASS_ID;
    i.cardinality = kManyInstances;
    put_str(&mut i.category, "Audio Module Class");
    put_str(&mut i.name, NAME);
    kResultOk
}
unsafe extern "C" fn get_class_info2(_this: *mut c_void, index: i32, info: *mut PClassInfo2) -> TResult {
    if index != 0 || info.is_null() { return kInvalidArgument; }
    let i = &mut *info;
    i.cid = CLASS_ID;
    i.cardinality = kManyInstances;
    put_str(&mut i.category, "Audio Module Class");
    put_str(&mut i.name, NAME);
    i.classFlags = 0;
    put_str(&mut i.subCategories, "Instrument|Generator");
    put_str(&mut i.vendor, VENDOR);
    put_str(&mut i.version, VERSION);
    put_str(&mut i.sdkVersion, "VST 3.7.9");
    kResultOk
}
unsafe extern "C" fn create_instance(_this: *mut c_void, cid: *const c_char, iid: *const c_char, obj: *mut *mut c_void) -> TResult {
    if obj.is_null() { return kInvalidArgument; }
    *obj = std::ptr::null_mut();
    if !iid_eq(cid as *const u8, &CLASS_ID) { return kNoInterface; }
    guard(kInternalError, || {
        let p = Plugin::new();
        let r = (*p).query(iid as *const u8, obj);
        Plugin::release(p); // drop our own reference; the host now holds the only one (if the query worked)
        r
    })
}

static FACTORY_VTBL: IPluginFactory2Vtbl = IPluginFactory2Vtbl {
    unknown: FUnknownVtbl { queryInterface: f_query, addRef: f_add_ref, release: f_release },
    getFactoryInfo: get_factory_info, countClasses: count_classes, getClassInfo: get_class_info,
    createInstance: create_instance, getClassInfo2: get_class_info2,
};
static FACTORY: Factory = Factory { vtbl: &FACTORY_VTBL };

// ----- exported entry points -----

#[no_mangle]
pub extern "C" fn GetPluginFactory() -> *mut c_void { &FACTORY as *const Factory as *mut c_void }
#[no_mangle]
pub extern "C" fn bundleEntry(_bundle: *mut c_void) -> bool { true }
#[no_mangle]
pub extern "C" fn bundleExit() -> bool { true }

#[cfg(test)]
mod tests {
    //! Acts as a host: loads the factory, creates the plugin, runs blocks with a fake transport
    //! and an event list, and checks the MIDI that comes out.
    use super::*;

    struct Host { events: Vec<Event> }
    #[repr(C)]
    struct EvList { vtbl: *const IEventListVtbl, host: *mut Host }
    unsafe extern "C" fn el_query(_t: *mut c_void, _i: *const u8, _o: *mut *mut c_void) -> TResult { kNoInterface }
    unsafe extern "C" fn el_ref(_t: *mut c_void) -> u32 { 1 }
    unsafe extern "C" fn el_count(t: *mut c_void) -> i32 { (*(*(t as *mut EvList)).host).events.len() as i32 }
    unsafe extern "C" fn el_get(_t: *mut c_void, _i: i32, _e: *mut Event) -> TResult { kInvalidArgument }
    unsafe extern "C" fn el_add(t: *mut c_void, e: *mut Event) -> TResult { (*(*(t as *mut EvList)).host).events.push(*e); kResultOk }
    static EL_VTBL: IEventListVtbl = IEventListVtbl {
        unknown: FUnknownVtbl { queryInterface: el_query, addRef: el_ref, release: el_ref },
        getEventCount: el_count, getEvent: el_get, addEvent: el_add,
    };

    unsafe fn create(iid: &Tuid) -> *mut c_void {
        let f = GetPluginFactory();
        let vt = &*(*(f as *const Factory)).vtbl;
        let mut obj = std::ptr::null_mut();
        assert_eq!((vt.createInstance)(f, CLASS_ID.as_ptr() as *const c_char, iid.as_ptr() as *const c_char, &mut obj), kResultOk);
        obj
    }

    #[test]
    fn host_transport_drives_midi_out() {
        unsafe {
            let comp = create(&IID_IComponent);
            let cvt = &**(comp as *const *const IComponentVtbl);
            assert_eq!((cvt.getBusCount)(comp, kEvent, kOutput), 1);
            let mut proc_ = std::ptr::null_mut();
            assert_eq!((cvt.unknown.queryInterface)(comp, IID_IAudioProcessor.as_ptr(), &mut proc_), kResultOk);
            let pvt = &**(proc_ as *const *const IAudioProcessorVtbl);
            let mut ctrl = std::ptr::null_mut();
            assert_eq!((cvt.unknown.queryInterface)(comp, IID_IEditController.as_ptr(), &mut ctrl), kResultOk);

            let mut setup = ProcessSetup { processMode: 0, symbolicSampleSize: 0, maxSamplesPerBlock: 512, sampleRate: 48000.0 };
            (pvt.setupProcessing)(proc_, &mut setup);
            (cvt.setActive)(comp, 1);
            (pvt.setProcessing)(proc_, 1);
            lock(&from_component(comp).shared).app.load_song(Song::demo(), 0.0);   // the MIDI demo (a sound build starts with the drums demo)

            let mut host = Host { events: vec![] };
            let mut el = EvList { vtbl: &EL_VTBL, host: &mut host };
            let mut l = [0f32; 512]; let mut r = [0f32; 512];
            let mut chans = [l.as_mut_ptr() as *mut c_void, r.as_mut_ptr() as *mut c_void];
            let mut out = AudioBusBuffers { numChannels: 2, silenceFlags: 0, channelBuffers: chans.as_mut_ptr() };
            let mut ctx: ProcessContext = std::mem::zeroed();
            let mut all = vec![];
            // 2 s at 120 bpm = one bar, transport playing from 0
            for block in 0..(48000 * 2 / 512) {
                ctx.state = kPlaying | kTempoValid | kProjectTimeMusicValid;
                ctx.tempo = 120.0;
                ctx.projectTimeMusic = block as f64 * 512.0 / 48000.0 * 2.0;
                let mut data = ProcessData {
                    processMode: 0, symbolicSampleSize: 0, numSamples: 512, numInputs: 0, numOutputs: 1,
                    inputs: std::ptr::null_mut(), outputs: &mut out, inputParameterChanges: std::ptr::null_mut(),
                    outputParameterChanges: std::ptr::null_mut(), inputEvents: std::ptr::null_mut(),
                    outputEvents: &mut el as *mut EvList as *mut IEventList, processContext: &mut ctx,
                };
                assert_eq!((pvt.process)(proc_, &mut data), kResultOk);
                for e in host.events.drain(..) { all.push((block * 512 + e.sampleOffset as usize, e)); }
            }
            let ons: Vec<&(usize, Event)> = all.iter().filter(|(_, e)| e.type_ == kNoteOnEvent && e.body.noteOn.channel < 3).collect();
            // pattern 00, columns 1–3: 8 + 3 + 3 notes in the bar, the first three exactly on sample 0, channels 0 1 2
            assert_eq!(ons.len(), 14, "{}", ons.len());
            let first: Vec<i16> = ons.iter().filter(|(t, _)| *t == 0).map(|(_, e)| e.body.noteOn.channel).collect();
            assert_eq!(first, vec![0, 1, 2]);
            // the nudged note (channel 1, F4 = 65) at step 8.15: 8.15 * 0.125 s * 48000
            let nudged = ons.iter().find(|(_, e)| e.body.noteOn.channel == 1 && e.body.noteOn.pitch == 65).unwrap();
            assert!((nudged.0 as f64 - 8.15 * 0.125 * 48000.0).abs() <= 1.0, "{}", nudged.0);
            // column 5 is a CC column: controller 74 on channel 1, a wave between 20 and 110
            // (the controllers reset when the song was loaded, CC 121, aside)
            let cc: Vec<(u8, i8, i8)> = all.iter().filter(|(_, e)| e.type_ == kLegacyMIDICCOutEvent && e.body.cc.controlNumber != 121).map(|(_, e)| (e.body.cc.controlNumber, e.body.cc.channel, e.body.cc.value)).collect();
            assert!(cc.len() > 40 && cc.iter().all(|(n, ch, _)| *n == 74 && *ch == 0), "{}", cc.len());
            assert!(cc.iter().any(|c| c.2 == 20) && cc.iter().any(|c| c.2 == 110));
            assert_eq!(out.silenceFlags, 0b11);

            // host stops: only note-offs follow
            ctx.state = kTempoValid;
            let mut data = ProcessData {
                processMode: 0, symbolicSampleSize: 0, numSamples: 512, numInputs: 0, numOutputs: 1,
                inputs: std::ptr::null_mut(), outputs: &mut out, inputParameterChanges: std::ptr::null_mut(),
                outputParameterChanges: std::ptr::null_mut(), inputEvents: std::ptr::null_mut(),
                outputEvents: &mut el as *mut EvList as *mut IEventList, processContext: &mut ctx,
            };
            (pvt.process)(proc_, &mut data);
            assert!(host.events.iter().all(|e| e.type_ == kNoteOffEvent || e.type_ == kLegacyMIDICCOutEvent));

            // the editor view exists and is the size of the screen
            let evt = &**(ctrl as *const *const IEditControllerVtbl);
            let view = (evt.createView)(ctrl, c"editor".as_ptr());
            assert!(!view.is_null());
            let vvt = &**(view as *const *const IPlugViewVtbl);
            let mut rect = ViewRect::default();
            (vvt.getSize)(view, &mut rect);
            assert_eq!((rect.right, rect.bottom), (noteline_core::view::W as i32, noteline_core::view::H as i32));
            assert_eq!((vvt.isPlatformTypeSupported)(view, c"NSView".as_ptr()), kResultTrue);
            (vvt.unknown.release)(view);

            (evt.unknown.release)(ctrl);
            (pvt.unknown.release)(proc_);
            assert_eq!((cvt.unknown.release)(comp), 0);
        }
    }

    /// A sound build: the metal demo's columns all use built-in sounds, so the host hears audio and
    /// gets no notes as MIDI; a column switched back to MIDI out sends its notes again.
    #[cfg(feature = "sound")]
    #[test]
    fn built_in_sounds_play_into_the_audio_output() {
        unsafe {
            let comp = create(&IID_IComponent);
            let cvt = &**(comp as *const *const IComponentVtbl);
            let mut proc_ = std::ptr::null_mut();
            assert_eq!((cvt.unknown.queryInterface)(comp, IID_IAudioProcessor.as_ptr(), &mut proc_), kResultOk);
            let pvt = &**(proc_ as *const *const IAudioProcessorVtbl);
            let mut setup = ProcessSetup { processMode: 0, symbolicSampleSize: 0, maxSamplesPerBlock: 512, sampleRate: 48000.0 };
            (pvt.setupProcessing)(proc_, &mut setup);
            (cvt.setActive)(comp, 1);
            (pvt.setProcessing)(proc_, 1);
            let shared = &from_component(comp).shared;
            assert!(lock(shared).app.shell.sound_on);
            let mut host = Host { events: vec![] };
            let mut el = EvList { vtbl: &EL_VTBL, host: &mut host };
            let mut l = [0f32; 512]; let mut r = [0f32; 512];
            let mut chans = [l.as_mut_ptr() as *mut c_void, r.as_mut_ptr() as *mut c_void];
            let mut out = AudioBusBuffers { numChannels: 2, silenceFlags: 0, channelBuffers: chans.as_mut_ptr() };
            let mut ctx: ProcessContext = std::mem::zeroed();
            let (mut notes, mut energy, mut peak) = (0, 0.0f64, 0.0f32);
            let mut run = |blocks: std::ops::Range<usize>, notes: &mut usize, energy: &mut f64, peak: &mut f32| {
                for block in blocks {
                    ctx.state = kPlaying | kTempoValid | kProjectTimeMusicValid;
                    ctx.tempo = 140.0;
                    ctx.projectTimeMusic = block as f64 * 512.0 / 48000.0 * 140.0 / 60.0;
                    let mut data = ProcessData {
                        processMode: 0, symbolicSampleSize: 0, numSamples: 512, numInputs: 0, numOutputs: 1,
                        inputs: std::ptr::null_mut(), outputs: &mut out, inputParameterChanges: std::ptr::null_mut(),
                        outputParameterChanges: std::ptr::null_mut(), inputEvents: std::ptr::null_mut(),
                        outputEvents: &mut el as *mut EvList as *mut IEventList, processContext: &mut ctx,
                    };
                    assert_eq!((pvt.process)(proc_, &mut data), kResultOk);
                    *notes += host.events.drain(..).filter(|e| e.type_ == kNoteOnEvent).count();
                    for v in l.iter().chain(&r) { assert!(v.is_finite() && v.abs() <= 1.0); *energy += (*v as f64).powi(2); *peak = peak.max(v.abs()); }
                }
            };
            run(0..160, &mut notes, &mut energy, &mut peak);                 // about 1.7 s
            assert_eq!(notes, 0, "every column is a built-in sound: no MIDI notes out");
            assert!(peak > 0.1 && energy > 100.0, "peak {peak}, energy {energy}");
            // column 7 (the hats) back to MIDI out on a channel of its own: its notes go to the host again
            { let mut s = lock(shared); s.app.song.tracks[6].sound = 0; s.app.song.tracks[6].ch = 15; }
            run(160..400, &mut notes, &mut energy, &mut peak);
            assert!(notes > 0);
            (pvt.unknown.release)(proc_);
            assert_eq!((cvt.unknown.release)(comp), 0);
        }
    }
}

/// See `editor::window_check` (used by examples/window_check.rs).
#[doc(hidden)]
pub fn window_check(png_path: &str) -> Result<String, String> {
    let p = Plugin::new();
    let shared = unsafe { (*p).shared.clone() };
    let r = editor::window_check(shared, png_path);
    unsafe { Plugin::release(p); }
    r
}
#[cfg(test)] mod regress_tests;
#[cfg(test)] mod regress_review;

/// The built-in sounds, in a build with the `sound` feature: the synth plays its channels' notes into
/// the plugin's audio output, sample-accurately.
#[cfg(feature = "sound")]
mod sound {
    use super::*;

    /// The synth and what it needs each block, made before the first block: nothing is allocated while processing.
    pub struct Sound {
        pub synth: noteline_synth::Synth,
        /// The RHY page's chain beside the song: its drums.
        pub beside: noteline_synth::Beside,
        /// This block's notes for the synth (offset in the block, message), from the transport.
        pub mine: Vec<(usize, [u8; 3])>,
        /// The right side when the host gives one buffer (a mono bus): the two sides are mixed into it.
        mono: Vec<f32>,
    }

    /// Made, or made again at a new rate, when the host sets up processing (the main thread): the synth's tables
    /// and buffers, the block's lists at the size the host asked for.
    pub fn prepare(plugin: &Plugin, sr: f64, max: usize) {
        let mut g = plugin.synth.lock().unwrap_or_else(|e| e.into_inner());
        let max = max.clamp(512, 1 << 16);
        match g.as_mut() {
            Some(s) if (s.synth.sample_rate() as f64 - sr).abs() <= 0.5 => if s.mono.len() < max { s.mono.resize(max, 0.0); s.beside.room(max); },
            _ => *g = Some(Sound { synth: noteline_synth::Synth::new(sr as f32), beside: noteline_synth::Beside::new(sr as f32, max), mine: Vec::with_capacity(4096), mono: vec![0.0; max] }),
        }
    }

    impl Sound {
        /// This block's events (from `start`, `n` samples long) for the synth and the RHY page's drums.
        pub fn take(&mut self, tr: &Transport<()>, start: f64, sr: f64, n: usize) {
            self.mine.clear();
            self.mine.extend(tr.here.iter().map(|(e, _)| ((((e.t - start) * sr).round().max(0.0) as usize).min(n.saturating_sub(1)), e.msg)));
            self.beside.take(tr.rhythm(), start, n);
        }
    }

    /// The synth as it is (a block without the app).
    pub fn held(plugin: &Plugin) -> MutexGuard<'_, Option<Sound>> { plugin.synth.lock().unwrap_or_else(|e| e.into_inner()) }
    /// The synth following the song (patches, tempo, the MIXER meters), locked for this block. None before the
    /// host set up processing: then nothing plays here (its notes go out as MIDI).
    pub fn follow<'a>(plugin: &'a Plugin, app: &App, t0: f64) -> MutexGuard<'a, Option<Sound>> {
        let mut g = held(plugin);
        if let Some(s) = g.as_mut() {
            s.synth.set_hold(app.player.hold);                    // (CROSSFADE: "hold")
            let bpm = app.player.bpm_at(&app.song, t0);           // (a tempo column's)
            s.synth.follow_at(&app.song, bpm);
            s.beside.follow(app.rhythm_song(), bpm);
            s.synth.share_meters(&app.shell.meters);              // the MIXER page's meters
        }
        g
    }

    /// Render the synth into the first output bus (stereo, 32-bit), with this block's notes (`Sound::take`).
    pub unsafe fn render(plugin: &Plugin, d: &mut ProcessData, n: usize) {
        if n == 0 || d.outputs.is_null() || d.numOutputs < 1 || d.symbolicSampleSize != kSample32 { return; }
        let mut g = plugin.synth.lock().unwrap_or_else(|e| e.into_inner());
        let Some(Sound { synth, beside, mine, mono }) = g.as_mut() else { return };
        let evs: &[(usize, [u8; 3])] = mine;
        if evs.is_empty() && !synth.busy() && !beside.busy() { return; }   // quiet: the buffers stay zero, marked silent
        let bus = &mut *d.outputs;
        if bus.channelBuffers.is_null() || bus.numChannels < 1 { return; }
        let l = *bus.channelBuffers as *mut f32;
        let r = if bus.numChannels >= 2 { *bus.channelBuffers.add(1) as *mut f32 } else { l };
        if l.is_null() || r.is_null() { return; }
        let left = std::slice::from_raw_parts_mut(l, n);
        beside.room(n);                                                 // (only when the host passes more than it set up)
        let drums = beside.play(n);
        if std::ptr::eq(l, r) {
            // one buffer for both sides: the right goes to a buffer of its own (never two &mut on one buffer)
            if mono.len() < n { mono.resize(n, 0.0); }                 // only when the host passes more than it set up
            let right = &mut mono[..n];
            right.fill(0.0);
            synth.render_events_rigs(left, right, evs, None, None, drums);
            for (a, b) in left.iter_mut().zip(right.iter()) { *a = (*a + b) * 0.5; }
        } else {
            synth.render_events_rigs(left, std::slice::from_raw_parts_mut(r, n), evs, None, None, drums);
        }
        bus.silenceFlags = 0;
    }
}
