//! Bug hunt 11 (2026-12-15): latency, from a key or a pad button to the sound.
//! - The app busy while a block is due (a folder listed, a song saved or loaded, a frame recorded at the wrong moment):
//!   the block's notes came with the next one, late. They play on time now (`Transport::skip`, `Player::peek_into`).
//! - Space started 50 ms after the key whatever the audio needed: it starts as soon as the shell says it can.
//! - Two stops before the audio took the first one's note-offs (Space three times fast, Space then another song): lost.
//! - A held D-pad repeated at 15 a second instead of 18, each repeat counted from the frame that saw the last.
//!
//! `SEEDS=2000 cargo test --release -p noteline-core --test regress_hunt11` for a long run.
use std::collections::BTreeMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};
use noteline_core::model::*;
use noteline_core::pad::{Button, REPEAT_AFTER, REPEAT_EVERY};
use noteline_core::player::START_LEAD;
use noteline_core::transport::{lock_within, Transport};
use noteline_core::{App, Key, MidiEvent, Mods};

const SR: f64 = 44100.0;
const HALF: f64 = 0.5 / SR;

struct Rng(u64);
impl Rng {
    fn n(&mut self, m: u64) -> u64 { self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (self.0 >> 33) % m }
}

/// The showcase with hits, rolls, bends and glides on its notes.
fn song() -> Song {
    let mut s = Song::showcase();
    let kinds = [(FxKind::Ret, 4), (FxKind::Rol, 2), (FxKind::Bnd, 2), (FxKind::Gls, -3)];
    let mut i = 0;
    for pat in s.patterns.iter_mut() { for v in pat.iter_mut() { for n in v.notes.values_mut() {
        if n.fx.is_empty() && i % 3 == 0 { let (kind, val) = kinds[(i / 3) % kinds.len()]; n.fx.push(Fx { kind, val }); }
        i += 1;
    } } }
    s
}

/// Channel 4 and up out as MIDI, the rest played here.
fn dest(e: &MidiEvent) -> Option<()> { (e.msg[0] & 15 < 3).then_some(()) }

/// `blocks` blocks of `n` frames, those `busy` says played without the app: everything handed out, each event checked to
/// be in its own block (MIDI out: no later than its block, `early` sooner at most).
fn play(busy: impl Fn(usize) -> bool, n: f64, early: f64, blocks: usize) -> Vec<(i64, [u8; 3])> {
    let mut app = App::new(song());
    let mut tr: Transport<()> = Transport::new();
    let (mut t0, mut all) = (1.0, vec![]);
    for i in 0..blocks {
        let t1 = t0 + n / SR;
        if i == 3 { app.toggle_play(t0); }
        if i > 3 && busy(i) { tr.skip(t0, t1, HALF, early, dest); } else { tr.block(&mut app, t0, t1, HALF, None, Some(0.03), early, dest); }
        for (e, _) in &tr.here { assert!(e.t > t0 - 1e-4 && e.t <= t1 - HALF, "block {i}, {t0:.4}..{t1:.4}: {:?} at {}", e.msg, e.t); }
        for e in &tr.out { assert!(e.t > t0 + early.min(0.0) - 1e-4 && e.t <= t1 + early, "block {i}: MIDI out {:?} at {}", e.msg, e.t); }
        all.extend(tr.here.iter().map(|(e, _)| e).chain(&tr.out).map(|e| ((e.t * 1e6).round() as i64, e.msg)));
        t0 = t1;
    }
    all.sort();
    all
}

#[test]
fn a_busy_app_never_makes_playback_late() {
    for (n, early) in [(512.0, 0.0), (128.0, 0.0), (512.0, 0.01), (2048.0, 0.0)] {
        let blocks = (12.0 * SR / n) as usize;
        let free = play(|_| false, n, early, blocks);
        assert!(free.iter().filter(|(_, m)| m[0] & 0xF0 == 0x90).count() > 100);
        // one block in three, and as long in a row as is known beforehand
        let row = ((0.09 * SR / n) as usize).max(1);
        assert!(play(|i| i % 3 == 0, n, early, blocks) == free, "one in three, {n} frames, {early} early");
        assert!(play(|i| i % (row + 4) >= 4, n, early, blocks) == free, "{row} in a row, {n} frames, {early} early");
    }
}

/// Space, a cue, another tempo, another song, ENTER notes… while blocks go by without the app: no key left on, none
/// struck while on.
fn busy_run(seed: u64) -> Result<(), String> {
    let mut r = Rng(seed.wrapping_mul(7919) + 5);
    let mut app = App::new(song());
    app.player.hold = seed % 2 == 1;
    app.player.cue.set_on(seed % 4 == 2);
    let mut tr: Transport<()> = Transport::new();
    let n = [128.0, 512.0, 1024.0][r.n(3) as usize];
    let early = [0.0, 0.01][r.n(2) as usize];
    let (mut t0, mut busy) = (1.0, 0);
    let mut on: BTreeMap<(u8, u8), bool> = BTreeMap::new();
    let mut bend = [64u8; 16];
    for i in 0..900 {
        let t1 = t0 + n / SR;
        if i > 700 || std::env::var_os("FREE").is_some() { busy = 0; } else if busy == 0 && r.n(6) == 0 { busy = 1 + r.n(12); }
        if (700..710).contains(&i) && (app.player.playing || !app.player.latch_ids().is_empty()) { app.toggle_play(t0); }
        if i < 700 && r.n(9) == 0 {
            let key = |app: &mut App, k: Key| { app.key_down(k, Mods::default(), false, t0 - 0.02); app.key_up(k); };
            match r.n(9) {
                0..=2 => key(&mut app, Key::Space),
                3 => app.song.bpm = 70.0 + r.n(150) as f64,
                4 => app.player.cue.fire(),
                5 => key(&mut app, Key::G),
                6 => key(&mut app, Key::Down),
                7 => key(&mut app, Key::Digit(1 + r.n(7) as u8)),
                _ => app.load_song(if r.n(2) == 0 { song() } else { Song::metal_demo() }, t0 - 0.02),
            }
        }
        if busy > 0 { busy -= 1; tr.skip(t0, t1, HALF, early, dest); } else { tr.block(&mut app, t0, t1, HALF, None, Some(0.03), early, dest); }
        for (here, e) in tr.here.iter().map(|(e, _)| (true, e)).chain(tr.out.iter().map(|e| (false, e))) {
            let k = (e.msg[0] & 15, e.msg[1]);
            if e.msg[0] & 0xF0 == 0xE0 { bend[k.0 as usize] = e.msg[2]; }
            if !e.is_note() { continue; }
            if e.is_on() && on.insert(k, true) == Some(true) { return Err(format!("seed {seed} block {i}: {k:?} struck while on (here {here}, t {:.4})", e.t)); }
            if !e.is_on() { on.insert(k, false); }
        }
        t0 = t1;
    }
    let left: Vec<_> = on.iter().filter(|(_, v)| **v).map(|(k, _)| *k).collect();
    if !left.is_empty() { return Err(format!("seed {seed}: left on {left:?}")); }
    if bend != [64; 16] { return Err(format!("seed {seed}: left bent {bend:?}")); }
    Ok(())
}

#[test]
fn nothing_hangs_when_things_change_while_the_app_is_busy() {
    let seeds = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(60);
    let bad: Vec<String> = (0..seeds).filter_map(|s| busy_run(s).err()).collect();
    assert!(bad.is_empty(), "{} of {seeds}:\n{}", bad.len(), bad[..bad.len().min(8)].join("\n"));
}

#[test]
fn space_starts_as_soon_as_the_audio_can() {
    let first = |lead: f64| {
        let mut app = App::new(Song::metal_demo());
        app.player.lead = lead;
        app.toggle_play(1.0);
        app.player.drain(2.0).iter().find(|e| e.is_on()).unwrap().t - 1.0
    };
    assert!((first(0.012) - 0.012).abs() < 1e-9, "a small buffer: {}", first(0.012));
    assert!((first(0.08) - 0.08).abs() < 1e-9);
    assert!((first(0.0) - START_LEAD).abs() < 1e-9, "a shell that says nothing");
}

/// Space to stop, to start and to stop again before the audio took anything: the first stop's note-offs still go.
#[test]
fn two_stops_in_one_block_leave_nothing_on() {
    let mut app = App::new(Song::metal_demo());
    app.player.lead = 0.03;
    app.toggle_play(1.0);
    app.update(1.0);
    let on: Vec<_> = app.player.drain(1.1).iter().filter(|e| e.is_on()).map(|e| (e.msg[0] & 15, e.msg[1])).collect();
    assert!(!on.is_empty());
    for i in 0..3 { app.toggle_play(1.08 + i as f64 * 0.002); }
    let off: Vec<_> = app.player.drain(2.0).iter().filter(|e| e.is_note() && !e.is_on()).map(|e| (e.msg[0] & 15, e.msg[1])).collect();
    for k in on { assert!(off.contains(&k), "{k:?} left on"); }
}

#[test]
fn a_held_dpad_repeats_at_its_own_rate() {
    let mut app = App::new(Song::demo());
    app.pad_down(Button::Down, 1.0);
    // the frames of 3 s at 60 a second
    let n = (1..=180).filter(|i| app.pad_tick(1.0 + *i as f64 / 60.0)).count() as f64;
    let want = (3.0 - REPEAT_AFTER) / REPEAT_EVERY;
    assert!((n - want).abs() <= 1.5, "{n} repeats, {want:.1} wanted");
    // held up for a second (a song loading): it goes on, no burst
    assert!(app.pad_tick(5.0));
    assert!(!app.pad_tick(5.02));
}

#[test]
fn a_lock_held_for_an_instant_is_waited_for() {
    let m = &Mutex::new(0);
    std::thread::scope(|s| {
        let g = m.lock().unwrap();
        let (tx, rx) = std::sync::mpsc::channel();
        let h = s.spawn(move || { tx.send(()).unwrap(); lock_within(m, Duration::from_secs(5)).is_some() });
        rx.recv().unwrap();
        std::thread::sleep(Duration::from_millis(2));
        drop(g);
        assert!(h.join().unwrap());
        let _g = m.lock().unwrap();
        let t = Instant::now();
        assert!(s.spawn(|| lock_within(m, Duration::from_millis(3)).is_none()).join().unwrap(), "no longer than asked");
        assert!(t.elapsed() >= Duration::from_millis(3));
    });
}
