//! The drum grid (V on drum views): two views of drum columns side by side as lanes, six bars at a time.
//! Frames go to target/frames (92–94).

use noteline_core::app::{Focus, Layout};
use noteline_core::model::*;
use noteline_core::{view, App, Canvas, Key, Mods};

struct User { app: App, now: f64 }

impl User {
    fn new(song: Song) -> User { User { app: App::new(song), now: 1.0 } }
    fn press_m(&mut self, k: Key, m: Mods) { self.app.act_down(k, m, false, self.now); self.app.act_up(k); }
    fn press(&mut self, k: Key) { self.press_m(k, Mods::default()); }
    fn shift(&mut self, k: Key) { self.press_m(k, Mods { shift: true, ..Mods::default() }); }
    fn hold(&mut self, h: Key, keys: &[Key]) {
        self.app.act_down(h, Mods::default(), false, self.now);
        for k in keys { self.press(*k); }
        self.app.act_up(h);
    }
    /// Keys on the keyboard (V held + arrows: the layout map).
    fn kb(&mut self, holds: &[Key], keys: &[Key]) {
        for h in holds { self.app.key_down(*h, Mods::default(), false, self.now); }
        for k in keys { self.app.key_down(*k, Mods::default(), false, self.now); self.app.key_up(*k); }
        for h in holds.iter().rev() { self.app.key_up(*h); }
    }
    fn frame(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
    fn at(&self) -> (usize, usize, usize) { (self.app.view_slot(), self.app.cur_v, self.app.cur_s()) }
}

#[test]
fn the_drum_demo_pairs_its_two_views_into_twelve_lanes() {
    let u = User::new(Song::drum_demo());
    assert_eq!(u.app.drum_views(), vec![0, 1]);
    assert_eq!(u.app.drum_lanes(), (0..12).collect::<Vec<_>>());
    assert_eq!(u.app.drum_split(), 6);
    // each lane's own drum: the kind it plays most (kick snare clap stick tom conga | hat ride crash china shaker bell)
    let own: Vec<i32> = (0..12).map(|v| u.app.lane_pc(v)).collect();
    assert_eq!(own, vec![0, 2, 3, 1, 4, 5, 7, 6, 11, 9, 8, 10]);
}

#[test]
fn v_reaches_the_grid_only_on_drum_views() {
    let mut u = User::new(Song::drum_demo());
    for want in [Layout::Bars, Layout::Overview, Layout::Drums, Layout::Columns] {
        u.press(Key::V);
        assert_eq!(u.app.layout, want);
    }
    // the layout map (V held + U I O P): down from MULTI
    u.kb(&[Key::V], &[Key::I]);
    assert_eq!(u.app.layout, Layout::Drums);
    u.kb(&[Key::V], &[Key::O]);
    assert_eq!(u.app.layout, Layout::Columns);
    // the metal demo's view mixes drums with guitars: no grid, V goes round without it, and the map steps past it
    let mut m = User::new(Song::metal_demo());
    assert!(m.app.drum_lanes().is_empty());
    for want in [Layout::Bars, Layout::Overview, Layout::Columns] { m.press(Key::V); assert_eq!(m.app.layout, want); }
    m.kb(&[Key::V], &[Key::I]);
    assert_eq!(m.app.layout, Layout::Overview, "down from MULTI: round to HARM");
}

#[test]
fn the_cursor_walks_lanes_across_both_views_then_on_into_the_next_bar() {
    let mut u = User::new(Song::drum_demo());
    u.app.layout = Layout::Drums;
    u.app.set_row(0);
    for want in 1..12 {
        u.press(Key::Right);
        assert_eq!(u.app.cur_v, want);
    }
    assert_eq!(u.app.view, 1, "the second view's lanes: the views list follows");
    assert_eq!(u.app.layout, Layout::Drums);
    u.press(Key::Right);
    assert_eq!((u.app.view_slot(), u.app.cur_v), (1, 0), "past the last lane: the next bar's first");
    u.press(Key::Left);
    assert_eq!((u.app.view_slot(), u.app.cur_v), (0, 11));
    // down a bar's 16ths, then on into the next bar
    u.press(Key::Right);
    assert_eq!(u.at(), (1, 0, 0));
    for _ in 0..15 { u.press(Key::Down); }
    assert_eq!(u.at(), (1, 0, 15));
    u.press(Key::Down);
    assert_eq!(u.at(), (2, 0, 0));
    u.frame("92_drum_grid");
}

#[test]
fn a_new_hit_is_the_lanes_own_drum_and_its_octave_is_its_variation() {
    let mut u = User::new(Song::drum_demo());
    u.app.layout = Layout::Drums;
    u.app.cur_v = 1; u.app.set_row(1);                           // the snare lane, an empty step
    assert!(u.app.note_at().is_none());
    u.press(Key::X);
    assert_eq!(u.app.note_at().map(|n| n.midi), Some(38), "the snare, in the kit's own octave");
    u.hold(Key::X, &[Key::Up]);                                // an octave up: the rimshot
    assert_eq!(u.app.note_at().map(|n| n.midi), Some(50));
    assert_eq!(noteline_core::sound::drum_name(50), "rimshot");
    u.hold(Key::Z, &[Key::Down, Key::Down, Key::Down]);        // softer
    u.hold(Key::N, &[Key::Right, Key::Right]);                 // a little late
    let n = u.app.note_at().cloned().unwrap();
    assert!(n.vel < 80 && n.off > 0);
    // the same column in the other layouts: an ordinary track
    u.press(Key::V);
    assert_eq!(u.app.layout, Layout::Columns);
    assert_eq!(u.app.note_at().map(|n| n.midi), Some(50));
    u.app.layout = Layout::Drums;
    u.frame("93_drum_grid_edit");
}

#[test]
fn a_selection_spans_lanes_of_both_views() {
    let mut u = User::new(Song::drum_demo());
    u.app.layout = Layout::Drums;
    u.app.cur_v = 4; u.app.set_row(0);
    for _ in 0..3 { u.shift(Key::Right); }
    for _ in 0..3 { u.shift(Key::Down); }
    assert_eq!(u.app.sel_cols(), vec![4, 5, 6, 7]);
    assert_eq!(u.app.focus, Focus::Pattern);
    u.frame("94_drum_grid_selection");
    u.press(Key::Backspace);                                   // clears the four lanes' first beat
    let p = &u.app.song.patterns[u.app.song.seq[0]];
    for vi in 4..8 { assert!(p[vi].notes.range(..key(4.0)).next().is_none(), "lane {vi}"); }
}

#[test]
fn the_demo_has_a_band_view_for_the_harmonic_layout() {
    let mut u = User::new(Song::drum_demo());
    assert_eq!(u.app.drum_views(), vec![0, 1], "the band's view is no drum view");
    // views list: down twice to the band (bass, clean, three pad voices as a chord, lead, fretless)
    u.press(Key::V); u.press(Key::V);                          // the harmonic view
    assert_eq!(u.app.layout, Layout::Overview);
    u.app.view = 2; u.app.cur_v = 12; u.app.set_row(0);
    assert_eq!(u.app.ov_voices(), (12..19).collect::<Vec<_>>());
    // the pad's three columns play the chord of each half bar: D minor (D F A) first
    let p = &u.app.song.patterns[0];
    let pad: Vec<i32> = (14..17).map(|vi| p[vi].notes.values().next().unwrap().midi % 12).collect();
    assert_eq!(pad, vec![0, 3, 7], "degrees from the root: 1 3b 5");
    u.frame("95_demo_band_harm");
}

/// Tuplets with empty rows in them, in the drum grid and the harmonic view: the outlines follow the rows.
#[test]
fn empty_tuplet_rows_get_outlines_that_fit() {
    let mut song = Song::drum_demo();
    // a dense 9 over the snare lane's last beat, only the first and last rows hit; a 3 on the hat lane, middle empty
    {
        let v = &mut song.patterns[0][1];
        v.rows.retain(|t| *t < 12 * TK);
        for i in 0..9 { v.rows.push(split_at(12 * TK, 16 * TK, 9, i)); }
        v.notes.retain(|k, _| *k < key(12.0));
        v.notes.insert(key(12.0), Note::new(2, 2, 0.4, 100));
        v.notes.insert(key(12.0 + 32.0 / 9.0), Note::new(2, 2, 0.4, 100));
        v.splits.push(Split { t0: key(12.0), t1: key(16.0), n: 9 });
    }
    let mut u = User::new(song);
    u.app.layout = Layout::Drums;
    u.app.set_row(0);
    u.frame("96_drum_grid_tuplets");
    u.app.layout = Layout::Overview;
    u.frame("97_harm_tuplets");
}

/// F+N cycles solo: the column with its chord group → the view (the drum grid: both its views) → off.
/// F+. mutes every column outside the view, again unmutes them; F+M mutes a whole selection.
#[test]
fn solo_cycles_column_view_off_and_other_views_mute() {
    let alt = Mods { alt: true, ..Mods::default() };
    let soloed = |u: &User| -> Vec<usize> { (0..u.app.song.tracks.len()).filter(|i| u.app.song.tracks[*i].solo).collect() };
    let mut u = User::new(Song::drum_demo());
    // the band view, cursor on the pad's middle voice: its chord group is the three pad columns
    u.press(Key::V); u.press(Key::V);
    u.app.view = 2; u.app.cur_v = 15; u.app.set_row(0);
    u.press_m(Key::S, alt);
    assert_eq!(soloed(&u), vec![14, 15, 16], "the column and its chord");
    u.frame("98_solo_chord_harm");
    u.press_m(Key::S, alt);
    assert_eq!(soloed(&u), (12..19).collect::<Vec<_>>(), "then the view");
    u.press_m(Key::S, alt);
    assert!(soloed(&u).is_empty(), "then off");
    // the bass has no chord: its column alone
    u.app.cur_v = 12;
    u.press_m(Key::S, alt);
    assert_eq!(soloed(&u), vec![12]);
    // the drum grid: the view step is both drum views
    u.press_m(Key::Digit(0), alt);
    u.app.view = 0; u.app.cur_v = 3; u.app.show_drums();
    u.press_m(Key::S, alt);
    assert_eq!(soloed(&u), vec![3]);
    u.frame("100_solo_drum_lane");
    u.press_m(Key::S, alt);
    assert_eq!(soloed(&u), (0..12).collect::<Vec<_>>(), "the kit across its two views");
    u.press_m(Key::S, alt);
    assert!(soloed(&u).is_empty());
    // F+. on the keyboard: the band goes quiet, the kit plays; again: back
    u.kb(&[Key::F], &[Key::Period]);
    assert!((12..19).all(|i| u.app.song.tracks[i].mute) && (0..12).all(|i| !u.app.song.tracks[i].mute));
    u.frame("99_mute_other_views");
    u.kb(&[Key::F], &[Key::Period]);
    assert!(u.app.song.tracks.iter().all(|t| !t.mute));
    // F+M over a selection of three lanes mutes the three
    u.app.cur_v = 2;
    u.shift(Key::Right); u.shift(Key::Right);
    u.press_m(Key::M, alt);
    assert_eq!((0..19).filter(|i| u.app.song.tracks[*i].mute).collect::<Vec<_>>(), vec![2, 3, 4]);
    u.press_m(Key::M, alt);
    assert!(u.app.song.tracks.iter().all(|t| !t.mute));
}
