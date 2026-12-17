//! The SETUP page (Alt+8, standalone app only): audio device, sample rate, buffer, MIDI ports, the MIDI
//! instruments plugged in and the cue one of them gives (`cue`). The core knows nothing about devices: the
//! shell fills `Setup` with rows of choices, the page moves the choices (X+arrows), and the shell applies what
//! changed when X is let go (`Setup::changed`). The shell also hands in a CPU meter (the audio callback's share
//! of its time), what each instrument last sent (`Ear`) and info lines.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

/// One setting: which of its choices is on.
#[derive(Clone, Debug, PartialEq)]
pub struct Row { pub group: &'static str, pub key: String, pub label: String, pub choices: Vec<String>, pub cur: usize }

impl Row {
    pub fn new(group: &'static str, key: impl Into<String>, label: impl Into<String>, choices: Vec<String>, cur: usize) -> Row {
        let cur = cur.min(choices.len().saturating_sub(1));
        Row { group, key: key.into(), label: label.into(), choices, cur }
    }
    pub fn value(&self) -> &str { self.choices.get(self.cur).map_or("", |s| s.as_str()) }
}

/// The audio callback's load, 0..1 of its time, as f32 bits (written by the audio thread).
#[derive(Clone, Default)]
pub struct Cpu(pub Arc<AtomicU32>);
impl Cpu {
    pub fn get(&self) -> f32 { f32::from_bits(self.0.load(Ordering::Relaxed)) }
    pub fn set(&self, v: f32) { self.0.store(v.to_bits(), Ordering::Relaxed) }
}

/// What an instrument sent last, and how many messages it has sent (written by its MIDI-in callback).
#[derive(Clone, Default)]
pub struct Ear(Arc<[AtomicU32; 3]>);
impl Ear {
    pub fn heard(&self, msg: &[u8]) {
        let b = |i: usize| msg.get(i).copied().unwrap_or(0) as u32;
        self.0[0].store(b(0) << 16 | b(1) << 8 | b(2), Ordering::Relaxed);
        self.0[1].fetch_add(1, Ordering::Relaxed);
    }
    pub fn count(&self) -> u32 { self.0[1].load(Ordering::Relaxed) }
    /// Whether it sent something since the last time this was asked (the SETUP page's light).
    pub fn fresh(&self) -> bool { let n = self.count(); self.0[2].swap(n, Ordering::Relaxed) != n }
    /// The last message (None: nothing yet).
    pub fn last(&self) -> Option<[u8; 3]> {
        let v = self.0[0].load(Ordering::Relaxed);
        (self.count() > 0).then_some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
    }
}

/// An instrument's row: its key in the file (no spaces there).
pub fn device_key(name: &str) -> String { format!("in:{}", name.replace(' ', "_")) }

#[derive(Clone, Default)]
pub struct Setup {
    pub rows: Vec<Row>,
    /// a choice moved; the shell applies it once X is up, then clears this
    pub changed: bool,
    pub cpu: Option<Cpu>,
    /// what is running now, a line each (e.g. "Scarlett 2i2 USB · 48000 Hz · 256 frames = 5.3 ms")
    pub info: Vec<String>,
    /// the app itself: version, when it was built, the commit (the shell fills it)
    pub about: Vec<String>,
    /// The MIDI instruments plugged in, by their row's key: what each sends.
    pub ears: Vec<(String, Ear)>,
    /// Every choice ever saved, by key: an instrument unplugged keeps its own for when it is back.
    pub saved: Vec<(String, String)>,
}

impl Setup {
    pub fn row(&self, key: &str) -> Option<&Row> { self.rows.iter().find(|r| r.key == key) }
    pub fn value(&self, key: &str) -> Option<&str> { self.row(key).map(|r| r.value()) }
    pub fn ear(&self, key: &str) -> Option<&Ear> { self.ears.iter().find(|e| e.0 == key).map(|e| &e.1) }
    /// Put a setting on one of its choices, if it has it.
    pub fn choose(&mut self, key: &str, value: &str) {
        if let Some(r) = self.rows.iter_mut().find(|r| r.key == key) { if let Some(i) = r.choices.iter().position(|c| c == value) { r.cur = i; } }
    }
    /// The rows' choices go into `saved` (before the rows are made again, before the file is written).
    pub fn keep(&mut self) {
        for r in &self.rows {
            match self.saved.iter_mut().find(|(k, _)| *k == r.key) { Some(s) => s.1 = r.value().to_string(), None => self.saved.push((r.key.clone(), r.value().to_string())) }
        }
    }
    /// Saved as "key value" lines (the choice's text, so a device keeps its name across launches), those of instruments
    /// not plugged in now too.
    pub fn to_text(&self) -> String {
        let mut s = String::from("tracker-setup 1\n");
        for r in &self.rows { s += &format!("{} {}\n", r.key, r.value()); }
        for (k, v) in self.saved.iter().filter(|(k, _)| k.starts_with("in:") && self.row(k).is_none()) { s += &format!("{k} {v}\n"); }
        s
    }
    /// The saved choices, by key.
    pub fn saved(text: &str) -> Vec<(String, String)> {
        let mut l = text.lines();
        if l.next() != Some("tracker-setup 1") { return vec![]; }
        l.filter_map(|line| line.split_once(' ').map(|(k, v)| (k.to_string(), v.to_string()))).collect()
    }
}
