//! Repeats and jumps on the sequence (2026-12-12): marks on the slots (`‖:` `:‖`×n, endings, Segno, Coda, To Coda, Fine,
//! D.C. / D.S.) put on with the marks map (B, pad RT, on the SEQ list), kept in the song and its undo, drawn by the slots,
//! and followed by playback and the MIDI export.
use noteline_core::app::Area;
use noteline_core::model::*;
use noteline_core::{library, view, App, Canvas, Key, Mods};

/// Six slots, each its own pattern with one note: 60 + the slot number on its first row.
fn song() -> Song {
    let mut s = String::from("tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0 1 2 3 4 5\ntrack 0 0 0\n");
    for i in 0..6 { s += &format!("pattern\nvoice\nrows 0 4 8 12\nnote 0 {} 80 25 0\n", 60 + i); }
    Song::from_text(&s).unwrap()
}

struct User { app: App, now: f64 }
impl User {
    fn new() -> User { let mut u = User { app: App::new(song()), now: 1.0 }; u.app.go_to(Area::Sequence); u }
    fn key(&mut self, k: Key) { self.app.key_down(k, Mods::default(), false, self.now); self.app.key_up(k); self.now += 0.25; }
    fn keys(&mut self, ks: &[Key]) { for k in ks { self.key(*k); } }
    fn frame(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
}

/// The note-ons of a standard MIDI file, in order: their pitches.
fn midi_pitches(b: &[u8]) -> Vec<u8> {
    let mut i = 14 + 8;
    let mut out = vec![];
    let mut status = 0u8;
    let vlq = |i: &mut usize| { let mut v = 0u32; loop { let x = b[*i]; *i += 1; v = (v << 7) | (x & 0x7f) as u32; if x & 0x80 == 0 { return v; } } };
    while i < b.len() {
        vlq(&mut i);
        if b[i] == 0xFF { i += 2; let n = vlq(&mut i); i += n as usize; continue; }
        if b[i] & 0x80 != 0 { status = b[i]; i += 1; }
        let n = if matches!(status & 0xF0, 0xC0 | 0xD0) { 1 } else { 2 };
        if status & 0xF0 == 0x90 && b[i + 1] > 0 { out.push(b[i]); }
        i += n;
    }
    out
}
fn played(s: &Song) -> Vec<u8> { midi_pitches(&library::export_midi(s)).into_iter().map(|p| p - 60).collect() }

#[test]
fn the_marks_map_puts_repeats_and_jumps_on_the_slots() {
    let mut u = User::new();
    assert_eq!(played(&u.app.song), vec![0, 1, 2, 3, 4, 5]);
    // slot 1: B opens the map on ‖:, → to the plain :‖, D puts it on
    u.keys(&[Key::K]);
    assert_eq!(u.app.seq_cur, 1);
    u.key(Key::B);
    assert_eq!(u.app.marks_map, Some((0, 0)));
    u.keys(&[Key::Semicolon, Key::D]);
    assert_eq!(u.app.song.mark(1).end, 2);
    // slots 2-3 selected: ‖: goes on the first, :‖ ×3 on the last
    u.key(Key::Escape);
    assert!(u.app.marks_map.is_none());
    u.keys(&[Key::K]);
    u.app.key_down(Key::S, Mods::default(), false, u.now); u.key(Key::K); u.app.key_up(Key::S);
    u.key(Key::B);
    u.key(Key::D);                                             // ‖: on slot 2
    u.keys(&[Key::Semicolon, Key::Semicolon, Key::D]);        // :‖ ×3 on slot 3
    assert!(u.app.song.mark(2).start && u.app.song.mark(3).end == 3);
    // slot 4: Fine; slot 5: D.C. al Fine
    u.key(Key::X);
    u.keys(&[Key::K]);
    u.key(Key::B);
    u.keys(&[Key::K, Key::K, Key::Semicolon, Key::Semicolon, Key::Semicolon, Key::D]);   // SIGN row, the 4th: Fine
    assert!(u.app.song.mark(4).fine);
    u.key(Key::X);
    u.keys(&[Key::K]);
    u.key(Key::B);
    u.keys(&[Key::K, Key::K, Key::K, Key::Semicolon, Key::D]);                           // D.C. al Fine
    assert_eq!(u.app.song.mark(5).jump, Jump::DcFine);
    u.frame("231_marks_map");
    u.key(Key::X);
    u.frame("232_marks_on_the_seq");
    // played: 0 1 twice, 2 3 three times, 4 5, then from the start to Fine (repeats once)
    assert_eq!(played(&u.app.song), vec![0, 1, 0, 1, 2, 3, 2, 3, 2, 3, 4, 5, 0, 1, 2, 3, 4]);
    // kept in the song text; undo takes the last mark back
    let again = Song::from_text(&u.app.song.to_text()).unwrap();
    assert_eq!(again.marks, u.app.song.marks);
    u.app.key_down(Key::Z, Mods { cmd: true, ..Default::default() }, false, u.now); u.app.key_up(Key::Z);
    assert_eq!(u.app.song.mark(5).jump, Jump::None, "undo");
    // D on a cell it has: off again; BKSP clears the slot
    u.keys(&[Key::L, Key::L, Key::L, Key::L]);
    assert_eq!(u.app.seq_cur, 1);
    u.key(Key::B);
    assert_eq!(u.app.marks_map, Some((0, 1)), "opens on the slot's own mark");
    u.key(Key::D);
    assert_eq!(u.app.song.mark(1).end, 0);
    u.key(Key::D);
    u.key(Key::Backspace);
    assert!(u.app.song.mark(1).is_none());
    // another key closes the map and does its own job
    u.key(Key::Z);
    assert!(u.app.marks_map.is_none());
    assert_eq!(u.app.song.seq.len(), 7, "Z: a copy of the slot");
}

#[test]
fn playback_follows_the_marks_and_a_loop_ignores_them() {
    let mut s = song();
    for (i, t) in [(1, ":|2"), (3, "e1"), (3, ":|2"), (4, "e2")] { s.mark_mut(i).read(t); }
    // 0 1 0 1 2 [1. 3 :‖] [2. 4] 5: the second half (2-) from just after slot 1's :‖
    assert_eq!(played(&s), vec![0, 1, 0, 1, 2, 3, 2, 4, 5]);
    assert_eq!(s.route(), vec![0, 1, 0, 1, 2, 3, 2, 4, 5]);
    // the player: bar by bar as the export
    let mut p = noteline_core::player::Player::new();
    p.start_at(&s, 0, 0.0, 0.0);
    let bar = s.step_dur() * 16.0;
    let mut slots = vec![];
    for i in 0..12 { let t = i as f64 * bar + bar / 2.0; p.schedule(&s, t); slots.push(p.now_playing(t).unwrap().slot); }
    assert_eq!(slots, vec![0, 1, 0, 1, 2, 3, 2, 4, 5, 0, 1, 0], "and round again from the start");
    // a loop range plays its slots straight
    s.loop_range = Some((2, 4));
    let mut p = noteline_core::player::Player::new();
    p.start(&s, 2, 0, noteline_core::player::PlayMode::LoopSeq, 0, 0.0);
    let mut slots = vec![];
    for i in 0..5 { let t = 0.05 + i as f64 * bar + bar / 2.0; p.schedule(&s, t); slots.push(p.now_playing(t).unwrap().slot); }
    assert_eq!(slots, vec![2, 3, 4, 2, 3]);
    // a host's bar 6 is the second time through slot 2
    assert_eq!(p.place_for_bar(&{ let mut s = s.clone(); s.loop_range = None; s }, 6).0, 2);
}

#[test]
fn slots_inserted_and_deleted_keep_their_marks() {
    let mut u = User::new();
    u.app.song.mark_mut(3).read(":|2");
    u.app.song.mark_mut(0).read("segno");
    // a copy of slot 1 under it (Z): slot 3's mark goes with it to 4
    u.key(Key::K);
    u.key(Key::Z);
    assert_eq!(u.app.song.seq.len(), 7);
    assert_eq!(u.app.song.mark(4).end, 2);
    assert!(u.app.song.mark(0).segno);
    // deleted: its marks go
    assert_eq!(u.app.seq_cur, 2, "on the copy");
    for _ in 0..2 { u.key(Key::K); }
    assert_eq!(u.app.seq_cur, 4);
    u.key(Key::Backspace);
    assert!(u.app.song.marks.iter().all(|m| m.end == 0));
}

#[test]
fn play_mode_steps_through_the_repeats() {
    // 0 :‖ 1 2 (slot 0 repeated, then on): A walks 0 0 1 2, Y back up the same way
    let mut s = song();
    s.mark_mut(0).read(":|2");
    let mut u = User { app: App::new(s), now: 1.0 };
    u.app.go_to(Area::Pattern);
    u.app.cur_v = 0; u.app.set_row(0);
    u.key(Key::H);
    let mut heard = vec![];
    for _ in 0..4 {
        u.app.key_down(Key::D, Mods::default(), false, u.now); u.app.key_up(Key::D); u.now += 0.25;
        heard.push(u.app.player.latched.iter().map(|l| l.pitch - 60).max().unwrap());
    }
    assert_eq!(heard, vec![0, 0, 1, 2], "slot 0 twice");
    // back up: 2, 1, then the second time through 0 (A from there goes on to 1, not back again)
    for _ in 0..2 { u.key(Key::F); }
    assert_eq!(u.app.view_slot(), 1);
    u.key(Key::F);
    assert_eq!(u.app.view_slot(), 0);
    u.app.key_down(Key::D, Mods::default(), false, u.now); u.app.key_up(Key::D);
    assert_eq!(u.app.view_slot(), 1, "the second pass goes on");
}

#[test]
fn the_pad_opens_it_with_rt() {
    let mut u = User::new();
    u.app.pad_down(noteline_core::pad::Button::RT, u.now); u.app.pad_up(noteline_core::pad::Button::RT, u.now + 0.05);
    assert!(u.app.marks_map.is_some(), "RT on the SEQ list");
    u.app.song.mark_mut(2).read(":|2");
    u.app.pad_down(noteline_core::pad::Button::Right, u.now); u.app.pad_up(noteline_core::pad::Button::Right, u.now);
    u.frame("233_marks_help_pad");
    u.app.pad_down(noteline_core::pad::Button::Left, u.now); u.app.pad_up(noteline_core::pad::Button::Left, u.now);
    u.app.pad_down(noteline_core::pad::Button::A, u.now + 0.1); u.app.pad_up(noteline_core::pad::Button::A, u.now + 0.15);
    assert!(u.app.song.mark(0).start, "A puts the mark on");
    u.app.pad_down(noteline_core::pad::Button::B, u.now + 0.2); u.app.pad_up(noteline_core::pad::Button::B, u.now + 0.25);
    assert!(u.app.marks_map.is_none(), "B closes it");
}
