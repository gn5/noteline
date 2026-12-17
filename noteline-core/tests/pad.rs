//! A game controller (`pad.rs`): each button does what its key does on the keyboard, View + the D-pad steps
//! through the song and the pages, View + Menu opens the command menu. Frames 109–111.

use noteline_core::app::Focus;
use noteline_core::model::*;
use noteline_core::pad::{Button, Button::*};
use noteline_core::{view, App, Canvas, Key, Mods};

struct User { app: App, now: f64 }

impl User {
    fn new() -> User { User { app: App::new(Song::metal_demo()), now: 1.0 } }
    /// Buttons: `holds` down in order, `taps` pressed and let go one by one, then the holds let go.
    fn pad(&mut self, holds: &[Button], taps: &[Button]) {
        for h in holds { self.app.pad_down(*h, self.now); }
        for t in taps { self.app.pad_down(*t, self.now); self.app.pad_up(*t, self.now); }
        for h in holds.iter().rev() { self.app.pad_up(*h, self.now); }
    }
    fn kb(&mut self, holds: &[Key], taps: &[Key]) {
        for h in holds { self.app.key_down(*h, Mods::default(), false, self.now); }
        for t in taps { self.app.key_down(*t, Mods::default(), false, self.now); self.app.key_up(*t); }
        for h in holds.iter().rev() { self.app.key_up(*h); }
    }
    fn cmd(&mut self, k: Key) { self.app.key_down(k, Mods { cmd: true, ..Mods::default() }, false, self.now); }
    fn state(&self) -> String {
        let a = &self.app;
        format!("{}|{:?}|{} {} {} {:?} {:?} {:?} {} {}", a.song.to_text(), (a.song.tracks.iter().map(|t| (t.mute, t.solo)).collect::<Vec<_>>(), a.player.lock_start, a.player.lock_end), a.view_slot(), a.cur_v, a.cur_s(), a.focus, a.layout, a.player.playing, a.help.open, a.view)
    }
    fn frame(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
}

/// The same moves on the pad and on the keyboard end in the same place with the same song.
fn same(pad: &[(&[Button], &[Button])], keys: &[(&[Key], &[Key])]) {
    let (mut p, mut k) = (User::new(), User::new());
    for (h, t) in pad { p.pad(h, t); }
    for (h, t) in keys { k.kb(h, t); }
    assert_eq!(p.state(), k.state(), "pad {pad:?} vs keys {keys:?}");
}

#[test]
fn each_button_does_what_its_key_does() {
    same(&[(&[], &[Down, Down, Right, Up])], &[(&[], &[Key::K, Key::K, Key::Semicolon, Key::L])]);
    same(&[(&[], &[Down, A])], &[(&[], &[Key::Down, Key::D])]);                       // A tapped: add a note
    same(&[(&[A], &[Up, Up, Right])], &[(&[Key::D], &[Key::L, Key::L, Key::Semicolon])]);   // A held: edit
    same(&[(&[B], &[A])], &[(&[Key::X], &[Key::D])]);                                 // B+A: delete
    same(&[(&[B], &[Down])], &[(&[Key::X], &[Key::K])]);                              // B held: velocity
    same(&[(&[LT], &[Right])], &[(&[Key::C], &[Key::Semicolon])]);                    // LT: length
    same(&[(&[RT], &[Right])], &[(&[Key::B], &[Key::Semicolon])]);                    // RT: nudge
    same(&[(&[X], &[Down, Down])], &[(&[Key::S], &[Key::K, Key::K])]);                // X: select
    same(&[(&[], &[RB])], &[(&[], &[Key::V])]);                                       // RB tapped: the next layout
    same(&[(&[RB], &[Right])], &[(&[Key::V], &[Key::Semicolon])]);                    // RB held: move the column
    same(&[(&[], &[LB])], &[(&[], &[Key::A])]);                                       // LB tapped: link
    same(&[(&[LB, A], &[Up])], &[(&[Key::A, Key::D], &[Key::L])]);                    // LB + A: the whole chord
    same(&[(&[LB, X], &[Down])], &[(&[Key::A, Key::S], &[Key::K])]);                  // no link when let go
    same(&[(&[], &[LT])], &[(&[], &[Key::G])]);                                       // LT tapped: hear (ENTER)
    same(&[(&[LT], &[Right])], &[(&[Key::C], &[Key::Semicolon])]);                    // used: no hear
    same(&[(&[Y], &[Right])], &[(&[Key::F], &[Key::Semicolon])]);                     // Y: the extra layer
    same(&[(&[], &[Menu])], &[(&[], &[Key::Space])]);                                 // Menu: play
    // the right stick's flicks: mute, solo, mute the other views, all on
    same(&[(&[], &[RLeft])], &[(&[Key::F], &[Key::M])]);
    same(&[(&[], &[RRight, RRight])], &[(&[Key::F], &[Key::N, Key::N])]);
    same(&[(&[], &[RDown])], &[(&[Key::F], &[Key::Period])]);
    same(&[(&[], &[RLeft, RUp])], &[(&[Key::F], &[Key::M, Key::Comma])]);
}

#[test]
fn view_and_lb_turn_the_d_pad_into_the_song_and_the_page_map() {
    same(&[(&[View], &[Right, Down])], &[(&[], &[Key::P, Key::I])]);                  // the song: next pattern, next view
    same(&[(&[LB], &[Down])], &[(&[], &[Key::M])]);                                   // LB: the page map (M8: SHIFT)
    let mut u = User::new();
    u.pad(&[LB], &[Down]);
    assert_eq!(u.app.focus, Focus::Sequence);                                         // PAT ↓ = the PLAY fields
    // View tapped: the help; used with the D-pad it is no tap
    let mut u = User::new();
    u.pad(&[], &[View]);
    assert!(u.app.help.open);
    let mut u = User::new();
    u.pad(&[View], &[Right]);
    assert!(!u.app.help.open);
}

#[test]
fn a_held_d_pad_repeats() {
    let mut u = User::new();
    let s0 = u.app.cur_s();
    u.app.pad_down(Down, u.now);
    assert!(!u.app.pad_tick(u.now + 0.1));                    // not yet
    assert!(u.app.pad_tick(u.now + 0.4));
    assert!(u.app.pad_tick(u.now + 0.46));
    u.app.pad_up(Down, u.now + 0.5);
    assert!(!u.app.pad_tick(u.now + 0.6));
    let mut k = User::new();
    for i in 0..3 { k.app.key_down(Key::Down, Mods::default(), i > 0, k.now); }
    k.app.key_up(Key::Down);
    assert_eq!(u.app.cur_s(), k.app.cur_s());
    assert_ne!(u.app.cur_s(), s0);
}

#[test]
fn the_command_menu_types_degrees_divides_and_undoes() {
    let mut u = User::new();
    u.pad(&[], &[Down, Down, Down]);
    u.pad(&[View], &[Menu]);
    assert!(u.app.pad.menu_open());
    u.pad(&[], &[Right, Down, Down, Down, Down]);             // NOTE › 5
    u.frame("109_pad_menu");
    u.pad(&[], &[A]);
    assert!(!u.app.pad.menu_open());
    let mut k = User::new();
    k.kb(&[], &[Key::Down, Key::Down, Key::Down, Key::Digit(5)]);
    assert_eq!(u.state(), k.state());

    // DIVIDE › 3 = Z+3
    u.pad(&[View], &[Menu]);
    u.pad(&[], &[Down, A, Down, A]);
    k.kb(&[Key::Z], &[Key::Digit(3)]);
    assert_eq!(u.state(), k.state());

    // EDIT › undo, twice
    for _ in 0..2 { u.pad(&[View], &[Menu]); u.pad(&[], &[Down, Down, Down, A, A]); }
    let mut fresh = User::new();
    fresh.kb(&[], &[Key::Down, Key::Down, Key::Down]);
    assert_eq!(u.app.song.to_text(), fresh.app.song.to_text());

    // B steps back out, at the top it closes; nothing typed
    u.pad(&[View], &[Menu]);
    u.pad(&[], &[A, B, B]);
    assert!(!u.app.pad.menu_open());
    assert_eq!(u.app.song.to_text(), fresh.app.song.to_text());
    // closing with View does not open the help
    u.pad(&[View], &[Menu]);
    u.pad(&[], &[View]);
    assert!(!u.app.pad.menu_open() && !u.app.help.open);
}

#[test]
fn the_octave_signs_keep_the_menu_open() {
    let mut u = User::new();
    u.pad(&[], &[Down, Down, Down]);
    u.pad(&[View], &[Menu]);
    u.pad(&[], &[A, Up]);                                      // NOTE › + (the last one)
    u.pad(&[], &[A]);
    assert!(u.app.pad.menu_open());
    u.pad(&[], &[Down, A]);                                    // round to 1
    let mut k = User::new();
    k.kb(&[], &[Key::Down, Key::Down, Key::Down, Key::Plus, Key::Digit(1)]);
    assert_eq!(u.state(), k.state());
}

#[test]
fn view_held_says_what_the_d_pad_does() {
    let mut u = User::new();
    u.app.pad_down(View, u.now);
    u.frame("110_pad_view_held");
    u.app.pad_release_all();
    u.app.pad_down(LB, u.now);
    assert!(u.app.pad.page_held() && !u.app.help.open);
    u.frame("111_pad_page_map");
    u.app.pad_release_all();
    assert!(!u.app.pad.view_held());
}

#[test]
fn random_buttons_never_panic() {
    // a small xorshift: buttons down and up at random, the menu included, with time going on (repeats)
    let mut s: u64 = 0x9e37_79b9_7f4a_7c15;
    let mut rnd = move |n: u64| { s ^= s << 13; s ^= s >> 7; s ^= s << 17; s % n };
    let mut u = User::new();
    let n: usize = std::env::var("FUZZ_N").ok().and_then(|v| v.parse().ok()).unwrap_or(4000);
    for _ in 0..n {
        let b = Button::ALL[rnd(Button::ALL.len() as u64) as usize];
        u.now += rnd(100) as f64 / 400.0;
        if rnd(2) == 0 { u.app.pad_down(b, u.now) } else { u.app.pad_up(b, u.now) }
        u.app.pad_tick(u.now);
        if u.app.help.open && rnd(4) == 0 { u.app.pad_release_all(); u.kb(&[], &[Key::Escape]); }
    }
    u.app.pad_release_all();
    u.frame("112_pad_fuzz");
}

#[test]
fn rt_with_a_flats_and_steps_by_semitones() {
    // column 4 (a guitar in E minor), a 3 typed on an empty row
    let mut u = User::new();
    u.kb(&[], &[Key::Right, Key::Right, Key::Right, Key::Down, Key::Down, Key::Down, Key::Digit(3)]);
    let m0 = u.app.note_at().unwrap().midi;
    u.pad(&[A], &[RT]);                                        // tapped: flat
    assert_eq!(u.app.note_at().unwrap().midi, m0 - 1);
    u.pad(&[A], &[RT]);                                        // again: natural
    assert_eq!(u.app.note_at().unwrap().midi, m0);
    u.pad(&[A, RT], &[Right, Right, Left, Right]);             // held: semitones, no flat on release
    assert_eq!(u.app.note_at().unwrap().midi, m0 + 2);
    u.pad(&[A], &[Up]);                                        // the octave as before
    assert_eq!(u.app.note_at().unwrap().midi, m0 + 14);
    assert!(u.app.note_at().is_some());
    // the keyboard: B with D held does the same
    let mut k = User::new();
    k.kb(&[], &[Key::Right, Key::Right, Key::Right, Key::Down, Key::Down, Key::Down, Key::Digit(3)]);
    k.kb(&[Key::D], &[Key::B]);
    k.kb(&[Key::D], &[Key::B]);
    k.kb(&[Key::D, Key::B], &[Key::Semicolon, Key::Semicolon, Key::J, Key::Semicolon]);
    k.kb(&[Key::D], &[Key::L]);
    assert_eq!(u.state(), k.state());
    // and one undo takes each of them back
    let undo = |u: &mut User| u.app.act_down(Key::Z, Mods { cmd: true, ..Mods::default() }, false, u.now);
    undo(&mut u); undo(&mut u);
    assert_eq!(u.app.note_at().unwrap().midi, m0);
}

#[test]
fn the_left_stick_steps_through_the_song_and_with_y_sets_the_locks() {
    same(&[(&[], &[LRight, LDown, LUp, LLeft])], &[(&[], &[Key::P, Key::I, Key::O, Key::U])]);
    same(&[(&[], &[Down, Down]), (&[Y], &[LLeft]), (&[], &[Down, Down]), (&[Y], &[LRight])],
         &[(&[], &[Key::K, Key::K]), (&[Key::F], &[Key::I]), (&[], &[Key::K, Key::K]), (&[Key::F], &[Key::O])]);
    let mut u = User::new();
    u.pad(&[], &[Down]);
    u.pad(&[Y], &[LLeft]);
    assert!(u.app.player.lock_start.is_some());
    u.pad(&[Y], &[LUp, LDown]);                               // Y + ↑↓ on the stick: nothing
    assert!(u.app.player.lock_end.is_none());
    // held: the patterns go by like a held key
    let mut u = User::new();
    u.app.pad_down(LRight, u.now);
    assert!(u.app.pad_tick(u.now + 0.4));
    u.app.pad_up(LRight, u.now + 0.45);
}

#[test]
fn the_sticks_pressed_in_undo_redo_and_paste() {
    let mut u = User::new();
    let fresh = u.app.song.to_text();
    u.pad(&[], &[Down, Down, Down, A]);
    let added = u.app.song.to_text();
    assert_ne!(added, fresh);
    u.pad(&[RB], &[L3]);
    assert_eq!(u.app.song.to_text(), fresh);
    u.pad(&[View], &[L3]);
    assert_eq!(u.app.song.to_text(), added);
    assert!(!u.app.help.open);                                // View used: no help
    // select two rows, copy, move on, paste: as Cmd+C / Cmd+V
    let mut p = User::new();
    p.pad(&[X], &[Down, Down]);
    p.pad(&[RB], &[X]);                                       // RB + X: copy
    p.pad(&[], &[Down, Down, Down, Down, Down]);
    p.pad(&[RB], &[A]);                                       // RB + A: paste
    let mut k = User::new();
    k.kb(&[Key::S], &[Key::K, Key::K]);
    k.cmd(Key::C);
    k.kb(&[], &[Key::K, Key::K, Key::K, Key::K, Key::K]);
    k.cmd(Key::V);
    assert_eq!(p.state(), k.state());
    // RB + A pastes the same way
    let mut q = User::new();
    q.pad(&[X], &[Down, Down]);
    q.pad(&[RB], &[X]);
    q.pad(&[], &[Down, Down, Down, Down, Down]);
    q.pad(&[RB], &[A]);                                       // RB + A: paste
    assert_eq!(q.state(), k.state());
    q.pad(&[], &[Down, Down, Down, Down, Down]);
    q.pad(&[View], &[R3]);                                    // View + R3: paste again
    k.kb(&[], &[Key::K, Key::K, Key::K, Key::K, Key::K]);
    k.cmd(Key::V);
    assert_eq!(q.state(), k.state());
}

#[test]
fn the_pairs_left_alone_still_do_what_their_keys_do() {
    let to = |p: &mut Vec<(&'static [Button], &'static [Button])>| { p.insert(0, (&[], &[Down, Down, Down, A])); };
    type Presses<T> = Vec<(&'static [T], &'static [T])>;
    let mut cases: Vec<(Presses<Button>, Presses<Key>)> = vec![
        (vec![(&[B], &[A])], vec![(&[Key::X], &[Key::D])]),          // delete
        (vec![(&[A], &[Y])], vec![(&[Key::D], &[Key::F])]),
        (vec![(&[Y], &[B])], vec![(&[Key::F], &[Key::X])]),
        (vec![(&[Y], &[X])], vec![(&[Key::F], &[Key::S])]),
        (vec![(&[B], &[Y])], vec![(&[Key::X], &[Key::F])]),
        (vec![(&[X], &[A])], vec![(&[Key::S], &[Key::D])]),          // the chord above, as S+D
        (vec![(&[Y], &[A])], vec![(&[Key::F], &[Key::D])]),
        (vec![(&[], &[A])], vec![(&[], &[Key::D])]),                 // A twice on the same row: nothing more
        (vec![(&[X], &[Y])], vec![(&[Key::S], &[Key::F])]),
        (vec![(&[X], &[B])], vec![(&[Key::S], &[Key::X])]),
        (vec![(&[B], &[X])], vec![(&[Key::X], &[Key::S])]),
        (vec![(&[], &[Down, A, Down, A])], vec![(&[], &[Key::K, Key::D, Key::K, Key::D])]),   // taps on different rows
    ];
    for (p, k) in cases.iter_mut() {
        to(p);
        k.insert(0, (&[], &[Key::K, Key::K, Key::K, Key::D]));
        same(p, k);
    }
}

#[test]
fn a_then_b_cuts_rb_x_copies_a_then_x_duplicates() {
    let mut u = User::new();
    u.pad(&[], &[Down, Down, Down, A]);                        // a note
    let with = u.app.song.to_text();
    u.pad(&[A], &[B]);                                         // cut
    assert!(u.app.note_at().is_none(), "{} {}", u.app.cur_v, u.app.cur_s());
    u.pad(&[RB], &[A]);                                        // paste it back
    assert_eq!(u.app.song.to_text(), with);
    // A→B left no tap behind: A let go did not add a note again
    u.pad(&[A], &[B]);
    assert!(u.app.note_at().is_none(), "{} {}", u.app.cur_v, u.app.cur_s());
    u.pad(&[RB], &[L3]);                                         // undo: the cut taken back
    assert_eq!(u.app.song.to_text(), with);

    // duplicate: the note again on the next row, the cursor on it; again: the one after
    let mut u = User::new();
    u.pad(&[], &[Down, Down, Down, A]);
    let n = u.app.note_at().unwrap().clone();
    let s = u.app.cur_s();
    u.pad(&[A], &[X]);
    assert_eq!(u.app.cur_s(), s + 1);
    assert_eq!(u.app.note_at().unwrap().midi, n.midi);
    u.pad(&[A], &[X]);
    assert_eq!(u.app.cur_s(), s + 2);
    assert_eq!(u.app.note_at().unwrap().midi, n.midi);

    // copy a selection with X→B, paste with View + R3: as Cmd+C / Cmd+V
    let mut p = User::new();
    p.pad(&[X], &[Down, Down]);
    p.pad(&[RB], &[X]);
    p.pad(&[], &[Down, Down, Down, Down, Down]);
    p.pad(&[View], &[R3]);
    let mut k = User::new();
    k.kb(&[Key::S], &[Key::K, Key::K]);
    k.cmd(Key::C);
    k.kb(&[], &[Key::K, Key::K, Key::K, Key::K, Key::K]);
    k.cmd(Key::V);
    assert_eq!(p.app.song.to_text(), k.app.song.to_text());
}

#[test]
fn rb_y_widens_the_selection() {
    let mut u = User::new();
    u.pad(&[], &[Down, Down]);
    let (v, cols) = (u.app.cur_v, u.app.screen_cols());
    u.pad(&[RB], &[Y]);                                        // the row
    assert_eq!(u.app.sel_cols(), vec![v]);
    let (t0, t1) = u.app.sel_span();
    assert!(t1 - t0 <= TK);
    u.pad(&[RB], &[Y]);                                        // the bar in the column
    assert_eq!(u.app.sel_span(), (0, u.app.song.bar_end()));
    assert_eq!(u.app.sel_cols(), vec![v]);
    u.pad(&[RB], &[Y]);                                        // the bar in every column
    assert_eq!(u.app.sel_cols(), cols);
    u.pad(&[RB], &[Y]);                                        // none
    assert_eq!(u.app.layout, noteline_core::Layout::Columns);   // RB let go after a combo: no next layout
    assert!(u.app.pat_anchor.is_none());
}

#[test]
fn rb_b_divides_and_both_triggers_set_play() {
    let mut u = User::new();
    u.pad(&[], &[Down, Down]);
    u.app.pad_down(RB, u.now);
    u.app.pad_down(B, u.now);
    u.pad(&[], &[Right]);                                      // →: 5
    u.frame("115_pad_cross_divide");
    u.app.pad_up(B, u.now);
    u.app.pad_up(RB, u.now);
    let mut k = User::new();
    k.kb(&[], &[Key::K, Key::K]);
    k.kb(&[Key::Z], &[Key::Digit(5)]);
    assert_eq!(u.app.song.to_text(), k.app.song.to_text());

    let mut u = User::new();
    u.app.pad_down(LT, u.now);
    u.app.pad_down(RT, u.now);
    u.pad(&[], &[Left, Left]);                                 // enter plays: from what it is, one on
    u.frame("114_pad_cross_play");
    u.app.pad_up(RT, u.now);
    u.app.pad_up(LT, u.now);
    assert_eq!(u.app.listen, noteline_core::app::Audition::Tick);
    assert!(!u.app.player.playing);                            // LT let go after: no hear, no play
    u.app.pad_down(RT, u.now);
    u.app.pad_down(LT, u.now);
    u.pad(&[], &[Up]);                                         // play from: bar start
    u.app.pad_up(LT, u.now);
    u.app.pad_up(RT, u.now);
    assert!(u.app.player.playing);
}

#[test]
fn rb_alone_still_moves_the_column_and_changes_the_layout() {
    same(&[(&[], &[RB])], &[(&[], &[Key::V])]);
    same(&[(&[RB], &[Right])], &[(&[Key::V], &[Key::Semicolon])]);
}

#[test]
fn r3_repeats_a_cross_pick() {
    // DIVIDE → 3 on a row, then the next row by View + R3
    let mut u = User::new();
    u.pad(&[], &[Down, Down]);
    u.app.pad_down(RB, u.now); u.app.pad_down(B, u.now);
    u.pad(&[], &[Up, Up]);
    u.app.pad_up(B, u.now); u.app.pad_up(RB, u.now);
    u.pad(&[], &[Down]);
    u.pad(&[View], &[R3]);
    let mut k = User::new();
    k.kb(&[], &[Key::K, Key::K]);
    k.kb(&[Key::Z], &[Key::Digit(3)]);
    k.kb(&[], &[Key::K]);
    k.kb(&[Key::Z], &[Key::Digit(3)]);
    assert_eq!(u.app.song.to_text(), k.app.song.to_text());
}

#[test]
fn the_help_has_the_controller_pages() {
    let mut u = User::new();
    u.pad(&[], &[View]);                                       // the help, on the controller's page
    assert!(u.app.help.open);
    assert_eq!(u.app.help.page, 1);
    u.frame("116_help_controller");
    u.pad(&[], &[View]);                                       // VIEW: the next page
    assert_eq!(u.app.help.page, 2);
    u.frame("117_help_combos");
    // past the last help page View goes on as / does: files, (setup,) back where it started
    let mut w = User::new();
    let start = w.app.focus;
    w.pad(&[], &[View, View, View]);
    assert!(!w.app.help.open);
    assert_eq!(w.app.focus, noteline_core::app::Focus::Files);
    w.pad(&[], &[View]);                                       // no setup here (tests have none): back
    assert_eq!(w.app.focus, start);
    u.pad(&[], &[Left]);                                       // ←: back a page
    assert_eq!(u.app.help.page, 1);
    u.pad(&[LB], &[Up]);                                       // LB + ↑: back where it was
    assert!(!u.app.help.open);
    // the keyboard: / opens the keyboard page, TAB turns it
    let mut k = User::new();
    k.kb(&[], &[Key::Slash]);
    assert_eq!(k.app.help.page, 0);
    k.kb(&[], &[Key::Tab]);
    assert_eq!(k.app.help.page, 1);
    k.kb(&[], &[Key::Tab, Key::Tab]);                         // COMBOS, then PIANO
    assert_eq!(k.app.help.page, noteline_core::app::PIANO_PAGE);
    k.kb(&[], &[Key::Tab]);                                    // round to the keyboard's
    assert_eq!(k.app.help.page, 0);
    k.kb(&[], &[Key::Down]);                                   // the keyboard page's cursor still walks
    assert_ne!(k.app.help.cur, 0);
}

/// Edit tapped on an fx opens the kinds map (M8 style, rows time / pitch / touch); the arrows walk it, edit picks,
/// velocity (pad B) leaves it as it was. Edit held + arrows still change the value, with no list in the way.
#[test]
fn the_fx_kinds_map() {
    let kind = |u: &User| u.app.note_at().and_then(|n| n.fx.get(u.app.cur_fx?).map(|f| f.kind));
    // the keyboard
    let mut k = User::new();
    k.kb(&[], &[Key::Digit(1)]);                               // a note
    k.kb(&[Key::F], &[Key::Semicolon]);                        // onto its fx slot
    k.kb(&[], &[Key::D]);                                      // add one: no map yet
    assert_eq!(k.app.fx_map, None);
    assert_eq!(kind(&k), Some(FxKind::Ret));
    k.kb(&[Key::D], &[Key::Semicolon]);                        // edit + →: the value, no list
    assert_eq!(k.app.note_at().unwrap().fx[0].val, 3);
    assert_eq!(k.app.fx_map, None);
    k.kb(&[], &[Key::D]);                                      // tapped on it: the map, on its kind
    assert_eq!(k.app.fx_map, Some((0, 0)));
    k.kb(&[], &[Key::K, Key::Semicolon]);                      // ↓ →: glide in
    assert_eq!(k.app.fx_map, Some((1, 1)));
    k.frame("118_fx_map");
    let undo = k.app.undo_len();
    k.kb(&[], &[Key::D]);                                      // picked
    assert_eq!((k.app.fx_map, kind(&k)), (None, Some(FxKind::Gls)));
    assert_eq!(k.app.note_at().unwrap().fx[0].val, FxKind::Gls.default_val());
    assert_eq!(k.app.undo_len(), undo + 1, "one undo step");
    k.kb(&[], &[Key::D, Key::L]);                              // ↑ from pitch: time, the same column (roll)
    k.kb(&[], &[Key::X]);                                      // velocity: back, unchanged
    assert_eq!((k.app.fx_map, kind(&k)), (None, Some(FxKind::Gls)));
    k.kb(&[], &[Key::D, Key::K, Key::D]);                      // ↓ from glide in: touch, dead note
    assert_eq!(kind(&k), Some(FxKind::Ded));
    k.kb(&[], &[Key::D, Key::Semicolon, Key::Semicolon]);      // → → in touch: the crossfade, a second
    assert_eq!(k.app.fx_map, Some((2, 3)));
    k.frame("273_fx_crossfade");
    k.kb(&[], &[Key::D]);
    assert_eq!((kind(&k), k.app.note_at().unwrap().fx[0].val), (Some(FxKind::Xfd), 10));
    k.kb(&[Key::D], &[Key::Semicolon]);                        // edit + →: a tenth more
    assert_eq!(k.app.note_at().unwrap().fx[0].label(), "XF1.1");
    // the pad: the same moves with A, the D-pad and B
    let mut p = User::new();
    p.kb(&[], &[Key::Digit(1)]);
    p.pad(&[Y], &[Right]);
    p.pad(&[], &[A]);
    p.pad(&[], &[A, Down, Down, Right, A]);                    // touch row: dead note
    assert_eq!(kind(&p), Some(FxKind::Ded));
    p.pad(&[], &[A, Up, B]);                                   // B: back
    assert_eq!((p.app.fx_map, kind(&p)), (None, Some(FxKind::Ded)));
    p.pad(&[], &[A, Up, Up, A]);                               // up to pitch (column 1: glide in), up to time (roll)
    assert_eq!(kind(&p), Some(FxKind::Rol));
}

/// Y tapped (keyboard F) on an fx slot opens the kinds map, on "+" too (the pick adds one); Y + ← from a note
/// goes straight onto the left column's fx slots.
#[test]
fn y_opens_the_fx_map_and_y_left_reaches_the_left_columns_fx() {
    let mut p = User::new();
    p.app.cur_v = 1;
    p.kb(&[], &[Key::Digit(1)]);                               // a note in column 2
    p.pad(&[Y], &[Right]);                                     // onto its "+"
    assert_eq!((p.app.cur_fx, p.app.fx_at()), (Some(0), None));
    p.pad(&[], &[Y]);                                          // Y tapped: the map
    assert!(p.app.fx_map.is_some());
    assert_eq!(view::fx_map_shown(&p.app), Some((0, 0)), "drawn over the + too");
    p.frame("119_fx_map_new");
    p.pad(&[], &[Down, Right, A]);                             // pitch row, glide in: added
    assert_eq!(p.app.fx_at().map(|f| f.kind), Some(FxKind::Gls));
    p.pad(&[], &[Y, B]);                                       // on an fx too; B: back
    assert_eq!((p.app.fx_map, p.app.note_at().unwrap().fx.len()), (None, 1));
    // Y + ←: from column 2's note to column 1's fx slots
    p.pad(&[], &[Left]);                                       // back onto the note
    assert_eq!(p.app.cur_fx, None);
    p.app.cur_v = 1;
    let row = p.app.cur_s();
    p.app.cur_v = 0;
    p.kb(&[], &[Key::Digit(1)]);                               // a note in column 1, same row
    p.app.cur_v = 1;
    assert_eq!(p.app.cur_s(), row);
    p.pad(&[Y], &[Left]);
    assert_eq!((p.app.cur_v, p.app.cur_fx), (0, Some(0)), "column 1, its + slot");
    // the keyboard: F tapped / F+J the same
    let mut k = User::new();
    k.app.cur_v = 1;
    k.kb(&[], &[Key::Digit(1)]);
    k.kb(&[Key::F], &[Key::Semicolon]);
    k.kb(&[], &[Key::F]);
    assert!(k.app.fx_map.is_some());
    k.kb(&[], &[Key::D]);                                      // retrigger, the first
    assert_eq!(k.app.fx_at().map(|f| f.kind), Some(FxKind::Ret));
}

/// Both sticks pressed in: quit (the shell does it); neither stick's own job happens then. One stick alone still
/// undoes / pastes when let go, View held for redo / copy.
#[test]
fn both_sticks_ask_to_quit() {
    let mut u = User::new();
    let start = u.state();
    u.kb(&[], &[Key::L, Key::Digit(1)]);                       // a note on an empty row: something to undo
    let edited = u.state();
    assert_ne!(edited, start);
    u.app.pad_down(L3, u.now); u.app.pad_down(R3, u.now); u.app.pad_up(R3, u.now); u.app.pad_up(L3, u.now);
    assert!(!u.app.shell.quit_asked, "L3 first: no quit");
    assert_eq!(u.state(), edited, "no undo, no repeat");
    u.app.pad_down(R3, u.now); u.app.pad_down(L3, u.now); u.app.pad_up(L3, u.now); u.app.pad_up(R3, u.now);
    assert!(u.app.shell.quit_asked, "R3 held, then L3: quit");
    assert_eq!(u.state(), edited, "no undo, no paste");
    u.app.shell.quit_asked = false;
    u.pad(&[RB], &[L3]);                                         // alone: undo
    assert_ne!(u.state(), edited);
    u.pad(&[View], &[L3]);                                     // View + L3: redo
    assert_eq!(u.state(), edited);
    assert!(!u.app.shell.quit_asked);
}

/// HARM (the overview): X held + D-pad selects across its columns too, not only up and down.
/// MONO (the bars view): the left stick ←→ steps bars as in the other layouts, ↑↓ the column.
#[test]
fn overview_selects_sideways_and_mono_sticks_step_bars() {
    use noteline_core::app::Layout;
    let mut u = User::new();
    u.app.layout = Layout::Overview;
    let v0 = u.app.cur_v;
    u.pad(&[X], &[Down, Right, Right]);
    assert_eq!(u.app.sel_cols().len(), 3, "three columns selected");
    assert!(u.app.sel_cols().contains(&v0));
    u.frame("121_overview_selection");
    let mut m = User::new();
    m.app.song.seq = vec![0, 0, 0];
    m.app.layout = Layout::Bars;
    let v = m.app.cur_v;
    m.pad(&[], &[LRight]);
    assert_eq!((m.app.view_slot(), m.app.cur_v), (1, v), "left stick →: the next bar");
    m.pad(&[], &[LDown]);
    assert_eq!((m.app.view_slot(), m.app.cur_v), (1, v + 1), "left stick ↓: the next column");
}

/// A held: the left stick, LB, RB, Menu and Share type degrees as the keyboard's number row does (the closest
/// octave), over an empty row and over a note; RT still does the accidentals, LT hears without moving the cursor.
#[test]
fn a_held_types_degrees_absolutely() {
    let to_row = |u: &mut User| u.kb(&[], &[Key::Right, Key::Right, Key::Right, Key::Down, Key::Down, Key::Down]);
    for (b, d) in [(LDown, 1), (LLeft, 2), (LRight, 3), (LUp, 4), (LB, 5), (RB, 6), (Menu, 7), (View, 7), (Share, 0)] {
        let (mut p, mut k) = (User::new(), User::new());
        to_row(&mut p); to_row(&mut k);
        p.pad(&[A], &[b]);
        k.kb(&[], &[Key::Digit(d)]);
        assert_eq!(p.state(), k.state(), "A + {b:?} = degree {d}");
        // again over that note: a 3 there, in the octave closest to the note it replaces
        let before = p.app.note_at().unwrap().midi;
        p.pad(&[A], &[LRight]);
        let after = p.app.note_at().unwrap().midi;
        assert_eq!(after.rem_euclid(12), 4, "a 3 (E, as if the root were C)");
        if before >= 0 { assert!((after - before).abs() <= 6, "{b:?}: {before} → {after}: the closest octave to it"); }
    }
    // 1, 4, 5 typed over the same row in one hold: each near the one before (no jump down an octave)
    let mut p = User::new();
    to_row(&mut p);
    p.app.pad_down(A, p.now);
    for (b, pc) in [(LDown, 0), (LUp, 5), (LB, 7)] {
        let before = p.app.note_at().map(|n| n.midi);
        p.app.pad_down(b, p.now); p.app.pad_up(b, p.now);
        let m = p.app.note_at().unwrap().midi;
        assert_eq!(m.rem_euclid(12), pc);
        if let Some(x) = before { assert!((m - x).abs() <= 6, "{x} → {m}"); }
    }
    p.app.pad_up(A, p.now);
    // the D-pad still steps it, in the same hold
    let (mut p, mut k) = (User::new(), User::new());
    to_row(&mut p); to_row(&mut k);
    p.pad(&[A], &[LLeft, Up]);
    k.kb(&[], &[Key::Digit(2)]); k.kb(&[Key::D], &[Key::L]);
    assert_eq!(p.state(), k.state());
    // LT with A held: heard, the cursor stays even with "then next note"
    let mut u = User::new();
    u.app.advance = noteline_core::app::Advance::Any;
    let at = (u.app.cur_v, u.app.cur_s());
    u.pad(&[A], &[LT]);
    assert_eq!((u.app.cur_v, u.app.cur_s()), at, "no advance with A held");
    assert!(!u.app.player.latched.is_empty(), "the note is heard");
    u.pad(&[], &[LT]);                                          // alone: ENTER, then on to the next note
    assert_ne!((u.app.cur_v, u.app.cur_s()), at);
}

/// Share: tapped flips the edit step; held, the left stick ↑↓ sets its rows (and turns it on), ← off, → on.
/// While it is on, A let go on a note it made or changed moves the cursor that many rows down.
#[test]
fn share_sets_the_edit_step() {
    let mut u = User::new();
    assert!(!u.app.pad.step_on);
    assert_eq!(u.app.pad.step(), 1);
    u.app.pad_down(Share, u.now);
    assert!(u.app.pad.step_will_be_on(), "shown as what the release makes it");
    u.app.pad_up(Share, u.now);
    assert!(u.app.pad.step_on);
    u.pad(&[], &[Share]);
    assert!(!u.app.pad.step_on);
    u.pad(&[Share], &[RUp, RUp]);                              // 3 rows, and on
    assert!(u.app.pad.step_on);
    assert_eq!(u.app.pad.step(), 3);
    u.pad(&[Share], &[RLeft]);
    assert!(!u.app.pad.step_on);
    u.pad(&[Share], &[RRight]);
    assert!(u.app.pad.step_on);
    u.pad(&[Share], &[RDown]);
    assert_eq!(u.app.pad.step(), 2);
    // a note added (A tapped) on an empty row (column 4, row 4) then the cursor 2 rows on; A held, a degree typed
    // over the note there: 2 rows on again
    u.kb(&[], &[Key::Right, Key::Right, Key::Right, Key::Up, Key::Up, Key::Up, Key::Up, Key::Up, Key::Up]);
    u.pad(&[B], &[A]);                                         // emptied first
    let r = u.app.cur_s();
    assert!(u.app.note_at().is_none());
    u.pad(&[], &[A]);
    assert_eq!(u.app.cur_s(), r + 2);
    u.pad(&[A], &[LLeft]);
    assert_eq!(u.app.cur_s(), r + 4);
    // A held without changing anything: stays
    let r = u.app.cur_s();
    u.app.pad_down(A, u.now); u.app.pad_up(A, u.now);
    u.app.pad_down(A, u.now); u.app.pad_up(A, u.now);
    assert!(u.app.cur_s() >= r);
    let r = u.app.cur_s();
    u.pad(&[A], &[]);
    assert_eq!(u.app.cur_s(), r, "A held and let go, nothing changed: no step");
    // the session keeps it
    let text = u.app.session_text();
    let mut back = App::new(Song::metal_demo());
    assert!(back.restore_session(&text, 1.0, &|_| None));
    assert!(back.pad.step_on);
    assert_eq!(back.pad.step(), 2);
}

/// Y held + D-pad ↑↓ (keyboard F + K / L): the next / previous time a note starts in any column in view.
#[test]
fn y_up_down_jumps_to_the_next_note() {
    let mut u = User::new();
    let start = u.app.row_time();
    let col = u.app.cur_v;
    u.pad(&[Y], &[Down]);
    let t1 = u.app.row_time();
    assert!(t1 > start);
    assert_eq!(u.app.cur_v, col, "only the cursor's column");
    assert!(u.app.note_at().is_some_and(|n| !n.is_blank()), "on a note");
    // nothing in the column starts between the two
    let slot = u.app.view_slot();
    let pat = u.app.song.seq[slot];
    for vi in [col] {
        for (k, n) in &u.app.song.patterns[pat][vi].notes {
            let t = *k;
            assert!(n.is_blank() || !(t > start && t < t1), "skipped a note at {t}");
        }
    }
    u.pad(&[Y], &[Down, Up]);
    assert_eq!(u.app.row_time(), t1, "and back");
    let mut k = User::new();
    k.kb(&[Key::F], &[Key::K]);
    let mut p = User::new();
    p.pad(&[Y], &[Down]);
    assert_eq!(p.state(), k.state(), "the keyboard's F + K does the same");
}

#[test]
fn frame_edit_step() {
    let mut u = User::new();
    u.pad(&[Share], &[RUp]);
    u.app.pad_down(Share, u.now);
    u.frame("pad_step_held");
    u.app.pad_up(Share, u.now);
    u.frame("pad_step_on");
    u.app.help.open = true; u.app.help.page = 1; u.frame("pad_help_1");
    u.app.help.page = 2; u.frame("pad_help_2");
    u.app.help.page = 0; u.frame("pad_help_0");
}

#[test]
fn view_walks_help_files_and_setup_with_a_setup_page() {
    let mut u = User::new();
    u.app.setup = Some(Default::default());
    let mut seen = vec![];
    for _ in 0..5 {
        u.pad(&[], &[View]);
        seen.push((u.app.help.open, u.app.help.page, u.app.focus));
    }
    use noteline_core::app::Focus;
    assert_eq!(seen, vec![(true, 1, Focus::Pattern), (true, 2, Focus::Pattern), (false, 2, Focus::Files),
        (false, 2, Focus::Setup), (false, 2, Focus::Pattern)]);
}

/// In the kinds map, LT (keyboard G / ENTER) plays the note with the kind under the map's cursor, as picking it would
/// make it, and leaves the song and the map as they were: quick exploring. The value is the slot's own, else the
/// column's last fx of that kind, else the default; the map shows it and picking keeps it.
#[test]
fn lt_in_the_fx_map_hears_the_kind_under_the_cursor() {
    let pos = |u: &User, k: FxKind| u.app.fx_map_rows().iter().enumerate()
        .find_map(|(r, row)| row.1.iter().position(|f| f.kind == k).map(|c| (r, c))).unwrap();
    let heard = |u: &mut User| {
        let mut out = vec![];
        let end = u.now + 1.0;
        while u.now < end { u.now += 0.001; u.app.update(u.now); out.extend(u.app.player.drain(u.now)); }
        u.kb(&[], &[Key::Space]);                                // the latch let go
        for _ in 0..200 { u.now += 0.001; u.app.update(u.now); out.extend(u.app.player.drain(u.now)); }
        if u.app.player.playing { u.kb(&[], &[Key::Space]); }
        out
    };
    let mut u = User::new();
    u.kb(&[], &[Key::Digit(1)]);                               // a note
    u.kb(&[Key::F], &[Key::Semicolon]);                        // onto its "+"
    u.kb(&[], &[Key::F]);                                      // F tapped: the map
    assert!(u.app.fx_map.is_some());
    heard(&mut u);                                             // typing the note auditioned it: let that go
    let song = u.app.song.to_text();
    // retrigger: two hits
    u.app.fx_map = Some(pos(&u, FxKind::Ret));
    u.kb(&[], &[Key::G]);
    assert!(u.app.fx_map.is_some(), "the map stays open");
    assert_eq!(u.app.song.to_text(), song, "the song is as it was");
    let ev = heard(&mut u);
    assert_eq!(ev.iter().filter(|e| e.is_on()).count(), 2, "R2: two hits {ev:?}");
    // bend: pitch bend goes out
    u.app.fx_map = Some(pos(&u, FxKind::Bnd));
    u.pad(&[], &[LT]);                                         // the pad: LT
    assert!(u.app.fx_map.is_some());
    let ev = heard(&mut u);
    assert!(ev.iter().any(|e| e.msg[0] & 0xF0 == 0xE0 && e.msg[2] != 64), "a bend {ev:?}");
    assert_eq!(u.app.song.to_text(), song);
    // nothing changed on the way out
    u.kb(&[], &[Key::X]);
    assert_eq!((u.app.fx_map, u.app.song.to_text()), (None, song.clone()));
    // a value: R5 on this note, then a later note's map offers R5 and picking keeps it
    u.kb(&[], &[Key::F]);
    u.app.fx_map = Some(pos(&u, FxKind::Ret));
    u.kb(&[], &[Key::D]);                                      // picked: R2
    u.kb(&[Key::D], &[Key::Semicolon, Key::Semicolon, Key::Semicolon]);
    assert_eq!(u.app.fx_at(), Some(Fx { kind: FxKind::Ret, val: 5 }));
    u.kb(&[], &[Key::J, Key::K, Key::K, Key::K, Key::K]);      // back on the note, four rows down
    u.kb(&[], &[Key::Digit(3)]);
    u.kb(&[Key::F], &[Key::Semicolon]);
    u.kb(&[], &[Key::F]);
    assert_eq!(u.app.fx_candidate(Fx::new(FxKind::Ret)).val, 5, "the column's last retrigger");
    assert_eq!(u.app.fx_candidate(Fx::new(FxKind::Gls)).val, FxKind::Gls.default_val(), "none earlier: the default");
    u.app.fx_map = Some(pos(&u, FxKind::Ret));
    u.frame("158_fx_map_values");
    u.kb(&[], &[Key::D]);
    assert_eq!(u.app.fx_at(), Some(Fx { kind: FxKind::Ret, val: 5 }));
}
