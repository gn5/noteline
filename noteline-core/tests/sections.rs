//! Sections of the sequence: coloured bookmarks over runs of slots in the SEQ list, folded into one row or open.
//! Keyboard F + → / ← / ↑↓ and F tapped on the sequence (pad: Y), the SEQUENCE cross (pad: RB + B), D / A then X.

use noteline_core::app::Area;
use noteline_core::model::*;
use noteline_core::pad::Button::{self, *};
use noteline_core::{view, App, Canvas, Key, Mods};

struct User { app: App, now: f64 }
impl User {
    fn new(song: Song) -> User { let mut app = App::new(song); app.go_to(Area::Sequence); User { app, now: 1.0 } }
    fn kb(&mut self, holds: &[Key], taps: &[Key]) {
        for h in holds { self.app.key_down(*h, Mods::default(), false, self.now); }
        for t in taps { self.app.key_down(*t, Mods::default(), false, self.now); self.app.key_up(*t); }
        for h in holds.iter().rev() { self.app.key_up(*h); }
    }
    fn pad(&mut self, holds: &[Button], taps: &[Button]) {
        for h in holds { self.app.pad_down(*h, self.now); }
        for t in taps { self.app.pad_down(*t, self.now); self.app.pad_up(*t, self.now); }
        for h in holds.iter().rev() { self.app.pad_up(*h, self.now); }
    }
    fn starts(&self) -> Vec<usize> { self.app.song.sections.iter().map(|s| s.start).collect() }
}

#[test]
fn every_song_has_a_section_and_the_text_keeps_them() {
    let s = Song::metal_demo();
    assert_eq!(s.sections, vec![FIRST_SECTION]);
    assert!(!s.to_text().contains("section"), "one plain section: nothing written");
    let mut x = Song::showcase();
    x.sections[2].fold = true;
    let back = Song::from_text(&x.to_text()).unwrap();
    assert_eq!(back.sections, x.sections);
    // an old song: one section; a broken one: put right
    let old = Song::from_text(&Song::metal_demo().to_text()).unwrap();
    assert_eq!(old.sections, vec![FIRST_SECTION]);
    let bad = x.to_text().replace("section 0 0", "section 3 0").replace("section 6 3", "section 99 3");
    let b = Song::from_text(&bad).unwrap();
    assert_eq!(b.sections[0].start, 0);
    assert!(b.sections.iter().all(|s| s.start < b.seq.len()));
}

#[test]
fn slots_added_and_removed_keep_the_sections_in_place() {
    let mut s = Song::showcase();                       // starts 0 1 3 4 5 6 (intro verse chorus verse chorus bridge)
    s.insert_slots(3, &[0], true);                      // above the chorus, into it
    assert_eq!(s.sections.iter().map(|x| x.start).collect::<Vec<_>>(), vec![0, 1, 3, 5, 6, 7]);
    s.insert_slots(3, &[0], false);                     // there again, into the verse above
    assert_eq!(s.sections.iter().map(|x| x.start).collect::<Vec<_>>(), vec![0, 1, 4, 6, 7, 8]);
    s.remove_slots(1, 4);                               // the verse and the chorus's first slot
    assert_eq!(s.sections.iter().map(|x| x.start).collect::<Vec<_>>(), vec![0, 1, 2, 3, 4]);
    assert_eq!(s.section_span(1), (1, 1));
}

#[test]
fn f_and_arrows_make_colour_and_remove_sections() {
    let mut u = User::new(Song::showcase());
    u.kb(&[], &[Key::K, Key::K]);                       // slot 2 (a verse's second)
    assert_eq!(u.app.seq_cur, 2);
    u.kb(&[Key::F], &[Key::Semicolon]);                 // a section starts here
    assert_eq!(u.starts(), vec![0, 1, 2, 3, 4, 5, 6]);
    let c = u.app.song.sections[2].color;
    u.kb(&[Key::F], &[Key::Semicolon]);                 // again: its next colour
    assert_eq!(u.app.song.sections[2].color, (c + 1) % SECTION_COLORS);
    u.kb(&[Key::F], &[Key::J]);                         // ←: joins the one above
    assert_eq!(u.starts(), vec![0, 1, 3, 4, 5, 6]);
    u.app.undo();                                       // undo steps
    assert_eq!(u.starts(), vec![0, 1, 2, 3, 4, 5, 6]);
    u.kb(&[Key::F], &[Key::K]);                         // ↓: the next section
    assert_eq!(u.app.seq_cur, 3);
    u.kb(&[Key::F], &[Key::L, Key::L]);                 // ↑ ↑
    assert_eq!(u.app.seq_cur, 1);
    u.app.seq_cur = 0;
    u.kb(&[Key::F], &[Key::J]);                         // the first can't go
    assert_eq!(u.app.song.sections.len(), 7);
    // the pad: Y + D-pad does the same
    let mut p = User::new(Song::showcase());
    p.pad(&[], &[Down, Down]);
    p.pad(&[Y], &[Right]);
    assert_eq!(p.starts(), vec![0, 1, 2, 3, 4, 5, 6]);
}

#[test]
fn a_folded_section_is_one_row() {
    let mut u = User::new(Song::showcase());
    u.kb(&[], &[Key::K]);                               // the first verse (slots 1, 2)
    u.kb(&[], &[Key::F]);                               // F tapped: fold
    assert!(u.app.song.sections[1].fold);
    assert_eq!(u.app.seq_rows().len(), 6);
    u.kb(&[], &[Key::K]);                               // ↓ goes past both slots
    assert_eq!(u.app.seq_cur, 3);
    u.kb(&[], &[Key::L]);
    assert_eq!(u.app.seq_cur, 1);
    assert_eq!(u.app.seq_sel(), (1, 2), "selected whole");
    u.kb(&[Key::S], &[Key::K]);                         // select it and the chorus
    assert_eq!(u.app.seq_sel(), (1, 3));
    u.kb(&[], &[Key::Backspace]);                       // delete: three slots
    assert_eq!(u.app.song.seq.len(), 4);
    assert_eq!(u.starts(), vec![0, 1, 2, 3]);
    u.app.undo();
    assert_eq!(u.app.song.seq.len(), 7);
    u.app.seq_cur = 1; u.app.seq_anchor = None;
    u.kb(&[], &[Key::F]);                               // open again
    assert!(!u.app.song.sections[1].fold);
    u.kb(&[], &[Key::F]);
    let mut c = Canvas::new(view::W, view::H, 2.0);
    u.app.update(u.now);
    view::draw(&mut c, &u.app, u.now);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write("../target/frames/120_sections.png", c.to_png()).unwrap();
}

#[test]
fn the_sequence_cross_copies_and_adds_patterns() {
    let mut u = User::new(Song::showcase());
    u.pad(&[], &[Down, Down, Down]);                    // slot 3, the chorus
    let (n, pats) = (u.app.song.seq.len(), u.app.song.patterns.len());
    let chorus = u.app.song.patterns[u.app.song.seq[3]].clone();
    // RB + B, ↓ ↓ (copy below ×2), let go of B
    u.app.pad_down(RB, u.now); u.app.pad_down(B, u.now);
    u.pad(&[], &[Down, Down]);
    u.app.pad_up(B, u.now); u.app.pad_up(RB, u.now);
    assert_eq!(u.app.song.seq.len(), n + 2);
    assert_eq!(u.app.song.patterns.len(), pats + 2);
    assert_eq!(u.app.song.patterns[u.app.song.seq[4]], chorus);
    assert_eq!(u.app.song.seq[4], pats, "a new pattern, not the same one");
    assert_eq!(u.app.seq_cur, 4, "the cursor on the copies");
    assert_eq!(u.app.song.section_of(5), u.app.song.section_of(3), "in the chorus");
    // ← new above: an empty pattern over the selection
    u.app.pad_down(RB, u.now); u.app.pad_down(B, u.now);
    u.pad(&[], &[Left]);
    u.app.pad_up(B, u.now); u.app.pad_up(RB, u.now);
    assert_eq!(u.app.song.seq.len(), n + 3);
    let p = &u.app.song.patterns[u.app.song.seq[u.app.seq_cur]];
    assert!(p.iter().all(|v| v.notes.is_empty()), "empty");
    // undo takes each back
    u.app.undo(); u.app.undo();
    assert_eq!(u.app.song.seq.len(), n);
    // A then X: a copy under it; the keyboard's D the same
    let mut a = User::new(Song::showcase());
    a.pad(&[], &[Down]);
    a.pad(&[A], &[X]);
    let mut k = User::new(Song::showcase());
    k.kb(&[], &[Key::K]);
    k.kb(&[], &[Key::Z]);
    assert_eq!(a.app.song.seq, k.app.song.seq);
    assert_eq!(a.app.song.sections, k.app.song.sections);
    assert_eq!(a.app.seq_cur, k.app.seq_cur);
}
