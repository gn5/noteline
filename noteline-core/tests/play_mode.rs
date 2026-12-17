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
    assert_eq!(u.at(), (0, 0, 4.0), "nothing played before it: it stays");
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
