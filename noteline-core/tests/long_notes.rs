//! Notes longer than a whole note (2026-12-15): a song keeps them, they sound all the way, and C grows past a whole
//! note on a fresh press, as it goes past the next note. Loading used to cut them to 100 %.
use noteline_core::model::*;
use noteline_core::{App, Key, Mods};

fn held(pct: f64, bars: usize) -> Song {
    let mut s = format!("tracker 1\ntk 63000\nbpm 120\nseq {}\ntrack 0 0 0\n", (0..bars).map(|i| i.to_string()).collect::<Vec<_>>().join(" "));
    for b in 0..bars { s += "pattern\nvoice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n"; if b == 0 { s += &format!("note 0 60 80 {pct} 0\n"); } }
    Song::from_text(&s).unwrap()
}
fn len(a: &App) -> f64 { pct_of_len(a.song.patterns[0][0].notes[&0].len) }

#[test]
fn a_song_keeps_a_note_of_four_bars() {
    let s = held(400.0, 6);
    assert_eq!(s.patterns[0][0].notes[&0].len, 4 * WHOLE);
    let again = Song::from_text(&s.to_text()).unwrap();
    assert_eq!(again.patterns[0][0].notes[&0].len, 4 * WHOLE, "saved and loaded");
    assert_eq!(held(5000.0, 1).patterns[0][0].notes[&0].len, MAX_LEN, "there is still a limit");
}

#[test]
fn it_sounds_to_its_end() {
    let mut a = App::new(held(400.0, 6));
    a.act_down(Key::Space, Mods::default(), false, 0.0);
    let (mut now, mut on, mut off) = (0.0, None, None);
    while now < 11.0 {
        a.player.schedule(&a.song, now);
        for e in a.player.drain(now) {
            if e.msg[0] & 0xf0 == 0x90 && e.msg[1] == 60 { on.get_or_insert(e.t); }
            if e.msg[0] & 0xf0 == 0x80 && e.msg[1] == 60 { off.get_or_insert(e.t); }
        }
        now += 0.01;
    }
    let d = off.expect("its note-off") - on.expect("its note-on");
    assert!((d - 8.0).abs() < 0.02, "four bars at 120 bpm are 8 s: {d}");
}

#[test]
fn c_grows_past_a_whole_note_on_a_fresh_press_only() {
    let mut a = App::new(held(90.0, 2));
    let d = Mods::default();
    a.set_row(0);
    a.act_down(Key::C, d, false, 1.0);
    for i in 0..5 { a.act_down(Key::Up, d, i > 0, 1.0 + i as f64 * 0.05); }
    assert_eq!(len(&a), 100.0, "held down it stops at a whole note");
    a.act_up(Key::Up);
    a.act_down(Key::Up, d, false, 2.0);
    a.act_up(Key::Up);
    assert!(len(&a) > 100.0, "a fresh press goes on: {}", len(&a));
    for i in 0..200 { a.act_down(Key::Up, d, false, 3.0 + i as f64 * 0.05); a.act_up(Key::Up); }
    assert_eq!(len(&a), 800.0, "up to eight whole notes");
    a.act_up(Key::C);
}
