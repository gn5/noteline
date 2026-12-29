//! The SETUP page's settings in the app: audio output device, sample rate and buffer (with the sound
//! engine), MIDI out port, the MIDI instruments plugged in (found as they are plugged in, several at once: where
//! each plays) and the cue one of them gives (`noteline_core::cue`). Kept in `.setup` beside the songs
//! (the choices by name, so a device keeps its choice whenever it is plugged in). The first time, a USB
//! audio interface (e.g. a Scarlett 2i2) is the output when one is there, else the system default.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};
use std::time::Instant;
use noteline_core::cue::{Cue, Detector, Fed, Signal, TOUCHES};
use noteline_core::setup::{device_key, Cpu, Ear, Row, Setup};
use noteline_core::{library, App, MidiEvent};
use noteline_core::rig::KINDS;

pub const VIRTUAL: &str = "Noteline (virtual port)";
// where an instrument plays (or channel 1–16)
const TO_COLUMN: &str = "the cursor's column";
const TO_OWN: &str = "its own channel";
const CUE_ONLY: &str = "only the cue";
const OFF: &str = "off";
const ANY: &str = "any instrument";
#[cfg(feature = "sound")]
const SYSTEM: &str = "system default";

/// `Port.to`: an instrument plays on the cursor's column, its own channel, or nowhere (else a channel, 0–15).
const COLUMN: u8 = 254;
const OWN: u8 = 255;
const NOWHERE: u8 = 253;
/// The first of the rigs (`noteline_core::rig`: the EWI's, the SL88's), not channels of the song.
const RIG: u8 = 240;

/// What an instrument's MIDI callback goes by; SETUP changes it as it plays.
#[derive(Default)]
struct Port { to: AtomicU8, cue: AtomicBool, ear: Ear }
/// What the callback keeps: which channel each held key went to (`remap`), so its note-off follows it after the cursor
/// moves, and the cue's detector.
struct Hands { held: [[u8; 128]; 17], cue: Detector }
/// An instrument plugged in and listened to.
struct In { name: String, id: u32, port: Arc<Port>, conn: midir::MidiInputConnection<Hands> }

/// The instruments' names as SETUP shows them (two alike: "EWI-USB", "EWI-USB 2"), with whether each is an instrument
/// plugged in (else another app's port or a bus: off until it is chosen). Never our own port.
pub fn instruments() -> Vec<(String, bool, u32)> {
    let mut v: Vec<(String, bool, u32)> = vec![];
    for (name, real, id) in crate::midiout::sources().into_iter().filter(|s| s.0 != "Noteline") {
        let n = v.iter().filter(|(x, ..)| *x == name || x.strip_prefix(&format!("{name} ")).is_some_and(|r| r.parse::<u32>().is_ok())).count();
        v.push((if n == 0 { name } else { format!("{name} {}", n + 1) }, real, id));
    }
    v
}

pub fn path() -> PathBuf { library::default_root().join(".setup") }

/// What runs, and what to restart when a choice changes.
#[cfg_attr(not(feature = "sound"), allow(dead_code))]   // the audio bits
pub struct Engine {
    pub app: Arc<Mutex<App>>,
    pub clock: Instant,
    pub outbox: Arc<Mutex<Vec<MidiEvent>>>,
    pub live: Arc<Mutex<Vec<[u8; 3]>>>,
    /// The cursor's column's channel: where an instrument set to it plays
    pub live_ch: Arc<AtomicU8>,
    pub audio_on: Arc<AtomicBool>,
    /// The audio is being started again (another OUTPUT, BUFFER, RATE).
    pub restarting: Arc<AtomicBool>,
    pub cpu: Cpu,
    /// new MIDI out connections go to the MIDI thread
    pub midi_tx: Sender<crate::midiout::Out>,
    /// The machine clock in the app's seconds, timing stats, MIDI OUT TIMING (µs: + later, − earlier)
    pub timing: crate::hosttime::Timing,
    /// The instruments listened to, the numbers they had in the order they came (the cue is learnt by number), and the list
    /// of ports as last seen.
    ins: Vec<In>,
    pub names: Vec<String>,
    seen: Vec<(String, bool, u32)>,
    /// the audio devices and the MIDI out ports as last seen
    outs_seen: Option<(Vec<u32>, Vec<String>)>,
    cue: Cue,
    #[cfg(feature = "sound")]
    pub audio: Option<crate::audio::Audio>,
    /// what was applied, by key (to restart only what changed)
    applied: Vec<(String, String)>,
    info_out: String,
}

/// Two more things `apply` compares, not rows: whether the MIDI port is there, the device that plays.
const MIDI_THERE: &str = "midi_out there";
#[cfg(feature = "sound")]
const OUT_ID: &str = "out id";

impl Engine {
    pub fn new(app: Arc<Mutex<App>>, clock: Instant, outbox: Arc<Mutex<Vec<MidiEvent>>>, midi_tx: Sender<crate::midiout::Out>) -> Engine {
        let cue = app.lock().unwrap_or_else(|e| e.into_inner()).player.cue.clone();
        Engine {
            app, clock, outbox, live: Arc::default(), live_ch: Arc::new(AtomicU8::new(255)), audio_on: Arc::default(), restarting: Arc::default(), cpu: Cpu::default(), midi_tx,
            timing: crate::hosttime::Timing { host: crate::hosttime::HostClock::new(clock), stats: Arc::default(), midi_offset: Arc::default() },
            ins: vec![], names: vec![], seen: vec![], outs_seen: None, cue, #[cfg(feature = "sound")] audio: None, applied: vec![], info_out: String::new(),
        }
    }

    /// The rows as they are now on this Mac (devices, ports), each on its saved / current choice.
    pub fn rows(setup: &Setup) -> Vec<Row> {
        let pick = |key: &str| setup.value(key).map(str::to_string).or_else(|| setup.saved.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone()));
        let at = |choices: &[String], want: Option<String>, or: usize| want.and_then(|w| choices.iter().position(|c| *c == w)).unwrap_or(or);
        let mut rows = vec![];
        #[cfg(feature = "sound")]
        {
            use crate::devices as d;
            let devs = d::outputs();
            let mut outs = vec![SYSTEM.to_string()];
            outs.extend(devs.iter().map(|x| x.name.clone()));
            // the first time: a USB interface if there is one
            let usb = devs.iter().position(|x| x.usb).map_or(0, |i| i + 1);
            // the one chosen stays a choice while it is unplugged: the system's plays meanwhile
            if let Some(w) = pick("out").filter(|w| !outs.contains(w)) { outs.push(w); }
            let o = at(&outs, pick("out"), usb);
            let id = o.checked_sub(1).and_then(|i| devs.get(i)).map(|d| d.id).or_else(d::system_default);
            let rates: Vec<f64> = id.map(d::rates).unwrap_or_default();
            let now_rate = id.and_then(d::rate).unwrap_or(48000.0);
            let rate_txt: Vec<String> = rates.iter().map(|r| format!("{r:.0} Hz")).collect();
            let r = at(&rate_txt, pick("rate"), rates.iter().position(|x| (*x - now_rate).abs() < 1.0).unwrap_or(0));
            let sr = rates.get(r).copied().unwrap_or(now_rate);
            let bufs: Vec<u32> = id.map(d::buffers).unwrap_or_default();
            let buf_txt: Vec<String> = bufs.iter().map(|b| format!("{b} frames · {:.1} ms", *b as f64 * 1000.0 / sr)).collect();
            let frames = |s: &str| s.split(' ').next().and_then(|n| n.parse::<u32>().ok());
            let now_buf = id.and_then(d::buffer).unwrap_or(512);
            let want = pick("buffer").and_then(|s| frames(&s));
            let b = want.and_then(|w| bufs.iter().position(|x| *x == w)).or_else(|| bufs.iter().position(|x| *x == now_buf)).unwrap_or(bufs.len().saturating_sub(1).min(3));
            rows.push(Row::new("AUDIO", "out", "OUTPUT", outs, o));
            rows.push(Row::new("AUDIO", "rate", "SAMPLE RATE", rate_txt, r));
            rows.push(Row::new("AUDIO", "buffer", "BUFFER", buf_txt, b));
        }
        let mut outs = vec![VIRTUAL.to_string()];
        outs.extend(crate::midiout::destinations());
        if let Some(w) = pick("midi_out").filter(|w| !outs.contains(w)) { outs.push(w); }
        rows.push(Row::new("MIDI OUT", "midi_out", "OUT", outs.clone(), at(&outs, pick("midi_out"), 0)));
        let offs: Vec<String> = (-OFFSET_MS..=OFFSET_MS).map(offset_text).collect();
        rows.push(Row::new("MIDI OUT", "midi_offset", "OUT TIMING", offs.clone(), at(&offs, pick("midi_offset"), OFFSET_MS as usize)));
        // the instruments plugged in: one new here plays on the cursor's column (another app's port, a bus: off until chosen)
        let mut to = vec![TO_COLUMN.to_string(), TO_OWN.to_string()];
        to.extend((1..=16).map(|c| format!("channel {c}")));
        #[cfg(feature = "sound")]
        to.extend(KINDS.iter().map(|k| k.page.to_string()));
        to.extend([CUE_ONLY.to_string(), OFF.to_string()]);
        let there = instruments();
        // (before 2026-12-15 one port was chosen, and one setting for where it plays: that still counts for a new one)
        let first = pick("midi_in_to").filter(|t| to.contains(t)).unwrap_or(TO_COLUMN.into());
        for (name, real, _) in &there {
            let key = device_key(name);
            // the EWI and the SL88 play their own pages, a Yamaha P-45 the SL88's (that one's other ports: nothing to play)
            let own = if cfg!(feature = "sound") { noteline_core::rig::rig_for(name) } else { None };
            let or = match own { Some(k) => KINDS[k].page, None if noteline_core::rig::side_port(name) => OFF, None if *real || pick("midi_in").as_deref() == Some(name) => &first, None => OFF };
            rows.push(Row::new("INSTRUMENTS", key.clone(), name.clone(), to.clone(), at(&to, pick(&key), to.iter().position(|t| t == or).unwrap_or(0))));
        }
        if there.is_empty() { rows.push(Row::new("INSTRUMENTS", "in", "MIDI IN", vec!["none plugged in".into()], 0)); }
        let signals: Vec<String> = Signal::all().iter().map(|s| s.name()).collect();
        rows.push(Row::new("CUE", "cue", "SIGNAL", signals.clone(), at(&signals, pick("cue"), 1)));
        let touch: Vec<String> = TOUCHES.iter().map(|t| t.0.to_string()).collect();
        rows.push(Row::new("CUE", "cue_touch", "TOUCH", touch.clone(), at(&touch, pick("cue_touch"), 0)));
        let mut from = vec![ANY.to_string()];
        from.extend(there.into_iter().map(|t| t.0));
        // the one chosen stays a choice while it is unplugged
        if let Some(f) = pick("cue_from").filter(|f| !from.contains(f)) { from.push(f); }
        rows.push(Row::new("CUE", "cue_from", "FROM", from.clone(), at(&from, pick("cue_from"), 0)));
        rows
    }

    /// Start (or restart) whatever differs from what runs; then the info lines and the file.
    pub fn apply(&mut self, setup: &mut Setup) {
        setup.keep();
        let mut now: Vec<(String, String)> = setup.rows.iter().map(|r| (r.key.to_string(), r.value().to_string())).collect();
        // (a device or a port that went, or is back: what plays changes though the choice didn't)
        now.push((MIDI_THERE.into(), Self::midi_there(setup).to_string()));
        #[cfg(feature = "sound")]
        now.push((OUT_ID.into(), Self::out_id(setup)));
        #[cfg(feature = "sound")]
        let restart = self.audio_restarts(setup);
        let applied = std::mem::take(&mut self.applied);
        let differs = |k: &str| applied.iter().find(|(a, _)| a == k) != now.iter().find(|(a, _)| a == k);
        #[cfg(feature = "sound")]
        if restart { self.start_audio(setup); }
        self.timing.midi_offset.store(setup.value("midi_offset").and_then(offset_of).unwrap_or(0), Ordering::Relaxed);
        if differs("midi_out") || differs(MIDI_THERE) { self.connect_out(setup.value("midi_out").unwrap_or(VIRTUAL)); }
        self.listen(setup);
        self.applied = now;
        self.info(setup);
        let _ = std::fs::create_dir_all(library::default_root());
        let _ = std::fs::write(path(), setup.to_text());
    }

    /// Whether the MIDI OUT port chosen is there now.
    fn midi_there(setup: &Setup) -> bool { setup.value("midi_out").is_some_and(|w| w == VIRTUAL || crate::midiout::destinations().iter().any(|d| d == w)) }
    /// The device that plays for the OUTPUT chosen: its number, else the system's (chosen, or standing in for one unplugged).
    #[cfg(feature = "sound")]
    fn out_id(setup: &Setup) -> String {
        let out = setup.value("out").unwrap_or(SYSTEM);
        crate::devices::outputs().into_iter().find(|x| out != SYSTEM && x.name == out).map_or_else(
            // (its number too: headphones plugged in are another default, with a latency and a buffer of their own)
            || format!("{SYSTEM} {}", crate::devices::system_default().unwrap_or(0)), |x| x.id.to_string())
    }
    /// Whether `apply` will start the audio again (a plugin's window has to close first: its unit goes with the old one).
    #[cfg(feature = "sound")]
    pub fn audio_restarts(&self, setup: &Setup) -> bool {
        let was = |k: &str| self.applied.iter().find(|(a, _)| a == k).map(|(_, v)| v.as_str());
        self.applied.is_empty() || ["out", "rate", "buffer"].iter().any(|k| was(k) != setup.value(k)) || was(OUT_ID) != Some(Self::out_id(setup).as_str())
    }
    /// Whether an audio device or a MIDI out port came or went since the last time (asked twice a second).
    pub fn outs_moved(&mut self) -> bool {
        #[cfg(feature = "sound")]
        let devs = { let mut d = crate::devices::all(); d.extend(crate::devices::system_default()); d };
        #[cfg(not(feature = "sound"))]
        let devs = vec![];
        let now = Some((devs, crate::midiout::destinations()));
        if now == self.outs_seen { return false; }
        std::mem::replace(&mut self.outs_seen, now).is_some()
    }

    /// The cursor's column's channel, after each key (the cursor may be on another column now).
    pub fn follow_cursor(&self, a: &App) {
        self.live_ch.store(a.song.tracks.get(a.cur_v).map_or(OWN, |t| t.ch), Ordering::Relaxed);
    }

    #[cfg(feature = "sound")]
    fn start_audio(&mut self, setup: &Setup) {
        use crate::devices as d;
        // (meanwhile the MIDI thread leaves the player alone: it sent the sounds' notes out as MIDI, whose ends the new callback
        // then kept to itself: stuck notes. The song waits, and goes on from there: `Player::waited`)
        self.restarting.store(true, Ordering::Release);
        if let Some(a) = self.audio.take() { self.audio_on.store(false, Ordering::Release); a.stop(); }
        let out = setup.value("out").unwrap_or(SYSTEM);
        let id = if out == SYSTEM { None } else { d::outputs().into_iter().find(|x| x.name == out).map(|x| x.id) };
        let target = id.or_else(d::system_default);
        if let Some(t) = target {
            if let Some(r) = setup.value("rate").and_then(|s| s.split(' ').next()?.parse::<f64>().ok()) { d::set_rate(t, r); }
            if let Some(b) = setup.value("buffer").and_then(|s| s.split(' ').next()?.parse::<u32>().ok()) { d::set_buffer(t, b); }
        }
        self.audio = crate::audio::Audio::start(self.app.clone(), self.clock, self.outbox.clone(), id, self.cpu.clone(), self.live.clone(), &self.timing);
        self.audio_on.store(self.audio.is_some(), Ordering::Release);
        self.restarting.store(false, Ordering::Release);
        if self.audio.is_none() { eprintln!("no audio output: MIDI only"); }
    }

    fn connect_out(&mut self, name: &str) {
        let out = if name == VIRTUAL { crate::midiout::Out::virtual_port("Noteline") } else { crate::midiout::Out::port(name) };
        match out {
            Ok(c) => { let _ = self.midi_tx.send(c); self.info_out = format!("MIDI out: {name}"); }
            // unplugged: the virtual port meanwhile (it is taken up again once it is back)
            Err(e) => {
                if let Ok(c) = crate::midiout::Out::virtual_port("Noteline") { let _ = self.midi_tx.send(c); }
                self.info_out = format!("MIDI out: {name}: {e}; {VIRTUAL} meanwhile");
            }
        }
    }

    /// Whether instruments were plugged in or out since the last time: which (asked twice a second). None: no.
    pub fn plugged(&mut self) -> Option<(Vec<String>, Vec<String>)> {
        let now = instruments();
        if now == self.seen { return None; }
        let was = std::mem::replace(&mut self.seen, now);
        let gone = was.iter().filter(|w| !self.seen.contains(w)).map(|w| w.0.clone()).collect();
        Some((self.seen.iter().filter(|n| !was.contains(n)).map(|n| n.0.clone()).collect(), gone))
    }

    /// Listen to every instrument plugged in, each as SETUP says (off ones too: their light shows they are there), and
    /// for the cue. One unplugged lets its keys go.
    fn listen(&mut self, setup: &mut Setup) {
        let there = instruments();
        self.seen = there.clone();
        let (gone, stay): (Vec<_>, Vec<_>) = std::mem::take(&mut self.ins).into_iter().partition(|i| !there.iter().any(|t| t.0 == i.name && t.2 == i.id));
        self.ins = stay;
        let rigs = self.app.lock().unwrap_or_else(|e| e.into_inner()).shell.rigs.clone();
        for i in gone {
            let (_, hands) = i.conn.close();
            // (here, not only when its name goes: pulled out and back in within the half second, the name is still there)
            if let Some(e) = rig_to(i.port.to.load(Ordering::Relaxed)).and_then(|k| rigs.get(k)) { e.let_go(); }
            self.live.lock().unwrap_or_else(|e| e.into_inner()).extend(let_go(&hands.held));
        }
        for (n, (name, _, id)) in there.iter().enumerate() {
            if self.ins.iter().any(|i| i.name == *name) { continue; }
            let Ok(mut m) = midir::MidiInput::new("Noteline") else { continue };
            m.ignore(midir::Ignore::All);                          // sysex, clock, active sensing
            // the n-th port but ours, as `instruments` counts them
            let Some(p) = m.ports().into_iter().filter(|p| m.port_name(p).ok().as_deref() != Some("Noteline")).nth(n) else { continue };
            let port = Arc::new(Port { to: AtomicU8::new(NOWHERE), ..Port::default() });
            let dev = self.names.iter().position(|x| x == name).unwrap_or_else(|| { self.names.push(name.clone()); self.names.len() - 1 });
            let (live, live_ch, cue, here) = (self.live.clone(), self.live_ch.clone(), self.cue.clone(), port.clone());
            let rigs = rigs.clone();
            let cb = move |_: u64, msg: &[u8], h: &mut Hands| {
                here.ear.heard(msg);
                let to = here.to.load(Ordering::Relaxed);
                let rig = rig_to(to).and_then(|k| rigs.get(k));
                if let Some(e) = rig { e.heard(msg); }
                // the cue first: it is there for the audio thread's next block; its own messages aren't played
                let msg: [u8; 3] = match h.cue.feed(&cue, dev, here.cue.load(Ordering::Relaxed), msg) {
                    Fed::Eat => return,
                    Fed::Instead(m) => m,
                    Fed::Play => [msg.first().copied().unwrap_or(0), msg.get(1).copied().unwrap_or(0), msg.get(2).copied().unwrap_or(0)],
                };
                let to = match to {
                    COLUMN => live_ch.load(Ordering::Relaxed),
                    // a rig (below, a key still down from where it played before comes up there)
                    to if rig_to(to).is_some() => { if let Some(e) = rig { e.play(msg); } NOWHERE }
                    to => to,
                };
                let Some(m) = remap(&msg, to, &mut h.held) else { return };
                live.lock().unwrap_or_else(|e| e.into_inner()).push(m);
            };
            match m.connect(&p, "Noteline in", cb, Hands { held: [[255; 128]; 17], cue: Detector::default() }) {
                Ok(conn) => self.ins.push(In { name: name.clone(), id: *id, port, conn }),
                Err(e) => eprintln!("MIDI in: {name}: {e}"),
            }
        }
        let from = setup.value("cue_from").unwrap_or(ANY);
        for i in &self.ins {
            let to = setup.value(&device_key(&i.name)).unwrap_or(OFF);
            i.port.to.store(channel_of(to), Ordering::Relaxed);
            i.port.cue.store(to != OFF && (from == ANY || from == i.name), Ordering::Relaxed);
        }
        // (after the callbacks know: a note struck meanwhile isn't left on the rig)
        for (k, e) in rigs.iter().enumerate() { e.plug(self.ins.iter().filter(|i| setup.value(&device_key(&i.name)).map(channel_of).and_then(rig_to) == Some(k)).map(|i| i.name.clone()).collect()); }
        let touch = setup.value("cue_touch").and_then(|v| TOUCHES.iter().find(|t| t.0 == v)).map_or(TOUCHES[0].1, |t| t.1);
        self.cue.listen(setup.value("cue").and_then(Signal::parse).unwrap_or_default(), touch);
        setup.ears = self.ins.iter().map(|i| (device_key(&i.name), i.port.ear.clone())).collect();
    }

    fn info(&self, setup: &mut Setup) {
        let mut v = vec![];
        #[cfg(feature = "sound")]
        {
            use crate::devices as d;
            v.push(match &self.audio {
                Some(a) => {
                    let out = setup.value("out").unwrap_or(SYSTEM);
                    let id = if out == SYSTEM { d::system_default() } else { d::outputs().into_iter().find(|x| x.name == out).map(|x| x.id) };
                    let (id, gone) = match id { Some(i) => (Some(i), ""), None => (d::system_default(), " (the one chosen isn't plugged in)") };
                    let name = id.and_then(|i| d::outputs().into_iter().find(|x| x.id == i)).map_or(out.to_string(), |x| x.name) + gone;
                    let b = id.and_then(d::buffer).unwrap_or(0);
                    let lat = id.map_or(0, d::output_latency);
                    format!("audio: {name} · {:.0} Hz · {b} frames = {:.1} ms · device latency {:.1} ms", a.rate, b as f64 * 1000.0 / a.rate, lat as f64 * 1000.0 / a.rate)   // the page wraps it at the dots
                }
                None => "audio: none (MIDI only)".into(),
            });
            setup.cpu = Some(self.cpu.clone());
        }
        v.push(self.info_out.clone());
        setup.info = v;
        setup.about = about();
    }
}

/// The rig `Port.to` means, if one.
fn rig_to(to: u8) -> Option<usize> { to.checked_sub(RIG).map(|k| k as usize).filter(|k| *k < KINDS.len()) }

/// Where an instrument plays, as `Port.to`.
fn channel_of(s: &str) -> u8 {
    if let Some(k) = KINDS.iter().position(|k| k.page == s) { return RIG + k as u8; }
    match s { TO_COLUMN => COLUMN, TO_OWN => OWN, s => s.strip_prefix("channel ").and_then(|c| c.parse::<u8>().ok()).map_or(NOWHERE, |c| (c - 1) & 15) }
}

/// What an instrument unplugged still held (`remap`'s `held`): its keys up, its pedals up, its wheel back.
fn let_go(held: &[[u8; 128]; 17]) -> Vec<[u8; 3]> {
    let mut v = vec![];
    for row in &held[..16] { for (k, ch) in row.iter().enumerate() { if *ch < 16 { v.push([0x80 | ch, k as u8, 0]); } } }
    for (i, ch) in held[16].iter().enumerate().filter(|(_, ch)| **ch < 16) {
        if i < 48 { v.push([0xB0 | ch, [64, 66, 67][i % 3], 0]); } else if i >= 64 { v.push([0xE0 | ch, 0, 64]); }
    }
    v
}

/// Where something pressed goes: where it already went down, else `to`, remembered unless that is nowhere.
fn kept(slot: &mut u8, to: u8) -> u8 {
    if *slot != 255 { return *slot; }
    if to != NOWHERE { *slot = to; }
    to
}

/// A MIDI-in message on the channel it plays on (`ch` 255: its own; `NOWHERE`: only what lets go of something held);
/// notes, CCs, pitch bend, aftertouch.
/// MIDI OUT TIMING: from 20 ms earlier to 20 ms later than the sound, in 1 ms steps (gear that is slow to
/// sound gets its notes early; earlier than the audio output's latency they can't come, they go at once).
const OFFSET_MS: i64 = 20;
fn offset_text(ms: i64) -> String { if ms == 0 { "on time".into() } else { format!("{ms:+} ms") } }
fn offset_of(s: &str) -> Option<i64> {
    if s == "on time" { return Some(0); }
    s.strip_suffix(" ms")?.parse::<i64>().ok().map(|ms| ms * 1000)
}

/// `held`: rows 0–15 = where each key's note-on went (by source channel); row 16 = where a pedal (CC 64 / 66 / 67, at
/// 3 · source + which) or the pitch wheel (64 + source) went while it is down / off centre: its release goes there too.
pub fn remap(msg: &[u8], ch: u8, held: &mut [[u8; 128]; 17]) -> Option<[u8; 3]> {
    let (&s, rest) = msg.split_first()?;
    if !(0x80..0xF0).contains(&s) { return None; }
    let kind = s & 0xF0;
    let (a, b) = (*rest.first().unwrap_or(&0) & 127, *rest.get(1).unwrap_or(&0) & 127);
    let src = (s & 15) as usize;
    let to = if ch == OWN { s & 15 } else { ch };
    let out = match kind {
        0x90 if b > 0 && to == NOWHERE => return None,
        0x90 if b > 0 => { held[src][a as usize] = to; to }
        0x80 | 0x90 => { let h = std::mem::replace(&mut held[src][a as usize], 255); if h == 255 { to } else { h } }
        // a key's own pressure goes where the key went down
        0xA0 => { let h = held[src][a as usize]; if h == 255 { to } else { h } }
        // a pedal down goes where it went down, until it is up (the cursor may move to another channel meanwhile)
        0xB0 if matches!(a, 64 | 66 | 67) => {
            let slot = &mut held[16][src * 3 + [64u8, 66, 67].iter().position(|x| *x == a).unwrap_or(0)];
            if b >= 64 { kept(slot, to) } else { let h = std::mem::replace(slot, 255); if h == 255 { to } else { h } }
        }
        // the pitch wheel: off centre on one channel until it is back
        0xE0 => {
            let slot = &mut held[16][64 + src];
            if a == 0 && b == 64 { let h = std::mem::replace(slot, 255); if h == 255 { to } else { h } } else { kept(slot, to) }
        }
        _ => to,
    };
    (out < 16).then_some([kind | out, a, b])
}

/// The app's version lines for SETUP: the version, when it was built, the commit and its web page (a release: the release's page) (build.rs).
pub fn about() -> Vec<String> {
    let (commit, dirty, built, page) = (env!("NOTELINE_COMMIT"), !env!("NOTELINE_DIRTY").is_empty(), env!("NOTELINE_BUILT"), env!("NOTELINE_PAGE"));
    let count = env!("NOTELINE_COUNT");
    let version = if count.is_empty() { format!("version {}", env!("CARGO_PKG_VERSION")) } else { format!("version {} · build {count}", env!("CARGO_PKG_VERSION")) };
    let mut v = vec![version, format!("built {built}")];
    if !commit.is_empty() { v.push(format!("commit {commit}{}", if dirty { " + changes not committed" } else { "" })); }
    if !page.is_empty() { v.push(page.trim_start_matches("https://").to_string()); }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn an_output_or_port_unplugged_stays_chosen() {
        let mut s = Setup { saved: vec![("out".into(), "Gone Interface".into()), ("midi_out".into(), "Gone Synth".into())], ..Setup::default() };
        for _ in 0..2 {                                        // (SETUP opened twice while they are away)
            s.keep();
            s.rows = Engine::rows(&s);
        }
        assert!(s.to_text().contains("midi_out Gone Synth"), "{}", s.to_text());
        assert!(!Engine::midi_there(&s));
        #[cfg(feature = "sound")]
        { assert!(s.to_text().contains("out Gone Interface")); assert!(Engine::out_id(&s).starts_with(SYSTEM)); }
    }
    #[test]
    fn a_note_off_follows_its_note_on_after_the_cursor_moves() {
        let mut held = [[255u8; 128]; 17];
        assert_eq!(remap(&[0x90, 60, 100], 3, &mut held), Some([0x93, 60, 100]));
        assert_eq!(remap(&[0x80, 60, 0], 7, &mut held), Some([0x83, 60, 0]));     // the cursor went to ch 8: the off still on 4
        assert_eq!(remap(&[0xB1, 74, 10], 255, &mut held), Some([0xB1, 74, 10])); // own channel
        assert_eq!(remap(&[0xF8], 3, &mut held), None);                            // clock
        // the sustain pedal and the pitch wheel are let go where they were pressed
        assert_eq!(remap(&[0xB0, 64, 127], 3, &mut held), Some([0xB3, 64, 127]));
        assert_eq!(remap(&[0xB0, 64, 0], 7, &mut held), Some([0xB3, 64, 0]));
        assert_eq!(remap(&[0xE0, 0, 90], 3, &mut held), Some([0xE3, 0, 90]));
        assert_eq!(remap(&[0xE0, 0, 100], 7, &mut held), Some([0xE3, 0, 100]));
        assert_eq!(remap(&[0xE0, 0, 64], 7, &mut held), Some([0xE3, 0, 64]));
        assert_eq!(remap(&[0xE0, 0, 70], 7, &mut held), Some([0xE7, 0, 70]));
        // aftertouch: a key's own pressure follows the key, the channel's goes to the cursor's
        assert_eq!(remap(&[0x90, 62, 100], 3, &mut held), Some([0x93, 62, 100]));
        assert_eq!(remap(&[0xA0, 62, 90], 7, &mut held), Some([0xA3, 62, 90]));
        assert_eq!(remap(&[0xD0, 90], 7, &mut held), Some([0xD7, 90, 0]));
    }
    /// A port made here stands for an instrument: found, listened to, its notes on the cursor's column, its thumb plate the
    /// cue; gone, its held key is let go. (Nothing to check where CoreMIDI doesn't run.)
    #[test]
    fn an_instrument_plays_and_gives_the_cue() {
        let Ok(out) = crate::midiout::Out::virtual_port("Test EWI") else { return };
        let wait = |ok: &dyn Fn() -> bool| (0..200).any(|_| { if !ok() { std::thread::sleep(std::time::Duration::from_millis(5)); } ok() });
        if !wait(&|| instruments().iter().any(|i| i.0 == "Test EWI")) { return; }
        let app = Arc::new(Mutex::new(App::new(noteline_core::model::Song::demo())));
        let cue = app.lock().unwrap().player.cue.clone();
        let (tx, _rx) = std::sync::mpsc::channel();
        let mut e = Engine::new(app, Instant::now(), Arc::default(), tx);
        let key = device_key("Test EWI");
        let mut s = Setup { saved: vec![(key.clone(), TO_COLUMN.into()), ("cue_from".into(), "Test EWI".into())], ..Setup::default() };
        s.rows = Engine::rows(&s);
        assert_eq!((s.value(&key), s.value("cue"), s.value("cue_from")), (Some(TO_COLUMN), Some("pitch bend up"), Some("Test EWI")));
        e.listen(&mut s);
        assert!(e.plugged().is_none(), "nothing new since");
        e.live_ch.store(5, Ordering::Relaxed);
        let live = e.live.clone();
        let heard = |n: usize| wait(&|| live.lock().unwrap().len() >= n);
        out.send(&[(0, [0x90, 60, 90]), (0, [0xE0, 0, 100])]);
        assert!(heard(2));
        assert_eq!(*live.lock().unwrap(), [[0x95, 60, 90], [0xE5, 0, 100]], "cue off: the plate bends");
        assert_eq!(cue.count(), 0);
        out.send(&[(0, [0xE0, 0, 64])]);
        assert!(heard(3));
        cue.set_on(true);
        out.send(&[(0, [0xE0, 0, 100]), (0, [0xE0, 0, 120]), (0, [0xE0, 0, 64]), (0, [0xB0, 2, 50])]);
        assert!(heard(4));
        assert_eq!((live.lock().unwrap().last().copied(), cue.count()), (Some([0xB5, 2, 50]), 1), "cue on: one cue, and no bend");
        assert_eq!(s.ear(&key).unwrap().last(), Some([0xB0, 2, 50]));
        drop(out);
        assert!(wait(&|| !instruments().iter().any(|i| i.0 == "Test EWI")));
        assert_eq!(e.plugged().map(|p| p.1), Some(vec!["Test EWI".to_string()]));
        s.keep();
        s.rows = Engine::rows(&s);
        e.listen(&mut s);
        assert_eq!(live.lock().unwrap().last(), Some(&[0x85, 60, 0]), "unplugged with a key down: let go");
        assert_eq!(s.value("cue_from"), Some("Test EWI"), "still the one, for when it is back");
        assert!(s.ear(&key).is_none() && s.to_text().contains("in:Test_EWI the cursor's column"));
        // an EWI nothing was chosen for plays its own page (with the sounds built in), whatever its channel; unplugged, its
        // key is let go there too
        if !cfg!(feature = "sound") { return; }
        e.app.lock().unwrap().set_rigs(Default::default());
        let rig = e.app.lock().unwrap().shell.rigs[noteline_core::rig::EWI].clone();
        let mut s = Setup::default();
        let Ok(out) = crate::midiout::Out::virtual_port("Test EWI") else { return };
        assert!(wait(&|| instruments().iter().any(|i| i.0 == "Test EWI")));
        s.rows = Engine::rows(&s);
        assert_eq!(s.value(&key), Some("the EWI page"));
        e.listen(&mut s);
        assert!(rig.names().contains(&"Test EWI".to_string()));      // (beside a real one plugged in)
        let before = live.lock().unwrap().len();
        out.send(&[(0, [0x92, 60, 90]), (0, [0xB2, 2, 50])]);
        assert!(wait(&|| rig.count() >= 2));
        std::thread::sleep(std::time::Duration::from_millis(10));
        let mut got = Vec::with_capacity(64);
        rig.take(&mut got);
        assert_eq!(got.iter().map(|m| m.1).collect::<Vec<_>>(), [[0x90, 60, 90], [0xB0, 2, 50]]);
        assert_eq!(live.lock().unwrap().len(), before, "and nothing for the song");
        drop(out);
        assert!(wait(&|| !instruments().iter().any(|i| i.0 == "Test EWI")));
        s.keep();
        s.rows = Engine::rows(&s);
        e.listen(&mut s);
        got.clear();
        rig.take(&mut got);
        assert!(!rig.names().contains(&"Test EWI".to_string()) && got.iter().any(|m| m.1 == [0x80, 60, 0]));
    }
    #[test]
    fn an_instrument_turned_off_or_unplugged_lets_go() {
        let mut held = [[255u8; 128]; 17];
        for m in [[0x90, 60, 100], [0xB0, 64, 127], [0xE0, 0, 90], [0x92, 48, 70]] { assert!(remap(&m, 3, &mut held).is_some()); }
        let mut off = held;
        // off: nothing new plays, what was held comes up where it went
        assert_eq!(remap(&[0x90, 61, 100], NOWHERE, &mut off), None);
        assert_eq!(remap(&[0xB0, 1, 100], NOWHERE, &mut off), None);
        assert_eq!(remap(&[0x80, 61, 0], NOWHERE, &mut off), None);
        assert_eq!(remap(&[0x80, 60, 0], NOWHERE, &mut off), Some([0x83, 60, 0]));
        assert_eq!(remap(&[0xB0, 64, 0], NOWHERE, &mut off), Some([0xB3, 64, 0]));
        assert_eq!(remap(&[0xE0, 0, 64], NOWHERE, &mut off), Some([0xE3, 0, 64]));
        assert_eq!(remap(&[0xB0, 64, 127], NOWHERE, &mut off), None);
        assert_eq!(remap(&[0xE0, 0, 90], NOWHERE, &mut off), None);
        assert_eq!(let_go(&off), [[0x83, 48, 0]]);
        let mut v = let_go(&held);
        v.sort();
        assert_eq!(v, [[0x83, 48, 0], [0x83, 60, 0], [0xB3, 64, 0], [0xE3, 0, 64]]);
        assert_eq!((channel_of(TO_COLUMN), channel_of(TO_OWN), channel_of("channel 16"), channel_of(CUE_ONLY), channel_of(OFF)), (COLUMN, OWN, 15, NOWHERE, NOWHERE));
    }
    /// OUTPUT "system default": the device behind it is part of what plays, so another default (headphones plugged in) starts the
    /// audio again with that one's latency and buffer.
    #[cfg(feature = "sound")]
    #[test]
    fn another_system_default_is_another_output() {
        let Some(d) = crate::devices::system_default() else { return };
        let mut s = Setup { saved: vec![("out".into(), SYSTEM.into())], ..Setup::default() };
        s.rows = Engine::rows(&s);
        assert_eq!(Engine::out_id(&s), format!("{SYSTEM} {d}"));
    }
}
