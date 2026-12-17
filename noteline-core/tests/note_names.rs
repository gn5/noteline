//! NOTES on the PLAY line (2026-12-12): each note's name as heard (D5, Cb3) written where its fx labels go, with the
//! column's root, its key fx and the global transpose in; drum columns keep their fx, and so does the cursor's column
//! while the cursor is on its fx.
use noteline_core::app::{Area, Field};
use noteline_core::model::*;
use noteline_core::{view, App, Canvas, Key, Mods};

#[test]
fn names_are_spelt_in_their_key() {
    let (maj, min) = (0, 1);
    assert_eq!(spell(0, 60, 0, maj), "C4");
    assert_eq!(spell(4, 66, 2, maj), "F#4", "the 3rd of D major");
    assert_eq!(spell(3, 65, 2, min), "F4", "the 3b of D minor");
    assert_eq!(spell(8, 70, 2, min), "Bb4");
    assert_eq!(spell(11, 68, 9, min), "G#4", "A minor's raised 7th");
    assert_eq!(spell(11, 72, 1, min), "B#4", "C# minor's raised 7th: a B#, not a C (B#4 sounds as C5)");
    assert_eq!(spell(5, 66, 1, maj), "Gb4", "the 4th of Db major");
    assert_eq!(spell(8, 59, 3, min), "Cb4", "the 6b of Eb minor: Cb4 sounds as B3");
    assert_eq!(spell(6, 68, 2, maj), "Ab4", "a 5b is a fifth, flattened");
    assert_eq!(spell(0, 21, 9, maj), "A0");
    assert_eq!(spell(0, 0, 0, maj), "C-1");
}

/// A D major column: D E F#, then a key fx to Bb minor (its 1 3b 5), and a drum column with a retrigger.
fn song() -> Song {
    let s = "tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0\ntrack 0 2 0\ntrack 0 0 9 sound drums\n\
             pattern\nvoice\nrows 0 2 4 6 8 10 12 14\nnote 0 60 80 12.5 0\nnote 2 62 80 12.5 0\nnote 4 64 80 12.5 0\n\
             note 8 60 80 12.5 0 T 321\nnote 10 63 80 12.5 0\nnote 12 67 80 12.5 0 R 2\n\
             voice\nrows 0 4 8 12\nnote 0 60 90 6.25 0 R 3\n";
    Song::from_text(s).expect("the song")
}

struct User { app: App, now: f64 }
impl User {
    fn key(&mut self, k: Key) { self.app.key_down(k, Mods::default(), false, self.now); self.app.key_up(k); self.now += 0.25; }
    fn frame(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
}

#[test]
fn the_notes_field_writes_names_over_the_fx() {
    let mut u = User { app: App::new(song()), now: 1.0 };
    u.app.go_to(Area::Play);
    for _ in 0..20 { if u.app.seq_field == Some(Field::Names) { break; } u.key(Key::Semicolon); }
    assert_eq!(u.app.seq_field, Some(Field::Names), "a field of the PLAY line");
    u.app.key_down(Key::D, Mods::default(), false, u.now);
    u.app.key_down(Key::Right, Mods::default(), false, u.now); u.app.key_up(Key::Right);
    u.app.key_up(Key::D);
    assert!(u.app.names);
    u.app.song.transpose = -2;
    u.frame("234_note_names");                      // C4 D4 E4 · then G#4 B4 D#5 (Bb minor down a tone: G# minor)
    // the cursor on the column's fx: its fx come back there
    u.app.go_to(Area::Pattern);
    u.app.cur_v = 0; u.app.set_row(6);
    u.app.cur_fx = Some(0);
    u.frame("235_note_names_fx");
    // kept in the session, not in the song
    let text = u.app.session_text();
    let mut b = App::new(song());
    assert!(b.restore_session(&text, 1.0, &|_| None));
    assert!(b.names);
    assert!(!u.app.song.to_text().contains("names"));
}
