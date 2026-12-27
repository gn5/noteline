//! Capture (2026-11-28): any sound the app plays (a built-in sound, an Audio Unit such as a Kontakt library) sampled
//! note by note into a multisample of its own, an `.elmulti` pack the multi sound plays like any other. The SAMPLE page
//! (above SOUNDS on the page map) sets what is played (`SETTINGS`: the notes, the velocity layers, how long each is held,
//! how much tail is kept, round robins, loops, the files) and which channels; `plan` works out every take, `run` plays
//! and records them through a `Render` the shell makes (`Shell.capture`), off the audio thread, one thread a channel.
//!
//! Each take: the note struck at frame 0, held, let go, recorded until it falls under SILENCE (or TAIL runs out), then
//! the channel left to go quiet before the next. Takes go to a scratch folder as raw floats; once all are in, they are
//! written as WAV at the chosen format (LEVEL normalized: one gain for the whole instrument, so soft layers stay soft),
//! with a loop found in the held part when LOOP is auto, and the `.elmulti` map beside them: key zones split halfway
//! between the sampled notes, velocity layers split halfway between the recorded velocities.

use crate::sound::{Fmt, SoundParam};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

/// Where captured instruments go, under the library's multisamples (`multis::root`).
pub const DIR: &str = "Captured";

pub const PER_OCT: [&str; 6] = ["1", "2", "3", "4", "6", "12"];
const PER_OCT_N: [u8; 6] = [1, 2, 3, 4, 6, 12];
/// LOOP: none; auto, a loop found on whole cycles; pad, the held part made one that can be held for minutes (`pad_loop`).
pub const LOOPS: [&str; 3] = ["off", "auto", "pad"];
pub const RECORDS: [&str; 2] = ["channel", "+ master"];
pub const LEVELS: [&str; 2] = ["as played", "normalized"];
pub const FORMATS: [&str; 4] = ["48k 24-bit", "44.1k 24-bit", "48k 16-bit", "44.1k 16-bit"];
pub const TRIM: [&str; 2] = ["keep", "trim"];

#[allow(clippy::too_many_arguments)]
const fn s(key: &'static str, label: &'static str, group: &'static str, min: f32, max: f32, step: f32, default: f32, fmt: Fmt) -> SoundParam {
    SoundParam { key, label, group, min, max, step, default, fmt, note: 0, log: false, sub: &[], order: &[], about: &[] }
}
const fn lg(p: SoundParam) -> SoundParam { SoundParam { log: true, ..p } }

/// The page's settings, by group. Their values live in `CapPage.vals` (by place) and the session.
pub static SETTINGS: [SoundParam; 17] = [
    s("from", "FROM", "NOTES", 0.0, 127.0, 1.0, 36.0, Fmt::Note),
    s("to", "TO", "NOTES", 0.0, 127.0, 1.0, 96.0, Fmt::Note),
    s("per_oct", "PER OCTAVE", "NOTES", 0.0, 5.0, 1.0, 3.0, Fmt::Pick(&PER_OCT)),
    s("layers", "LAYERS", "VELOCITY", 1.0, 8.0, 1.0, 1.0, Fmt::Num(0, "")),
    s("vel_lo", "SOFTEST", "VELOCITY", 1.0, 127.0, 1.0, 40.0, Fmt::Num(0, "")),
    s("vel_hi", "LOUDEST", "VELOCITY", 1.0, 127.0, 1.0, 127.0, Fmt::Num(0, "")),
    lg(s("hold", "HOLD", "TIME", 0.05, 30.0, 0.05, 2.0, Fmt::Num(2, "s"))),
    lg(s("tail", "TAIL", "TIME", 0.1, 30.0, 0.05, 3.0, Fmt::Num(2, "s"))),
    s("silence", "SILENCE", "TIME", -110.0, -30.0, 1.0, -70.0, Fmt::Num(0, "dB")),
    s("robins", "ROUND ROBIN", "TAKES", 1.0, 5.0, 1.0, 1.0, Fmt::Num(0, "")),
    s("loop", "LOOP", "TAKES", 0.0, 2.0, 1.0, 0.0, Fmt::Pick(&LOOPS)),
    lg(s("xfade", "XFADE", "TAKES", 1.0, 500.0, 1.0, 40.0, Fmt::Num(0, "ms"))),
    s("record", "RECORD", "OUTPUT", 0.0, 1.0, 1.0, 0.0, Fmt::Pick(&RECORDS)),
    s("level", "LEVEL", "OUTPUT", 0.0, 1.0, 1.0, 1.0, Fmt::Pick(&LEVELS)),
    s("format", "FORMAT", "OUTPUT", 0.0, 3.0, 1.0, 0.0, Fmt::Pick(&FORMATS)),
    lg(s("gap", "GAP", "OUTPUT", 0.05, 10.0, 0.05, 0.5, Fmt::Num(2, "s"))),
    s("start", "TRIM START", "OUTPUT", 0.0, 1.0, 1.0, 1.0, Fmt::Pick(&TRIM)),
];

/// Every setting at its default.
pub fn defaults() -> Vec<f32> { SETTINGS.iter().map(|p| p.default).collect() }

/// A setting's value by key from `vals` (its default if missing).
pub fn get(vals: &[f32], key: &str) -> f32 {
    SETTINGS.iter().position(|p| p.key == key).map_or(0.0, |i| vals.get(i).copied().unwrap_or(SETTINGS[i].default))
}

/// What one capture plays and writes, from the settings.
#[derive(Clone, Debug, PartialEq)]
pub struct Spec {
    pub notes: Vec<u8>,
    pub vels: Vec<u8>,
    pub robins: usize,
    pub hold: f32,
    pub tail: f32,
    /// the level a take's tail ends under (linear)
    pub gate: f32,
    pub looped: bool,
    /// LOOP pad
    pub pad: bool,
    pub xfade: f32,
    /// the master's effects too (RECORD + master)
    pub master: bool,
    pub normalize: bool,
    pub rate: u32,
    pub bits: u16,
    /// the most a channel is left to go quiet between takes
    pub gap: f32,
    /// silence before the sound starts taken off (an Audio Unit's latency)
    pub trim: bool,
}

impl Spec {
    pub fn of(vals: &[f32]) -> Spec {
        let g = |k| get(vals, k);
        let (lo, hi) = { let (a, b) = (g("from") as u8, g("to") as u8); (a.min(b), a.max(b)) };
        let per = PER_OCT_N[(g("per_oct") as usize).min(5)];
        let step = 12.0 / per as f32;
        // from FROM in equal steps (rounded to keys), TO the last even if the steps don't land on it
        let mut notes: Vec<u8> = (0..).map(|i| (lo as f32 + i as f32 * step).round() as i32).take_while(|n| *n <= hi as i32).map(|n| n as u8).collect();
        if notes.last() != Some(&hi) && hi as f32 - *notes.last().unwrap_or(&lo) as f32 >= step / 2.0 { notes.push(hi); }
        notes.dedup();
        let n = g("layers").round().max(1.0) as usize;
        let (a, b) = { let (x, y) = (g("vel_lo"), g("vel_hi")); (x.min(y), x.max(y)) };
        let mut vels: Vec<u8> = (0..n).map(|i| if n == 1 { b } else { a + (b - a) * i as f32 / (n - 1) as f32 }.round().clamp(1.0, 127.0) as u8).collect();
        vels.dedup();
        let fmt = g("format") as usize;
        Spec {
            notes, vels, robins: g("robins").round().clamp(1.0, 5.0) as usize, hold: g("hold"), tail: g("tail"),
            gate: 10f32.powf(g("silence") / 20.0), looped: g("loop") >= 0.5, pad: g("loop") >= 1.5, xfade: g("xfade"), master: g("record") >= 0.5,
            normalize: g("level") >= 0.5, rate: if fmt.is_multiple_of(2) { 48000 } else { 44100 }, bits: if fmt < 2 { 24 } else { 16 }, gap: g("gap"),
            trim: g("start") >= 0.5,
        }
    }
    /// How many takes.
    pub fn takes(&self) -> usize { self.notes.len() * self.vels.len() * self.robins }
    /// Each sampled note's key zone, (lowest, highest): halfway to its neighbours, the ends out to 0 / 127.
    pub fn zones(&self) -> Vec<(u8, u8)> {
        let n = &self.notes;
        (0..n.len()).map(|i| {
            let lo = if i == 0 { 0 } else { (n[i - 1] as u16 + n[i] as u16).div_ceil(2) as u8 };
            let hi = if i + 1 == n.len() { 127 } else { ((n[i] as u16 + n[i + 1] as u16).div_ceil(2) - 1) as u8 };
            (lo, hi.max(lo))
        }).collect()
    }
    /// Each layer's lowest velocity (0..1): halfway to the one below, the softest from 0.
    pub fn vel_bounds(&self) -> Vec<f32> {
        let v = &self.vels;
        if v.len() == 1 { return vec![1.0]; }
        (0..v.len()).map(|i| if i == 0 { 0.0 } else { ((v[i - 1] as f32 + v[i] as f32) / 2.0).ceil() / 127.0 }).collect()
    }
    /// About how long a take lasts (held + tail + gap at most), seconds.
    pub fn take_secs(&self) -> f32 { self.hold + self.tail }
    /// About how many bytes the files take (each take held + half its tail, stereo).
    pub fn bytes(&self) -> u64 {
        (self.takes() as f64 * (self.hold + self.tail * 0.5) as f64 * self.rate as f64 * 2.0 * (self.bits / 8) as f64) as u64
    }
}

/// What makes the sound of a channel for a capture: the shell's (`Shell.capture`), the built-in sounds or an Audio Unit.
pub trait Render: Send {
    /// One block: these MIDI messages at their frames, the channel's sound into l / r (which start silent).
    fn render(&mut self, evs: &[(usize, [u8; 3])], l: &mut [f32], r: &mut [f32]);
    /// Ready to play (samples loaded): the capture waits for it.
    fn ready(&mut self) -> bool { true }
}
/// Makes the `Render` of some channels played together (one note on each, their sounds mixed) from the song at a
/// sample rate, with the master's effects or without.
pub type MakeRender = fn(&crate::model::Song, &[u8], u32, bool) -> Result<Box<dyn Render>, String>;

impl std::fmt::Debug for Progress {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Progress({} {})", self.ch, self.name) }
}

/// One capture under way (or done): what it is and how far it got. The page reads it each frame.
pub struct Progress {
    /// the channels played together (the first gives the colour)
    pub chs: Vec<u8>,
    pub ch: u8,
    pub name: String,
    pub total: usize,
    pub done: AtomicUsize,
    pub cancel: AtomicBool,
    pub now: Mutex<Now>,
}
/// What a capture is doing now.
#[derive(Clone, Debug, Default)]
pub struct Now {
    /// the take being recorded: note, velocity, round robin (0-based)
    pub take: Option<(u8, u8, usize)>,
    /// its sound so far: a peak every `PEAK_FRAMES`
    pub peaks: Vec<f32>,
    /// the takes done: note, velocity, peak
    pub got: Vec<(u8, u8, f32)>,
    pub stage: Stage,
    /// where it went (the `.elmulti`), once written
    pub out: Option<PathBuf>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage { #[default] Starting, Waiting, Recording, Writing, Done, Stopped, Failed(String) }
impl Stage { pub fn over(&self) -> bool { matches!(self, Stage::Done | Stage::Stopped | Stage::Failed(_)) } }

/// A peak in `Now.peaks` covers this many frames.
pub const PEAK_FRAMES: usize = 1024;
const BLOCK: usize = 256;

impl Progress {
    pub fn new(chs: &[u8], name: &str, total: usize) -> Arc<Progress> {
        Arc::new(Progress { chs: chs.to_vec(), ch: chs.first().copied().unwrap_or(0), name: name.to_string(), total, done: AtomicUsize::new(0), cancel: AtomicBool::new(false), now: Mutex::new(Now::default()) })
    }
    pub fn stop(&self) { self.cancel.store(true, Ordering::Relaxed); }
    /// Done, stopped or failed (without copying what it holds).
    pub fn over(&self) -> bool { self.now.lock().unwrap_or_else(|e| e.into_inner()).stage.over() }
    pub fn is_done(&self) -> bool { self.now.lock().unwrap_or_else(|e| e.into_inner()).stage == Stage::Done }
    pub fn now(&self) -> Now { self.now.lock().unwrap_or_else(|e| e.into_inner()).clone() }
    fn set(&self, f: impl FnOnce(&mut Now)) { f(&mut self.now.lock().unwrap_or_else(|e| e.into_inner())); }
    fn stopped(&self) -> bool { self.cancel.load(Ordering::Relaxed) }
}

/// A file or folder name made safe: letters, digits, space - _ . only, at most 60.
pub fn clean_name(s: &str) -> String {
    let t: String = s.chars().map(|c| if c.is_alphanumeric() || " -_.+".contains(c) { c } else { '-' }).collect();
    let t = t.trim_matches(|c: char| c == '.' || c == ' ').chars().take(60).collect::<String>();
    if t.is_empty() { "capture".into() } else { t }
}

/// A folder under `root` named `name` that doesn't exist yet ("name", "name 2", …).
pub fn free_dir(root: &Path, name: &str) -> PathBuf {
    (1..).map(|i| root.join(if i == 1 { name.to_string() } else { format!("{name} {i}") })).find(|p| !p.exists()).unwrap()
}

/// "c#3": a note as the files name it (MIDI 60 = c4 as in `ROOTS`).
pub fn note_file_name(n: u8) -> String {
    const N: [&str; 12] = ["c", "c#", "d", "d#", "e", "f", "f#", "g", "g#", "a", "a#", "b"];
    format!("{}{}", N[n as usize % 12], n as i32 / 12 - 1)
}

/// One recorded take before it is written.
struct Take { note: usize, layer: usize, robin: usize, frames: usize, held: usize, tmp: PathBuf }

/// Plays and records every take of `spec` through `r` into `dir` (made here; a folder that doesn't exist yet),
/// named `name`. Sets `p` as it goes; stops early when it is told to (the folder then removed). Returns the `.elmulti`.
pub fn run(r: &mut dyn Render, chs: &[u8], spec: &Spec, dir: &Path, name: &str, p: &Progress) -> Result<PathBuf, String> {
    let res = record_all(r, chs, spec, dir, name, p);
    if res.is_err() || p.stopped() { let _ = std::fs::remove_dir_all(dir); }
    match &res {
        Ok(f) => p.set(|n| { n.stage = Stage::Done; n.out = Some(f.clone()); n.take = None; }),
        Err(_) if p.stopped() => p.set(|n| { n.stage = Stage::Stopped; n.take = None; }),
        Err(e) => p.set(|n| { n.stage = Stage::Failed(e.clone()); n.take = None; }),
    }
    res
}

fn record_all(r: &mut dyn Render, chs: &[u8], spec: &Spec, dir: &Path, name: &str, p: &Progress) -> Result<PathBuf, String> {
    let rate = spec.rate as usize;
    std::fs::create_dir_all(dir).map_err(|e| format!("can't make {}: {e}", dir.display()))?;
    let tmp_dir = dir.join(".takes");
    std::fs::create_dir_all(&tmp_dir).map_err(|e| e.to_string())?;
    let (mut l, mut rr) = (vec![0.0f32; BLOCK], vec![0.0f32; BLOCK]);
    // ready: samples loaded (at most a minute), then a moment of silence to settle
    p.set(|n| n.stage = Stage::Waiting);
    let t0 = std::time::Instant::now();
    while !r.ready() {
        if p.stopped() { return Err("stopped".into()); }
        if t0.elapsed().as_secs() > 60 { return Err("the sound never got ready".into()); }
        std::thread::sleep(std::time::Duration::from_millis(20));
        r.render(&[], &mut l, &mut rr);
    }
    for _ in 0..rate / 4 / BLOCK { l.fill(0.0); rr.fill(0.0); r.render(&[], &mut l, &mut rr); }
    p.set(|n| n.stage = Stage::Recording);
    let mut takes: Vec<Take> = vec![];
    let mut peak = 0.0f32;
    let hold_n = ((spec.hold * rate as f32) as usize).max(1);
    let tail_n = (spec.tail * rate as f32) as usize;
    // the window a tail must stay under the gate for to count as over
    let quiet_n = (rate / 20).max(BLOCK);
    for (ni, &note) in spec.notes.iter().enumerate() {
        for (li, &vel) in spec.vels.iter().enumerate() {
            for robin in 0..spec.robins {
                if p.stopped() { return Err("stopped".into()); }
                p.set(|n| { n.take = Some((note, vel, robin)); n.peaks.clear(); });
                let (mut tl, mut tr) = (Vec::with_capacity(hold_n + tail_n), Vec::with_capacity(hold_n + tail_n));
                // held, then let go, then until it is quiet (or the tail runs out)
                let mut at = 0usize;
                let mut since_loud = 0usize;
                loop {
                    let mut evs: Vec<(usize, [u8; 3])> = vec![];
                    for &ch in chs {
                        if at == 0 { evs.push((0, [0x90 | ch, note, vel])); }
                        if at < hold_n && at + BLOCK >= hold_n { evs.push((hold_n - at, [0x80 | ch, note, 0])); }
                    }
                    let evs: Vec<_> = evs.into_iter().map(|(f, m)| (f.min(BLOCK - 1), m)).collect();
                    l.fill(0.0); rr.fill(0.0);
                    r.render(&evs, &mut l, &mut rr);
                    tl.extend_from_slice(&l); tr.extend_from_slice(&rr);
                    let bp = l.iter().chain(&rr).fold(0.0f32, |a, x| a.max(x.abs()));
                    since_loud = if bp >= spec.gate { 0 } else { since_loud + BLOCK };
                    at += BLOCK;
                    if tl.len().div_ceil(PEAK_FRAMES) > p.now.lock().map_or(0, |n| n.peaks.len()) {
                        let k = tl.len() / PEAK_FRAMES * PEAK_FRAMES;
                        let pk = tl[k.saturating_sub(PEAK_FRAMES)..].iter().chain(&tr[k.saturating_sub(PEAK_FRAMES)..]).fold(0.0f32, |a, x| a.max(x.abs()));
                        p.set(|n| n.peaks.push(pk));
                    }
                    if at > hold_n && (since_loud >= quiet_n || at >= hold_n + tail_n) { break; }
                    if at > hold_n + tail_n + rate { break; }
                    if p.stopped() { return Err("stopped".into()); }
                }
                // its end where it last rose above the gate, with a short fade; its start where the sound starts
                let last = (0..tl.len()).rev().find(|&i| tl[i].abs().max(tr[i].abs()) >= spec.gate).unwrap_or(0);
                let fade = rate / 200;
                let end = (last + fade).min(tl.len()).max(hold_n.min(tl.len()));
                let first = if spec.trim { (0..end).find(|&i| tl[i].abs().max(tr[i].abs()) >= 1e-5).unwrap_or(0) } else { 0 };
                let (mut tl, mut tr) = (tl[first..end].to_vec(), tr[first..end].to_vec());
                let len = tl.len();
                if len > hold_n.saturating_sub(first) {
                    let f = fade.min(len);
                    for i in 0..f { let g = 1.0 - (i + 1) as f32 / f as f32; tl[len - f + i] *= g; tr[len - f + i] *= g; }
                }
                let pk = tl.iter().chain(&tr).fold(0.0f32, |a, x| a.max(x.abs()));
                if pk < spec.gate { return Err(format!("note {} at velocity {vel} made no sound", note_file_name(note))); }
                peak = peak.max(pk);
                let tmp = tmp_dir.join(format!("{ni}-{li}-{robin}.f32"));
                let mut raw = Vec::with_capacity(len * 8);
                for i in 0..len { raw.extend(tl[i].to_le_bytes()); raw.extend(tr[i].to_le_bytes()); }
                std::fs::write(&tmp, raw).map_err(|e| e.to_string())?;
                takes.push(Take { note: ni, layer: li, robin, frames: len, held: hold_n.saturating_sub(first), tmp });
                p.done.fetch_add(1, Ordering::Relaxed);
                p.set(|n| n.got.push((note, vel, pk)));
                // the channel left to go quiet before the next (its delay, its reverb)
                let mut quiet = 0usize;
                for _ in 0..((spec.gap * rate as f32) as usize).div_ceil(BLOCK) {
                    l.fill(0.0); rr.fill(0.0);
                    r.render(&[], &mut l, &mut rr);
                    let bp = l.iter().chain(&rr).fold(0.0f32, |a, x| a.max(x.abs()));
                    quiet = if bp < spec.gate * 0.5 { quiet + BLOCK } else { 0 };
                    if quiet >= quiet_n { break; }
                }
            }
        }
    }
    // the files: one gain for the whole instrument, loops, the map
    p.set(|n| { n.stage = Stage::Writing; n.take = None; });
    let gain = if spec.normalize && peak > 0.0 { 0.891 / peak } else { 1.0 };
    let base = clean_name(name);
    let mut files = vec![];
    for t in &takes {
        let raw = std::fs::read(&t.tmp).map_err(|e| e.to_string())?;
        let mut fl: Vec<f32> = raw.as_chunks::<4>().0.iter().map(|b| f32::from_le_bytes(*b) * gain).collect();
        let held = t.held.min(t.frames);
        let pad = if spec.pad { pad_loop(&mut fl, held, rate) } else { None };
        let lp = pad.or_else(|| if spec.looped { find_loop(&fl, held, rate) } else { None });
        // (a pad's crossfade is in the sound already)
        let xf = lp.map(|(s, e)| if pad.is_some() { 1 } else { ((spec.xfade / 1000.0 * rate as f32) as usize).min((e - s) / 2).min(s) });
        let file = format!("{base}-{:03}-{}-v{:03}-{:03}.wav", spec.notes[t.note], note_file_name(spec.notes[t.note]), spec.vels[t.layer], t.robin);
        std::fs::write(dir.join(&file), wav(&fl, spec.rate, spec.bits)).map_err(|e| format!("can't write {file}: {e}"))?;
        let _ = std::fs::remove_file(&t.tmp);
        files.push((file, lp.zip(xf).map(|((s, e), x)| (s, e, x))));
    }
    let _ = std::fs::remove_dir(&tmp_dir);
    let text = elmulti(name, spec, &takes.iter().zip(&files).map(|(t, (f, lp))| (t.note, t.layer, f.as_str(), *lp)).collect::<Vec<_>>());
    let map = dir.join(format!("{base}.elmulti"));
    std::fs::write(&map, text).map_err(|e| e.to_string())?;
    Ok(map)
}

/// A WAV file of interleaved stereo `x` at `rate`, 16 or 24-bit.
pub fn wav(x: &[f32], rate: u32, bits: u16) -> Vec<u8> {
    let bytes = (bits / 8) as u32;
    let data = x.len() as u32 * bytes;
    let mut out = Vec::with_capacity(44 + data as usize);
    out.extend(b"RIFF"); out.extend((36 + data).to_le_bytes()); out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes()); out.extend(1u16.to_le_bytes()); out.extend(2u16.to_le_bytes());
    out.extend(rate.to_le_bytes()); out.extend((rate * 2 * bytes).to_le_bytes()); out.extend(((2 * bytes) as u16).to_le_bytes()); out.extend(bits.to_le_bytes());
    out.extend(b"data"); out.extend(data.to_le_bytes());
    for &v in x {
        let v = v.clamp(-1.0, 1.0);
        if bits == 24 { let i = (v * 8_388_607.0).round() as i32; out.extend(&i.to_le_bytes()[..3]); } else { out.extend(((v * 32767.0).round() as i16).to_le_bytes()); }
    }
    out
}

/// The `.elmulti` text: a key zone per sampled note, a velocity layer per velocity, a slot per round robin.
/// `takes`: (note index, layer index, file, loop (start, end, crossfade) in frames).
#[allow(clippy::type_complexity)]
pub fn elmulti(name: &str, spec: &Spec, takes: &[(usize, usize, &str, Option<(usize, usize, usize)>)]) -> String {
    let mut t = format!("# ELEKTRON MULTI-SAMPLE MAPPING FORMAT\nversion = 0\nname = '{}'\n\n", name.replace('\'', ""));
    let (zones, bounds) = (spec.zones(), spec.vel_bounds());
    for (ni, &n) in spec.notes.iter().enumerate() {
        t += &format!("[[key-zones]]\npitch = {}\nkey-center = {n}.0\n\n", zones[ni].0);
        for (li, b) in bounds.iter().enumerate() {
            t += &format!("[[key-zones.velocity-layers]]\nvelocity = {b:.8}\nstrategy = 'Forward'\n\n");
            for (_, _, f, lp) in takes.iter().filter(|(a, b, ..)| *a == ni && *b == li) {
                t += &format!("[[key-zones.velocity-layers.sample-slots]]\nsample = '{f}'\n");
                t += &match lp {
                    Some((s, e, x)) => format!("loop-mode = 'Forward'\nkeep-looping-on-release = true\nloop-start = {s}\nloop-end = {e}\nloop-crossfade = {x}\n\n"),
                    None => "loop-mode = 'Off'\n\n".to_string(),
                };
            }
        }
    }
    t
}

/// A loop in the held part of interleaved stereo `x` (its first `held` frames): (start, end) on rising zero crossings
/// of the mono sum, the end near the held part's end, the start where the sound before it matches the sound before the
/// end best. None when the held part is too short (a third of a second).
pub fn find_loop(x: &[f32], held: usize, rate: usize) -> Option<(usize, usize)> {
    let n = x.len() / 2;
    let held = held.min(n);
    if held < rate / 3 { return None; }
    let m: Vec<f32> = (0..held).map(|i| x[2 * i] + x[2 * i + 1]).collect();
    let rising: Vec<usize> = (1..held).filter(|&i| m[i - 1] < 0.0 && m[i] >= 0.0).collect();
    let end_at = held * 92 / 100;
    let e = *rising.iter().rev().find(|&&i| i <= end_at)?;
    let lo = held / 4;
    let w = 1024.min((e - lo) / 4).max(32);
    let min_len = (rate / 10).max(2 * w);
    let cands: Vec<usize> = rising.iter().copied().filter(|&s| s >= lo.max(w) && s + min_len <= e).collect();
    if cands.is_empty() { return None; }
    let stride = cands.len().div_ceil(1500);
    let corr = |a: usize, b: usize| {
        let (mut ab, mut aa, mut bb) = (0.0f64, 0.0f64, 0.0f64);
        for k in 0..w { let (p, q) = (m[a - w + k] as f64, m[b - w + k] as f64); ab += p * q; aa += p * p; bb += q * q; }
        if aa <= 0.0 || bb <= 0.0 { 0.0 } else { ab / (aa * bb).sqrt() }
    };
    let s = cands.iter().step_by(stride).copied().max_by(|a, b| corr(*a, e).total_cmp(&corr(*b, e)))?;
    Some((s, e))
}

/// The held part of interleaved stereo `x` (its first `held` frames) made one that can be held for minutes (LOOP pad,
/// 2026-12-16): one level from start to end (a slow gain, at most 14 dB up), a soft start, and its last 2 / 5 (2.5 s at most)
/// turning into what comes before the loop's start, where the two are most alike, at equal loudness; what came after is let
/// go. Returns the loop (start, end). None, `x` as it was: held for less than a second and a half.
pub fn pad_loop(x: &mut Vec<f32>, held: usize, rate: usize) -> Option<(usize, usize)> {
    let sr = rate as f32;
    let le = held.min(x.len() / 2);
    if le < rate * 3 / 2 { return None; }
    // the level every hundredth of a second (RMS over half a second)
    let hop = (rate / 100).max(1);
    let mut sum = Vec::with_capacity(le + 1);
    sum.push(0.0f64);
    for i in 0..le { sum.push(sum[i] + (x[2 * i] as f64).powi(2) + (x[2 * i + 1] as f64).powi(2)); }
    let lv: Vec<f32> = (0..=le / hop).map(|k| { let (a, b) = ((k * hop).saturating_sub(rate / 4), (k * hop + rate / 4).min(le)); ((sum[b] - sum[a]) / (2 * (b - a).max(1)) as f64).sqrt() as f32 }).collect();
    let mut sorted = lv.clone();
    sorted.sort_by(f32::total_cmp);
    let usual = sorted[sorted.len() * 7 / 10];
    if usual <= 1e-6 { return None; }
    let start = rate / 4;
    let xf = ((le - start) * 2 / 5).min(rate * 5 / 2);
    let (lo, hi) = (start + xf, (start + xf + rate * 2 / 5).min(le - xf));
    if lo >= hi { return None; }
    for i in 0..le {
        let f = i as f32 / hop as f32;
        let j = (f as usize).min(lv.len() - 1);
        let l = lv[j] + (lv[(j + 1).min(lv.len() - 1)] - lv[j]) * f.fract();
        let t = (i as f32 / (0.12 * sr)).min(1.0);
        let g = usual / l.max(usual * 0.2) * t * t * (3.0 - 2.0 * t);
        x[2 * i] *= g; x[2 * i + 1] *= g;
    }
    let m: Vec<f32> = (0..le).map(|i| x[2 * i] + x[2 * i + 1]).collect();
    let alike = |ls: usize, st: usize| -> f64 {
        let (p, q) = (&m[le - xf..le], &m[ls - xf..ls]);
        let (mut a, mut b, mut c) = (0.0f64, 0.0, 0.0);
        for k in (0..xf).step_by(st) { let (u, v) = (p[k] as f64, q[k] as f64); a += u * v; b += u * u; c += v * v; }
        a / (b * c).sqrt().max(1e-12)
    };
    let best = (lo..hi).max_by(|a, b| alike(*a, 61).total_cmp(&alike(*b, 61)))?;
    let ls = (best.saturating_sub(6).max(lo)..(best + 7).min(hi)).max_by(|a, b| alike(*a, 3).total_cmp(&alike(*b, 3)))?;
    let rho = alike(ls, 1) as f32;
    let before: Vec<f32> = x[2 * (ls - xf)..2 * ls].to_vec();
    for k in 0..xf {
        let v = k as f32 / xf as f32;
        let u = 1.0 - v;
        let n = (u * u + v * v + 2.0 * u * v * rho).max(0.05).sqrt();
        for c in 0..2 { let i = 2 * (le - xf + k) + c; x[i] = (x[i] * u + before[2 * k + c] * v) / n; }
    }
    // a little past the loop's end, for reading between samples
    x.truncate(2 * le);
    for k in 0..128 { let v = x[2 * ls + k]; x.push(v); }
    Some((ls, le))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Sine { ch: u8, on: Option<(u8, u8)>, env: f32, ph: f64, rate: f32 }
    impl Render for Sine {
        fn render(&mut self, evs: &[(usize, [u8; 3])], l: &mut [f32], r: &mut [f32]) {
            for i in 0..l.len() {
                for (_, m) in evs.iter().filter(|(f, _)| *f == i) {
                    assert_eq!(m[0] & 15, self.ch);
                    if m[0] & 0xf0 == 0x90 { self.on = Some((m[1], m[2])); } else if self.on.is_some_and(|o| o.0 == m[1]) { self.on = None; }
                }
                let (target, note) = match self.on { Some((n, v)) => (v as f32 / 127.0, n), None => (0.0, 69) };
                self.env += (target - self.env) * if self.on.is_some() { 0.01 } else { 0.002 };
                self.ph += 440.0 * 2f64.powf((note as f64 - 69.0) / 12.0) / self.rate as f64;
                let s = (self.ph * std::f64::consts::TAU).sin() as f32 * self.env * 0.5;
                l[i] = s; r[i] = s;
            }
        }
    }

    fn vals(pairs: &[(&str, f32)]) -> Vec<f32> {
        let mut v = defaults();
        for (k, x) in pairs { v[SETTINGS.iter().position(|p| p.key == *k).unwrap()] = *x; }
        v
    }

    #[test]
    fn notes_and_velocities_from_the_settings() {
        let s = Spec::of(&vals(&[("from", 36.0), ("to", 96.0), ("per_oct", 3.0), ("layers", 3.0), ("vel_lo", 40.0), ("vel_hi", 120.0)]));
        assert_eq!(s.notes.first(), Some(&36)); assert_eq!(s.notes.last(), Some(&96));
        assert_eq!(s.notes.len(), 21);
        assert!(s.notes.windows(2).all(|w| w[1] - w[0] == 3));
        assert_eq!(s.vels, vec![40, 80, 120]);
        let z = s.zones();
        assert_eq!((z[0].0, z[0].1), (0, 37));
        assert_eq!(z[1], (38, 40));
        assert_eq!(z.last().unwrap().1, 127);
        assert!(z.windows(2).all(|w| w[1].0 == w[0].1 + 1));
        assert_eq!(s.vel_bounds(), vec![0.0, 60.0 / 127.0, 100.0 / 127.0]);
        // one a key, one an octave, FROM above TO
        assert_eq!(Spec::of(&vals(&[("from", 60.0), ("to", 64.0), ("per_oct", 5.0)])).notes, vec![60, 61, 62, 63, 64]);
        assert_eq!(Spec::of(&vals(&[("from", 72.0), ("to", 48.0), ("per_oct", 0.0)])).notes, vec![48, 60, 72]);
        // TO off the steps: still sampled when it is half a step or more past the last
        assert_eq!(Spec::of(&vals(&[("from", 48.0), ("to", 66.0), ("per_oct", 0.0)])).notes, vec![48, 60, 66]);
        assert_eq!(Spec::of(&vals(&[("from", 48.0), ("to", 62.0), ("per_oct", 0.0)])).notes, vec![48, 60]);
    }

    /// LOOP pad: a chord of two beating tones that dies away comes out at one level that turns round for minutes unheard.
    #[test]
    fn a_pad_loop_holds_its_level_all_the_way_round() {
        let sr = 48000;
        let mut x = vec![];
        for i in 0..sr * 6 {
            let t = i as f32 / sr as f32;
            let g = 0.4 * (-t / 2.5).exp();
            let s = g * ((t * 220.0 * std::f32::consts::TAU).sin() + (t * 331.3 * std::f32::consts::TAU).sin());
            x.push(s); x.push(0.8 * s);
        }
        let (ls, le) = pad_loop(&mut x, sr * 5, sr).unwrap();
        assert!(le - ls > sr && le == sr * 5, "{ls} {le}");
        // a minute of it
        let (mut p, mut out) = (0usize, vec![]);
        for _ in 0..sr * 60 { out.push(x[2 * p]); p += 1; if p >= le { p -= le - ls; } }
        let lv: Vec<f32> = out[sr / 2..].chunks_exact(sr / 10).map(|c| (c.iter().map(|v| v * v).sum::<f32>() / c.len() as f32).sqrt()).collect();
        let (lo, hi) = lv.iter().fold((f32::MAX, 0.0f32), |(a, b), v| (a.min(*v), b.max(*v)));
        assert!(hi / lo < 1.45, "{lo} {hi}");
        let jump = |x: &[f32]| x.windows(3).map(|w| (w[0] - 2.0 * w[1] + w[2]).abs()).fold(0.0, f32::max);
        assert!(jump(&out[le - 4..le + 4]) <= jump(&out[sr..sr * 2]) * 1.3, "no click at the seam");
        // too short: as it was
        let mut y = vec![0.1; 2 * sr];
        assert_eq!(pad_loop(&mut y, sr, sr), None);
        assert_eq!(y.len(), 2 * sr);
    }

    #[test]
    fn a_capture_writes_its_takes_and_a_map_the_parser_reads() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/test-songs/capture-unit");
        let _ = std::fs::remove_dir_all(&root);
        let spec = Spec::of(&vals(&[("from", 48.0), ("to", 72.0), ("per_oct", 0.0), ("layers", 2.0), ("hold", 0.6), ("tail", 1.0), ("robins", 2.0), ("loop", 1.0)]));
        let dir = free_dir(&root, "Sine Test");
        let p = Progress::new(&[2], "Sine Test", spec.takes());
        let mut r = Sine { ch: 2, on: None, env: 0.0, ph: 0.0, rate: 48000.0 };
        let map = run(&mut r, &[2], &spec, &dir, "Sine Test", &p).unwrap();
        assert_eq!(p.done.load(Ordering::Relaxed), 12);
        assert_eq!(p.now().stage, Stage::Done);
        let text = std::fs::read_to_string(&map).unwrap();
        assert_eq!(text.matches("[[key-zones]]").count(), 3);
        assert_eq!(text.matches("sample = ").count(), 12);
        assert_eq!(text.matches("loop-mode = 'Forward'").count(), 12);
        // every file there, 24-bit 48 kHz, its tail cut where it went quiet (well before hold + tail)
        let wavs: Vec<_> = std::fs::read_dir(&dir).unwrap().filter_map(|e| e.ok()).filter(|e| e.path().extension().is_some_and(|x| x == "wav")).collect();
        assert_eq!(wavs.len(), 12);
        let b = std::fs::read(wavs[0].path()).unwrap();
        assert_eq!(u16::from_le_bytes([b[34], b[35]]), 24);
        assert_eq!(u32::from_le_bytes([b[24], b[25], b[26], b[27]]), 48000);
        let frames = (b.len() - 44) / 6;
        assert!(frames > 28800 && frames < 48000 * 16 / 10, "{frames} frames");
        assert!(!dir.join(".takes").exists());
        // a second one beside it gets a name of its own
        assert_eq!(free_dir(&root, "Sine Test").file_name().unwrap(), "Sine Test 2");
    }

    #[test]
    fn stopping_leaves_nothing() {
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/test-songs/capture-stop");
        let _ = std::fs::remove_dir_all(&root);
        let spec = Spec::of(&vals(&[("hold", 0.2), ("tail", 0.2)]));
        let dir = root.join("x");
        let p = Progress::new(&[0], "x", spec.takes());
        p.stop();
        let mut r = Sine { ch: 0, on: None, env: 0.0, ph: 0.0, rate: 48000.0 };
        assert!(run(&mut r, &[0], &spec, &dir, "x", &p).is_err());
        assert_eq!(p.now().stage, Stage::Stopped);
        assert!(!dir.exists());
    }

    #[test]
    fn a_loop_lands_on_whole_cycles_of_a_steady_tone() {
        let rate = 48000;
        let hz = 220.0;
        let x: Vec<f32> = (0..rate).flat_map(|i| { let v = (i as f32 / rate as f32 * hz * std::f32::consts::TAU).sin() * 0.5; [v, v] }).collect();
        let (s, e) = find_loop(&x, rate, rate).unwrap();
        let cycles = (e - s) as f32 / (rate as f32 / hz);
        assert!((cycles - cycles.round()).abs() < 0.02, "{cycles} cycles");
        assert!(s >= rate / 4 && e <= rate * 92 / 100);
        assert!(find_loop(&x, rate / 4, rate).is_none());
    }

    #[test]
    fn silence_fails_with_a_reason() {
        struct Mute;
        impl Render for Mute { fn render(&mut self, _: &[(usize, [u8; 3])], _: &mut [f32], _: &mut [f32]) {} }
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/test-songs/capture-mute");
        let _ = std::fs::remove_dir_all(&root);
        let spec = Spec::of(&vals(&[("hold", 0.1), ("tail", 0.1)]));
        let p = Progress::new(&[0], "m", spec.takes());
        let e = run(&mut Mute, &[0], &spec, &root.join("m"), "m", &p).unwrap_err();
        assert!(e.contains("no sound"), "{e}");
        assert!(matches!(p.now().stage, Stage::Failed(_)));
        assert!(!root.join("m").exists());
    }

    #[test]
    fn channels_picked_together_each_get_every_note() {
        // a sound that is on while any note is: it counts the channels each note-on came to
        struct Count { on: usize, chs: Vec<u8>, ph: f32 }
        impl Render for Count {
            fn render(&mut self, evs: &[(usize, [u8; 3])], l: &mut [f32], r: &mut [f32]) {
                for (_, m) in evs {
                    if m[0] & 0xf0 == 0x90 { self.on += 1; if !self.chs.contains(&(m[0] & 15)) { self.chs.push(m[0] & 15); } }
                    else if m[0] & 0xf0 == 0x80 { self.on -= 1; }
                }
                for (a, b) in l.iter_mut().zip(r.iter_mut()) { self.ph += 0.05; *a = if self.on > 0 { 0.3 * self.on as f32 * self.ph.sin() } else { 0.0 }; *b = *a; }
            }
        }
        let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../target/test-songs/capture-together");
        let _ = std::fs::remove_dir_all(&root);
        let spec = Spec::of(&vals(&[("from", 60.0), ("to", 72.0), ("per_oct", 0.0), ("hold", 0.1), ("tail", 0.1)]));
        let p = Progress::new(&[1, 3], "both", spec.takes());
        let mut r = Count { on: 0, chs: vec![], ph: 0.0 };
        run(&mut r, &[1, 3], &spec, &root.join("both"), "both", &p).unwrap();
        assert_eq!(r.chs, [1, 3]);
        // one instrument, a take per note (not one per channel)
        assert_eq!(p.done.load(Ordering::Relaxed), 2);
        assert_eq!(std::fs::read_dir(root.join("both")).unwrap().filter(|e| e.as_ref().unwrap().path().extension().is_some_and(|x| x == "wav")).count(), 2);
    }
}
