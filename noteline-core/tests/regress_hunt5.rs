//! Bug hunt 5 (2026-11-24, one blind agent): locks on a bar's first row, locks vs the loop range, a pad cut of a
//! chord follower, a song loaded over another (the plugin's set_state).
use noteline_core::model::*;
use noteline_core::pad::Button;
use noteline_core::player::{Player, PlayMode};
use noteline_core::{App, Key, Mods, MidiEvent};

/// One note column (or `cols` of them); each pattern is its voices' lines, voices split by "|".
fn song(cols: usize, seq: &str, extra: &str, pats: &[&str]) -> Song {
    let mut s = format!("tracker 1\nbpm 120\nmeter 4 4\n{extra}seq {seq}\n");
    for c in 0..cols { s += &format!("track 0 0 {c}\n"); }
    let rows = (0..16).map(|r| r.to_string()).collect::<Vec<_>>().join(" ");
    for p in pats {
        s += "pattern\n";
        for v in p.split('|') { s += &format!("voice\nrows {rows}\n{}\n", v.trim()); }
    }
    Song::from_text(&s).unwrap()
}
fn run(p: &mut Player, s: &Song, secs: f64) -> Vec<MidiEvent> {
    let mut out = vec![]; let mut now = 0.0;
    while now < secs { now += 0.001; p.schedule(s, now); out.extend(p.drain(now)); }
    out
}
fn heard(ev: &[MidiEvent]) -> Vec<u8> { ev.iter().filter(|e| e.is_on()).map(|e| e.msg[1]).collect() }

/// An end lock on a bar's first row: the run goes back to the start lock there instead of playing that bar.
#[test]
fn an_end_lock_on_row_0_loops_back() {
    let s = song(1, "0 1 2", "loop -\n", &["note 0 60 80 6.25 0", "note 0 70 80 6.25 0", "note 0 72 80 6.25 0"]);
    let mut p = Player::new();
    p.lock_start = Some((0, 0)); p.lock_end = Some((1, 0));
    p.start(&s, 0, 0, PlayMode::Locks, 0, 0.0);
    let h = heard(&run(&mut p, &s, 6.0));
    assert!(!h.contains(&70) && !h.contains(&72), "slot 1 and on are past the end lock: {h:?}");
    assert_eq!(h.iter().filter(|n| **n == 60).count(), 3, "slot 0 again and again: {h:?}");
}

/// The locks loop even when the sequence's loop range would lead away from them.
#[test]
fn locks_win_over_the_loop_range() {
    let s = song(1, "0 1 2 3", "loop 0 1\n",
        &["note 0 60 80 6.25 0", "note 0 61 80 6.25 0", "note 0 62 80 6.25 0\nnote 12 66 80 6.25 0", "note 0 63 80 6.25 0"]);
    let mut p = Player::new();
    p.lock_start = Some((1, 0)); p.lock_end = Some((2, key(8.0)));
    p.start(&s, 1, 0, PlayMode::Locks, 0, 0.0);
    let h = heard(&run(&mut p, &s, 7.5));
    assert!(h.starts_with(&[61, 62, 61, 62]), "slot 1, half of slot 2, back to slot 1: {h:?}");
    assert!(!h.iter().any(|n| [60, 63, 66].contains(n)), "nothing outside the locks: {h:?}");
}

/// A pad cut (A then B) on a chord follower copies the whole chord; a paste where the cursor is puts it back.
#[test]
fn a_pad_cut_of_a_follower_pastes_back_in_place() {
    let s = song(3, "0", "loop -\n", &["note 0 60 80 6.25 0 | link 0 16\nnote 0 64 80 6.25 0 | note 0 67 80 6.25 0"]);
    let mut a = App::new(s);
    a.cur_v = 1; a.set_row(0);
    a.pad_down(Button::A, 1.0); a.pad_down(Button::B, 1.0); a.pad_up(Button::B, 1.0); a.pad_up(Button::A, 1.0);
    assert!((0..2).all(|c| a.voice(c).notes.is_empty()), "the chord (columns 1 and 2) is cut whole");
    assert_eq!(a.voice(2).notes[&0].midi, 67, "column 3 is not in it");
    a.pad_down(Button::RB, 1.0); a.pad_down(Button::A, 1.0); a.pad_up(Button::A, 1.0); a.pad_up(Button::RB, 1.0);
    let at0: Vec<i32> = (0..3).map(|c| a.voice(c).notes.get(&0).map_or(-99, |n| n.midi)).collect();
    assert_eq!(at0, vec![60, 64, 67], "the chord back where it was");
}

/// A song loaded over another (the plugin's set_state calls load_song directly, no key pass after it) leaves no fx
/// slot and no drum grid behind.
#[test]
fn load_song_leaves_no_fx_slot_or_drum_grid() {
    let mut a = App::new(Song::drum_demo());
    a.layout = noteline_core::app::Layout::Drums;
    a.cur_fx = Some(0);
    a.load_song(song(1, "0", "loop -\n", &[""]), 1.0);
    assert_eq!(a.cur_fx, None);
    assert_ne!(a.layout, noteline_core::app::Layout::Drums, "no drum lanes in the new song");
    a.act_down(Key::X, Mods::default(), false, 1.0); a.act_up(Key::X);   // edit (X = its letter before the layout)
    assert_eq!(a.voice(0).notes.len(), 1, "an edit adds a note");
    assert_ne!(a.voice(0).notes.values().next().unwrap().midi, 36, "not a drum note");
}
