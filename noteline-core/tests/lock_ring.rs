//! The end lock: nothing struck before it sounds past it, from whichever bar it came (2026-12-28).
use noteline_core::model::*;
use noteline_core::player::{PlayMode, Player};

/// `n` empty bars at 150 bpm (a 16th = 0.1 s), one pattern each.
fn bars(n: usize) -> Song {
    let mut s = Song::from_text(&Song::demo().to_text()).unwrap();
    s.tracks.truncate(1);
    s.tracks[0] = Track { ch: 0, root: 0, scale: s.tracks[0].scale, ..s.tracks[0].clone() };
    (s.beats_per_bar, s.ticks, s.loop_range, s.bpm) = (4, 4, None, 150.0);
    let one = s.empty_pattern();
    s.patterns = vec![one; n];
    s.seq = (0..n).collect();
    s
}
fn locked(a: (usize, Tk), b: (usize, Tk)) -> Player {
    let mut p = Player::new();
    (p.lock_start, p.lock_end) = (Some(a), Some(b));
    p
}
/// What goes out in the first `secs`, in small blocks: (time in ms from the start, status, data 1, data 2).
fn run(p: &mut Player, song: &Song, secs: f64) -> Vec<(i64, u8, u8, u8)> {
    p.start(song, 0, 0, PlayMode::Locks, 0, 0.0);
    let (mut out, mut now) = (vec![], 0.0);
    while now < secs { p.schedule(song, now); out.extend(p.drain(now + 0.005)); now += 0.005; }
    let t0 = out.iter().find(|e| e.is_on()).unwrap().t;                  // (a bend's range goes out before the first note)
    out.iter().map(|e| (((e.t - t0) * 1000.0).round() as i64, e.msg[0] & 0xF0, e.msg[1], e.msg[2])).collect()
}
fn notes(v: &[(i64, u8, u8, u8)]) -> Vec<(i64, bool, u8)> { v.iter().filter(|e| e.1 < 0xA0).map(|e| (e.0, e.1 == 0x90 && e.3 > 0, e.2)).collect() }
fn held(s: &mut Song, len: Tk, fx: Vec<Fx>) { s.patterns[0][0].notes.insert(0, Note { len, fx, ..Note::new(0, 4, 4.0, 100) }); }

#[test]
fn a_note_held_from_an_earlier_bar_stops_at_the_end_lock() {
    // three bars long; the locks go round a bar and a half: 2.4 s
    for (end, ms) in [((1, 8 * TK), 2400), ((2, 0), 3200)] {
        let mut s = bars(4);
        held(&mut s, 3 * WHOLE, vec![]);
        let got = notes(&run(&mut locked((0, 0), end), &s, 2.2 * ms as f64 / 1000.0));
        assert_eq!(got[..4], [(0, true, 60), (ms, false, 60), (ms, true, 60), (2 * ms, false, 60)], "{end:?}");
    }
    // from the middle of the loop, on another key than what starts it: off at the jump, silent till it comes again
    let mut s = bars(4);
    s.patterns[0][0].notes.insert(8 * TK, Note { len: 3 * WHOLE, ..Note::new(4, 4, 4.0, 100) });
    let got = notes(&run(&mut locked((0, 0), (1, 8 * TK)), &s, 5.0));
    assert_eq!(got[..3], [(0, true, 64), (1600, false, 64), (2400, true, 64)]);
}

#[test]
fn its_hits_and_bend_stop_there_too() {
    // twelve hits over three bars: the last ones are past the lock
    let mut s = bars(4);
    held(&mut s, 3 * WHOLE, vec![Fx { kind: FxKind::Ret, val: 12 }]);
    let got = notes(&run(&mut locked((0, 0), (1, 8 * TK)), &s, 4.7));
    let ons: Vec<i64> = got.iter().filter(|e| e.1).map(|e| e.0).collect();
    assert_eq!(ons[..8], [0, 400, 800, 1200, 1600, 2000, 2400, 2800], "every hit on its beat, none from the pass before");
    assert_eq!(got.iter().filter(|e| e.1).count(), 12);
    // a bend held over: centred at the jump
    let mut s = bars(4);
    held(&mut s, 3 * WHOLE, vec![Fx { kind: FxKind::Bnd, val: 2 }]);
    let got = run(&mut locked((0, 0), (1, 8 * TK)), &s, 2.6);
    assert!(got.iter().any(|e| e.0 == 2400 && e.1 == 0xE0 && (e.2, e.3) == (0, 64)), "back to the centre: {:?}", got.iter().filter(|e| e.0 > 2000).collect::<Vec<_>>());
}

#[test]
fn hold_goes_on_over_the_jump_and_a_tempo_change_keeps_it() {
    let mut s = bars(4);
    held(&mut s, 3 * WHOLE, vec![]);
    let mut p = locked((0, 0), (1, 8 * TK));
    p.hold = true;
    assert_eq!(notes(&run(&mut p, &s, 7.0)), [(0, true, 60)], "held on, never struck again");
    // twice as fast after 0.8 s (8 of the 24 16ths): the jump comes 0.8 s later, the note with it
    let mut p = locked((0, 0), (1, 8 * TK));
    p.start(&s, 0, 0, PlayMode::Locks, 0, 0.0);
    let (mut out, mut now) = (vec![], 0.0);
    while now < 1.9 { if now >= 0.8 { s.bpm = 300.0; } p.schedule(&s, now); out.extend(p.drain(now + 0.005)); now += 0.005; }
    let at: Vec<(bool, i64)> = out.iter().filter(|e| e.is_note()).map(|e| (e.is_on(), ((e.t - out[0].t) * 100.0).round() as i64)).collect();
    assert_eq!(at.len(), 3, "{at:?}");
    assert!(!at[1].0 && at[2].0 && at[1].1 == at[2].1 && (at[1].1 - 160).abs() <= 6, "{at:?}");
}

#[test]
fn a_pedal_down_at_the_end_lock_comes_up() {
    let mut s = bars(4);
    held(&mut s, TK, vec![]);
    s.add_track(0);
    s.tracks[1].kind = TrackKind::Cc(64);
    s.patterns[0][1].points.insert(4 * TK, Point { val: 127, smooth: 0 });
    s.patterns[2][1].points.insert(0, Point { val: 0, smooth: 0 });
    let got = run(&mut locked((0, 0), (1, 8 * TK)), &s, 5.0);
    let ped: Vec<(i64, u8)> = got.iter().filter(|e| e.1 == 0xB0 && e.2 == 64).map(|e| (e.0, e.3)).collect();
    assert_eq!(ped, [(400, 127), (2400, 0), (2800, 127), (4800, 0)]);
}

/// Random notes (long ones, retriggers, rolls, bends, nudged late), random locks: right after each jump back only what was
/// struck from there on sounds. With a tempo column too (the jumps are then read off a mark struck on the start lock).
#[test]
fn nothing_sounds_over_a_jump_whatever_the_song() {
    let seeds: u64 = std::env::var("SEEDS").ok().and_then(|s| s.parse().ok()).unwrap_or(300);
    for seed in 0..seeds {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1;
        let mut r = |n: i64| { x ^= x << 13; x ^= x >> 7; x ^= x << 17; (x >> 8) as i64 % n };
        let mut s = bars(6);
        s.add_track(0); s.add_track(1); s.add_track(2);
        for (i, t) in s.tracks.iter_mut().enumerate() { t.ch = i as u8; }
        if r(2) == 0 { s.tracks[3].kind = TrackKind::Tempo; }
        let tempo = s.tracks[3].kind == TrackKind::Tempo;
        let start = (r(3) as usize, r(15) * TK);
        let end = loop { let e = (start.0 + r(3) as usize, r(16) * TK); if e > start && !(e.0 == start.0 && e.1 - start.1 < TK) { break e; } };
        for p in &mut s.patterns {
            for v in 0..3 {
                for _ in 0..r(4) {
                    let fx = match r(6) { 0 => vec![Fx { kind: FxKind::Ret, val: 2 + r(14) as i32 }], 1 => vec![Fx { kind: FxKind::Rol, val: 1 + r(4) as i32 }], 2 => vec![Fx { kind: FxKind::Bnd, val: 3 }], _ => vec![] };
                    let off = if r(4) == 0 { r(TK / 2) } else { 0 };
                    p[v].notes.insert(r(16) * TK, Note { len: 1 + r(3 * WHOLE), off, fx, ..Note::new(r(7) as i32, 4, 4.0, 100) });
                }
            }
            if tempo { for _ in 0..r(3) { p[3].points.insert(r(16) * TK, Point { val: 80 + r(200) as i32, smooth: r(101) as i32 }); } }
        }
        // the mark: a short note of its own on the start lock (channel 1, a key nothing else plays)
        s.patterns[start.0][0].notes.insert(start.1, Note { len: TK / 8, ..Note::new(0, 9, 4.0, 100) });
        let mut p = locked(start, end);
        p.start(&s, 0, 0, PlayMode::Locks, 0, 0.0);
        let (mut ev, mut now) = (vec![], 0.0);
        while now < 12.0 { p.schedule(&s, now); ev.extend(p.drain(now + 0.01)); now += 0.01; }
        let mark = ev.iter().find(|e| e.is_on() && e.msg[0] & 15 == 0 && e.msg[1] > 110).expect("the mark").msg[1];
        let mut on: Vec<(u8, u8, f64)> = vec![];
        let mut jumps: Vec<f64> = ev.iter().filter(|e| e.is_on() && e.msg[0] & 15 == 0 && e.msg[1] == mark).map(|e| e.t).collect();
        jumps.remove(0);
        for (i, e) in ev.iter().enumerate() {
            // (a millisecond on: a hit struck right before the jump still lasts its shortest, half of one)
            if let Some(j) = jumps.first().copied().filter(|j| e.t > j + 0.001) {
                jumps.remove(0);
                let late: Vec<_> = on.iter().filter(|k| k.2 < j - 1e-6).collect();
                assert!(late.is_empty(), "seed {seed}: {late:?} still on after the jump at {j} (locks {start:?} {end:?}, event {i})");
            }
            let k = (e.msg[0] & 15, e.msg[1]);
            if e.is_on() { on.retain(|n| (n.0, n.1) != k); on.push((k.0, k.1, e.t)); } else if e.is_note() { on.retain(|n| (n.0, n.1) != k); }
        }
    }
}
