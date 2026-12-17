//! The two instruments with a page of their own (2026-12-15): the Akai EWI and the Studiologic SL88. Each plays a rig, an
//! Audio Unit chain that belongs to the app and not to the song: an instrument and its effects, a shift in semitones, its
//! level into the effects, and a mixer strip of its own (volume, pan, mute, whether it goes through the main reverb).
//! Loading a song, undo and the song's unsaved mark leave it alone; the shell keeps it in a file beside the songs
//! (`Kind::file`, `Rig::to_text`). Switched off, its plugins aren't loaded and it plays nothing. On the app's pages a rig is
//! a channel (`rig_ch`, `App::chain`), so an effect's face, presets, locks and the plugins' windows work as on a song's.
//!
//! `RigIn` is what the threads share: the MIDI-in callback leaves the messages there (`play`), the audio callback takes
//! them (`take`) and reads the gains, the page shows what the instrument does (`heard`).

use crate::model::Plug;
use crate::sound::{Fmt, SoundParam};
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

pub const RIGS: usize = 2;
pub const EWI: usize = 0;
pub const SL88: usize = 1;

/// One of them: what differs.
pub struct Kind {
    /// on the page map, the page, the mixer
    pub name: &'static str,
    /// its file in the library, and SETUP's choice that sends an instrument here
    pub file: &'static str,
    pub page: &'static str,
    /// played with breath: the test note has some, and the page shows one note
    pub wind: bool,
    /// the test note as fingered
    pub test: u8,
}
pub static KINDS: [Kind; RIGS] = [
    Kind { name: "EWI", file: ".ewi", page: "the EWI page", wind: true, test: 72 },
    Kind { name: "SL88", file: ".sl88", page: "the SL88 page", wind: false, test: 60 },
];

/// Rig `k`'s channel on the app's pages (0–15 the song's, 16 the master).
pub const fn rig_ch(k: usize) -> u8 { 17 + k as u8 }
pub fn rig_of(ch: u8) -> Option<usize> { (ch as usize).checked_sub(17).filter(|k| *k < RIGS) }
/// The sound's name a rig's mixer strip goes by.
pub const RIG: &str = "rig";

/// The rig a device plays when it is new here, by its name: "EWI-USB"; "SL CTRL" (the port an SL88's keys come on) or an
/// older one's "SL GRAND".
pub fn rig_for(name: &str) -> Option<usize> {
    let n = name.trim().to_uppercase();
    if n.contains("EWI") { return Some(EWI); }
    ((n.starts_with("SL ") || n.contains("SL88")) && !side_port(name)).then_some(SL88)
}
/// An SL88's other ports (its remote for a DAW, its link): nothing to play from them.
pub fn side_port(name: &str) -> bool {
    let n = name.trim().to_uppercase();
    (n.starts_with("SL ") || n.contains("SL88")) && (n.ends_with(" DAW") || n.ends_with(" LINK"))
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rig {
    /// the instrument first, then its effects (empty: nothing picked yet)
    pub chain: Vec<Plug>,
    /// semitones added to every note
    pub transpose: i32,
    /// dB from the instrument into its effects
    pub drive: f32,
    /// dB, and -100..100: after the effects
    pub volume: f32,
    pub pan: f32,
    pub mute: bool,
    /// off: its plugins aren't loaded, nothing plays
    pub on: bool,
    /// through the main mixer's reverb (`reverb` %: how much goes into it) and the master's effects; off: past them both,
    /// straight to the master's EQ and volume
    pub main: bool,
    pub reverb: f32,
}
impl Default for Rig { fn default() -> Rig { Rig { chain: vec![], transpose: 0, drive: 0.0, volume: 0.0, pan: 0.0, mute: false, on: true, main: false, reverb: 30.0 } } }

const fn p(key: &'static str, label: &'static str, min: f32, max: f32, step: f32, default: f32, fmt: Fmt) -> SoundParam {
    SoundParam { key, label, group: "RIG", min, max, step, default, fmt, note: 0, log: false, sub: &[], order: &[] }
}
const OFF_ON: Fmt = Fmt::Pick(&["off", "on"]);
/// A rig's settings, in the order the page lists them (the mixer strip has those of `sound::MIX_KEYS`, and MUTE).
pub static RIG_PARAMS: [SoundParam; 8] = [
    p("on", "ON", 0.0, 1.0, 1.0, 1.0, OFF_ON),
    p("transpose", "TRANSPOSE", -36.0, 36.0, 1.0, 0.0, Fmt::Num(0, "st")),
    p("drive", "INTO FX", -30.0, 12.0, 0.5, 0.0, Fmt::Num(1, "dB")),
    p("volume", "VOLUME", -30.0, 12.0, 0.5, 0.0, Fmt::Num(1, "dB")),
    p("pan", "PAN", -100.0, 100.0, 5.0, 0.0, Fmt::Pan),
    p("main", "MAIN REVERB", 0.0, 1.0, 1.0, 0.0, OFF_ON),
    p("reverb", "SEND", 0.0, 100.0, 1.0, 30.0, Fmt::Num(0, "%")),
    p("mute", "MUTE", 0.0, 1.0, 1.0, 0.0, OFF_ON),
];
/// A setting that is a switch (edit tapped flips it).
pub fn is_switch(key: &str) -> bool { matches!(key, "on" | "main" | "mute") }

impl Rig {
    pub fn has_instrument(&self) -> bool { self.chain.first().is_some_and(|p| p.is_instrument()) }
    pub fn get(&self, key: &str) -> f32 {
        let b = |b: bool| f32::from(u8::from(b));
        match key {
            "on" => b(self.on), "transpose" => self.transpose as f32, "drive" => self.drive, "volume" => self.volume, "pan" => self.pan,
            "main" => b(self.main), "reverb" => self.reverb, "mute" => b(self.mute), _ => 0.0,
        }
    }
    pub fn set(&mut self, key: &str, v: f32) {
        let Some(p) = RIG_PARAMS.iter().find(|p| p.key == key).filter(|_| v.is_finite()) else { return };
        let v = v.clamp(p.min, p.max);
        match key {
            "on" => self.on = v >= 0.5, "transpose" => self.transpose = v.round() as i32, "drive" => self.drive = v, "volume" => self.volume = v, "pan" => self.pan = v,
            "main" => self.main = v >= 0.5, "reverb" => self.reverb = v, _ => self.mute = v >= 0.5,
        }
    }
    pub fn flip(&mut self, key: &str) { self.set(key, 1.0 - self.get(key)); }
    pub fn to_text(&self) -> String {
        let mut s = String::from("rig 1\n");
        for p in &RIG_PARAMS { if self.get(p.key) != p.default { s += &format!("{} {}\n", p.key, self.get(p.key)); } }
        crate::model::plug_lines(&mut s, 0, &self.chain);
        s
    }
    /// None: not a rig's text. A line it can't read is left out.
    pub fn from_text(text: &str) -> Option<Rig> {
        let mut lines = text.lines();
        if lines.next()?.split_whitespace().next() != Some(RIG) { return None; }
        let (mut r, mut plugs) = (Rig::default(), BTreeMap::new());
        for l in lines {
            if crate::model::plug_line(&mut plugs, l, 0).is_some() { continue; }
            if let Some((k, v)) = l.split_once(' ') { if let Ok(v) = v.trim().parse() { r.set(k, v); } }
        }
        r.chain = plugs.remove(&0).unwrap_or_default();
        // an instrument anywhere but first can't play there
        let mut first = true;
        r.chain.retain(|p| std::mem::take(&mut first) || !p.is_instrument());
        Some(r)
    }
    /// What the audio thread multiplies by: into the effects; left and right after them (pan: the middle both alike, to a
    /// side the other fades out); then how much of that goes through the main mixer (the rest past it) and into its reverb.
    pub fn gains(&self) -> Gains {
        let g = if self.mute || !self.on { 0.0 } else { 10f32.powf(self.volume / 20.0) };
        let p = self.pan / 100.0;
        let main = f32::from(u8::from(self.main));
        [10f32.powf(self.drive / 20.0), g * (1.0 - p.max(0.0)), g * (1.0 + p.min(0.0)), main, main * self.reverb / 100.0]
    }
}
pub type Gains = [f32; 5];

/// What the instrument does now, for the page: relaxed atomics, written by its MIDI-in callback.
#[derive(Default)]
struct Now {
    count: AtomicU32,
    /// the last note (+ 1), its velocity; the keys down, a bit each
    note: AtomicU8, vel: AtomicU8, down: [AtomicU32; 4],
    /// the controls: CC 0–127, 128 aftertouch, 129 pitch bend (its upper 7 bits); `seen`: sent since the app started
    val: Ctls, seen: [AtomicU32; 5],
}
struct Ctls([AtomicU8; 130]);
impl Default for Ctls { fn default() -> Ctls { Ctls(std::array::from_fn(|_| AtomicU8::new(0))) } }
/// A control's place in `RigIn::controls`: aftertouch and the bend after the 128 CCs.
pub const PRESSURE: u8 = 128;
pub const BEND: u8 = 129;
/// A control by its name.
pub fn control_name(c: u8) -> String {
    match c { 64 => "CC 64 sustain".into(), 66 => "CC 66 sostenuto".into(), 67 => "CC 67 soft".into(), PRESSURE => "aftertouch".into(), BEND => "bend".into(), 1 => "CC 1 mod".into(), 2 => "CC 2 breath".into(), 5 => "CC 5 glide time".into(), 7 => "CC 7 volume".into(),
              11 => "CC 11 expression".into(), 65 => "CC 65 glide".into(), n => format!("CC {n}") }
}

struct Sent([AtomicU8; 128]);
impl Default for Sent { fn default() -> Sent { Sent(std::array::from_fn(|_| AtomicU8::new(255))) } }

/// What the rig's threads share (see the module).
#[derive(Default)]
pub struct RigIn {
    /// the instruments playing here ("EWI-USB"); none: not plugged in, or SETUP sends it elsewhere
    names: Mutex<Vec<String>>,
    /// the plugins are wanted: its instrument was plugged in, or the page opened (until then none is loaded)
    pub wanted: AtomicBool,
    /// switched off: nothing is played
    off: AtomicBool,
    transpose: AtomicI32,
    /// `Rig::gains` (f32 bits)
    gain: [AtomicU32; 5],
    queue: Mutex<Vec<[u8; 3]>>,
    /// what each note was sent as (its note-off goes the same way after a transpose)
    sent: Sent,
    now: Now,
}
/// The most messages kept while nothing takes them (no audio).
const QUEUE: usize = 2048;

impl RigIn {
    pub fn new(rig: &Rig) -> Arc<RigIn> {
        let e = RigIn::default();
        e.queue.lock().unwrap_or_else(|e| e.into_inner()).reserve(QUEUE);
        e.follow(rig);
        Arc::new(e)
    }
    /// The rig's shift and gains, as they are now.
    pub fn follow(&self, rig: &Rig) {
        if !rig.on && !self.off.swap(true, Relaxed) { self.let_go(); }
        if rig.on { self.off.store(false, Relaxed); }
        self.transpose.store(rig.transpose, Relaxed);
        for (a, v) in self.gain.iter().zip(rig.gains()) { a.store(v.to_bits(), Relaxed); }
    }
    pub fn gains(&self) -> Gains { std::array::from_fn(|i| f32::from_bits(self.gain[i].load(Relaxed))) }
    pub fn names(&self) -> Vec<String> { self.names.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    pub fn connected(&self) -> bool { !self.names.lock().unwrap_or_else(|e| e.into_inner()).is_empty() }
    /// The instruments playing here now; the last one gone lets its notes go.
    pub fn plug(&self, names: Vec<String>) {
        if !names.is_empty() { self.wanted.store(true, Relaxed); }
        let was = std::mem::replace(&mut *self.names.lock().unwrap_or_else(|e| e.into_inner()), names.clone());
        if was.iter().any(|w| !names.contains(w)) { self.let_go(); }
    }
    fn push(&self, m: [u8; 3]) {
        let mut q = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        if q.len() >= QUEUE { q.retain(|m| m[0] & 0xF0 == 0x80); }        // nothing plays it: no pile of old notes, but what is down still comes up
        if q.len() >= QUEUE { q.clear(); }
        q.push(m);
    }
    /// A message for the rig, all on one channel, as it came but for the shift: a note past 0–127 isn't played.
    pub fn play(&self, msg: [u8; 3]) {
        let (kind, n) = (msg[0] & 0xF0, (msg[1] & 127) as usize);
        match kind {
            0x90 if msg[2] > 0 => {
                if self.off.load(Relaxed) { return; }
                // struck again without its note-off, after a shift: the old one goes first
                let was = self.sent.0[n].swap(255, Relaxed);
                let to = n as i32 + self.transpose.load(Relaxed);
                if was != 255 && was as i32 != to { self.push([0x80, was, 0]); }
                if !(0..128).contains(&to) { return; }
                self.sent.0[n].store(to as u8, Relaxed);
                self.push([0x90, to as u8, msg[2]]);
            }
            0x80 | 0x90 => { let was = self.sent.0[n].swap(255, Relaxed); if was != 255 { self.push([0x80, was, msg[2]]); } }
            0xA0 => { let was = self.sent.0[n].load(Relaxed); if was != 255 { self.push([0xA0, was, msg[2]]); } }
            // a program or bank change (an SL88 sends one with each of its programs) would put the plugin on another preset
            // than the page says: the preset is picked here
            0xB0 if matches!(msg[1], 0 | 32) => {}
            0xB0 | 0xD0 | 0xE0 => self.push([kind, msg[1], msg[2]]),
            _ => {}
        }
    }
    /// Every note up, the bend back to the middle, no more pressure: the instrument went (or plays elsewhere now).
    pub fn let_go(&self) {
        for n in 0..128 { if self.sent.0[n].load(Relaxed) != 255 { self.play([0x80, n as u8, 0]); } }
        for m in [[0xE0, 0, 64], [0xD0, 0, 0], [0xB0, 2, 0], [0xB0, 64, 0], [0xB0, 66, 0], [0xB0, 67, 0]] { self.push(m); }
        for d in &self.now.down { d.store(0, Relaxed); }
    }
    /// The messages since the last block, added to `out` at its start; false: the queue was busy (the next block's). Waits
    /// for nothing, allocates nothing while `out` has room.
    pub fn take(&self, out: &mut Vec<(usize, [u8; 3])>) -> bool {
        // (the MIDI callback holds it for an instant: a breath's messages come by the hundred, and each miss cost a block)
        let Some(mut q) = crate::transport::lock_within(&self.queue, std::time::Duration::from_micros(20)) else { return false };
        let room = out.capacity() - out.len();
        let n = q.len().min(room);
        out.extend(q.drain(..n).map(|m| (0, m)));
        true
    }

    /// What it just did (every message, also one the cue keeps), for the page.
    pub fn heard(&self, msg: &[u8]) {
        let b = |i: usize| msg.get(i).copied().unwrap_or(0) & 127;
        let (s, w) = (msg.first().copied().unwrap_or(0), &self.now);
        let ctl = |c: u8, v: u8| { w.val.0[c as usize].store(v, Relaxed); w.seen[c as usize / 32].fetch_or(1 << (c % 32), Relaxed); };
        match s & 0xF0 {
            0x90 if b(2) > 0 => { w.note.store(b(1) + 1, Relaxed); w.vel.store(b(2), Relaxed); w.down[b(1) as usize / 32].fetch_or(1 << (b(1) % 32), Relaxed); }
            0x80 | 0x90 => { w.down[b(1) as usize / 32].fetch_and(!(1 << (b(1) % 32)), Relaxed); }
            0xB0 => ctl(b(1), b(2)),
            0xD0 => ctl(PRESSURE, b(1)),
            0xE0 => ctl(BEND, b(2)),
            _ => return,
        }
        w.count.fetch_add(1, Relaxed);
    }
    /// How many messages it has sent (the page moves while this does).
    pub fn count(&self) -> u32 { self.now.count.load(Relaxed) }
    /// The last note as fingered, and its velocity.
    pub fn note(&self) -> Option<(u8, u8)> { Some((self.now.note.load(Relaxed).checked_sub(1)?, self.now.vel.load(Relaxed))) }
    /// The keys down, low to high.
    pub fn down(&self) -> Vec<u8> { (0..128u8).filter(|n| self.now.down[*n as usize / 32].load(Relaxed) >> (n % 32) & 1 == 1).collect() }
    /// The controls it has used, in order: (which, 0–127).
    pub fn controls(&self) -> Vec<(u8, u8)> {
        (0..130u8).filter(|c| self.now.seen[*c as usize / 32].load(Relaxed) >> (c % 32) & 1 == 1).map(|c| (c, self.now.val.0[c as usize].load(Relaxed))).collect()
    }
}
