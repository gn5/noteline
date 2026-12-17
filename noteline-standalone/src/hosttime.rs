//! The machine's clock (mach host time, what CoreAudio and CoreMIDI stamp with) in the app's seconds
//! (`clock.elapsed()`, an `Instant`, which on macOS counts the same ticks). Audio blocks and MIDI messages
//! are placed on it, so a note sent out as MIDI and one played by the built-in sounds come out together.

use std::sync::atomic::{AtomicU64, Ordering::Relaxed};
use std::time::Instant;

#[repr(C)]
#[derive(Default)]
struct Timebase { numer: u32, denom: u32 }
extern "C" {
    fn mach_absolute_time() -> u64;
    fn mach_timebase_info(info: *mut Timebase) -> i32;
}

#[derive(Clone, Copy, Debug)]
pub struct HostClock { origin: f64, ns_per_tick: f64 }

impl HostClock {
    /// The host time at which `clock` read zero, found by reading both now.
    pub fn new(clock: Instant) -> HostClock {
        let mut tb = Timebase::default();
        unsafe { mach_timebase_info(&mut tb) };
        let ns_per_tick = if tb.denom == 0 { 1.0 } else { tb.numer as f64 / tb.denom as f64 };
        // read the two clocks as close together as possible: the pair with the shortest gap
        let mut best = (f64::MAX, 0.0);
        for _ in 0..5 {
            let a = unsafe { mach_absolute_time() };
            let s = clock.elapsed().as_secs_f64();
            let b = unsafe { mach_absolute_time() };
            let gap = (b - a) as f64;
            if gap < best.0 { best = (gap, (a as f64 + gap / 2.0) * ns_per_tick * 1e-9 - s); }
        }
        HostClock { origin: best.1, ns_per_tick }
    }
    /// App seconds of a host time.
    #[cfg_attr(not(feature = "sound"), allow(dead_code))]
    pub fn secs(&self, host: u64) -> f64 { host as f64 * self.ns_per_tick * 1e-9 - self.origin }
    /// Host time of app seconds.
    pub fn host(&self, secs: f64) -> u64 { (((secs + self.origin) * 1e9) / self.ns_per_tick).max(0.0) as u64 }
    /// App seconds of host nanoseconds (as midir stamps MIDI in, in µs).
    pub fn secs_ns(&self, ns: f64) -> f64 { ns * 1e-9 - self.origin }
    pub fn now_host() -> u64 { unsafe { mach_absolute_time() } }
}

/// Make the calling thread a real-time one (as CoreAudio's are): it wakes when asked, within tens of
/// microseconds, instead of whenever the scheduler gets round to it. `period` / `work` in seconds.
pub fn realtime(period: f64, work: f64) {
    #[repr(C)]
    struct TimeConstraint { period: u32, computation: u32, constraint: u32, preemptible: u32 }
    extern "C" {
        fn pthread_mach_thread_np(t: usize) -> u32;
        fn pthread_self() -> usize;
        fn thread_policy_set(thread: u32, flavor: u32, info: *const TimeConstraint, count: u32) -> i32;
    }
    const THREAD_TIME_CONSTRAINT_POLICY: u32 = 2;
    let mut tb = Timebase::default();
    unsafe { mach_timebase_info(&mut tb) };
    let ticks = |s: f64| (s * 1e9 * tb.denom.max(1) as f64 / tb.numer.max(1) as f64) as u32;
    let p = TimeConstraint { period: ticks(period), computation: ticks(work), constraint: ticks(period), preemptible: 1 };
    unsafe { thread_policy_set(pthread_mach_thread_np(pthread_self()), THREAD_TIME_CONSTRAINT_POLICY, &p, 4); }
}

/// The clocks the audio callback and the MIDI thread share.
#[derive(Clone)]
pub struct Timing { pub host: HostClock, pub stats: std::sync::Arc<Stats>, pub midi_offset: std::sync::Arc<std::sync::atomic::AtomicI64> }

/// What NOTELINE_TRACE reports about timing every 2 s (the MIDI thread prints it): audio blocks, events
/// played after their time (keys and ENTER are, by the output's latency; playback never should be), blocks
/// that found the app busy, clock resyncs, and how far ahead of its time each MIDI message was handed over.
#[derive(Default)]
pub struct Stats {
    pub blocks: AtomicU64,
    pub late: AtomicU64,
    pub late_max_us: AtomicU64,
    pub busy: AtomicU64,
    pub resync: AtomicU64,
    pub lead_us: AtomicU64,
    pub midi: AtomicU64,
    /// µs ahead of its time at hand-over, offset by 1 s so a late one (negative) fits
    pub midi_min: AtomicU64,
    pub midi_max: AtomicU64,
}
const MID: u64 = 1_000_000;
impl Stats {
    #[cfg_attr(not(feature = "sound"), allow(dead_code))]
    pub fn late(&self, by: f64) {
        self.late.fetch_add(1, Relaxed);
        self.late_max_us.fetch_max((by * 1e6) as u64, Relaxed);
    }
    pub fn midi(&self, ahead: f64) {
        let v = (MID as i64 + (ahead * 1e6) as i64).max(0) as u64;
        if self.midi.fetch_add(1, Relaxed) == 0 { self.midi_min.store(v, Relaxed); self.midi_max.store(v, Relaxed); }
        self.midi_min.fetch_min(v, Relaxed);
        self.midi_max.fetch_max(v, Relaxed);
    }
    /// The line to print, and back to zero.
    pub fn take(&self) -> String {
        let z = |a: &AtomicU64| a.swap(0, Relaxed);
        let (blocks, late, late_max, busy, resync, lead) = (z(&self.blocks), z(&self.late), z(&self.late_max_us), z(&self.busy), z(&self.resync), self.lead_us.load(Relaxed));
        let (midi, lo, hi) = (z(&self.midi), z(&self.midi_min), z(&self.midi_max));
        let ms = |v: u64| (v as f64 - MID as f64) / 1000.0;
        let mut s = format!("timing: {blocks} audio blocks, start lead {:.1} ms", lead as f64 / 1000.0);
        if late > 0 { s += &format!(", {late} played after their time (keys / ENTER, at most {:.1} ms)", late_max as f64 / 1000.0); }
        if busy > 0 { s += &format!(", {busy} blocks found the app busy"); }
        if resync > 0 { s += &format!(", {resync} clock resyncs"); }
        if midi > 0 { s += &format!(" · MIDI {midi} sent {:.2} to {:.2} ms ahead of their time", ms(lo), ms(hi)); }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn host_time_and_app_seconds_agree() {
        let clock = Instant::now();
        std::thread::sleep(std::time::Duration::from_millis(5));
        let h = HostClock::new(clock);
        let (a, s) = (HostClock::now_host(), clock.elapsed().as_secs_f64());
        assert!((h.secs(a) - s).abs() < 50e-6, "{} vs {s}", h.secs(a));
        assert!((h.secs(h.host(1.234)) - 1.234).abs() < 1e-6);
    }
}
