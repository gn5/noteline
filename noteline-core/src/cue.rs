//! CUE (2026-12-15, for practising over changes with no clock to keep up with): playback goes round one bar until a cue
//! comes, then is at once on the next bar of the loop. The cue is a key (G), or a touch on a MIDI instrument: a note, a
//! controller, the pitch wheel one way (the EWI USB's thumb plates are bend sensors), aftertouch. Which one is chosen, or
//! learnt by touching it, on the SETUP page.
//!
//! `Cue` is the part the app, the player and the MIDI-in callbacks share (atomics only); a `Detector` per instrument reads
//! its messages.

use std::sync::atomic::{AtomicBool, AtomicU32, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Instant;

/// What on a MIDI instrument gives the cue.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Signal { #[default] None, BendUp, BendDown, Pressure, Cc(u8), Note(u8) }

/// MIDI note 60 is C4.
pub fn note_name(n: u8) -> String {
    const N: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];
    format!("{}{}", N[n as usize % 12], n as i32 / 12 - 1)
}

impl Signal {
    /// Every choice, as the SETUP page lists them.
    pub fn all() -> Vec<Signal> {
        let mut v = vec![Signal::None, Signal::BendUp, Signal::BendDown, Signal::Pressure];
        v.extend((0..128).map(Signal::Cc));
        v.extend((0..128).map(Signal::Note));
        v
    }
    pub fn name(self) -> String {
        match self {
            Signal::None => "none (G only)".into(), Signal::BendUp => "pitch bend up".into(), Signal::BendDown => "pitch bend down".into(),
            Signal::Pressure => "aftertouch".into(), Signal::Cc(c) => format!("CC {c}"), Signal::Note(n) => format!("note {} ({n})", note_name(n)),
        }
    }
    pub fn parse(s: &str) -> Option<Signal> { Signal::all().into_iter().find(|x| x.name() == s) }
    fn code(self) -> u32 {
        match self { Signal::None => 0, Signal::BendUp => 1, Signal::BendDown => 2, Signal::Pressure => 3, Signal::Cc(c) => 0x100 | c as u32, Signal::Note(n) => 0x200 | n as u32 }
    }
    fn from_code(c: u32) -> Signal {
        let d = (c & 127) as u8;
        match (c >> 8 & 3, c & 255) { (1, _) => Signal::Cc(d), (2, _) => Signal::Note(d), (_, 1) => Signal::BendUp, (_, 2) => Signal::BendDown, (_, 3) => Signal::Pressure, _ => Signal::None }
    }
    /// The signal a message belongs to and how far it is pressed, 0–127.
    pub fn of(msg: &[u8]) -> Option<(Signal, u8)> {
        let (&s, rest) = msg.split_first()?;
        let (a, b) = (*rest.first()? & 127, rest.get(1).map_or(0, |b| *b & 127));
        Some(match s & 0xF0 {
            0x90 => (Signal::Note(a), b),
            0x80 => (Signal::Note(a), 0),
            0xB0 => (Signal::Cc(a), b),
            0xD0 => (Signal::Pressure, a),
            0xE0 => {
                let v = (b as i32) << 7 | a as i32;
                let far = ((v - 8192).abs() / 64).min(127) as u8;
                (if v >= 8192 { Signal::BendUp } else { Signal::BendDown }, far)
            }
            _ => return None,
        })
    }
}

/// What a message was, for the SETUP page ("CC 65 127", "note C4 (60) 90").
pub fn msg_name(msg: [u8; 3]) -> String {
    match Signal::of(&msg) { Some((Signal::BendUp | Signal::BendDown, 0)) => "bend at rest".into(), Some((s, v)) => format!("{} · {v}", s.name()), None => String::new() }
}

/// How far the signal has to go to count (0–127), the SETUP page's TOUCH choices. A note counts at any velocity.
pub const TOUCHES: [(&str, u8); 3] = [("light", 12), ("half way", 64), ("all the way", 115)];
/// A second cue this soon after the last is the same touch, bouncing.
const BOUNCE: f64 = 0.06;

#[derive(Default)]
struct Shared { on: AtomicBool, count: AtomicU32, signal: AtomicU32, touch: AtomicU32, learning: AtomicBool, learnt: AtomicU32 }

/// The cue, shared by the app, the player and the MIDI-in callbacks.
#[derive(Clone, Default)]
pub struct Cue(Arc<Shared>);

impl Cue {
    /// CUE on the PLAY line: playback waits on each bar, and the signal is the cue (no longer played).
    pub fn on(&self) -> bool { self.0.on.load(Relaxed) }
    pub fn set_on(&self, on: bool) { self.0.on.store(on, Relaxed); }
    /// The cue: the next bar, now.
    pub fn fire(&self) { self.0.count.fetch_add(1, Relaxed); }
    pub fn count(&self) -> u32 { self.0.count.load(Relaxed) }
    pub fn signal(&self) -> Signal { Signal::from_code(self.0.signal.load(Relaxed)) }
    /// The signal, and how far it goes to count (0–127).
    pub fn listen(&self, s: Signal, touch: u8) { self.0.signal.store(s.code(), Relaxed); self.0.touch.store(touch as u32, Relaxed); }
    /// SETUP waits for a touch on any instrument: that is the signal from then on.
    pub fn learning(&self) -> bool { self.0.learning.load(Relaxed) }
    pub fn learn(&self, on: bool) { self.0.learnt.store(0, Relaxed); self.0.learning.store(on, Relaxed); }
    /// What was touched while learning, and on which instrument (its number, the shell's): once.
    pub fn learnt(&self) -> Option<(Signal, usize)> {
        let c = self.0.learnt.swap(0, Relaxed);
        (c != 0).then(|| (Signal::from_code(c & 0xFFFF), (c >> 16) as usize - 1))
    }
}

/// What becomes of a message the cue has looked at.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Fed { /// play it
    Play, /// it is the cue's: not played
    Eat, /// the cue's, but the wheel was left off centre the other way: play this instead
    Instead([u8; 3]) }

/// One instrument's messages, watched for the cue.
#[derive(Default)]
pub struct Detector {
    signal: Signal,
    /// The signal is past its touch (it has to come back before it counts again), and when it last counted.
    down: bool,
    at: Option<Instant>,
    /// The signal's last message was played on (pressed before CUE was on: its way back is played too), or kept from it.
    played: bool,
    eaten: bool,
    /// The wheel was left off centre on the side that is not the signal.
    other: bool,
}

impl Detector {
    /// A message from instrument `dev`. `heard`: this instrument may give the cue (SETUP's CUE FROM).
    pub fn feed(&mut self, cue: &Cue, dev: usize, heard: bool, msg: &[u8]) -> Fed {
        let Some((s, v)) = Signal::of(msg) else { return Fed::Play };
        if cue.learning() {
            // the first thing clearly pressed (a controller resting at a few, a wheel that isn't quite centred: not yet)
            if v >= if matches!(s, Signal::Note(_)) { 1 } else { 24 } {
                cue.0.learnt.store(s.code() | (dev as u32 + 1) << 16, Relaxed);
                cue.0.learning.store(false, Relaxed);
                *self = Detector { signal: s, down: true, eaten: true, ..Detector::default() };
            }
            return if v == 0 { Fed::Play } else { Fed::Eat };
        }
        let want = cue.signal();
        if want != self.signal { *self = Detector { signal: want, ..Detector::default() }; }
        if want == Signal::None || !heard { return Fed::Play; }
        let bend = |s: Signal| matches!(s, Signal::BendUp | Signal::BendDown);
        // the wheel going the other way: the signal is let go, and that is played (at rest it is either's)
        if s != want && !(bend(s) && bend(want) && v == 0) {
            if bend(s) && bend(want) { (self.down, self.eaten, self.played, self.other) = (false, false, false, true); }
            return Fed::Play;
        }
        let touch = if matches!(want, Signal::Note(_)) { 1 } else { cue.0.touch.load(Relaxed).clamp(1, 127) as u8 };
        if !self.down && v >= touch {
            self.down = true;
            if cue.on() && !self.played && self.at.is_none_or(|t| t.elapsed().as_secs_f64() > BOUNCE) { cue.fire(); self.at = Some(Instant::now()); }
        } else if self.down && v < (touch / 2).max(1) { self.down = false; }
        if v == 0 { self.other = false; }
        if (cue.on() && !self.played && v > 0) || (self.eaten && v == 0) {
            self.eaten = v > 0;
            if std::mem::take(&mut self.other) { return Fed::Instead([msg[0], 0, 64]); }
            return Fed::Eat;
        }
        self.eaten = self.eaten && v > 0;
        self.played = v > 0;
        Fed::Play
    }
}
