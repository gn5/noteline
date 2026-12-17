//! Bug hunt 4 (2026-11-22): MIDI out timing and the player's hand-off.
use noteline_core::model::*;
use noteline_core::player::{Player, PlayMode};
use noteline_core::MidiEvent;

/// Two note columns, both on MIDI channel 0 (e.g. two piano voices of one instrument); one pattern.
fn two_cols_one_channel(notes0: &str, notes1: &str) -> Song {
    let s = format!("tracker 1\nbpm 120\nmeter 4 4\nloop -\nseq 0\ntrack 0 0 0\ntrack 0 0 0\npattern\nvoice\nrows 0 4 8 12\n{notes0}\nvoice\nrows 0 4 8 12\n{notes1}\n");
    Song::from_text(&s).unwrap()
}

fn drain_all(p: &mut Player, s: &Song, from: f64, secs: f64) -> Vec<MidiEvent> {
    let mut out = vec![]; let mut now = from;
    while now < from + secs { now += 0.001; p.schedule(s, now); out.extend(p.drain(now)); }
    out
}

fn last_bend(ev: &[MidiEvent], ch: u8) -> Option<u16> {
    ev.iter().rfind(|e| e.msg[0] == 0xE0 | ch).map(|e| e.msg[1] as u16 | (e.msg[2] as u16) << 7)
}

/// ENTER (listen: chord) latches a note in each of two columns that share a channel; the second has a bend.
/// Space releases both: the first release pushes the centre and clears the channel's `bent` bit, the second
/// release's `pending.retain` then deletes that very centre (an untagged bend on the channel after now), and
/// `unbend` sees no bit set. The channel stays bent after Space.
#[test]
fn space_after_chord_enter_leaves_a_shared_channel_bent() {
    let s = two_cols_one_channel("note 0 60 80 25 0", "note 0 64 80 25 0 B 5");
    let mut p = Player::default();
    let plain = Note { midi: 60, vel: 80, len: len_of_pct(25.0), off: key(0.0), fx: vec![] };
    let bent = Note { midi: 64, vel: 80, len: len_of_pct(25.0), off: key(0.0), fx: vec![] }.with_fx(&[(FxKind::Bnd, 5)]);
    p.latch(&s, 0, &plain, 0, None, 1.0);
    p.latch(&s, 1, &bent, 0, None, 1.0);
    let mut ev = drain_all(&mut p, &s, 1.0, 1.0);              // the bend ramps up to +5 and holds
    assert!(p.release_latched(2.0));
    ev.extend(drain_all(&mut p, &s, 2.0, 1.0));
    assert!(!ev.iter().any(|e| e.is_on() && e.t > 2.0));
    assert_eq!(last_bend(&ev, 0), Some(8192), "channel 0 left bent after Space released the ENTER chord");
}

/// ENTER on a note with retrigger (Ret 4, a whole bar = 2 s): hits at +0, +0.5, +1.0, +1.5 s, the last held.
/// Space right after: `release` only puts the held hit's note-off after its own (future) note-on; the earlier hits'
/// note-ons stay queued, so the note keeps retriggering for 1.5 s after Space.
#[test]
fn space_does_not_stop_an_enter_retrigger() {
    let s = two_cols_one_channel("note 0 60 80 100 0 R 4", "");
    let mut p = Player::default();
    let n = Note { midi: 60, vel: 80, len: len_of_pct(100.0), off: key(0.0), fx: vec![] }.with_fx(&[(FxKind::Ret, 4)]);
    p.latch(&s, 0, &n, 0, None, 1.0);
    let mut ev = drain_all(&mut p, &s, 1.0, 0.05);
    assert!(p.release_latched(1.05));
    ev.extend(drain_all(&mut p, &s, 1.05, 3.0));
    let late: Vec<f64> = ev.iter().filter(|e| e.is_on() && e.t > 1.06).map(|e| e.t).collect();
    assert!(late.is_empty(), "note-ons after Space released the ENTER note: {late:?}");
}

/// Space stops playback while a bent note is still queued: `stop` keeps every pending bend-to-centre (meant for a
/// released ENTER note's), including the note's own centre at its future end. Space again at once: the new run's
/// glide (G −12, a ramp from −12 to 0 over 0.12 s) gets that stale centre in the middle of its ramp.
#[test]
fn stop_keeps_a_queued_notes_centre_bend_into_the_next_run() {
    // 120 bpm: a 16th = 0.125 s. Row 0: bend over one 16th (ends 0.05 + 0.125 = 0.175); after restart a glide-in.
    let first = two_cols_one_channel("note 0 60 80 6.25 0 B 7", "");
    let second = two_cols_one_channel("note 0 60 80 12.5 0 G -12", "");
    let mut p = Player::default();
    p.start(&first, 0, 0, PlayMode::BarStart, 0, 0.0);
    let mut ev = drain_all(&mut p, &first, 0.0, 0.06);
    p.stop(0.06);
    ev.extend(drain_all(&mut p, &first, 0.06, 0.01));
    p.start(&second, 0, 0, PlayMode::BarStart, 0, 0.07);      // its note at 0.12, glide until 0.24
    let mut ev2 = drain_all(&mut p, &second, 0.07, 0.3);
    ev2.retain(|e| e.msg[0] == 0xE0 && e.t > 0.121 && e.t < 0.239);
    // inside the glide the bend only rises towards the centre: a centre (8192) before the ramp's end is a jump
    let vals: Vec<(f64, u16)> = ev2.iter().map(|e| (e.t, e.msg[1] as u16 | (e.msg[2] as u16) << 7)).collect();
    let jumps: Vec<_> = vals.windows(2).filter(|w| w[1].1 < w[0].1).collect();
    assert!(jumps.is_empty(), "the glide jumps back down after a stale centre from the stopped run: {vals:?}");
    let _ = ev;
}

/// ENTER on a bent note, then ENTER on a plain one in the same column: the second one owns the bend back to the
/// centre. A stop right then dropped that centre with the rest of what ENTER notes had queued: the channel stayed bent (while playback bent it too, the release
/// leaves its centre to playback).
#[test]
fn a_stop_keeps_the_centre_a_later_enter_note_queued() {
    let s = two_cols_one_channel("", "note 0 64 80 100 0 B 2");
    let mut p = Player::default();
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.9);
    drain_all(&mut p, &s, 0.9, 0.1);
    let bent = Note { midi: 60, vel: 80, len: len_of_pct(25.0), off: 0, fx: vec![Fx { kind: FxKind::Bnd, val: 3 }] };
    let plain = Note { midi: 62, fx: vec![], ..bent.clone() };
    p.latch(&s, 0, &bent, 0, None, 1.0);
    let mut ev = drain_all(&mut p, &s, 1.0, 0.5);
    assert_ne!(last_bend(&ev, 0), Some(8192), "the first note bends");
    p.latch(&s, 0, &plain, 0, None, 1.5);
    p.stop(1.5);
    p.release_latched(1.5);
    ev.extend(drain_all(&mut p, &s, 1.5, 0.5));
    assert_eq!(last_bend(&ev, 0), Some(8192), "the channel comes back to the centre");
}
