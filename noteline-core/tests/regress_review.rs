//! Review (2026-11-22): at the most patterns a song can hold (MAX_PAT + 1) a new one takes an empty pattern no slot
//! plays, else the status line says none was added; empty patterns past the last one played go; a file with more
//! patterns than the app makes is refused; notes an edit merges onto others (several on one row) are told.
use noteline_core::app::Focus;
use noteline_core::model::*;
use noteline_core::{Act, App, Key, Mods};

fn press(a: &mut App, k: impl Into<Act> + Copy) { a.act_down(k, Mods::default(), false, 1.0); a.act_up(k); }
fn hold(a: &mut App, h: Key, keys: &[Key]) { a.act_down(h, Mods::default(), false, 1.0); for k in keys { press(a, *k); } a.act_up(h); }
fn msg(a: &App) -> String { a.ms_msg.as_ref().map(|m| m.1.clone()).unwrap_or_default() }

/// `pats` patterns of one column, each with a note on its first 16th except the `empty` ones, played as `seq`.
fn song(pats: usize, empty: &[usize], seq: &[usize]) -> Option<Song> {
    let mut s = format!("tracker 1\n{TK_LINE}\nbpm 120\nloop -\nseq");
    for p in seq { s += &format!(" {p}"); }
    s += "\ntrack 0 0 0\n";
    for p in 0..pats {
        s += "pattern\nvoice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n";
        if !empty.contains(&p) { s += &format!("note 0 {} 80 6.25 0\n", 48 + p % 24); }
    }
    Song::from_text(&s)
}

#[test]
fn at_the_limit_an_empty_pattern_no_slot_plays_is_taken() {
    let mut a = App::new(song(MAX_PAT + 1, &[57], &[0]).unwrap());
    a.cur_v = 0;
    press(&mut a, Key::Left);
    assert_eq!(a.focus, Focus::Sequence);
    press(&mut a, Key::D);                                    // a copy of the slot under it
    assert_eq!(a.song.seq, vec![0, 57], "the copy went into the empty pattern no slot played");
    assert_eq!(a.song.patterns.len(), MAX_PAT + 1);
    assert_eq!(a.song.patterns[57][0].notes.len(), 1);
    press(&mut a, Key::D);                                    // none left: nothing added, and the status line says so
    assert_eq!(a.song.seq, vec![0, 57]);
    assert!(msg(&a).contains("all 100 patterns in use"), "{}", msg(&a));
}

#[test]
fn empty_patterns_past_the_last_one_played_go() {
    let mut a = App::new(song(2, &[], &[0, 1]).unwrap());
    a.cur_v = 0;
    press(&mut a, Key::Left);
    press(&mut a, Key::Down);                                 // slot 1
    hold(&mut a, Key::X, &[Key::Right, Key::Right, Key::Right]);   // its pattern number up to 04: 02 03 04 made
    assert_eq!((a.song.seq[1], a.song.patterns.len()), (4, 5));
    hold(&mut a, Key::X, &[Key::Left, Key::Left, Key::Left]);      // back to 01: the empty ones past it go
    assert_eq!((a.song.seq[1], a.song.patterns.len()), (1, 2));
}

#[test]
fn a_file_with_more_patterns_than_the_app_makes_is_refused() {
    assert!(song(MAX_PAT + 1, &[], &[0]).is_some());
    assert!(song(MAX_PAT + 2, &[], &[0]).is_none());
}

#[test]
fn notes_merged_onto_others_are_told() {
    let s = Song::from_text(&format!("tracker 1\n{TK_LINE}\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\npattern\nvoice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n\
        note 0 60 80 6.25 0\nnote 1 62 80 6.25 0\nnote 2 64 80 6.25 0\nnote 3 65 80 6.25 0\n")).unwrap();
    let mut a = App::new(s);
    a.cur_v = 0;
    a.set_row(0);
    for _ in 0..3 { a.act_down(Act::Down, Mods { shift: true, ..Mods::default() }, false, 1.0); a.act_up(Act::Down); }
    a.act_down(Act::Divide, Mods::default(), false, 1.0);    // the four rows into one: three notes merged away
    press(&mut a, Act::Num(1));
    a.act_up(Act::Divide);
    assert_eq!(a.song.patterns[0][0].notes.len(), 1);
    assert!(msg(&a).contains("3 notes merged onto others"), "{}", msg(&a));
    a.act_down(Key::Z, Mods { cmd: true, ..Mods::default() }, false, 1.1); a.act_up(Key::Z);   // undo brings them back
    assert_eq!(a.song.patterns[0][0].notes.len(), 4);
}
