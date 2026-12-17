//! A new note copies the note above it: in this pattern, else the last one of the slots before it in the sequence.
//! With no note above anywhere it gets the column's own velocity and length (tracks page VEL / LEN; Pianoteq starts
//! at 40 % and a beat).

use noteline_core::app::{Area, TrkField};
use noteline_core::model::*;
use noteline_core::{view, App, Canvas, Key, Mods};

fn press(a: &mut App, k: Key) { a.act_down(k, Mods::default(), false, 1.0); a.act_up(k); }
fn hold(a: &mut App, h: Key, keys: &[Key]) {
    a.act_down(h, Mods::default(), false, 1.0);
    for k in keys { a.act_down(*k, Mods::default(), false, 1.0); a.act_up(*k); }
    a.act_up(h);
}
fn frame(a: &mut App, name: &str) {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    a.update(1.0);
    view::draw(&mut c, a, 1.0);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
}
/// Two slots of two patterns, column 1 with one note in the first (vel 55, half a beat), the second empty.
fn two_bars() -> Song {
    let mut s = Song::demo();
    s.patterns.truncate(1);
    for v in s.patterns[0].iter_mut() { v.notes.clear(); v.links.clear(); }
    s.patterns[0][0].notes.insert(key(4.0), Note { midi: 67, vel: 55, len: len_of_pct(12.5), off: key(0.0), fx: vec![] });
    s.patterns.push(s.patterns[0].iter().map(|v| Voice { notes: Default::default(), ..v.clone() }).collect());
    s.seq = vec![0, 1];
    s.loop_range = None;
    s
}

#[test]
fn the_note_above_is_looked_for_in_the_slots_before() {
    let mut a = App::new(two_bars());
    a.seq_cur = 1; a.cur_v = 0; a.set_row(2);
    press(&mut a, Key::X);                                     // add a note
    let n = a.note_at().unwrap().clone();
    assert_eq!((n.midi, n.vel, n.len), (67, 55, len_of_pct(12.5)), "copied from the last note of the slot before");
    // a typed degree picks its octave near that note too
    a.set_row(6);
    press(&mut a, Key::Q);                                     // 1
    assert_eq!(a.note_at().unwrap().vel, 55);
}

#[test]
fn no_note_above_anywhere_takes_the_columns_own_velocity_and_length() {
    let mut a = App::new(two_bars());
    a.song.tracks[1].vel = 40;
    a.song.tracks[1].len = 25.0;
    a.seq_cur = 1; a.cur_v = 1; a.set_row(0);
    press(&mut a, Key::X);
    let n = a.note_at().unwrap().clone();
    assert_eq!((n.vel, n.len), (40, len_of_pct(25.0)));
    // a note below gives its pitch only
    a.seq_cur = 0; a.cur_v = 0; a.set_row(0);
    a.song.tracks[0].vel = 30;
    press(&mut a, Key::X);
    let n = a.note_at().unwrap().clone();
    assert_eq!((n.midi, n.vel), (67, 30));
    assert!(n.len <= len_of_pct(25.0), "never into the note below");
    // the song text keeps them; the plain ones are not written
    let text = a.song.to_text();
    assert!(text.contains("vel 30") && text.contains("vel 40 len 25"), "{text}");
    assert_eq!(Song::from_text(&text).unwrap(), a.song);
    assert!(!Song::demo().to_text().contains(" vel "));
}

#[test]
fn the_tracks_page_sets_vel_and_len() {
    let mut a = App::new(Song::demo());
    a.go_to(Area::Tracks);
    a.trk.cur = 0;
    while a.trk.field != TrkField::Vel { press(&mut a, Key::Right); }
    hold(&mut a, Key::X, &[Key::Down, Key::Down, Key::Down, Key::Left]);   // 80 - 30 - 1
    assert_eq!(a.song.tracks[0].vel, 49);
    press(&mut a, Key::Right);
    assert_eq!(a.trk.field, TrkField::Len);
    hold(&mut a, Key::X, &[Key::Up, Key::Right]);              // a 16th + a beat + a 16th
    assert_eq!(a.song.tracks[0].len, 37.5);
    frame(&mut a, "140_tracks_vel_len");
    press(&mut a, Key::Backspace);
    assert_eq!(a.song.tracks[0].len, 6.25);
    a.undo();
    assert_eq!(a.song.tracks[0].len, 37.5, "an undo step");
}

#[test]
fn pianoteq_starts_at_forty_percent_and_a_beat() {
    let mut a = App::new(Song::demo());
    a.shell.sound_on = true;
    a.shell.au_instruments = vec![("aumu:Pt9q:Mdrt".into(), "Pianoteq 9".into())];
    let ch = a.song.tracks[0].ch;
    a.set_sound_choice(0, SOUNDS.len());
    for t in a.song.tracks.iter().filter(|t| t.ch == ch) { assert_eq!((t.vel, t.len), (40, 25.0)); }
    a.set_sound_choice(0, 1);                                  // a built-in sound: the plain ones again
    assert_eq!((a.song.tracks[0].vel, a.song.tracks[0].len), (DEFAULT_NOTE.vel, pct_of_len(DEFAULT_NOTE.len)));
    assert_eq!((Song::piano_demo().tracks[0].vel, Song::piano_demo().tracks[0].len), (40, 25.0));
}

#[test]
fn note_numbers_in_their_degree_colours() {
    let mut a = App::new(Song::showcase());
    frame(&mut a, "141_degree_colours");
    a.seam = true;
    frame(&mut a, "142_degree_colours_seam");
}

/// A song with Pianoteq on a channel whose columns say nothing of VEL / LEN (saved before they existed, or at the
/// plain values) loads them at Pianoteq's; values set by hand stay, 80 and a 16th too.
#[test]
fn a_pianoteq_song_loads_at_pianoteqs_own() {
    let mut s = Song::piano_demo();
    for t in s.tracks.iter_mut() { (t.vel, t.len) = (DEFAULT_NOTE.vel, pct_of_len(DEFAULT_NOTE.len)); }
    let old: String = s.to_text().lines().map(|l| if l.starts_with("track ") { l.split(" vel ").next().unwrap().to_string() } else { l.to_string() })
        .collect::<Vec<_>>().join("\n");
    assert!(!old.contains(" vel ") && !old.contains(" len "));
    let back = Song::from_text(&old).unwrap();
    assert!(back.tracks.iter().all(|t| (t.vel, t.len) == (40, 25.0)), "Pianoteq's own");
    assert!(!back.to_text().contains(" vel "), "its own are not written");
    // 80 and a 16th set by hand on Pianoteq: written, and kept
    let text = s.to_text();
    assert!(text.contains("vel 80 len 6.25"), "{text}");
    assert_eq!(Song::from_text(&text).unwrap(), s);
}
