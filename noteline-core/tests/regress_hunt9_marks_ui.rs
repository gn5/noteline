//! Bug hunt: the marks map, its help panel, marks drawn.
use noteline_core::app::{Area, Layout};
use noteline_core::model::*;
use noteline_core::pad::Button;
use noteline_core::{view, App, Canvas, Key, Mods};

fn song(n: usize) -> Song {
    let seq: Vec<String> = (0..n).map(|i| (i % 6).to_string()).collect();
    let mut s = format!("tracker 1\ntk 63000\nbpm 120\nloop -\nseq {}\ntrack 0 0 0\n", seq.join(" "));
    for i in 0..6 { s += &format!("pattern\nvoice\nrows 0 4 8 12\nnote 0 {} 80 25 0\n", 60 + i); }
    Song::from_text(&s).unwrap()
}

struct User { app: App, now: f64 }
impl User {
    fn new(n: usize) -> User { let mut u = User { app: App::new(song(n)), now: 1.0 }; u.app.go_to(Area::Sequence); u }
    fn with(s: Song) -> User { let mut u = User { app: App::new(s), now: 1.0 }; u.app.go_to(Area::Sequence); u }
    fn key(&mut self, k: Key) { self.app.key_down(k, Mods::default(), false, self.now); self.app.key_up(k); self.now += 0.25; }
    fn keys(&mut self, ks: &[Key]) { for k in ks { self.key(*k); } }
    fn cmd(&mut self, k: Key) { self.app.key_down(k, Mods { cmd: true, ..Default::default() }, false, self.now); self.app.key_up(k); self.now += 0.25; }
    fn pad(&mut self, b: Button) { self.app.pad_down(b, self.now); self.app.pad_up(b, self.now + 0.05); self.now += 0.25; }
    fn select_down(&mut self, n: usize) {
        self.app.key_down(Key::S, Mods::default(), false, self.now);
        for _ in 0..n { self.key(Key::K); }
        self.app.key_up(Key::S);
    }
    fn frame(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
}

/// Pad: the map's hint says "B+A clear" (the controller's {BKSP}); B closes the map, then B+A on the SEQ list deletes the slot.
#[test]
fn pad_b_then_a_in_the_map() {
    let mut u = User::new(6);
    u.key(Key::K);
    u.app.song.mark_mut(1).read(":|2");
    u.pad(Button::RT);
    assert!(u.app.marks_map.is_some());
    let len = u.app.song.seq.len();
    u.app.pad_down(Button::B, u.now);
    u.app.pad_down(Button::A, u.now + 0.05);
    u.app.pad_up(Button::A, u.now + 0.1);
    u.app.pad_up(Button::B, u.now + 0.15);
    println!("after B+A: seq len {} (was {len}), marks map {:?}, mark(1) {:?}", u.app.song.seq.len(), u.app.marks_map, u.app.song.mark(1));
    assert_eq!(u.app.song.seq.len(), len, "B+A in the marks map (its hint: clear) deleted the slot");
}

/// Keyboard X+D (BKSP's other spelling) in the map.
#[test]
fn keyboard_x_then_d_in_the_map() {
    let mut u = User::new(6);
    u.key(Key::K);
    u.key(Key::B);
    let len = u.app.song.seq.len();
    u.app.key_down(Key::X, Mods::default(), false, u.now);
    u.app.key_down(Key::D, Mods::default(), false, u.now + 0.05);
    u.app.key_up(Key::D); u.app.key_up(Key::X);
    println!("keyboard X+D: seq len {} (was {len})", u.app.song.seq.len());
    assert_eq!(u.app.song.seq.len(), len, "X+D with the map open deleted the slot");
}

/// Selection 1–2, only slot 2 has ‖: — the map shows it off, the help says "takes it off", D puts it on slot 1.
#[test]
fn help_and_d_disagree_on_a_mixed_selection() {
    let mut u = User::new(6);
    u.app.song.mark_mut(2).read("|:");
    u.key(Key::K);
    u.select_down(1);
    assert_eq!(u.app.seq_sel(), (1, 2));
    u.key(Key::B);
    assert_eq!(u.app.marks_map, Some((0, 0)), "opens on the first slot's (none): Start");
    u.frame("hunt9_marks_mixed_start");
    let would = u.app.marks_would().unwrap();
    u.key(Key::D);
    println!("start: slot1 {:?} slot2 {:?}", u.app.song.mark(1), u.app.song.mark(2));
    assert_eq!(would.marks, u.app.song.marks, "preview = action");
    // the help panel's `has` (any of a..=b) was true: it said "takes it off" and labelled the preview WITHOUT IT
    assert!(u.app.song.mark(1).start, "D put it on (the help said: takes it off)");
}

/// Ending on a mixed selection: slot 1 has 1., slot 2 hasn't; the cell is drawn on, D puts it on slot 2 too.
#[test]
fn ending_mixed() {
    let mut u = User::new(6);
    u.app.song.mark_mut(1).read("e1");
    u.key(Key::K);
    u.select_down(1);
    u.key(Key::B);
    assert_eq!(u.app.marks_map, Some((1, 0)));
    u.frame("hunt9_marks_mixed_ending");
    u.key(Key::D);
    println!("ending: {:?} {:?}", u.app.song.mark(1), u.app.song.mark(2));
    assert!(u.app.song.mark(2).ending & 1 != 0);
}

/// '/' with the map open: help, files, back: the map is open again (stale), the selection gone.
#[test]
fn slash_round_trip_leaves_the_map_open() {
    let mut u = User::new(6);
    u.key(Key::K);
    u.select_down(1);
    u.key(Key::B);
    u.key(Key::Slash);
    assert!(u.app.help.open);
    println!("help open, map {:?}", u.app.marks_map);
    u.key(Key::Slash); // files
    u.key(Key::Slash); // back (no setup in tests)
    println!("back: focus {:?} map {:?} sel {:?}", u.app.focus, u.app.marks_map, u.app.seq_sel());
    u.frame("hunt9_marks_after_slash_round");
    assert!(u.app.marks_map.is_none() || u.app.focus != noteline_core::app::Focus::Sequence, "the map came back after help → files → back");
}

/// The map open, then the song replaced (a plugin's set_state / a load): the map is still Some; back on SEQ it shows.
#[test]
fn load_song_keeps_the_map() {
    let mut u = User::new(6);
    u.keys(&[Key::K, Key::K, Key::K]);
    u.key(Key::B);
    u.app.load_song(song(2), u.now);
    println!("after load: map {:?}", u.app.marks_map);
    u.app.go_to(Area::Sequence);
    u.frame("hunt9_marks_after_load");
    assert!(u.app.marks_map.is_none(), "load_song keeps the marks map open");
}

/// Undo whose step was made on the pattern: focus goes to the pattern, the map stays Some, comes back later.
#[test]
fn undo_with_the_map_open() {
    let mut u = User::new(6);
    u.app.go_to(Area::Pattern);
    u.key(Key::Digit(3));            // an edit on the pattern
    u.app.go_to(Area::Sequence);
    u.key(Key::B);
    u.cmd(Key::Z);
    println!("after undo: focus {:?} map {:?}", u.app.focus, u.app.marks_map);
    u.app.go_to(Area::Sequence);
    assert!(u.app.marks_map.is_none(), "undo left the map open while the focus went to the pattern; back on SEQ it shows again");
}

/// F tapped (pad: Y) with the map open: folds the section, the map stays open, now on the whole section.
#[test]
fn f_folds_under_the_map() {
    let mut u = User::new(6);
    u.keys(&[Key::K, Key::K]);
    u.key(Key::B);
    u.key(Key::F);
    println!("after F: map {:?} folded {:?} sel {:?}", u.app.marks_map, u.app.song.sections.iter().map(|s| s.fold).collect::<Vec<_>>(), u.app.seq_sel());
    u.frame("hunt9_marks_fold_under_map");
    assert!(u.app.marks_map.is_none(), "F folded the section with the map open, the map still open");
}

/// Pad: A then X with the map open: A toggles a mark, X (A held) copies the slot; the map stays open.
#[test]
fn pad_a_then_x_in_the_map() {
    let mut u = User::new(6);
    u.key(Key::K);
    u.pad(Button::RT);
    let len = u.app.song.seq.len();
    u.app.pad_down(Button::A, u.now);
    u.app.pad_down(Button::X, u.now + 0.05);
    u.app.pad_up(Button::X, u.now + 0.1);
    u.app.pad_up(Button::A, u.now + 0.15);
    println!("A then X: len {} (was {len}), map {:?}, mark1 {:?}", u.app.song.seq.len(), u.app.marks_map, u.app.song.mark(1));
    assert_eq!(u.app.song.seq.len(), len, "A then X in the map copied the slot");
}

/// Playing with follow: the map's slot moves with the playhead.
#[test]
fn follow_moves_the_maps_slot() {
    let mut u = User::new(6);
    u.key(Key::Space);
    u.app.update(u.now);
    u.key(Key::B);
    assert!(u.app.marks_map.is_some());
    let s0 = u.app.seq_cur;
    let bar = u.app.song.step_dur() * 16.0;
    u.now += bar * 1.5;
    u.app.update(u.now);
    let s1 = u.app.seq_cur;
    println!("map open on {s0}, a bar later on {s1}; map {:?}", u.app.marks_map);
    u.key(Key::D);
    println!("marks {:?}", u.app.song.marks);
    assert_eq!(s0, s1, "the map's slot moved under it while playing");
}

/// H (play mode) with the map open.
#[test]
fn h_with_the_map_open() {
    let mut u = User::new(6);
    u.key(Key::B);
    u.key(Key::H);
    println!("H: perform {} map {:?}", u.app.perform, u.app.marks_map);
}

/// One undo step per toggle; BKSP one step.
#[test]
fn undo_steps() {
    let mut u = User::new(6);
    u.key(Key::K);
    u.key(Key::B);
    u.key(Key::D);            // start
    u.key(Key::Semicolon);
    u.key(Key::D);            // end
    u.key(Key::Backspace);
    assert!(u.app.song.mark(1).is_none());
    u.cmd(Key::Z);
    println!("undo 1: {:?} map {:?} focus {:?}", u.app.song.mark(1), u.app.marks_map, u.app.focus);
    assert!(u.app.song.mark(1).start && u.app.song.mark(1).end == 2);
    u.cmd(Key::Z);
    assert!(u.app.song.mark(1).start && u.app.song.mark(1).end == 0);
}

/// Long sequence, slot ≥ 100, every mark on many slots, folded sections: no panic, frames.
#[test]
fn long_sequences_draw() {
    let mut s = song(130);
    for i in 0..130 { for t in ["|:", ":|4", "e1", "e2", "e3", "e4", "segno", "coda", "tocoda", "fine", "ds-coda"] { s.mark_mut(i).read(t); } }
    let mut u = User::with(s);
    u.app.seq_cur = 120; u.app.last_slot = 120;
    u.key(Key::B);
    for r in 0..5 { for c in 0..4 { u.app.marks_map = Some((r, c.min(if r >= 3 { 2 } else { 3 }))); u.frame(&format!("hunt9_marks_long_{r}{c}")); } }
    // narrow: the map near the bottom
    u.app.seq_cur = 129;
    u.frame("hunt9_marks_long_last");
}

/// Marks drawn in each layout, stacked bars, seam, paper.
#[test]
fn marks_in_layouts() {
    let mut s = song(12);
    let all = [("|:", 0), (":|3", 1), ("e1", 2), ("e2", 3), ("segno", 4), ("coda", 5), ("tocoda", 6), ("fine", 7), ("dc-fine", 8), ("ds-coda", 9)];
    for (t, i) in all { s.mark_mut(i).read(t); }
    for t in ["|:", "e1", "e2", "segno", "coda", ":|4", "tocoda", "fine", "ds-coda"] { s.mark_mut(10).read(t); }
    let mut u = User::with(s);
    u.app.go_to(Area::Pattern);
    u.frame("hunt9_marks_cols");
    u.app.seam = true;
    u.frame("hunt9_marks_seam");
    u.app.seam = false;
    for n in 2..=4 { u.app.song.bars_shown = n; u.frame(&format!("hunt9_marks_cols_shown{n}")); }
    u.app.song.bars_shown = 1;
    u.app.layout = Layout::Bars;
    u.frame("hunt9_marks_mono");
    u.app.song.bars_shown = 3;
    u.frame("hunt9_marks_mono_shown3");
    u.app.layout = Layout::Overview;
    u.frame("hunt9_marks_harm_shown3");
    u.app.song.bars_shown = 1;
    u.frame("hunt9_marks_harm");
    u.app.paper = true;
    u.frame("hunt9_marks_harm_paper");
    u.app.layout = Layout::Columns;
    u.app.go_to(Area::Sequence);
    u.key(Key::B);
    u.frame("hunt9_marks_map_paper");
}

#[test]
fn marks_on_drums() {
    let mut s = Song::drum_demo();
    for (i, t) in [(0, "|:"), (1, ":|2"), (2, "segno"), (3, "ds-coda")] { if i < s.seq.len() { s.mark_mut(i).read(t); } }
    let mut u = User::with(s);
    u.app.go_to(Area::Pattern);
    u.app.layout = Layout::Drums;
    u.frame("hunt9_marks_drums");
    u.app.song.bars_shown = 2;
    u.frame("hunt9_marks_drums_shown2");
}

/// F + ↓ (pad: Y + D-pad) with the map open: the cursor goes to the next section, the map stays open on it.
#[test]
fn f_arrow_moves_under_the_map() {
    let mut u = User::new(6);
    u.app.song.sections.push(Section { start: 3, color: 1, fold: false });
    u.key(Key::B);
    u.app.key_down(Key::F, Mods::default(), false, u.now);
    u.key(Key::K);
    u.app.key_up(Key::F);
    println!("F+K: seq_cur {} map {:?}", u.app.seq_cur, u.app.marks_map);
    assert!(u.app.marks_map.is_none() || u.app.seq_cur == 0, "F+↓ moved the slot under the open map");
}
