use noteline_core::model::*;
use noteline_core::player::{Player, PlayMode};
use noteline_core::MidiEvent;

fn rows() -> String { (0..16).map(|i| i.to_string()).collect::<Vec<_>>().join(" ") }
/// one note column, `pats` patterns each with the given note lines, seq as given
fn song(seq: &str, pats: &[&str]) -> Song {
    let mut s = format!("tracker 1\nbpm 120\nloop -\nseq {seq}\ntrack 0 0 0\n");
    for p in pats { s += &format!("pattern\nvoice\nrows {}\n{}\n", rows(), p); }
    Song::from_text(&s).unwrap()
}
fn run(p: &mut Player, s: &Song, from: f64, secs: f64) -> Vec<MidiEvent> {
    let mut out = vec![]; let mut now = from;
    while now < from + secs { now += 0.001; p.schedule(s, now); out.extend(p.drain(now)); }
    out
}

#[test]
fn negative_nudge_on_row_0_never_plays() {
    let s = song("0", &["note 0 60 80 6.25 -0.2\nnote 8 62 80 6.25 0"]);
    let mut p = Player::default();
    p.start(&s, 0, 0, PlayMode::LoopBar, 0, 0.0);
    let ev = run(&mut p, &s, 0.0, 4.5);          // > 2 passes of the bar
    let c = ev.iter().filter(|e| e.is_on() && e.msg[1] == 60).count();
    let d = ev.iter().filter(|e| e.is_on() && e.msg[1] == 62).count();
    assert!(c >= 2, "row-0 note nudged -0.2 played {c} times, D played {d}");
}

#[test]
fn end_lock_cut_note_cuts_its_own_repeat() {
    let s = song("0", &["note 0 60 80 100 0"]);
    let mut p = Player::default();
    p.lock_end = Some((0, key(8.0)));
    p.start(&s, 0, 0, PlayMode::Locks, 0, 0.0);
    let ev = run(&mut p, &s, 0.0, 3.0);
    let sd = s.step_dur();
    let t0 = 0.05;
    let mut log: Vec<(f64, bool)> = ev.iter().filter(|e| e.is_note()).map(|e| (((e.t - t0) / sd * 100.0).round() / 100.0, e.is_on())).collect();
    log.truncate(4);
    assert_eq!(log, vec![(0.0, true), (8.0, false), (8.0, true), (16.0, false)], "note events in 16ths: {log:?}");
}

#[test]
fn retrigger_hits_overlap_same_pitch() {
    let s = song("0", &["note 0 60 80 6.25 0 R 16"]);
    let mut p = Player::default();
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let ev = run(&mut p, &s, 0.0, 0.5);
    let mut depth = 0i32; let mut max = 0;
    for e in ev.iter().filter(|e| e.is_note() && e.msg[1] == 60) { depth += if e.is_on() { 1 } else { -1 }; max = max.max(depth); }
    assert!(max <= 1, "R16 on a 16th: up to {max} note-ons of the same pitch overlap");
}

#[test]
fn start_at_jump_keeps_old_bar_pending() {
    let s = song("0 1", &["note 0 60 80 6.25 0\nnote 8 60 80 6.25 0\nnote 12 60 80 6.25 0", "note 0 70 80 6.25 0\nnote 8 70 80 6.25 0"]);
    let mut p = Player::default();
    p.start_at(&s, 0, 0.0, 0.0);
    let _ = run(&mut p, &s, 0.0, 0.5);
    p.start_at(&s, 1, 0.0, 0.5);                   // host jumps to bar 2 (slot 1)
    let mut ev = run(&mut p, &s, 0.5, 1.0);
    ev.retain(|e| e.t > 0.5);
    let stray: Vec<_> = ev.iter().filter(|e| e.is_on() && e.msg[1] == 60).collect();
    assert!(stray.is_empty(), "after the jump to slot 1, slot 0's notes still sound: {stray:?}");
}

#[test]
fn host_tempo_change_mid_bar_drifts_for_good() {
    let mut s = song("0 1", &["note 0 60 80 6.25 0", "note 0 70 80 6.25 0"]);
    let mut p = Player::default();
    p.start_at(&s, 0, 0.0, 0.0);
    let _ = run(&mut p, &s, 0.0, 1.0);
    s.bpm = 60.0;
    let ev = run(&mut p, &s, 1.0, 3.0);
    let t = ev.iter().find(|e| e.is_on() && e.msg[1] == 70).unwrap().t;
    assert!((t - 3.0).abs() < 0.01, "bar 2 starts at {t} s, the host's bar 2 at 3 s");
}

#[test]
fn locks_do_not_follow_sequence_edits() {
    use noteline_core::app::Focus;
    use noteline_core::{App, Key, Mods};
    let mut a = App::new(Song::demo());
    a.song.seq = vec![0, 1, 0, 1];
    a.focus = Focus::Sequence; a.seq_cur = 1;
    a.act_down(Key::I, Mods::default(), false, 1.0); a.act_up(Key::I);
    assert_eq!(a.player.lock_start.map(|l| l.0), Some(1));
    a.seq_cur = 0;
    a.act_down(Key::Backspace, Mods::default(), false, 1.0); a.act_up(Key::Backspace);
    assert_eq!(a.song.seq.len(), 3);
    assert_eq!(a.player.lock_start.map(|l| l.0), Some(0), "the lock should stay on its bar (now slot 0)");
}

/// Two notes on the same key (one running over the next, e.g. Alt+C): the second strikes the key
/// again (note-off then note-on) and the key sounds until the later one ends; the first one's
/// note-off doesn't cut the second short.
#[test]
fn overlapping_notes_on_one_key_restrike_and_last_to_the_end() {
    let s = song("0", &["note 0 60 80 50 0\nnote 4 60 80 12.5 0"]);   // 0–8 and 4–6 (16ths)
    let mut p = Player::default();
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let ev = run(&mut p, &s, 0.0, 1.5);
    let (sd, t0) = (s.step_dur(), 0.05);
    let log: Vec<(f64, bool)> = ev.iter().filter(|e| e.is_note() && e.msg[1] == 60).map(|e| (((e.t - t0) / sd * 100.0).round() / 100.0, e.is_on())).collect();
    assert_eq!(log[..4], [(0.0, true), (4.0, false), (4.0, true), (8.0, false)], "{log:?}");
    // the same with legato repeats: a note that ends exactly where the same pitch starts again
    let s = song("0", &["note 0 60 80 25 0\nnote 4 60 80 25 0\nnote 8 60 80 25 0"]);
    let mut p = Player::default();
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let ev = run(&mut p, &s, 0.0, 1.5);
    let mut on = 0i32;
    for e in ev.iter().filter(|e| e.is_note()) { if e.is_on() { assert_eq!(on, 0, "struck while on"); on += 1; } else { on = (on - 1).max(0); } }
    assert_eq!(ev.iter().filter(|e| e.is_on()).count(), 3);
}

/// ENTER, then Space a millisecond later: the note-off still comes after the note-on.
#[test]
fn enter_then_space_at_once_leaves_nothing_on() {
    let s = song("0", &["note 0 60 80 25 0"]);
    let mut p = Player::default();
    let n = s.patterns[0][0].notes.values().next().unwrap().clone();
    p.latch(&s, 0, &n, 0, None, 1.0);
    assert!(p.release_latched(1.0005));
    let ev = run(&mut p, &s, 1.0005, 0.1);
    assert_eq!(ev.iter().filter(|e| e.is_note()).map(|e| e.is_on()).collect::<Vec<_>>(), [true, false]);
    assert!(p.sent_notes().is_empty());
}

/// Pitch-bend value of a message (0..16383, centre 8192), if it is one.
fn bend_of(e: &MidiEvent) -> Option<u16> { (e.msg[0] & 0xF0 == 0xE0).then(|| e.msg[1] as u16 | (e.msg[2] as u16) << 7) }

#[test]
fn bend_and_glide_fx_send_pitch_bend_and_come_back_to_the_centre() {
    // a note bending up 2 semitones (B 2) on beat 1, one gliding in from 3 below (G -3) on beat 3; notes a beat long
    let s = song("0", &["note 0 60 80 25 0 B 2\nnote 8 62 80 25 0 G -3"]);
    let mut p = Player::default();
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let ev = run(&mut p, &s, 0.0, 1.9);
    // the bend range (RPN 0 = 12 semitones) once, before the first bend
    let rpn: Vec<(u8, u8)> = ev.iter().filter(|e| e.msg[0] == 0xB0).map(|e| (e.msg[1], e.msg[2])).collect();
    assert_eq!(rpn, vec![(101, 0), (100, 0), (6, 12), (38, 0), (101, 127), (100, 127)]);
    let first_bend = ev.iter().position(|e| bend_of(e).is_some()).unwrap();
    assert!(ev.iter().position(|e| e.msg == [0xB0, 6, 12]).unwrap() < first_bend);
    let on = |pitch: u8| ev.iter().find(|e| e.is_on() && e.msg[1] == pitch).unwrap().t;
    let off = |pitch: u8| ev.iter().find(|e| e.is_note() && !e.is_on() && e.msg[1] == pitch).unwrap().t;
    let bends_in = |a: f64, b: f64| ev.iter().filter(|e| e.t >= a - 1e-9 && e.t <= b + 1e-9).filter_map(bend_of).collect::<Vec<_>>();
    let up = 8192 + (2.0 / 12.0 * 8191.0f64).round() as u16;
    // the bend: from the centre up to +2, held, back to the centre at the note's end
    let b = bends_in(on(60), off(60));
    assert_eq!(b.first(), Some(&8192));
    assert!(b.contains(&up) && b.iter().all(|v| (8192..=up).contains(v)), "{b:?}");
    assert_eq!(b.last(), Some(&8192), "back to the centre at its end");
    // the glide: -3 at the note-on (sent before it), up to the centre
    let down = 8192 - (3.0 / 12.0 * 8191.0f64).round() as u16;
    let i_on = ev.iter().position(|e| e.is_on() && e.msg[1] == 62).unwrap();
    assert_eq!(ev[..i_on].iter().rev().find_map(bend_of), Some(down), "starts 3 below, before its note-on");
    let g = bends_in(on(62), off(62));
    assert!(g.windows(2).all(|w| w[1] >= w[0]) && g.last() == Some(&8192), "{g:?}");
    // stopping mid-bend sets the channel back
    let mut p = Player::default();
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let mut ev = run(&mut p, &s, 0.0, 0.2);
    p.stop(0.2);
    ev.extend(p.drain(0.3));
    assert_eq!(ev.iter().rev().find_map(bend_of), Some(8192));
    // the text keeps the fx
    assert_eq!(Song::from_text(&s.to_text()).unwrap(), s);
}

#[test]
fn articulations_go_only_to_built_in_sounds() {
    let text = format!("tracker 1\nbpm 120\nloop -\nseq 0\ntrack 0 0 0 sound guitar\ntrack 0 0 1\npattern\nvoice\nrows {r}\nnote 0 40 80 6 0 P 50\nnote 4 40 80 6 0 D 1\nnote 8 40 80 6 0 X 9\nvoice\nrows {r}\nnote 0 60 80 6 0 P 50\n", r = rows());
    let s = Song::from_text(&text).unwrap();
    let arts = |p: &mut Player| -> Vec<[u8; 3]> {
        p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
        run(p, &s, 0.0, 1.9).iter().filter(|e| e.msg[0] & 0xF0 == 0xB0 || e.is_on()).map(|e| e.msg).collect()
    };
    let mut p = Player::default();
    p.built_in_sounds = true;
    let got = arts(&mut p);
    // channel 0 (guitar): mute 50 % then the note, dead then the note, a pinch (ARTS 9: CC 22 = 10) then the note;
    // channel 1 (MIDI): just its note
    assert_eq!(got, vec![[0xB0, 20, 63], [0xB0, 21, 0], [0xB0, 22, 0], [0x90, 40, 102], [0x91, 60, 102],
        [0xB0, 20, 0], [0xB0, 21, 127], [0xB0, 22, 0], [0x90, 40, 102], [0xB0, 20, 0], [0xB0, 21, 0], [0xB0, 22, 10], [0x90, 40, 102]]);
    assert_eq!(noteline_core::sound::ARTS[9].1, "pinch");
    // a MIDI-only build sends none
    let mut p = Player::default();
    assert!(arts(&mut p).iter().all(|m| m[0] & 0xF0 == 0x90));
}

#[test]
fn a_roll_hits_every_32nd_for_the_whole_note_and_swells() {
    // a beat-long snare (25 % of the bar) with RL2: 8 hits, a 32nd apart, getting louder
    let s = song("0", &["note 0 38 100 25 0 O 2"]);
    let mut p = Player::default();
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let ons: Vec<MidiEvent> = run(&mut p, &s, 0.0, 1.0).into_iter().filter(|e| e.is_on()).collect();
    assert_eq!(ons.len(), 8);
    let gap = s.step_dur() / 2.0;
    assert!(ons.windows(2).all(|w| ((w[1].t - w[0].t) - gap).abs() < 1e-6));
    assert!(ons.windows(2).all(|w| w[1].msg[2] >= w[0].msg[2]) && ons[0].msg[2] < ons[7].msg[2], "swells: {:?}", ons.iter().map(|e| e.msg[2]).collect::<Vec<_>>());
    assert_eq!(Song::from_text(&s.to_text()).unwrap(), s);
}

#[test]
fn enter_plays_a_notes_fx_like_playback() {
    let song = Song::metal_demo();                          // column 4: guitar, a built-in sound
    let gtr = song.tracks.iter().position(|t| t.sound == 2).unwrap();
    let ch = song.tracks[gtr].ch;
    let mut p = Player::default();
    p.built_in_sounds = true;
    let base = Note { midi: 40, vel: 100, len: len_of_pct(25.0), off: key(0.0), fx: vec![] };
    // a dead note: CC 21 on before the note-on
    let dead = Note { fx: vec![Fx { kind: FxKind::Ded, val: 1 }], ..base.clone() };
    p.latch(&song, gtr, &dead, 4, None, 0.0);
    let ev = p.drain(0.1);
    let cc = ev.iter().position(|e| e.msg == [0xB0 | ch, 21, 127]).expect("dead note CC");
    let on = ev.iter().position(|e| e.msg[0] == 0x90 | ch).unwrap();
    assert!(cc < on);
    // a bend: pitch bends while it is held, back to the centre on Space
    let bent = Note { fx: vec![Fx { kind: FxKind::Bnd, val: 2 }], ..base.clone() };
    p.latch(&song, gtr, &bent, 4, None, 1.0);
    let ev = p.drain(2.0);
    let up = ev.iter().rfind(|e| e.msg[0] == 0xE0 | ch).unwrap();
    assert!(up.msg[2] > 64, "held bent up");
    assert!(p.release_latched(2.0));
    let ev = p.drain(2.1);
    assert!(ev.iter().any(|e| e.msg == [0xE0 | ch, 0, 64]), "Space: back to the centre");
    // a retrigger: its hits over the note's length, the last one held until Space
    let ret = Note { fx: vec![Fx { kind: FxKind::Ret, val: 3 }], ..base };
    p.latch(&song, gtr, &ret, 4, None, 3.0);
    let ev = p.drain(5.0);
    assert_eq!(ev.iter().filter(|e| e.msg[0] == 0x90 | ch && e.msg[2] > 0).count(), 3);
    assert_eq!(ev.iter().filter(|e| e.msg[0] == 0x80 | ch).count(), 2, "the last hit still sounds");
}

/// A shell drains a little ahead (an audio block, MIDI handed to CoreMIDI early): Stop right then must not
/// send a note's off before its on (the note would hang), and Space starts as far ahead as the shell asks.
#[test]
fn stop_after_draining_ahead_never_leaves_a_note_on() {
    let s = song("0", &["note 0 60 80 6.25 0\nnote 4 62 80 6.25 0"]);
    let mut p = Player::default();
    p.lead = 0.03;
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let mut ev = p.drain(0.02);
    assert!(ev.is_empty(), "the first note waits for the lead: {ev:?}");
    let mut p = Player::default();
    p.lead = 0.2;
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 1.0);
    p.schedule(&s, 1.1);
    ev = p.drain(1.21);                                   // handed out 10 ms past the first note
    assert!(ev.iter().any(|e| e.is_on() && (e.t - 1.2).abs() < 1e-9), "first note at now + lead: {ev:?}");
    p.stop(1.19);                                         // Stop just before it is due
    ev.extend(p.drain(2.0));
    let on = ev.iter().find(|e| e.is_on()).unwrap().t;
    let off = ev.iter().find(|e| e.is_note() && !e.is_on()).expect("a note-off").t;
    assert!(off >= on, "note-off at {off} before its note-on at {on}");
}
