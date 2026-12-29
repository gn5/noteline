//! The global transpose (2026-12-08, the PLAY line's TRANSPOSE field): every note column moves by x semitones on top of
//! its root and key fx, drum columns and CC columns never; playback, ENTER, previews, the MIDI export and the piano's
//! "sent" marks follow; the song text keeps it (only when not 0); undo covers it. A note pushed past 0–127 is dropped,
//! as a root pushing it there already was.
use noteline_core::app::{Area, Field};
use noteline_core::model::*;
use noteline_core::player::{Player, PlayMode};
use noteline_core::{view, App, Canvas, Key, MidiEvent, Mods};

/// `tracks` = the track lines' tails (after "track "), each pattern = its voices' lines split by "|".
fn song(transpose: i32, tracks: &[&str], pats: &[&str]) -> Song {
    let mut s = format!("tracker 1\nbpm 120\nloop -\nseq {}\n", (0..pats.len()).map(|p| p.to_string()).collect::<Vec<_>>().join(" "));
    if transpose != 0 { s += &format!("transpose {transpose}\n"); }
    for t in tracks { s += &format!("track {t}\n"); }
    let rows = (0..16).map(|r| r.to_string()).collect::<Vec<_>>().join(" ");
    for p in pats {
        s += "pattern\n";
        for v in p.split('|') { s += &format!("voice\nrows {rows}\n{}\n", v.trim()); }
    }
    Song::from_text(&s).unwrap_or_else(|| panic!("bad song:\n{s}"))
}
fn run(s: &Song, secs: f64) -> Vec<MidiEvent> {
    let mut p = Player::new();
    p.start(s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let mut out = vec![]; let mut now = 0.0;
    while now < secs { now += 0.001; p.schedule(s, now); out.extend(p.drain(now)); }
    out
}
/// (channel, key) of each note-on, in order.
fn ons(ev: &[MidiEvent]) -> Vec<(u8, u8)> { ev.iter().filter(|e| e.is_on()).map(|e| (e.msg[0] & 15, e.msg[1])).collect() }
fn ccs(ev: &[MidiEvent]) -> Vec<(u8, u8, u8)> { ev.iter().filter(|e| e.msg[0] & 0xF0 == 0xB0).map(|e| (e.msg[0] & 15, e.msg[1], e.msg[2])).collect() }

/// A melodic column in D (ch 0), a drum column (ch 9, the built-in kit), a CC 74 column (ch 0).
const TRACKS: [&str; 3] = ["0 2 0", "13 0 9 sound drums", "0 0 0 cc 74"];
const PAT: &str = "note 0 60 80 6.25 0\nnote 4 64 80 6.25 0\nnote 8 67 80 6.25 0 | note 0 36 80 6.25 0\nnote 4 38 80 6.25 0\nnote 8 42 80 6.25 0 | point 0 20 0\npoint 8 100 0";

#[test]
fn playback_moves_note_columns_but_never_drums_or_ccs() {
    let plain = run(&song(0, &TRACKS, &[PAT]), 2.0);
    let up = run(&song(3, &TRACKS, &[PAT]), 2.0);
    let down = run(&song(-24, &TRACKS, &[PAT]), 2.0);
    let melodic = |ev: &[MidiEvent]| ons(ev).into_iter().filter(|(c, _)| *c == 0).map(|(_, k)| k).collect::<Vec<_>>();
    let drums = |ev: &[MidiEvent]| ons(ev).into_iter().filter(|(c, _)| *c == 9).map(|(_, k)| k).collect::<Vec<_>>();
    assert_eq!(melodic(&plain), vec![62, 66, 69], "60 64 67 in D");
    assert_eq!(melodic(&up), vec![65, 69, 72], "three semitones up, on top of the root");
    assert_eq!(melodic(&down), vec![38, 42, 45], "two octaves down");
    assert_eq!(drums(&up), drums(&plain), "the drums never move");
    assert_eq!(drums(&down), vec![36, 38, 42]);
    assert_eq!(ccs(&up), ccs(&plain), "CC columns untouched");
    // every note-off pairs with its note-on: nothing left hanging
    for ev in [&plain, &up, &down] {
        let offs: Vec<(u8, u8)> = ev.iter().filter(|e| e.is_note() && !e.is_on()).map(|e| (e.msg[0] & 15, e.msg[1])).collect();
        let mut a = ons(ev); a.sort(); let mut b = offs; b.sort();
        assert_eq!(a, b);
    }
}

#[test]
fn a_key_fx_and_the_transpose_stack() {
    // C major column; the second note carries a key fx to F major: everything after it is in F, then + 2 on top
    let k = ton_val(5, 0);
    let pat = format!("note 0 60 80 6.25 0\nnote 4 60 80 6.25 0 T {k}\nnote 8 64 80 6.25 0");
    let plain = ons(&run(&song(0, &["0 0 0"], &[&pat]), 2.0));
    let up = ons(&run(&song(2, &["0 0 0"], &[&pat]), 2.0));
    assert_eq!(plain, vec![(0, 60), (0, 65), (0, 69)]);
    assert_eq!(up, vec![(0, 62), (0, 67), (0, 71)]);
    // the key fx carries into the next slot, the transpose with it
    let two = ons(&run(&song(-1, &["0 0 0"], &[&pat, "note 0 60 80 6.25 0"]), 4.0));
    assert_eq!(two.last(), Some(&(0, 64)), "F in the next bar, a semitone down: {two:?}");
}

#[test]
fn past_the_midi_range_a_note_is_dropped() {
    let ev = run(&song(5, &["0 0 0"], &["note 0 124 80 6.25 0\nnote 4 60 80 6.25 0"]), 2.0);
    assert_eq!(ons(&ev), vec![(0, 65)], "124 + 5 = 129: not sent; the other one is");
    assert!(ev.iter().all(|e| !e.is_note() || e.msg[1] == 65), "and no note-off for it either");
    let ev = run(&song(-24, &["0 0 0"], &["note 0 10 80 6.25 0\nnote 4 60 80 6.25 0"]), 2.0);
    assert_eq!(ons(&ev), vec![(0, 36)]);
}

/// The MIDI export's note-ons, (channel, key), read back from the file.
fn export_ons(s: &Song) -> Vec<(u8, u8)> {
    let b = noteline_core::library::export_midi(s);
    assert_eq!(&b[..4], b"MThd");
    let mut i = 14 + 8;                                          // the header, then "MTrk" + its length
    let mut out = vec![];
    let mut status = 0u8;
    let vlq = |i: &mut usize| { let mut v = 0u32; loop { let x = b[*i]; *i += 1; v = v << 7 | (x & 0x7f) as u32; if x & 0x80 == 0 { return v; } } };
    while i < b.len() {
        vlq(&mut i);
        if b[i] & 0x80 != 0 { status = b[i]; i += 1; }
        match status {
            0xFF => { i += 1; let n = vlq(&mut i) as usize; i += n; }
            0xF0 | 0xF7 => { let n = vlq(&mut i) as usize; i += n; }
            s if s & 0xF0 == 0xC0 || s & 0xF0 == 0xD0 => i += 1,
            s => { if s & 0xF0 == 0x90 && b[i + 1] > 0 { out.push((s & 15, b[i])); } i += 2; }
        }
    }
    out
}

#[test]
fn the_midi_export_follows() {
    let plain = export_ons(&song(0, &TRACKS, &[PAT]));
    let up = export_ons(&song(7, &TRACKS, &[PAT]));
    assert_eq!(plain.len(), 6);
    let want: Vec<(u8, u8)> = plain.iter().map(|(c, k)| (*c, if *c == 9 { *k } else { k + 7 })).collect();
    assert_eq!(up, want);
}

struct User { app: App, now: f64 }
impl User {
    fn new(song: Song) -> User { User { app: App::new(song), now: 1.0 } }
    fn key(&mut self, holds: &[Key], taps: &[Key]) {
        for h in holds { self.app.key_down(*h, Mods::default(), false, self.now); }
        for t in taps { self.app.key_down(*t, Mods::default(), false, self.now); self.app.key_up(*t); }
        for h in holds.iter().rev() { self.app.key_up(*h); }
        self.now += 0.5;
    }
    fn undo(&mut self) { self.app.key_down(Key::Z, Mods { cmd: true, ..Mods::default() }, false, self.now); self.app.key_up(Key::Z); self.now += 0.5; }
    fn field(&mut self, f: Field) {
        self.app.go_to(Area::Play);
        for _ in 0..20 { if self.app.seq_field == Some(f) { return; } self.key(&[], &[Key::Semicolon]); }
        panic!("no field {f:?}");
    }
    fn heard(&mut self) -> Vec<(u8, u8)> { let ev = self.app.player.drain(f64::MAX); ons(&ev) }
}

#[test]
fn the_play_line_field_edits_and_undo_takes_it_back() {
    let mut u = User::new(song(0, &TRACKS, &[PAT]));
    u.field(Field::Transpose);
    u.key(&[Key::D], &[Key::Semicolon, Key::Semicolon]);       // D + → twice: +2
    assert_eq!(u.app.song.transpose, 2);
    u.key(&[Key::D], &[Key::L]);                                // D + ↑: an octave
    assert_eq!(u.app.song.transpose, 14);
    u.key(&[Key::D], &[Key::L]);
    assert_eq!(u.app.song.transpose, MAX_TRANSPOSE, "no more than two octaves");
    u.key(&[Key::D], &[Key::K, Key::K, Key::K, Key::K, Key::K]);
    assert_eq!(u.app.song.transpose, -MAX_TRANSPOSE);
    u.key(&[], &[Key::Backspace]);
    assert_eq!(u.app.song.transpose, 0, "BKSP: none");
    u.undo();
    assert_eq!(u.app.song.transpose, -MAX_TRANSPOSE, "undo brings it back");
    u.undo();
    assert_eq!(u.app.song.transpose, MAX_TRANSPOSE, "a held D + arrows is one step: back to before the ↓s");
    // drawn at the right end of the PLAY line, the field boxed
    u.field(Field::Transpose);
    u.key(&[], &[Key::Backspace]);
    u.key(&[Key::D], &[Key::Semicolon, Key::Semicolon, Key::Semicolon]);
    assert_eq!(u.app.song.transpose, 3);
    let mut c = Canvas::new(view::W, view::H, 2.0);
    u.app.update(u.now);
    view::draw(&mut c, &u.app, u.now);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write("../target/frames/220_transpose.png", c.to_png()).unwrap();
}

#[test]
fn enter_and_previews_follow_but_not_on_drums() {
    let mut u = User::new(song(3, &TRACKS, &[PAT]));
    u.app.go_to(Area::Pattern);
    u.app.cur_v = 0;
    u.app.set_row(0);
    u.key(&[], &[Key::Enter]);
    assert_eq!(u.heard(), vec![(0, 65)], "ENTER: 60 in D, three up");
    assert_eq!(u.app.sent_pitch(), Some(65), "the status line and the piano's outlined mark say what is sent");
    assert_eq!(u.app.cursor_notes().first().map(|n| (n.track, n.rel, n.sent)), Some((0, 60, 65)), "the piano: degrees as written, the top quarter sent");
    u.key(&[], &[Key::Space]);                                  // let the latch go
    u.app.player.drain(f64::MAX);
    u.app.cur_v = 1; u.app.set_row(0);
    u.key(&[], &[Key::Enter]);
    assert_eq!(u.heard(), vec![(9, 36)], "the kick stays a kick");
    assert_eq!(u.app.sent_pitch(), Some(36));
    u.key(&[], &[Key::Space]);
    u.app.player.drain(f64::MAX);
    // an edit's preview (D + → on the note): the next degree up, moved too
    u.app.cur_v = 0; u.app.set_row(0);
    u.key(&[Key::D], &[Key::Semicolon]);
    let h = u.heard();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0].1 as i32, u.app.note_at().unwrap().midi + 2 + 3, "{h:?}");
}

#[test]
fn the_song_text_keeps_it() {
    let s = song(-5, &TRACKS, &[PAT]);
    assert_eq!(s.transpose, -5);
    let t = s.to_text();
    assert!(t.lines().any(|l| l == "transpose -5"), "{t}");
    assert_eq!(Song::from_text(&t).unwrap(), s);
    let z = song(0, &TRACKS, &[PAT]);
    assert!(!z.to_text().contains("transpose"), "0 is not written");
    assert_ne!(s, z, "a transposed song is another song (the unsaved mark, undo)");
    // out of range comes back in range; an older song (no line) is at 0
    let far = Song::from_text(&t.replace("transpose -5", "transpose 99")).unwrap();
    assert_eq!(far.transpose, MAX_TRANSPOSE);
    // older builds skip lines they don't know (the parser's catch-all), the way this one skips a newer one's
    assert!(Song::from_text(&t.replace("transpose -5", "someday 3 4")).is_some());
    // the shift each column gets
    assert_eq!((s.shift_of(0), s.shift_of(1), s.shift_of(2)), (-5, 0, 0));
    assert_eq!((s.shift_of_ch(0), s.shift_of_ch(9)), (-5, 0));
}
