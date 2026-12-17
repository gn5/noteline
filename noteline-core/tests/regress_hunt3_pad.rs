//! Bug hunt 3 (2026-11-21): the controller (pad.rs). Each test pins one bug found by pressing buttons.

use noteline_core::model::*;
use noteline_core::pad::{Button, Button::*};
use noteline_core::{App, Key, Mods};

struct User { app: App, now: f64 }

impl User {
    fn new() -> User { User { app: App::new(Song::metal_demo()), now: 1.0 } }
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
}

/// Column 4 (a guitar in E minor), row 4: has a note in the metal demo? Go to an empty row there.
fn to_empty_row(u: &mut User) {
    u.kb(&[], &[Key::Right, Key::Right, Key::Right, Key::Down, Key::Down, Key::Down]);
    if u.app.note_at().is_some() { u.kb(&[], &[Key::Backspace]); }
    assert!(u.app.note_at().is_none());
}

/// A held + a stick degree on an empty row is one note typed: one undo takes it all back, as the keyboard's digit.
#[test]
fn a_held_degree_on_an_empty_row_is_one_undo_step() {
    let (mut p, mut k) = (User::new(), User::new());
    to_empty_row(&mut p); to_empty_row(&mut k);
    let before = p.app.song.to_text();
    p.pad(&[A], &[LDown]);                                    // degree 1
    k.kb(&[], &[Key::Digit(1)]);
    assert_eq!(p.app.song.to_text(), k.app.song.to_text(), "same note typed");
    k.cmd(Key::Z);
    assert_eq!(k.app.song.to_text(), before, "keyboard: one undo");
    p.pad(&[RB], &[L3]);                                        // undo
    assert_eq!(p.app.song.to_text(), before, "pad: one undo should take the typed degree back");
}

/// A held + LB types a 5; LB still down, the D-pad stays relative (pitch), it does not step on the page map.
#[test]
fn a_held_lb_degree_then_d_pad_still_edits_pitch() {
    let (mut p, mut k) = (User::new(), User::new());
    to_empty_row(&mut p); to_empty_row(&mut k);
    p.app.pad_down(A, p.now);
    p.app.pad_down(LB, p.now);                                // degree 5, LB kept down
    p.app.pad_down(Up, p.now); p.app.pad_up(Up, p.now);      // the octave up
    p.app.pad_up(LB, p.now);
    p.app.pad_up(A, p.now);
    k.kb(&[], &[Key::Digit(5)]);
    k.kb(&[Key::D], &[Key::L]);
    assert_eq!(p.state(), k.state());
}

/// A held, LT held (hear), then RT: RT is the accidental (flat), as A + RT; no PLAY cross, the edit not let go.
#[test]
fn a_held_lt_then_rt_flats_instead_of_opening_the_play_cross() {
    let (mut p, mut k) = (User::new(), User::new());
    to_empty_row(&mut p); to_empty_row(&mut k);
    p.kb(&[], &[Key::Digit(3)]); k.kb(&[], &[Key::Digit(3)]);
    p.app.pad_down(A, p.now);
    p.app.pad_down(LT, p.now);                                // heard
    p.app.pad_down(RT, p.now);
    assert!(!p.app.pad.cross_open(), "A held: RT is the accidentals, no PLAY cross");
    p.app.pad_up(RT, p.now);
    p.app.pad_up(LT, p.now);
    p.app.pad_up(A, p.now);
    k.kb(&[Key::D], &[Key::B]);                               // flat
    assert_eq!(p.app.song.to_text(), k.app.song.to_text());
}

/// The edit step moves the cursor only after A changed the song: an undo (L3) done while A is held is no edit by A.
#[test]
fn edit_step_does_not_follow_an_undo_made_while_a_is_held() {
    let mut u = User::new();
    u.pad(&[], &[Share]);                                     // step on, 1 row
    assert!(u.app.pad.step_on);
    // the drum column 1, row 0 (a demo note): typed over by the keyboard (no step), so there is something to undo
    u.app.cur_v = 0; u.app.set_row(0);
    let before = u.app.note_at().map(|n| n.midi);
    u.kb(&[], &[Key::Digit(4)]);
    assert_ne!(u.app.note_at().map(|n| n.midi), before);
    u.app.pad_down(A, u.now);                                 // over a note: A itself changes nothing
    u.app.pad_down(L3, u.now); u.app.pad_up(L3, u.now);      // undo the typed note
    assert_eq!(u.app.note_at().map(|n| n.midi), before);
    let at = u.app.cur_s();
    u.app.pad_up(A, u.now);
    assert_eq!(u.app.cur_s(), at, "A did not change anything itself: no step");
}

/// The sequence: LB tapped toggles the loop, as A tapped on the keyboard; A then X copies the slot once.
#[test]
fn sequence_lb_loops_and_a_then_x_copies_once() {
    let (mut p, mut k) = (User::new(), User::new());
    p.kb(&[], &[Key::J]); k.kb(&[], &[Key::J]);               // onto the sequence
    assert_eq!(p.app.focus, noteline_core::app::Focus::Sequence);
    p.pad(&[], &[LB]);
    k.kb(&[], &[Key::A]);
    assert_eq!(p.state(), k.state());
    assert!(p.app.song.loop_range.is_some());
    let n = p.app.song.seq.len();
    p.pad(&[A], &[X]);
    assert_eq!(p.app.song.seq.len(), n + 1, "one copy");
    p.pad(&[RB], &[L3]);
    assert_eq!(p.app.song.seq.len(), n, "one undo");
}

/// Share held while another button is pressed is no tap: letting it go leaves the edit step as it was.
#[test]
fn share_held_with_the_d_pad_is_no_tap() {
    let mut u = User::new();
    assert!(!u.app.pad.step_on);
    u.pad(&[Share], &[Down]);
    assert!(!u.app.pad.step_on, "Share was used with the D-pad: no flip");
}

/// The help asks ENTER to confirm a remap swap (keyboard: TAB does not turn the page then); View on the pad turns
/// the page anyway, leaving the half-done swap waiting on a page that does not show it.
#[test]
fn view_does_not_turn_the_help_page_while_a_swap_waits_for_enter() {
    use noteline_core::app::HelpMode;
    let mut k = User::new();
    k.kb(&[], &[Key::Slash]);
    k.app.help.mode = HelpMode::Confirm(Key::D, Key::S);
    k.kb(&[], &[Key::Tab]);
    assert_eq!((k.app.help.page, k.app.help.mode), (0, HelpMode::Confirm(Key::D, Key::S)), "TAB waits");
    let mut p = User::new();
    p.kb(&[], &[Key::Slash]);
    p.app.help.mode = HelpMode::Confirm(Key::D, Key::S);
    p.pad(&[], &[View]);
    assert!(p.app.help.page == 0 || p.app.help.mode == HelpMode::Browse,
        "View turned to page {} with {:?} still pending", p.app.help.page, p.app.help.mode);
}

/// A held + a degree on a note's fx slot does what the keyboard's digit does there.
#[test]
fn a_held_degree_on_an_fx_slot_is_the_keyboards_digit() {
    let (mut p, mut k) = (User::new(), User::new());
    for u in [&mut p, &mut k] {
        u.kb(&[], &[Key::Digit(1)]);
        u.kb(&[Key::F], &[Key::Semicolon]);                    // onto its "+"
        assert_eq!(u.app.cur_fx, Some(0));
    }
    p.pad(&[A], &[LUp]);
    k.kb(&[], &[Key::Digit(4)]);
    assert_eq!(p.state(), k.state());
}

/// Probes (kept when they pass: checked fine).
#[test]
fn probe_release_all_mid_chord_leaves_nothing_held() {
    let mut u = User::new();
    for b in [LB, A, RT, LT, X, Y, Down, LRight, Share, View] { u.app.pad_down(b, u.now); }
    u.app.pad_release_all();
    assert!(!u.app.any_held(), "hold keys still held");
    assert!(!u.app.pad.page_held() && !u.app.pad.view_held() && u.app.pad.share.is_none());
    for k in [Key::D, Key::S, Key::X, Key::C, Key::B, Key::F, Key::A] { assert!(!u.app.is_held(k) && !u.app.phys_held(k), "{k:?} still held"); }
}

#[test]
fn probe_r3_repeats_a_play_cross_pick() {
    let mut u = User::new();
    u.app.pad_down(LT, u.now); u.app.pad_down(RT, u.now);
    u.pad(&[], &[Left, Left]);                                  // enter plays: tick
    u.app.pad_up(RT, u.now); u.app.pad_up(LT, u.now);
    u.app.listen = noteline_core::app::Audition::Chord;
    u.pad(&[View], &[R3]);
    assert_eq!(u.app.listen, noteline_core::app::Audition::Tick);
}

#[test]
fn probe_edit_step_runs_on_into_the_next_slot() {
    let mut u = User::new();
    u.app.song.seq = vec![0, 0];
    u.pad(&[Share], &[RUp, RUp, RUp]);                         // 4 rows
    u.app.cur_v = 0; u.app.set_row(14);
    u.pad(&[A], &[Up]);                                        // pitch changed on a note
    assert_eq!((u.app.view_slot(), u.app.cur_s()), (1, 2));
}

#[test]
fn probe_a_held_d_pad_repeat_after_a_degree() {
    let (mut p, mut k) = (User::new(), User::new());
    to_empty_row(&mut p); to_empty_row(&mut k);
    p.kb(&[], &[Key::Digit(3)]); k.kb(&[], &[Key::Digit(3)]);
    p.app.pad_down(A, p.now);
    p.app.pad_down(LRight, p.now); p.app.pad_up(LRight, p.now);   // a 3 again
    p.app.pad_down(Right, p.now);
    p.app.pad_tick(p.now + 0.4);
    p.app.pad_up(Right, p.now + 0.45);
    p.app.pad_up(A, p.now + 0.5);
    k.kb(&[], &[Key::Digit(3)]);
    k.app.key_down(Key::D, Mods::default(), false, k.now);
    k.app.key_down(Key::Semicolon, Mods::default(), false, k.now);
    k.app.key_down(Key::Semicolon, Mods::default(), true, k.now);
    k.app.key_up(Key::Semicolon); k.app.key_up(Key::D);
    assert_eq!(p.app.note_at().map(|n| n.midi), k.app.note_at().map(|n| n.midi));
}
