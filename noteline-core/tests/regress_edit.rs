use noteline_core::app::{Area, Layout};
use noteline_core::model::*;
use noteline_core::{App, Key, Mods};

struct User { app: App, now: f64 }
impl User {
    fn new() -> User { User { app: App::new(Song::demo()), now: 1.0 } }
    fn press(&mut self, k: Key) { self.press_m(k, Mods::default()); }
    fn press_m(&mut self, k: Key, m: Mods) { self.app.act_down(k, m, false, self.now); self.app.act_up(k); }
    fn hold(&mut self, h: Key, keys: &[Key]) {
        self.app.act_down(h, Mods::default(), false, self.now);
        for k in keys { self.press(*k); }
        self.app.act_up(h);
    }
    fn shift(&mut self, k: Key) { self.press_m(k, Mods { shift: true, ..Mods::default() }); }
    fn alt(&mut self, k: Key) { self.press_m(k, Mods { alt: true, ..Mods::default() }); }
}

#[test]
fn a_stale_last_slot_after_deleting_slots() {
    let mut u = User::new();
    u.alt(Key::Digit(2));                       // sequence
    u.press(Key::Down); u.press(Key::Down);     // slot 2
    u.shift(Key::Down);                         // select slots 2..3
    u.press(Key::Backspace);                    // delete them: 2 slots left
    assert_eq!(u.app.song.seq.len(), 2);
    u.alt(Key::Digit(1)); u.alt(Key::Digit(2)); // back to the sequence
    eprintln!("seq_cur {} len {}", u.app.seq_cur, u.app.song.seq.len());
    u.press(Key::Backspace);                    // panics: drain out of range
}

#[test]
fn b_overview_with_only_cc_columns() {
    let mut u = User::new();
    u.alt(Key::Digit(4));
    for _ in 0..6 { u.hold(Key::Z, &[Key::X]); }  // down to one track
    assert_eq!(u.app.song.tracks.len(), 1);
    for _ in 0..5 { u.press(Key::Left); }       // the Name field, then right: Kind
    u.press(Key::Right);
    u.hold(Key::X, &[Key::Right]);              // -> CC
    assert!(u.app.is_cc(0));
    u.alt(Key::Digit(1));
    u.press(Key::V); u.press(Key::V);
    assert_eq!(u.app.layout, Layout::Overview);
    u.press(Key::Right);                        // panics: vs[0] on an empty list
}

#[test]
fn c_link_shrinks_cursor_column() {
    let mut u = User::new();
    u.app.cur_v = 2;
    for _ in 0..20 { u.press(Key::Down); }      // last row of slot 0? (may move slots)
    u.app.seq_cur = 0; u.app.last_slot = 0; u.app.set_row(15);
    u.hold(Key::D, &[Key::Digit(9)]);           // row 15 -> 9 rows
    eprintln!("lead rows {:?}", u.app.voice(1).rows); assert_eq!(u.app.voice(2).rows.len(), 24);
    for _ in 0..8 { u.shift(Key::Down); }       // select row 15 .. last
    assert_eq!(u.app.cur_s(), 23);
    u.press(Key::L);                            // chain to column 0 over [15,16)
    eprintln!("rows {} cur_s {}", u.app.voice(2).rows.len(), u.app.cur_s());
    let _ = u.app.row_time();                   // panics
}

#[test]
fn d_locks_dont_follow_slot_deletes() {
    let mut u = User::new();
    u.app.seq_cur = 3; u.app.last_slot = 3; u.app.set_row(0);
    u.press(Key::I);
    assert_eq!(u.app.player.lock_start.map(|l| l.0), Some(3));
    u.app.seq_cur = 0; u.app.last_slot = 0;
    u.app.go_to(Area::Sequence);
    u.press(Key::Backspace);                    // delete slot 0
    eprintln!("lock {:?} seq {:?}", u.app.player.lock_start, u.app.song.seq);
    assert!(u.app.player.lock_start.is_none_or(|l| l.0 < u.app.song.seq.len()), "lock points past the end");
}

#[test]
fn e_zero_on_cc_column_adds_a_hidden_note() {
    let mut u = User::new();
    u.app.cur_v = 4; assert!(u.app.is_cc(4));
    u.press(Key::Digit(0));
    assert!(u.app.voice(4).notes.is_empty(), "notes in a CC column: {:?}", u.app.voice(4).notes);
}

#[test]
fn f_duplicate_then_back_to_pattern() {
    let mut u = User::new();
    u.alt(Key::Digit(2));
    u.press(Key::D);                            // duplicate slot 0, cursor on the copy (slot 1)
    assert_eq!(u.app.seq_cur, 1);
    u.alt(Key::Digit(1));
    assert_eq!(u.app.view_slot(), 1, "pattern went back to slot {}", u.app.view_slot());
}

#[test]
fn h_shift_select_from_the_add_row() {
    let mut u = User::new();
    u.alt(Key::Digit(2));
    for _ in 0..4 { u.press(Key::Down); }       // the "+" row
    assert_eq!(u.app.seq_cur, 4);
    u.shift(Key::Up);                           // anchor on "+", cursor on slot 3
    eprintln!("seq_sel {:?}", u.app.seq_sel());
    u.press(Key::Backspace);                    // drain(3..=4) of a 4-long seq
}

#[test]
fn g_undo_merges_seq_edit_into_note_edit() {
    let mut u = User::new();
    u.app.set_row(0);                            // a note at row 0, column 0
    let n0 = u.app.undo_len();
    u.app.act_down(Key::X, Mods::default(), false, u.now);
    u.press(Key::Right);                        // X+→ pitch
    u.press(Key::Tab);                          // to the sequence, X still held
    u.press(Key::Right);                        // X+→ slot 0's pattern number
    u.app.act_up(Key::X);
    eprintln!("undo steps added: {}", u.app.undo_len() - n0);
    assert_eq!(u.app.undo_len() - n0, 2);
}
