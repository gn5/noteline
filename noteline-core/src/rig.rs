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
use crate::leaps::{Leaps, Waits};
use crate::phrase::{Loop, Rec};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU32, AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use std::time::Instant;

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
/// older one's "SL GRAND". A Yamaha P-45 (its USB port is only called "Digital Piano") plays the SL88's: the same piano, another keyboard.
pub fn rig_for(name: &str) -> Option<usize> {
    let n = name.trim().to_uppercase();
    if n.contains("EWI") { return Some(EWI); }
    if n.starts_with("DIGITAL PIANO") { return Some(SL88); }
    ((n.starts_with("SL ") || n.contains("SL88")) && !side_port(name)).then_some(SL88)
}
/// An SL88's other ports (its remote for a DAW, its link): nothing to play from them.
pub fn side_port(name: &str) -> bool {
    let n = name.trim().to_uppercase();
    (n.starts_with("SL ") || n.contains("SL88")) && (n.ends_with(" DAW") || n.ends_with(" LINK"))
}

/// The app's own sounds as a wind rig's instrument (2026-12-23, `noteline_synth`'s "wind"): which of them, and what was
/// changed in it. Switched on, it plays instead of the chain's instrument, which stays where it is, loaded and as it was set.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Own {
    pub on: bool,
    /// its place in the sound's list of presets
    pub preset: usize,
    /// settings changed from the preset's, by key
    pub set: BTreeMap<String, f32>,
    /// settings another preset leaves as they are
    pub locks: BTreeSet<String>,
    /// presets that keep what was changed in them (KEEP IN THIS SOUND), with the changes: gone back to, each is as it was left
    pub mine: BTreeMap<usize, BTreeMap<String, f32>>,
    /// presets starred
    pub stars: BTreeSet<usize>,
}
/// The sound it plays.
pub const OWN_SOUND: &str = "wind";
/// What it is called in the list of instruments.
pub const OWN_NAME: &str = "Noteline's sounds";

#[derive(Clone, Debug, PartialEq)]
pub struct Rig {
    /// the instrument first, then its effects (empty: nothing picked yet)
    pub chain: Vec<Plug>,
    /// semitones added to every note
    pub transpose: i32,
    /// ms a slurred step, and a leap, waits for the fingers to settle, and any note while they are still moving (`leaps`); 0: not at all
    pub step_wait: f32,
    pub wait: f32,
    pub move_wait: f32,
    /// dB from the instrument into its effects
    pub drive: f32,
    /// %: how far the effects' reverb and echoes go down at each new note (`StepBack`); 0: not at all
    pub duck: f32,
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
    pub own: Own,
    /// plugins taken out (another one picked, BKSP), as they were set: picked again, each comes back so, after a relaunch too
    /// (undo leaves the rigs alone)
    pub gone: Vec<Plug>,
    /// The player's own patches of its instruments (2026-12-25: what a plugin's window made, or one brought over): each a line of its own in
    /// the list of instruments, whatever preset or plugin is tried in between; and the one that plays now, if one does (`keep_patch`)
    pub patches: Vec<Plug>,
    pub patch: Option<usize>,
}
impl Default for Rig { fn default() -> Rig { Rig { chain: vec![], transpose: 0, step_wait: 0.0, wait: 0.0, move_wait: 0.0, drive: 0.0, duck: 0.0, volume: 0.0, pan: 0.0, mute: false, on: true, main: false, reverb: 30.0, own: Own::default(), gone: vec![], patches: vec![], patch: None } } }

const fn p(key: &'static str, label: &'static str, min: f32, max: f32, step: f32, default: f32, fmt: Fmt) -> SoundParam {
    SoundParam { key, label, group: "RIG", min, max, step, default, fmt, note: 0, log: false, sub: &[], order: &[], about: &[] }
}
const OFF_ON: Fmt = Fmt::Pick(&["off", "on"]);
/// A rig's settings, in the order the page lists them (the mixer strip has those of `sound::MIX_KEYS`, and MUTE).
pub static RIG_PARAMS: [SoundParam; 12] = [
    p("on", "ON", 0.0, 1.0, 1.0, 1.0, OFF_ON),
    p("transpose", "TRANSPOSE", -36.0, 36.0, 1.0, 0.0, Fmt::Num(0, "st")),
    p("stepwait", "STEPS WAIT", 0.0, 50.0, 1.0, 0.0, Fmt::Num(0, "ms")),
    p("wait", "LEAPS WAIT", 0.0, 50.0, 1.0, 0.0, Fmt::Num(0, "ms")),
    p("movewait", "WHILE MOVING", 0.0, 50.0, 1.0, 0.0, Fmt::Num(0, "ms")),
    p("drive", "INTO FX", -30.0, 12.0, 0.5, 0.0, Fmt::Num(1, "dB")),
    p("duck", "FX STEP BACK", 0.0, 100.0, 5.0, 0.0, Fmt::Num(0, "%")),
    p("volume", "VOLUME", -30.0, 12.0, 0.5, 0.0, Fmt::Num(1, "dB")),
    p("pan", "PAN", -100.0, 100.0, 5.0, 0.0, Fmt::Pan),
    p("main", "MAIN REVERB", 0.0, 1.0, 1.0, 0.0, OFF_ON),
    p("reverb", "SEND", 0.0, 100.0, 1.0, 30.0, Fmt::Num(0, "%")),
    p("mute", "MUTE", 0.0, 1.0, 1.0, 0.0, OFF_ON),
];
/// FX STEP BACK switched on with one tap (%).
pub const DUCK_ON: f32 = 80.0;
/// STEPS WAIT, LEAPS WAIT and WHILE MOVING switched on with one tap (ms): from a recording of his playing.
pub const STEP_WAIT_ON: f32 = 8.0;
pub const WAIT_ON: f32 = 15.0;
pub const MOVE_WAIT_ON: f32 = 25.0;
/// The settings only an instrument played with breath has.
pub fn wind_only(key: &str) -> bool { matches!(key, "duck" | "wait" | "stepwait" | "movewait") }
/// A setting that is a switch (edit tapped flips it).
pub fn is_switch(key: &str) -> bool { matches!(key, "on" | "main" | "mute") }

impl Rig {
    pub fn has_instrument(&self) -> bool { self.chain.first().is_some_and(|p| p.is_instrument()) }
    /// Something plays: one of the app's own sounds, or a plugin.
    pub fn sounds(&self) -> bool { self.own.on || self.has_instrument() }
    /// The patches kept up to date (after every key): the one playing as it is now, a new one the player made put with them. Another
    /// preset, or another plugin, in its place leaves it as it was.
    pub fn keep_patch(&mut self) {
        // (one taken out with its window open, or by a build before there were patches)
        while let Some(i) = self.gone.iter().position(|g| g.is_instrument() && !g.state.is_empty()) {
            let g = self.gone.remove(i);
            if !self.patches.iter().any(|p| p.id == g.id && p.state == g.state) { self.patches.push(g); }
        }
        let Some(now) = self.chain.first().filter(|p| p.is_instrument() && !p.state.is_empty()) else { self.patch = None; return };
        match self.patch.and_then(|k| self.patches.get_mut(k)).filter(|p| p.id == now.id) {
            Some(p) => if p != now { p.clone_from(now); },
            None => {
                let at = self.patches.iter().position(|p| p.id == now.id && p.state == now.state);
                if at.is_none() { self.patches.push(now.clone()); }
                self.patch = Some(at.unwrap_or(self.patches.len() - 1));
            }
        }
    }
    /// What patch `k` is called in the list: its own name if it has one, and its plugin's.
    pub fn patch_name(&self, k: usize) -> String {
        let Some(p) = self.patches.get(k) else { return String::new() };
        let called = p.called.trim_end_matches(" *");
        if !called.is_empty() { return format!("{called} · {}", p.name); }
        let unnamed = |q: &&Plug| q.id == p.id && q.called.is_empty();
        let n = self.patches[..k].iter().filter(unnamed).count() + 1;
        if self.patches.iter().filter(unnamed).count() > 1 { format!("your patch {n} · {}", p.name) } else { format!("your patch · {}", p.name) }
    }
    pub fn get(&self, key: &str) -> f32 {
        let b = |b: bool| f32::from(u8::from(b));
        match key {
            "on" => b(self.on), "transpose" => self.transpose as f32, "stepwait" => self.step_wait, "wait" => self.wait, "movewait" => self.move_wait, "drive" => self.drive, "duck" => self.duck, "volume" => self.volume, "pan" => self.pan,
            "main" => b(self.main), "reverb" => self.reverb, "mute" => b(self.mute), _ => 0.0,
        }
    }
    pub fn set(&mut self, key: &str, v: f32) {
        let Some(p) = RIG_PARAMS.iter().find(|p| p.key == key).filter(|_| v.is_finite()) else { return };
        let v = v.clamp(p.min, p.max);
        match key {
            "on" => self.on = v >= 0.5, "transpose" => self.transpose = v.round() as i32, "stepwait" => self.step_wait = v, "wait" => self.wait = v, "movewait" => self.move_wait = v, "drive" => self.drive = v, "duck" => self.duck = v, "volume" => self.volume = v, "pan" => self.pan = v,
            "main" => self.main = v >= 0.5, "reverb" => self.reverb = v, _ => self.mute = v >= 0.5,
        }
    }
    /// FX STEP BACK goes between off and `DUCK_ON`, the waits between off and `STEP_WAIT_ON` / `WAIT_ON` / `MOVE_WAIT_ON`.
    pub fn flip(&mut self, key: &str) {
        let on = match key { "duck" => DUCK_ON, "stepwait" => STEP_WAIT_ON, "wait" => WAIT_ON, "movewait" => MOVE_WAIT_ON, _ => 1.0 };
        self.set(key, if self.get(key) > 0.0 { 0.0 } else { on });
    }
    /// An effect playing here can step back (`aufx::dry_at`).
    pub fn can_duck(&self) -> bool { self.chain.iter().any(|p| !p.bypass && crate::aufx::dry_at(&p.id, 0.0).is_some()) }
    pub fn to_text(&self) -> String {
        let mut s = String::from("rig 1\n");
        for p in &RIG_PARAMS { if self.get(p.key) != p.default { s += &format!("{} {}\n", p.key, self.get(p.key)); } }
        let o = &self.own;
        if o.on { s += "own on\n"; }
        if o.preset > 0 { s += &format!("ownpreset {}\n", o.preset); }
        for (k, v) in &o.set { s += &format!("ownset {k} {v}\n"); }
        for k in &o.locks { s += &format!("ownlock {k}\n"); }
        for n in &o.stars { s += &format!("ownstar {n}\n"); }
        for (n, set) in &o.mine {
            s += &format!("ownmine {n}\n");
            for (k, v) in set { s += &format!("ownmine {n} {k} {v}\n"); }
        }
        crate::model::plug_lines(&mut s, 0, &self.chain);
        // (a word older builds pass over)
        let mut g = String::new();
        crate::model::plug_lines(&mut g, 0, &self.gone);
        for l in g.lines() { s += &format!("gone {l}\n"); }
        g.clear();
        crate::model::plug_lines(&mut g, 0, &self.patches);
        for l in g.lines() { s += &format!("patch {l}\n"); }
        if let Some(k) = self.patch { s += &format!("patchat {k}\n"); }
        s
    }
    /// None: not a rig's text. A line it can't read is left out.
    pub fn from_text(text: &str) -> Option<Rig> {
        let mut lines = text.lines();
        if lines.next()?.split_whitespace().next() != Some(RIG) { return None; }
        let (mut r, mut plugs, mut gone, mut patches) = (Rig::default(), BTreeMap::new(), BTreeMap::new(), BTreeMap::new());
        for l in lines {
            if l.starts_with("plug") && crate::model::plug_line(&mut plugs, l, 0).is_some() { continue; }
            if let Some(l) = l.strip_prefix("gone ") { crate::model::plug_line(&mut gone, l, 0); continue; }
            if let Some(l) = l.strip_prefix("patch ") { crate::model::plug_line(&mut patches, l, 0); continue; }
            let w: Vec<&str> = l.split_whitespace().collect();
            let o = &mut r.own;
            match w[..] {
                ["patchat", k] => { r.patch = k.parse().ok(); continue; }
                ["own", v] => { o.on = v == "on"; continue; }
                ["ownpreset", n] => { o.preset = n.parse().unwrap_or(0); continue; }
                ["ownset", k, v] => { if let Some(v) = v.parse::<f32>().ok().filter(|v| v.is_finite()) { o.set.insert(k.into(), v); } continue; }
                ["ownmine", n] => { if let Ok(n) = n.parse() { o.mine.entry(n).or_default(); } continue; }
                ["ownmine", n, k, v] => { if let (Ok(n), Some(v)) = (n.parse(), v.parse::<f32>().ok().filter(|v| v.is_finite())) { o.mine.entry(n).or_default().insert(k.into(), v); } continue; }
                ["ownlock", k] => { o.locks.insert(k.into()); continue; }
                ["ownstar", n] => { if let Ok(n) = n.parse() { o.stars.insert(n); } continue; }
                _ => {}
            }
            if let Some((k, v)) = l.split_once(' ') { if let Ok(v) = v.trim().parse() { r.set(k, v); } }
        }
        r.chain = plugs.remove(&0).unwrap_or_default();
        r.gone = gone.remove(&0).unwrap_or_default();
        r.patches = patches.remove(&0).unwrap_or_default();
        let n = r.patches.len();
        r.patches.retain(|p| p.is_instrument());
        r.patch = r.patch.filter(|k| r.patches.len() == n && *k < n);
        // an instrument anywhere but first can't play there
        let mut first = true;
        r.chain.retain(|p| std::mem::take(&mut first) || !p.is_instrument());
        Some(r)
    }
    /// What the audio thread multiplies by: into the effects; left and right after them (pan: the middle both alike, to a
    /// side the other fades out); then how much of that goes through the main mixer (the rest past it) and into its reverb; last
    /// how far its effects step back (`StepBack`).
    pub fn gains(&self) -> Gains {
        let g = if self.mute || !self.on { 0.0 } else { 10f32.powf(self.volume / 20.0) };
        let p = self.pan / 100.0;
        let main = f32::from(u8::from(self.main));
        [10f32.powf(self.drive / 20.0), g * (1.0 - p.max(0.0)), g * (1.0 + p.min(0.0)), main, main * self.reverb / 100.0, self.duck / 100.0]
    }
}
pub type Gains = [f32; 6];

/// FX STEP BACK (2026-12-23): how far down the reverb and the echoes are, 0 (as they are) to 1, from the notes played: down at once as the
/// note changes, back up on a note that is held, sooner once it is over (`sound::step_back`, as the app's own echoes do).
pub struct StepBack { down: u128, last: u8, breath: u8, since: usize, back: f32 }
impl Default for StepBack { fn default() -> StepBack { StepBack { down: 0, last: 0, breath: 127, since: usize::MAX, back: 0.0 } } }
impl StepBack {
    /// The samples `base..` of a block into `out`; `evs`: the block's messages, each at its sample. No allocation: the audio thread.
    pub fn run(&mut self, evs: &[(usize, [u8; 3])], base: usize, out: &mut [f32], sr: f32) {
        let end = base + out.len();
        let mut ev = evs.iter().filter(|e| e.0 >= base && e.0 < end).peekable();
        for (i, o) in out.iter_mut().enumerate() {
            self.since = self.since.saturating_add(1);
            while let Some((_, m)) = ev.next_if(|e| e.0 <= base + i) {
                let key = 1u128 << (m[1] & 127);
                match m[0] & 0xF0 {
                    0x90 if m[2] > 0 => { self.down |= key; self.last = m[1]; self.since = 0; }
                    // (the newest one up while another is held: back to that one, a new note too)
                    0x80 | 0x90 => { self.down &= !key; if self.down != 0 && m[1] == self.last { self.last = 127 - self.down.leading_zeros() as u8; self.since = 0; } }
                    0xB0 if m[1] == 2 => self.breath = m[2],
                    0xB0 if m[1] == 120 || m[1] == 123 => self.down = 0,
                    _ => {}
                }
            }
            self.back = crate::sound::step_back(self.back, 1.0, self.down != 0 && self.breath > 5, self.since, sr);
            *o = self.back;
        }
    }
}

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
    /// a wind controller: its CC 11 is the thumb plate, at rest at 0 (a keyboard's is how loud it is)
    pub wind: AtomicBool,
    transpose: AtomicI32,
    /// `Rig::gains` (f32 bits)
    gain: [AtomicU32; 6],
    /// each with when it came
    queue: Mutex<Vec<([u8; 3], Instant)>>,
    /// STEPS WAIT, LEAPS WAIT and WHILE MOVING (ms, f32 bits), and what does it: the audio thread's own
    wait: [AtomicU32; 3],
    leaps: Mutex<Leaps>,
    /// every note as it came and as it was played (NOTELINE_NOTES, to see what the waits do); off: nothing is kept
    diary_on: AtomicBool,
    diary: Mutex<Vec<Noted>>,
    /// what each note was sent as (its note-off goes the same way after a transpose)
    sent: Sent,
    now: Now,
    /// what the instrument played last; a phrase going round, and whether it does
    rec: Mutex<Rec>,
    round: Mutex<Loop>,
    looping: AtomicBool,
}
/// A note message for the diary: played (false: as it came), when (s, on the audio's clock), the message, the three waits then (ms).
pub type Noted = (bool, f64, [u8; 3], [f32; 3]);
/// The most messages kept while nothing takes them (no audio).
const QUEUE: usize = 2048;

impl RigIn {
    pub fn new(rig: &Rig) -> Arc<RigIn> {
        let e = RigIn::default();
        e.queue.lock().unwrap_or_else(|e| e.into_inner()).reserve(QUEUE);
        e.rec.lock().unwrap_or_else(|e| e.into_inner()).room();
        e.round.lock().unwrap_or_else(|e| e.into_inner()).ev.reserve(crate::phrase::MOST);
        // (macOS makes a lock's memory the first time it is taken: not on the audio thread)
        drop(e.leaps.lock());
        drop(e.diary.lock());
        e.follow(rig);
        Arc::new(e)
    }
    /// The rig's shift and gains, as they are now.
    pub fn follow(&self, rig: &Rig) {
        if !rig.on && !self.off.swap(true, Relaxed) { self.stop(); self.let_go(); }
        if rig.on { self.off.store(false, Relaxed); }
        self.transpose.store(rig.transpose, Relaxed);
        for (a, v) in self.wait.iter().zip([rig.step_wait, rig.wait, rig.move_wait]) { a.store(v.to_bits(), Relaxed); }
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
        if q.len() >= QUEUE { q.retain(|m| m.0[0] & 0xF0 == 0x80); }        // nothing plays it: no pile of old notes, but what is down still comes up
        if q.len() >= QUEUE { q.clear(); }
        q.push((m, Instant::now()));
    }
    /// A message from the instrument itself: remembered (`phrase`), then played; a note of it stops a phrase going round.
    pub fn play(&self, msg: [u8; 3]) {
        if msg[0] & 0xF0 == 0x90 && msg[2] > 0 { self.stop(); }
        self.rec.lock().unwrap_or_else(|e| e.into_inner()).hear([msg[0] & 0xF0, msg[1] & 127, msg[2] & 127], Instant::now());
        self.say(msg);
    }
    /// The last phrase the instrument played.
    pub fn phrase(&self) -> Option<Vec<crate::phrase::Ev>> { self.rec.lock().unwrap_or_else(|e| e.into_inner()).phrase() }
    /// `ev` goes round from now on, until `stop` (or a note from the instrument).
    pub fn go_round(&self, ev: &[crate::phrase::Ev]) {
        self.stop();
        self.round.lock().unwrap_or_else(|e| e.into_inner()).set(ev);
        self.looping.store(!ev.is_empty(), Relaxed);
    }
    pub fn round(&self) -> bool { self.looping.load(Relaxed) }
    /// The phrase stops, its notes let go.
    pub fn stop(&self) {
        let q = self.round.lock().unwrap_or_else(|e| e.into_inner());       // (the audio thread isn't in the middle of it)
        if !self.looping.swap(false, Relaxed) { return; }
        drop(q);
        self.quiet();
    }
    /// A message for the rig, all on one channel, as it came but for the shift: a note past 0–127 isn't played.
    pub fn say(&self, msg: [u8; 3]) { self.shifted(msg, |m| self.push(m)); }
    fn shifted(&self, msg: [u8; 3], mut to_rig: impl FnMut([u8; 3])) {
        let (kind, n) = (msg[0] & 0xF0, (msg[1] & 127) as usize);
        match kind {
            0x90 if msg[2] > 0 => {
                if self.off.load(Relaxed) { return; }
                // struck again without its note-off, after a shift: the old one goes first
                let was = self.sent.0[n].swap(255, Relaxed);
                let to = n as i32 + self.transpose.load(Relaxed);
                if was != 255 && was as i32 != to { to_rig([0x80, was, 0]); }
                if !(0..128).contains(&to) { return; }
                self.sent.0[n].store(to as u8, Relaxed);
                to_rig([0x90, to as u8, msg[2]]);
            }
            0x80 | 0x90 => { let was = self.sent.0[n].swap(255, Relaxed); if was != 255 { to_rig([0x80, was, msg[2]]); } }
            0xA0 => { let was = self.sent.0[n].load(Relaxed); if was != 255 { to_rig([0xA0, was, msg[2]]); } }
            // a program or bank change (an SL88 sends one with each of its programs) would put the plugin on another preset
            // than the page says: the preset is picked here
            0xB0 if matches!(msg[1], 0 | 32) => {}
            0xB0 | 0xD0 | 0xE0 => to_rig([kind, msg[1], msg[2]]),
            _ => {}
        }
    }
    /// Every note up, the bend back to the middle, no more pressure: the instrument went (or plays elsewhere now).
    pub fn let_go(&self) {
        self.rec.lock().unwrap_or_else(|e| e.into_inner()).up();
        self.quiet();
        for d in &self.now.down { d.store(0, Relaxed); }
    }
    fn quiet(&self) {
        for n in 0..128 { if self.sent.0[n].load(Relaxed) != 255 { self.say([0x80, n as u8, 0]); } }
        for m in [[0xE0, 0, 64], [0xD0, 0, 0], [0xB0, 2, 0], [0xB0, 64, 0], [0xB0, 66, 0], [0xB0, 67, 0]] { self.push(m); }
        if self.wind.load(Relaxed) { self.push([0xB0, 11, 0]); }
    }
    /// From now on every note is kept for `diary`.
    pub fn keep_diary(&self) {
        if self.diary_on.load(Relaxed) { return; }
        self.diary.lock().unwrap_or_else(|e| e.into_inner()).reserve(QUEUE);
        self.diary_on.store(true, Relaxed);
    }
    /// What was kept since the last time.
    pub fn diary(&self) -> Vec<Noted> {
        if !self.diary_on.load(Relaxed) { return vec![]; }
        let next = Vec::with_capacity(QUEUE);                                // (made before the lock is held)
        std::mem::replace(&mut *self.diary.lock().unwrap_or_else(|e| e.into_inner()), next)
    }
    /// The messages for a block of `n` samples, each at its sample: what came since the last one (at its start, a slurred one when it has
    /// waited), and the phrase going round. false: the queue was busy (the next block's). Allocates nothing while `out` has room.
    pub fn take_block(&self, out: &mut Vec<(usize, [u8; 3])>, n: usize, sr: f64) -> bool {
        if n == 0 { return self.take(out); }
        // (nobody else has it)
        let Ok(mut l) = self.leaps.try_lock() else { return false };
        let ms = |i: usize| f32::from_bits(self.wait[i].load(Relaxed)) as f64 / 1000.0;
        let wait = Waits { step: ms(0), leap: ms(1), moving: ms(2) };
        let (start, end) = (l.clock, l.clock + n as f64 / sr);
        // (a message makes four at most, the end of the block two)
        let full = |out: &Vec<(usize, [u8; 3])>| out.len() + 6 > out.capacity();
        let mut diary = self.diary_on.load(Relaxed).then(|| crate::transport::lock_within(&self.diary, std::time::Duration::from_micros(20))).flatten();
        let mut note = |played: bool, t: f64, m: [u8; 3]| if let Some(d) = diary.as_mut().filter(|d| d.len() < d.capacity() && matches!(m[0] & 0xF0, 0x80 | 0x90)) {
            d.push((played, t, m, std::array::from_fn(|i| ms(i) as f32 * 1000.0)));
        };
        let mut put = |out: &mut Vec<(usize, [u8; 3])>, t: f64, m: [u8; 3], came: bool| {
            note(!came, t, m);
            if !came { out.push((((((t - start) * sr).max(0.0)) as usize).min(n - 1), m)); }
        };
        // (the MIDI callback holds it for an instant: a breath's messages come by the hundred, and each miss cost a block)
        let queue = crate::transport::lock_within(&self.queue, std::time::Duration::from_micros(20));
        let ok = queue.is_some();
        if let Some(mut q) = queue {
            let (now, mut done) = (Instant::now(), 0);
            for (m, came) in q.iter() {
                if full(out) { break; }
                let t = start - now.saturating_duration_since(*came).as_secs_f64();
                put(out, t, *m, true);
                l.hear(t, *m, wait, &mut |t, m| put(out, t, m, false));
                done += 1;
            }
            q.drain(..done);
        }
        self.round_block(end, n as f64 / sr, |t, m| { if full(out) { return false; } put(out, t, m, true); l.hear(t, m, wait, &mut |t, m| put(out, t, m, false)); true });
        // what waits: up to this block's start only, what the fingers did after that is in the next one's queue (a note due in between went
        // out before the message that takes it back: the bigger the buffer, the shorter the wait). A phrase's messages are all here already.
        let known = if self.looping.load(Relaxed) { end } else { start };
        if !full(out) { l.run(known, wait, &mut |t, m| put(out, t, m, false)); }
        l.clock = end;
        ok
    }
    /// The phrase going round, over the `len` seconds that end at `end`: each message to `to` with its time (false: no room now).
    fn round_block(&self, end: f64, len: f64, mut to: impl FnMut(f64, [u8; 3]) -> bool) {
        if !self.looping.load(Relaxed) { return; }
        let Some(mut p) = crate::transport::lock_within(&self.round, std::time::Duration::from_micros(20)) else { return };
        if !self.looping.load(Relaxed) { return; }              // (stopped this moment: its notes are being let go)
        let until = p.t + len as f32;
        let mut room = true;
        while let Some(&(t, m)) = p.ev.get(p.i).filter(|e| room && e.0 < until) {
            let at = end - len + (t - p.t).max(0.0) as f64;
            self.shifted(m, |m| room &= to(at, m));
            p.i += 1;
        }
        p.t = until;
        if p.t >= p.len && p.i >= p.ev.len() { (p.t, p.i) = (0.0, 0); }
    }
    /// The messages since the last time, as they came, added to `out` at its start (no leap waits).
    pub fn take(&self, out: &mut Vec<(usize, [u8; 3])>) -> bool {
        // (the MIDI callback holds it for an instant: a breath's messages come by the hundred, and each miss cost a block)
        let Some(mut q) = crate::transport::lock_within(&self.queue, std::time::Duration::from_micros(20)) else { return false };
        let room = out.capacity() - out.len();
        let n = q.len().min(room);
        out.extend(q.drain(..n).map(|m| (0, m.0)));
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
