//! Random marks, sequence edits, undo and play mode together (2026-12-12): no panic, the marks list never longer than the
//! sequence, the route ends, the song text round-trips, and nothing is left sounding once play mode is left and stopped.
//! Long runs: `SEEDS=300 LEN=1500 cargo test --release --test fuzz_marks_play`.
mod scratch;
use std::collections::HashMap;
use std::panic::{catch_unwind, AssertUnwindSafe};
use noteline_core::app::Area;
use noteline_core::model::*;
use noteline_core::pad::Button;
use noteline_core::{view, App, Canvas, Key, Layout, Mods};

struct Rng(u64);
impl Rng {
    fn n(&mut self, m: u64) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) % m.max(1) }
}

const MARKS: &[&str] = &["|:", ":|2", ":|3", ":|4", "e1", "e2", "e3", "segno", "coda", "tocoda", "fine", "dc", "dc-fine", "dc-coda", "ds", "ds-fine", "ds-coda"];

fn song(r: &mut Rng) -> Song {
    let slots = 2 + r.n(9) as usize;
    let pats = 1 + r.n(4) as usize;
    let seq: Vec<String> = (0..slots).map(|_| r.n(pats as u64).to_string()).collect();
    let mut s = format!("tracker 1\ntk 63000\nbpm 120\nmeter 4 4\nloop -\nseq {}\ntrack 0 0 0\ntrack 0 0 1\ntrack 0 0 2\n", seq.join(" "));
    for _ in 0..pats {
        s += "pattern\n";
        for _ in 0..3 {
            s += "voice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n";
            for t in 0..16 { if r.n(3) == 0 { s += &format!("note {t} {} 80 {} {}\n", 48 + r.n(24), [6.25, 12.5, 25.0, 50.0][r.n(4) as usize], if r.n(6) == 0 { 0.25 } else { 0.0 }); } }
        }
    }
    for k in 0..slots { if r.n(3) == 0 { s += &format!("mark {k} {}\n", (0..1 + r.n(3)).map(|_| MARKS[r.n(MARKS.len() as u64) as usize]).collect::<Vec<_>>().join(" ")); } }
    Song::from_text(&s).unwrap_or_else(|| panic!("bad song:\n{s}"))
}

const PAD: &[Button] = &[Button::A, Button::A, Button::A, Button::B, Button::B, Button::X, Button::Y, Button::Y, Button::Up, Button::Down,
    Button::Left, Button::Right, Button::LB, Button::RB, Button::Menu, Button::L3, Button::RT, Button::LT];
const KEYS: &[Key] = &[Key::D, Key::X, Key::Z, Key::B, Key::A, Key::C, Key::F, Key::H, Key::J, Key::K, Key::L, Key::Semicolon, Key::U, Key::P,
    Key::Backspace, Key::Escape, Key::Space, Key::Enter, Key::Digit(1), Key::Digit(3)];

fn check(app: &App, what: &str) {
    let s = &app.song;
    assert!(s.marks.len() <= s.seq.len(), "{what}: {} marks for {} slots", s.marks.len(), s.seq.len());
    assert!(s.route_len() < 4096, "{what}: route of {} bars", s.route_len());
    assert!(app.view_slot() < s.seq.len(), "{what}: cursor slot {} of {}", app.view_slot(), s.seq.len());
    let back = Song::from_text(&s.to_text()).expect("text reads back");
    assert!(back.marks == s.marks, "{what}: marks {:?} came back {:?}", s.marks, back.marks);
}

fn run(seed: u64, len: usize, draw: bool) {
    let mut r = Rng(seed.wrapping_mul(0x9E3779B97F4A7C15) ^ 0xD1B54A32D192ED03);
    let mut app = App::new(song(&mut r));
    app.player.hold = seed % 2 == 1;                           // HOLD on in half the runs
    app.set_library(scratch::scratch("fuzz_marks_play"));
    app.go_to(Area::Pattern);
    let mut now = 1.0;
    let mut events = vec![];
    let mut held_pad: Vec<Button> = vec![];
    let mut held_key: Vec<Key> = vec![];
    for i in 0..len {
        let c = r.n(100);
        if c < 4 { app.key_down(Key::H, Mods::default(), false, now); app.key_up(Key::H); }
        else if c < 7 { app.go_to(if r.n(2) == 0 { Area::Sequence } else { Area::Pattern }); }
        else if c < 45 {
            let b = PAD[r.n(PAD.len() as u64) as usize];
            if let Some(p) = held_pad.iter().position(|h| *h == b) { held_pad.remove(p); app.pad_up(b, now); }
            else if r.n(3) == 0 { held_pad.push(b); app.pad_down(b, now); }
            else { app.pad_down(b, now); app.pad_up(b, now + 0.02); }
        } else if c < 90 {
            let k = KEYS[r.n(KEYS.len() as u64) as usize];
            if let Some(p) = held_key.iter().position(|h| *h == k) { held_key.remove(p); app.key_up(k); }
            else if r.n(4) == 0 { held_key.push(k); app.key_down(k, Mods::default(), false, now); }
            else { app.key_down(k, Mods::default(), false, now); app.key_up(k); }
        } else if c < 95 {
            now += 0.3 + r.n(30) as f64 * 0.1;                  // let it play a while
        } else {
            // the screen's settings: layouts, bars stacked, the seam, names, the transpose
            match r.n(8) {
                0 => app.layout = [Layout::Columns, Layout::Bars, Layout::Overview, Layout::Drums][r.n(4) as usize],
                1 => app.song.bars_shown = 1 + r.n(4) as u32,
                2 => app.seam = !app.seam,
                3 => { app.names = !app.names; app.signs = app.names != app.score; }
                4 => app.song.transpose = r.n(49) as i32 - 24,
                5 | 6 => app.ring = r.n(7) as usize,              // play mode's STOP
                _ => app.paper = !app.paper,
            }
        }
        now += 0.05;
        app.pad_tick(now);                                     // (held: the D-pad repeats, Y goes on back)
        app.update(now);
        events.extend(app.player.drain(now + 0.05));
        check(&app, &format!("seed {seed} step {i}"));
        if draw { let mut cv = Canvas::new(view::W, view::H, 1.0); view::draw(&mut cv, &app, now); }
    }
    // let everything go, leave play mode, stop
    for b in held_pad.drain(..) { app.pad_up(b, now); }
    for k in held_key.drain(..) { app.key_up(k); }
    if app.perform { app.key_down(Key::H, Mods::default(), false, now); app.key_up(Key::H); }
    if app.player.playing { app.key_down(Key::Space, Mods::default(), false, now); app.key_up(Key::Space); }
    if !app.player.latched.is_empty() { app.key_down(Key::Space, Mods::default(), false, now); app.key_up(Key::Space); }
    now += 5.0;
    app.update(now);
    events.extend(app.player.drain(now + 5.0));
    assert!(app.player.latched.is_empty(), "seed {seed}: still latched {:?}", app.player.latched.iter().map(|l| l.pitch).collect::<Vec<_>>());
    let mut on: HashMap<(u8, u8), i32> = HashMap::new();
    for e in &events {
        let (st, k) = (e.msg[0] & 0xF0, (e.msg[0] & 0x0F, e.msg[1]));
        if st == 0x90 && e.msg[2] > 0 { *on.entry(k).or_default() += 1; }
        else if st == 0x80 || st == 0x90 { let v = on.entry(k).or_default(); if *v > 0 { *v -= 1; } }
    }
    if std::env::var("STATS").is_ok() {
        let ons = events.iter().filter(|e| e.msg[0] & 0xF0 == 0x90 && e.msg[2] > 0).count();
        println!("seed {seed}: {} slots, marks {}, route {}, {ons} note-ons, {} undo steps", app.song.seq.len(), app.song.has_marks(), app.song.route_len(), app.history_ids().0.len());
    }
    let stuck: Vec<_> = on.iter().filter(|(_, v)| **v > 0).map(|(k, _)| *k).collect();
    assert!(stuck.is_empty(), "seed {seed}: notes left on {stuck:?}");
}

#[test]
fn fuzz_marks_and_play_mode() {
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(40);
    let len: usize = std::env::var("LEN").ok().and_then(|v| v.parse().ok()).unwrap_or(300);
    let mut fails = vec![];
    for seed in 0..seeds {
        if let Err(e) = catch_unwind(AssertUnwindSafe(|| run(seed, len, false))) {
            fails.push(e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default());
        }
    }
    assert!(fails.is_empty(), "{} of {seeds} failed:\n{}", fails.len(), fails.join("\n"));
}

/// The same, every key drawn (debug builds: the view's overflow asserts too).
#[test]
fn fuzz_marks_and_play_mode_drawn() {
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(4);
    let len: usize = std::env::var("LEN").ok().and_then(|v| v.parse().ok()).unwrap_or(150);
    let mut fails = vec![];
    for seed in 1000..1000 + seeds {
        if let Err(e) = catch_unwind(AssertUnwindSafe(|| run(seed, len, true))) {
            fails.push(e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default());
        }
    }
    assert!(fails.is_empty(), "{} of {seeds} failed:\n{}", fails.len(), fails.join("\n"));
}

/// Note-ons in a standard MIDI file (type 0, every event with its own status byte, as `export_midi` writes them).
fn smf_ons(b: &[u8]) -> usize {
    let mut i = b.windows(4).position(|w| w == b"MTrk").expect("a track") + 8;
    let vlq = |i: &mut usize| { let mut v = 0u32; loop { let x = b[*i]; *i += 1; v = (v << 7) | (x & 0x7f) as u32; if x & 0x80 == 0 { return v; } } };
    let mut ons = 0;
    while i < b.len() {
        vlq(&mut i);
        let st = b[i]; i += 1;
        assert!(st >= 0x80, "running status at {i}");
        match st {
            0xFF => { i += 1; let n = vlq(&mut i) as usize; i += n; }
            0xF0 | 0xF7 => { let n = vlq(&mut i) as usize; i += n; }
            _ => { let n = if matches!(st & 0xF0, 0xC0 | 0xD0) { 1 } else { 2 }; if st & 0xF0 == 0x90 && b[i + 1] > 0 { ons += 1; } i += n; }
        }
    }
    ons
}

/// The export plays the song's route once: as many note-ons as the notes of the slots it plays, in that order.
#[test]
fn export_follows_the_marks() {
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|v| v.parse().ok()).unwrap_or(60);
    for seed in 0..seeds {
        let mut r = Rng(seed ^ 0x5DEECE66D);
        let s = song(&mut r);
        let want: usize = s.route().iter().map(|k| s.patterns[s.seq[*k]].iter().map(|v| v.notes.iter().filter(|n| n.1.midi >= 0).count()).sum::<usize>()).sum();
        let got = smf_ons(&noteline_core::library::export_midi(&s));
        assert_eq!(got, want, "seed {seed}: route {:?} (marks {:?})", s.route(), s.marks);
    }
}
