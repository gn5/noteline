//! The piano strip while stopped (2026-12-27, Guillaume: in play mode the notes ringing and the notes to play next looked
//! alike, most of all with tracks of one colour): filled = sounding, dark with an outline = on the cursor's tick (with a hat: A's; without:
//! B adds it), faintly filled = written to last past the cursor (edit mode only); each track's number on its key.
use noteline_core::app::{Area, CursorAt, CursorNote};
use noteline_core::model::*;
use noteline_core::pad::Button;
use noteline_core::{view, App, Canvas};

/// Two bars of 4/4 on one channel (all tracks one colour): tracks 1 and 2 a chord group, a beat each (64 67, 65 69, …),
/// track 3 a half note 48 then 43, track 4 one 8th (55) on beat 1.
fn song() -> Song {
    let mut s = String::from("tracker 1\ntk 63000\nbpm 120\nmeter 4 4\nloop -\nseq 0 1\n") + &"track 0 0 0\n".repeat(4);
    let rows = "rows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n";
    for _ in 0..2 {
        s += "pattern\n";
        for v in [&[(0, 64, 25.0), (4, 65, 25.0), (8, 67, 25.0), (12, 65, 25.0)][..], &[(0, 67, 25.0), (4, 69, 25.0), (8, 71, 25.0), (12, 69, 25.0)],
            &[(0, 48, 50.0), (8, 43, 100.0)], &[(0, 55, 12.5)]] {
            s += "voice\n"; s += rows;
            for (t, p, l) in v { s += &format!("note {t} {p} 80 {l} 0\n"); }
            if v[0].1 == 67 { s += "link 0 16\n"; }
        }
    }
    Song::from_text(&s).unwrap()
}
fn app() -> App {
    let mut a = App::new(song());
    a.go_to(Area::Pattern);
    a.cur_v = 0; a.set_row(0);
    a
}
fn notes(a: &App) -> Vec<(usize, i32, CursorAt)> { a.cursor_notes().into_iter().map(|CursorNote { track, rel, at, .. }| (track, rel, at)).collect() }
fn frame(a: &mut App, now: f64, name: &str) -> Canvas {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    a.update(now);
    view::draw(&mut c, a, now);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    c
}
/// A white key's colour in its middle, under the black keys and over its number.
fn inside(c: &Canvas, m: i32) -> u32 {
    let (x, wk) = view::piano_key(m);
    c.buf[((view::PIANO_Y + view::PIANO_BH + 2.0) * 2.0) as usize * c.w + ((x + wk / 2.0) * 2.0) as usize]
}
/// The same key on its left edge: its outline.
fn edge(c: &Canvas, m: i32) -> u32 {
    let (x, _) = view::piano_key(m);
    c.buf[((view::PIANO_Y + view::PIANO_BH + 8.0) * 2.0) as usize * c.w + ((x + 0.5) * 2.0) as usize]
}

#[test]
fn play_mode_fills_what_rings_and_outlines_what_comes_next() {
    use CursorAt::*;
    let mut a = app();
    a.toggle_perform(1.0);
    assert_eq!(notes(&a), [(0, 64, Column), (1, 67, Column), (2, 48, Tick), (3, 55, Tick)], "A plays the chord group, B the others too");
    a.pad_down(Button::B, 2.0); a.pad_up(Button::B, 2.05);
    a.player.drain(2.1);
    assert_eq!(a.row_time(), 4 * TK);
    assert_eq!(notes(&a), [(0, 65, Column), (1, 69, Column)], "nothing guessed about the notes before");
    let c = frame(&mut a, 2.1, "301_piano_play_mode");
    let key = view::col::KEY_WHITE;
    for m in [64, 67, 48, 55] { assert_ne!(inside(&c, m), key, "{m} rings: filled"); }
    for m in [65, 69] { assert_eq!(inside(&c, m), view::col::KEY_NEXT, "{m} is next: dark"); assert_eq!(edge(&c, m), view::col::TRACK[0], "{m}: outlined"); }
    // the next chord: the first two stop, the bass goes on
    a.pad_down(Button::A, 3.0); a.pad_up(Button::A, 3.05);
    a.player.drain(3.1);
    let c = frame(&mut a, 3.5, "302_piano_play_mode_next");
    assert_eq!(notes(&a), [(0, 67, Column), (1, 71, Column), (2, 43, Tick)]);
    for m in [65, 69, 48] { assert_ne!(inside(&c, m), key, "{m} rings"); }
    for m in [64, 55] { assert_eq!(inside(&c, m), key, "{m} stopped"); }
    for m in [67, 71, 43] { assert_eq!(inside(&c, m), view::col::KEY_NEXT, "{m} is next"); }
}

#[test]
fn edit_mode_adds_only_the_notes_that_last_past_the_cursor() {
    use CursorAt::*;
    let mut a = app();
    a.set_row(4);
    assert_eq!(notes(&a), [(0, 65, Column), (1, 69, Column), (2, 48, Held)], "track 4's 8th is over");
    let c = frame(&mut a, 1.0, "303_piano_edit_mode");
    assert_ne!(inside(&c, 48), view::col::KEY_WHITE);
    assert_eq!(inside(&c, 55), view::col::KEY_WHITE);
    a.set_row(5);
    assert_eq!(notes(&a), [(0, 65, Held), (1, 69, Held), (2, 48, Held)]);
    // track 3's whole note from beat 3 lasts into the next bar, past a rest there
    a.song.patterns[1][2].notes.remove(&0);
    a.seq_cur = 1; a.last_slot = 1; a.set_row(4);
    assert!(notes(&a).contains(&(2, 43, Held)), "{:?}", notes(&a));
    a.set_row(8);
    assert!(notes(&a).contains(&(2, 43, Tick)));
}

#[test]
fn muted_tracks_are_not_shown_but_the_cursors_own_while_editing() {
    use CursorAt::*;
    let mut a = app();
    a.song.tracks[0].mute = true; a.song.tracks[2].mute = true;
    assert_eq!(notes(&a), [(0, 64, Column), (1, 67, Column), (3, 55, Tick)]);
    a.toggle_perform(1.0);
    assert_eq!(notes(&a), [(1, 67, Column), (3, 55, Tick)]);
}

/// Every channel's colour stands off the light keys, channel 16's grey too.
#[test]
fn every_channels_note_stands_out_on_a_light_key() {
    for ch in 0..16 {
        let mut a = App::new(Song::from_text(&format!("tracker 1\ntk 63000\nbpm 120\nmeter 4 4\nloop -\nseq 0\ntrack 0 0 {ch}\npattern\nvoice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\nnote 0 64 80 25 0\n")).unwrap());
        a.go_to(Area::Pattern);
        a.cur_v = 0; a.set_row(0);
        a.toggle_perform(1.0);
        a.pad_down(Button::A, 2.0);
        a.player.drain(2.1);
        a.set_row(5);                                       // (else the one note is next too, on a dark ground)
        let mut c = Canvas::new(view::W, view::H, 2.0);
        view::draw(&mut c, &a, 2.1);
        let (p, k) = (inside(&c, 64), view::col::KEY_WHITE);
        let far: u32 = [16, 8, 0].iter().map(|s| ((p >> s) & 255).abs_diff((k >> s) & 255)).sum();
        assert!(far > 100, "channel {}: {p:06x} on {k:06x}", ch + 1);
    }
}

#[test]
fn many_tracks_on_one_key_are_drawn_too() {
    let mut s = String::from("tracker 1\ntk 63000\nbpm 120\nmeter 4 4\nloop -\nseq 0\n") + &"track 0 0 0\n".repeat(14) + "view 10 11 12 13 14 1 2\npattern\n";
    for i in 0..14 { s += &format!("voice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\nnote 0 {} 80 25 0\n", match i { 9..=11 => 60, 12 | 13 => 61, _ => 72 }); }
    let mut a = App::new(Song::from_text(&s).unwrap());
    a.go_to(Area::Pattern);
    a.cur_v = 9; a.set_row(0);
    assert_eq!(notes(&a).len(), 7);
    frame(&mut a, 1.0, "304_piano_many");
}
