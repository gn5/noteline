//! MIDI fuzzer: random keys, playback, tempo changes, host jumps, mute / solo, song loads and meter
//! changes, with time running between them. Checks what a synth receives:
//! - a key (channel + pitch) is never switched on while it is already on (the first note's note-off
//!   would cut the second short: MIDI cannot tell them apart);
//! - nothing is left on once everything stops (no stuck notes);
//! - every message is in range and in time order.
//!
//! `SEEDS=200 LEN=1500 cargo test --release -p noteline-core --test fuzz_midi` for a long run.
mod scratch;

use noteline_core::model::*;
use noteline_core::{App, Key, Mods};

const KEYS: &[Key] = &[Key::Up, Key::Down, Key::Left, Key::Right, Key::Down, Key::Down,
    Key::X, Key::X, Key::Q, Key::W, Key::E, Key::R, Key::T, Key::Enter, Key::Enter, Key::Space, Key::Space,
    Key::K, Key::A, Key::I, Key::O, Key::V, Key::G, Key::D, Key::Digit(0), Key::Digit(3), Key::Backspace, Key::Tab];

struct Rng(u64);
impl Rng {
    fn n(&mut self, m: u64) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) % m }
}

fn press(app: &mut App, k: Key, m: Mods, now: f64) { app.act_down(k, m, false, now); app.act_up(k); }
fn hold(app: &mut App, h: Key, m: Mods, keys: &[Key], now: f64) {
    app.act_down(h, Mods::default(), false, now);
    for k in keys { app.act_down(*k, m, false, now); app.act_up(*k); }
    app.act_up(h);
}

/// What the synth sees: which keys are on, and every problem found.
#[derive(Default)]
struct Synth { on: std::collections::BTreeMap<(u8, u8), usize>, bend: [u16; 16], last_t: f64, problems: Vec<String> }
impl Synth {
    fn take(&mut self, evs: &[noteline_core::MidiEvent], when: &str) {
        if let Some(w) = std::env::var("WATCH").ok().and_then(|w| { let v: Vec<u8> = w.split(',').filter_map(|x| x.parse().ok()).collect(); (v.len() == 2).then(|| (v[0], v[1])) }) {
            for e in evs { if e.is_note() && (e.msg[0] & 15, e.msg[1]) == w { eprintln!("    {:.4} {} {:?}  [{when}]", e.t, if e.is_on() { "ON " } else { "off" }, e.msg); } }
        }
        for e in evs {
            if e.t + 1e-9 < self.last_t { self.problems.push(format!("{when}: out of order {} after {}", e.t, self.last_t)); }
            self.last_t = self.last_t.max(e.t);
            let (st, ch, a, b) = (e.msg[0] & 0xF0, e.msg[0] & 15, e.msg[1], e.msg[2]);
            if a > 127 || b > 127 { self.problems.push(format!("{when}: data byte out of range {:?}", e.msg)); }
            match st {
                0x90 if b > 0 => {
                    let c = self.on.entry((e.msg[0] & 15, a)).or_default();
                    if *c > 0 { self.problems.push(format!("{when}: ch {} note {a} on while on (t {:.4})", e.msg[0] & 15, e.t)); }
                    *c += 1;
                }
                0x80 | 0x90 => { if let Some(c) = self.on.get_mut(&(e.msg[0] & 15, a)) { *c = c.saturating_sub(1); } }
                0xB0 => {}
                0xE0 => self.bend[ch as usize] = a as u16 | (b as u16) << 7,
                _ => self.problems.push(format!("{when}: unexpected status {:?}", e.msg)),
            }
        }
    }
    fn stuck(&self) -> Vec<(u8, u8)> { self.on.iter().filter(|(_, c)| **c > 0).map(|(k, _)| *k).collect() }
}

fn run(seed: u64, len: usize) -> Vec<String> {
    let mut r = Rng(seed.wrapping_add(77));
    let mut app = App::new(Song::demo());
    app.player.hold = seed % 2 == 1;                           // HOLD on in half the runs
    let cues = seed % 4 >= 2;                                  // CUE in half of each
    app.player.cue.set_on(cues);
    // a folder of its own: random keys reach the files page (save, copy, trash), never the real songs
    app.set_library(scratch::scratch("fuzz_midi_lib"));
    let mut synth = Synth { bend: [8192; 16], ..Synth::default() };
    let mut now = 1.0;
    let mut log: Vec<String> = vec![];
    for _ in 0..len {
        let c = r.n(100);
        let what = if c < 50 {
            let k = KEYS[r.n(KEYS.len() as u64) as usize];
            let m = match r.n(8) { 0 => Mods { shift: true, ..Mods::default() }, 1 => Mods { alt: true, ..Mods::default() }, _ => Mods::default() };
            press(&mut app, k, m, now); format!("{k:?} {m:?}")
        } else if c < 58 {
            // lengths: grow, and let notes run over the next one (overlaps on the same pitch)
            let alt = r.n(2) == 0;
            hold(&mut app, Key::C, Mods { alt, ..Mods::default() }, &[Key::Up, Key::Up], now); format!("C+↑↑ alt {alt}")
        } else if c < 62 {
            hold(&mut app, Key::N, Mods::default(), &[Key::Left, Key::Left, Key::Left], now); "N+←←←".into()
        } else if c < 65 {
            hold(&mut app, Key::Z, Mods::default(), &[Key::Down], now); "Z+↓".into()
        } else if c < 68 {
            // repeated notes, legato, same pitch
            press(&mut app, Key::Q, Mods::default(), now); press(&mut app, Key::Down, Mods::default(), now);
            press(&mut app, Key::Q, Mods::default(), now); "Q ↓ Q".into()
        } else if c < 71 {
            app.song.bpm = [60.0, 97.0, 120.0, 174.0, 240.0][r.n(5) as usize]; format!("bpm {}", app.song.bpm)
        } else if c < 73 {
            let (slot, t) = (r.n(app.song.seq.len() as u64) as usize, r.n(16) as f64 * 0.75);
            let t = t.min(time_of(app.song.bar_end()) - 0.01);
            app.player.start_at(&app.song, slot, t, now); format!("host start_at {slot} {t}")
        } else if c < 74 {
            app.player.stop(now); "host stop".into()
        } else if c < 77 {
            press(&mut app, if r.n(2) == 0 { Key::M } else { Key::S }, Mods { alt: true, ..Mods::default() }, now); "mute/solo".into()
        } else if c < 78 {
            let s = app.song.clone(); app.load_song(s, now); "load".into()
        } else if c < 79 && !app.player.playing {
            app.set_meter(if app.song.beats_per_bar == 4 { 3 } else { 4 }); "meter".into()
        } else {
            // time runs: the player schedules, the MIDI thread drains
            let dt = [0.001, 0.004, 0.016, 0.05, 0.3, 1.0][r.n(6) as usize];
            let end = now + dt;
            if cues && r.n(3) == 0 { app.player.cue.fire(); log.push("cue".into()); }
            if cues && r.n(40) == 0 { let on = app.player.cue.on(); app.player.cue.set_on(!on); log.push("cue switch".into()); }
            while now < end { now += 0.001; app.update(now); let e = app.player.drain(now); synth.take(&e, "play"); }
            continue;
        };
        if std::env::var("WATCH").is_ok() { eprintln!("{now:.4} {what}"); }
        log.push(what);
        now += 0.0005;
        app.update(now);
        let e = app.player.drain(now);
        synth.take(&e, log.last().unwrap());
    }
    // everything stops: playback, then the ENTER notes (Space with nothing playing releases them)
    if app.player.playing { press(&mut app, Key::Space, Mods::default(), now); }
    press(&mut app, Key::Escape, Mods::default(), now);
    app.player.release_latched(now);
    for _ in 0..4000 { now += 0.002; app.update(now); let e = app.player.drain(now); synth.take(&e, "after stop"); }
    let stuck = synth.stuck();
    let mut p = synth.problems;
    for (ch, b) in synth.bend.iter().enumerate() { if *b != 8192 { p.push(format!("ch {ch} left bent ({b}) after stop")); } }
    if !stuck.is_empty() { p.push(format!("stuck after stop: {stuck:?} (playing {}, latched {:?}, focus {:?}, player thinks on {:?}, pending {})", app.player.playing, app.player.latched, app.focus, app.player.sent_notes(), app.player.has_pending())); }
    if !p.is_empty() { p.push(format!("last actions: {:?}", &log[log.len().saturating_sub(12)..])); }
    p
}

#[test]
fn midi_fuzz() {
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(12);
    let start: u64 = std::env::var("START").ok().and_then(|s| s.parse().ok()).unwrap_or(0);
    let len: usize = std::env::var("LEN").ok().and_then(|s| s.parse().ok()).unwrap_or(400);
    let mut bad = vec![];
    for seed in start..start + seeds {
        let p = run(seed, len);
        if !p.is_empty() { bad.push(format!("seed {seed}:\n  {}", p.iter().take(6).cloned().collect::<Vec<_>>().join("\n  "))); }
    }
    assert!(bad.is_empty(), "{} of {seeds} runs went wrong:\n{}", bad.len(), bad.join("\n"));
}
