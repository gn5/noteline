//! Play mode (2026-12-12, pad X + Y, keyboard H, the PLAY line's EDIT / PLAY): on the pattern A (keyboard D) plays the
//! cursor's column and B (keyboard X) every column in view on that tick and puts the cursor on the next note (its
//! column's / the next in any column), on into the next bar. The notes ring on after the button is let go, until the
//! cursor plays at or past their written end, or their column's next note (a voice held while another moves still
//! sounds); Space or leaving play mode stops them. Muted columns play nothing. Nothing is edited; the other buttons move
//! as in edit mode.
use noteline_core::app::{Area, Field};
use noteline_core::model::*;
use noteline_core::pad::Button;
use noteline_core::{view, App, Canvas, Key, Mods};

/// Two bars of 4/4: column 1 plays 60 62 64 65 on the beats, an 8th each, column 2 48 on beat 1 and 43 on beat 3, a half
/// note each (bar 2: an octave up in both).
const ROWS: &str = "rows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15";
fn song() -> Song {
    let mut s = String::from("tracker 1\ntk 63000\nbpm 120\nmeter 4 4\nloop -\nseq 0 1\ntrack 0 0 0\ntrack 0 0 1\n");
    for k in 0..2 {
        let o = 12 * k;
        s += &format!("pattern\nvoice\n{ROWS}\n");
        for (t, p) in [(0, 60), (4, 62), (8, 64), (12, 65)] { s += &format!("note {t} {} 80 12.5 0\n", p + o); }
        s += &format!("voice\n{ROWS}\n");
        for (t, p) in [(0, 48), (8, 43)] { s += &format!("note {t} {} 80 50 0\n", p + o); }
    }
    Song::from_text(&s).unwrap_or_else(|| panic!("bad song:\n{s}"))
}

struct User { app: App, now: f64 }
impl User {
    fn new() -> User {
        let mut u = User { app: App::new(song()), now: 1.0 };
        u.app.go_to(Area::Pattern);
        u.app.cur_v = 0; u.app.set_row(0);
        u
    }
    fn key(&mut self, k: Key) { self.app.key_down(k, Mods::default(), false, self.now); self.app.key_up(k); self.now += 0.25; }
    fn down(&mut self, b: Button) { self.app.pad_down(b, self.now); self.now += 0.1; }
    fn up(&mut self, b: Button) { self.app.pad_up(b, self.now); self.now += 0.1; }
    fn tap(&mut self, b: Button) { self.down(b); self.up(b); }
    /// What sounds: the pitches held now, low to high.
    fn held(&self) -> Vec<u8> { let mut v: Vec<u8> = self.app.player.latched.iter().map(|l| l.pitch).collect(); v.sort(); v }
    /// Where the cursor is: (slot, column, time in 16ths).
    fn at(&self) -> (usize, usize, f64) { (self.app.view_slot(), self.app.cur_v, time_of(self.app.row_time())) }
    fn frame(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
}

#[test]
fn x_and_y_together_or_h_turn_it_on_and_off_and_do_nothing_else() {
    let mut u = User::new();
    let before = u.app.song.clone();
    u.down(Button::X); u.down(Button::Y); u.up(Button::Y); u.up(Button::X);
    assert!(u.app.perform, "X then Y");
    u.down(Button::Y); u.down(Button::X); u.up(Button::X); u.up(Button::Y);
    assert!(!u.app.perform, "Y then X: off again");
    assert_eq!(u.app.song, before);
    assert!(u.app.pat_anchor.is_none() && u.app.fx_map.is_none(), "no tap job of either on the way out");
    u.key(Key::H);
    assert!(u.app.perform, "keyboard H");
    u.key(Key::H);
    assert!(!u.app.perform);
    // the PLAY line's field: D + arrows flips it
    u.app.go_to(Area::Play);
    for _ in 0..20 { if u.app.seq_field == Some(Field::Perform) { break; } u.key(Key::Semicolon); }
    assert_eq!(u.app.seq_field, Some(Field::Perform));
    u.app.key_down(Key::D, Mods::default(), false, u.now);
    u.app.key_down(Key::Right, Mods::default(), false, u.now); u.app.key_up(Key::Right);
    u.app.key_up(Key::D);
    assert!(u.app.perform);
    u.frame("228_play_mode_field");
    // kept in the session
    let text = u.app.session_text();
    let mut v = App::new(song());
    v.restore_session(&text, 1.0, &|_| None);
    assert!(v.perform);
}

#[test]
fn a_plays_the_column_and_goes_on_to_its_next_note() {
    let mut u = User::new();
    u.key(Key::H);
    let before = u.app.song.clone();
    u.down(Button::A);
    assert_eq!(u.held(), vec![60], "column 1's note, held");
    assert_eq!(u.at(), (0, 0, 4.0), "ready on its next note");
    u.frame("229_play_mode_held");
    u.up(Button::A);
    assert_eq!(u.held(), vec![60], "let go: it rings on");
    // the next one: the cursor is past the 8th's end, so it stopped
    for want in [62, 64, 65, 72] { u.down(Button::A); assert_eq!(u.held(), vec![want]); u.up(Button::A); }
    assert_eq!(u.at(), (1, 0, 4.0), "on into the next bar");
    assert_eq!(u.app.song, before, "nothing edited");
    // the keyboard's D does the same
    let mut k = User::new();
    k.key(Key::H);
    k.app.key_down(Key::D, Mods::default(), false, k.now);
    assert_eq!(k.held(), vec![60]);
    assert_eq!(k.at(), (0, 0, 4.0));
    k.app.key_up(Key::D);
    assert_eq!(k.held(), vec![60]);
}

#[test]
fn b_plays_every_column_on_the_tick_and_goes_on_to_the_next_in_any() {
    let mut u = User::new();
    u.tap(Button::X); // a plain X: select (nothing to check, just no play)
    u.down(Button::X); u.down(Button::Y); u.up(Button::Y); u.up(Button::X);
    assert!(u.app.perform);
    u.down(Button::B);
    assert_eq!(u.held(), vec![48, 60]);
    assert_eq!(u.at(), (0, 0, 4.0));
    u.up(Button::B);
    assert_eq!(u.held(), vec![48, 60], "let go: they ring on");
    // only column 1 moves on beat 2: column 2's half note still sounds under it
    u.down(Button::B); assert_eq!(u.held(), vec![48, 62]); u.up(Button::B);
    assert_eq!(u.at(), (0, 0, 8.0));
    u.frame("230_play_mode_rings");
    // beat 3: both ended there; a muted column plays nothing
    u.app.song.tracks[1].mute = true;
    u.down(Button::B); assert_eq!(u.held(), vec![64]); u.up(Button::B);
    u.app.song.tracks[1].mute = false;
    // back up to beat 1 by hand: what starts later stops
    u.app.set_row(0); u.app.cur_v = 1;
    u.down(Button::A);
    assert_eq!(u.held(), vec![48], "A: column 2 alone");
    assert_eq!(u.at(), (0, 1, 8.0), "its next note");
    u.down(Button::B);
    assert_eq!(u.held(), vec![43, 64], "48 ended at beat 3: 43 and 64");
    u.up(Button::A); u.up(Button::B);
    assert_eq!(u.held(), vec![43, 64]);
    // Space stops them (and plays nothing)
    u.key(Key::Space);
    assert!(u.held().is_empty());
    assert!(!u.app.player.playing);
    // leaving play mode stops them too
    u.tap(Button::B);
    assert!(!u.held().is_empty());
    u.down(Button::X); u.down(Button::Y); u.up(Button::Y); u.up(Button::X);
    assert!(u.held().is_empty());
}

#[test]
fn on_an_empty_row_it_plays_the_next_note() {
    let mut u = User::new();
    u.key(Key::H);
    u.app.set_row(1);
    assert!(u.app.note_at().is_none());
    u.down(Button::A);
    assert_eq!(u.held(), vec![62], "the next note, not nothing");
    assert_eq!(u.at(), (0, 0, 8.0));
    u.up(Button::A);
    // other buttons move as in edit mode
    u.tap(Button::Up);
    assert_eq!(u.at().2, 7.0, "a row up");
    // edit mode again: A edits as before (a note goes in on an empty row)
    u.key(Key::H);
    u.app.set_row(1);
    u.tap(Button::A);
    assert!(u.app.note_at().is_some());
}

#[test]
fn x_plays_again_and_y_goes_back_up_the_notes_played() {
    let mut u = User::new();
    u.key(Key::H);
    u.app.set_row(4);
    for _ in 0..3 { u.tap(Button::B); }                    // 62 · 64 + 43 · 65
    assert_eq!(u.at(), (1, 0, 0.0));
    // X: what B just played, again, held; the cursor stays where it waits
    assert_eq!(u.held(), vec![43, 65], "43's half note rings under 65");
    u.down(Button::X);
    assert_eq!(u.held(), vec![43, 65]);
    assert_eq!(u.at(), (1, 0, 0.0));
    u.up(Button::X);
    assert_eq!(u.held(), vec![43, 65]);
    // RB tapped: the next layout, as in edit mode
    u.tap(Button::RB);
    assert!(u.app.seam, "the split view");
    u.tap(Button::RB); u.tap(Button::RB); u.tap(Button::RB);
    assert!(!u.app.seam && u.app.layout == noteline_core::Layout::Columns);
    // Y tapped: up to where the last B played, then the one before, and so on (nothing played)
    u.tap(Button::Y);
    assert_eq!(u.at(), (0, 0, 12.0));
    assert_eq!(u.held(), vec![43, 65], "still sounding there");
    u.tap(Button::Y);
    assert_eq!(u.at(), (0, 0, 8.0));
    assert_eq!(u.held(), vec![43], "65 starts later: it stops");
    // B there plays it again and goes on; Y comes back up to it
    u.down(Button::B); assert_eq!(u.held(), vec![43, 64]); u.up(Button::B);
    assert_eq!(u.at(), (0, 0, 12.0));
    u.tap(Button::Y);
    assert_eq!(u.at(), (0, 0, 8.0));
    u.tap(Button::Y);
    assert_eq!(u.at(), (0, 0, 4.0));
    assert!(u.held().is_empty());
    u.tap(Button::Y);
    assert_eq!(u.at(), (0, 0, 0.0), "nothing played before it: the note written before");
    u.tap(Button::Y);
    assert_eq!(u.at(), (0, 0, 0.0), "the first note: it stays");
    u.app.set_row(4);
    // the keyboard: F tapped back, C again
    u.tap(Button::A); u.tap(Button::A);                    // 62 · 64
    u.key(Key::F);
    assert_eq!(u.at(), (0, 0, 8.0));
    u.app.key_down(Key::C, Mods::default(), false, u.now);
    assert_eq!(u.held(), vec![64], "C: again");
    u.app.key_up(Key::C);
    assert_eq!(u.held(), vec![64]);
    // none of it edits, and X then Y still turns play mode off (what X plays stops)
    assert_eq!(u.app.song, song());
    u.down(Button::X); u.down(Button::Y); u.up(Button::Y); u.up(Button::X);
    assert!(!u.app.perform);
    assert!(u.held().is_empty());
}

/// The PLAY line's STOP (2026-12-19): what A / B play stops by itself a set time after the button is let go, the
/// note-off at its exact time; held, it sounds on; their written end, the column's next note and Space still stop it sooner; off as before by default.
#[test]
fn the_notes_stop_by_themselves_a_set_time_after_the_button_is_let_go() {
    let mut u = User::new();
    u.key(Key::H);
    // the field: D + arrows go round the choices, BKSP back to ringing on
    u.app.go_to(Area::Play);
    for _ in 0..20 { if u.app.seq_field == Some(Field::Ring) { break; } u.key(Key::Semicolon); }
    assert_eq!((u.app.seq_field, u.app.ring), (Some(Field::Ring), 0), "they ring on by default");
    u.app.key_down(Key::D, Mods::default(), false, u.now);
    for want in [1, 2, 3, 4, 5, 6, 0, 1, 2] { u.key(Key::Semicolon); assert_eq!(u.app.ring, want); }
    u.frame("280_play_mode_stop_popup");
    u.app.key_up(Key::D);
    u.key(Key::Backspace);
    assert_eq!(u.app.ring, 0);
    u.app.ring = 2;                                            // half a second
    // kept in the session
    let mut other = App::new(Song::demo());
    assert!(other.restore_session(&u.app.session_text(), 1.0, &|_| None));
    assert_eq!((other.ring, other.perform), (2, true));
    // B held: both notes on for as long as it is; let go, off half a second later, at that time
    u.app.go_to(Area::Pattern); u.app.cur_v = 0; u.app.set_row(0);
    let notes = |v: &[noteline_core::MidiEvent]| v.iter().filter(|e| e.is_note()).map(|e| (e.is_on(), e.msg[1], (e.t * 1000.0).round() as i64)).collect::<Vec<_>>();
    u.app.pad_down(Button::B, 10.0);
    assert_eq!(notes(&u.app.player.drain(13.0)), [(true, 60, 10000), (true, 48, 10000)]);
    u.now = 13.0;
    u.frame("281_play_mode_stop");
    assert_eq!((u.held(), u.at()), (vec![48, 60], (0, 0, 4.0)), "held three seconds: still sounding");
    u.app.pad_up(Button::B, 13.2);
    assert_eq!(notes(&u.app.player.drain(13.69)), []);
    assert_eq!(u.held(), [48, 60]);
    assert_eq!(notes(&u.app.player.drain(13.8)), [(false, 48, 13700), (false, 60, 13700)]);
    assert!(u.held().is_empty());
    // a tap: half a second from there; the column's next note sooner: the one before goes then, once
    u.app.set_row(4);
    u.app.pad_down(Button::A, 20.0); u.app.pad_up(Button::A, 20.1);
    u.app.pad_down(Button::A, 20.2); u.app.pad_up(Button::A, 20.3);
    assert_eq!(notes(&u.app.player.drain(21.0)), [(true, 62, 20000), (false, 62, 20200), (true, 64, 20200), (false, 64, 20800)]);
    // X again the same, the keyboard too (the shell says when its key came up)
    u.app.pad_down(Button::X, 22.0);
    assert_eq!(notes(&u.app.player.drain(24.0)), [(true, 64, 22000)]);
    u.app.pad_up(Button::X, 24.0);
    assert_eq!(notes(&u.app.player.drain(25.0)), [(false, 64, 24500)]);
    u.app.set_row(0);
    u.app.key_down(Key::D, Mods::default(), false, 26.0);
    assert_eq!(notes(&u.app.player.drain(28.0)), [(true, 60, 26000)]);
    u.app.key_up_at(Key::D, 28.0);
    assert_eq!(notes(&u.app.player.drain(29.0)), [(false, 60, 28500)]);
    // Space while one rings on: it stops, once, and nothing plays; Space while held: the button's up sends nothing more
    u.app.set_row(0);
    u.app.pad_down(Button::A, 30.0); u.app.pad_up(Button::A, 30.05);
    u.app.pad_down(Button::Menu, 30.1); u.app.pad_up(Button::Menu, 30.1);
    assert!(!u.app.player.playing);
    assert_eq!(notes(&u.app.player.drain(31.0)), [(true, 60, 30000), (false, 60, 30100)]);
    u.app.set_row(0);
    u.app.pad_down(Button::A, 32.0); u.app.pad_down(Button::Menu, 32.1); u.app.pad_up(Button::Menu, 32.1); u.app.pad_up(Button::A, 32.2);
    assert_eq!(notes(&u.app.player.drain(34.0)), [(true, 60, 32000), (false, 60, 32100)]);
    // the window loses the keyboard with the button down: it counts as let go
    u.app.set_row(0);
    u.app.pad_down(Button::A, 35.0); u.app.came_up(36.0); u.app.pad_release_all();
    assert_eq!(notes(&u.app.player.drain(38.0)), [(true, 60, 35000), (false, 60, 36500)]);
    // a retrigger let go early: its hits past the time aren't struck, the rest end as they should, once; Space stops it
    let n = Note { len: WHOLE, fx: vec![Fx { kind: FxKind::Ret, val: 8 }], ..Note::new(0, 4, 4.0, 100) };
    let ons = |v: &[(bool, u8, i64)]| v.iter().filter(|e| e.0).map(|e| e.2).collect::<Vec<_>>();
    u.app.player.latch(&u.app.song, 0, &n, 0, None, 40.0);   // two seconds in eight hits
    let ids: Vec<u32> = u.app.player.latch_ids().iter().map(|l| l.0).collect();
    u.app.player.let_ring(&ids, 0.5, 40.1);
    let got = notes(&u.app.player.drain(45.0));
    assert_eq!((ons(&got), got.len()), (vec![40000, 40250, 40500], 6), "{got:?}");
    assert!(u.held().is_empty());
    u.app.player.latch(&u.app.song, 0, &n, 0, None, 50.0);
    let ids: Vec<u32> = u.app.player.latch_ids().iter().map(|l| l.0).collect();
    u.app.player.let_ring(&ids, 0.5, 50.1);
    u.app.player.drain(50.1);
    u.app.player.release_latched(50.15);
    assert!(ons(&notes(&u.app.player.drain(55.0))).is_empty(), "no hit after Space");
    assert!(u.app.player.sent_notes().is_empty());
    // ENTER's notes aren't play mode's: they ring until Space
    u.app.go_to(Area::Pattern); u.app.cur_v = 0; u.app.set_row(0);
    u.app.toggle_perform(60.0);
    u.app.key_down(Key::G, Mods::default(), false, 60.0); u.app.key_up(Key::G);
    u.app.player.drain(90.0);
    assert!(!u.held().is_empty());
}

/// Y (keyboard F) held keeps going back, note after note: up what was played, then on up the written notes, until it is let
/// go or the music starts (2026-12-19, as MuseScore's back arrow).
#[test]
fn back_held_keeps_going_back() {
    // ticks at 60 a second while `secs` go by: where the cursor went
    fn wait(u: &mut User, secs: f64) -> Vec<(usize, usize, f64)> {
        let (mut seen, end) = (vec![], u.now + secs);
        while u.now < end { u.now += 1.0 / 60.0; if u.app.pad_tick(u.now) { seen.push(u.at()); } }
        seen
    }
    let mut u = User::new();
    u.key(Key::H);
    u.app.seq_cur = 1; u.app.last_slot = 1; u.app.set_row(0);
    for _ in 0..3 { u.tap(Button::B); }                    // bar 2: beats 1 2 3
    assert_eq!(u.at(), (1, 0, 12.0));
    u.app.pad_down(Button::Y, u.now);
    assert!(wait(&mut u, 0.38).is_empty(), "not yet: it may be a tap");
    let back = [(1, 0, 8.0), (1, 0, 4.0), (1, 0, 0.0), (0, 0, 12.0), (0, 0, 8.0), (0, 0, 4.0), (0, 0, 0.0)];
    assert_eq!(wait(&mut u, 0.35), back[..4], "ten a second");
    assert_eq!(wait(&mut u, 3.0)[..3], back[4..], "on to the first note, and it stays there");
    assert_eq!(u.at(), (0, 0, 0.0));
    assert!(u.held().is_empty(), "nothing rings back there, nothing is played");
    u.app.pad_up(Button::Y, u.now);
    assert_eq!(u.app.song, song());
    // let go: no tap on top of it
    u.app.set_row(12);
    u.app.pad_down(Button::Y, u.now); wait(&mut u, 0.45); u.app.pad_up(Button::Y, u.now);
    assert_eq!(u.at(), (0, 0, 8.0), "one step, not two");
    assert!(wait(&mut u, 1.0).is_empty());
    // A last: its own column only (48 on beat 1, 43 on beat 3)
    u.app.cur_v = 1; u.app.set_row(8);
    u.tap(Button::A);                                      // 43, on to bar 2's 60
    assert_eq!(u.at(), (1, 1, 0.0));
    u.app.pad_down(Button::Y, u.now); let seen = wait(&mut u, 0.55); u.app.pad_up(Button::Y, u.now);
    assert_eq!(seen, [(0, 1, 8.0), (0, 1, 0.0)]);
    // another button meanwhile: Y held + D-pad is still the next note, and it goes back no more
    u.app.cur_v = 0; u.app.set_row(0);
    u.app.pad_down(Button::Y, u.now); u.app.pad_down(Button::Down, u.now); u.app.pad_up(Button::Down, u.now);
    assert_eq!(u.at(), (0, 0, 4.0));
    assert!(wait(&mut u, 2.0).is_empty());
    u.app.pad_up(Button::Y, u.now);
    assert_eq!(u.at(), (0, 0, 4.0));
    // the keyboard's F the same; edit mode: nothing
    u.app.set_row(12);
    u.app.key_down(Key::F, Mods::default(), false, u.now);
    for _ in 0..5 { u.app.key_down(Key::F, Mods::default(), true, u.now); }   // the keyboard's own repeats
    assert_eq!(wait(&mut u, 0.55), [(0, 0, 8.0), (0, 0, 4.0)]);
    u.app.key_up(Key::F);
    assert_eq!(u.at(), (0, 0, 4.0));
    u.key(Key::H);
    u.app.pad_down(Button::Y, u.now);
    assert!(wait(&mut u, 1.0).is_empty() && u.at() == (0, 0, 4.0));
    u.app.pad_up(Button::Y, u.now);
}

/// Follow takes the cursor along while a song plays: from a note's fx slot onto a row whose note has no such slot, it
/// leaves the slot (drawing it crashed, found by fuzz_marks_play, 2026-12-19).
#[test]
fn follow_leaves_an_fx_slot_the_next_bar_doesnt_have() {
    let mut s = song();
    s.patterns[0][0].notes.get_mut(&0).unwrap().fx = vec![Fx { kind: FxKind::Ret, val: 4 }];
    let mut app = App::new(s);
    app.go_to(Area::Pattern); app.set_row(0); app.cur_fx = Some(1);
    app.toggle_play(1.0);
    let mut c = Canvas::new(view::W, view::H, 1.0);
    for i in 0..60 {                                          // three seconds: into bar 2
        let now = 1.0 + i as f64 * 0.05;
        app.update(now);
        view::draw(&mut c, &app, now);
    }
    assert_eq!((app.seq_cur, app.cur_fx), (1, None));
}
