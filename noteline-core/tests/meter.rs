//! The meter: 1 to 7 beats a bar and 1 to 9 ticks a beat (the right end of the PLAY line, after bpm; in the PLAY
//! fields after follow). Fewer beats hide the last ones (more bring them back); new ticks move every note to the nearest
//! one in real time (undo takes it back). A bar of up to 16 ticks keeps the default row height, centred; more squeeze in.

use noteline_core::app::{Area, Field};
use noteline_core::model::*;
use noteline_core::{view, App, Canvas, Key, Mods};

struct User { app: App, now: f64 }
impl User {
    fn new(song: Song) -> User { User { app: App::new(song), now: 1.0 } }
    fn key(&mut self, holds: &[Key], taps: &[Key]) {
        for h in holds { self.app.key_down(*h, Mods::default(), false, self.now); }
        for t in taps { self.app.key_down(*t, Mods::default(), false, self.now); self.app.key_up(*t); }
        for h in holds.iter().rev() { self.app.key_up(*h); }
        self.now += 0.5;
    }
    /// Into the PLAY fields, onto `f`.
    fn field(&mut self, f: Field) {
        self.app.go_to(Area::Play);
        for _ in 0..20 { if self.app.seq_field == Some(f) { return; } self.key(&[], &[Key::Semicolon]); }
        panic!("no field {f:?}");
    }
    fn draw(&mut self) -> Canvas {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        c
    }
    fn frame(&mut self, name: &str) {
        let c = self.draw();
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
}

fn notes_at(s: &Song) -> Vec<(usize, usize, f64)> {
    s.patterns.iter().enumerate().flat_map(|(p, pat)| pat.iter().enumerate().flat_map(move |(vi, v)|
        v.notes.keys().map(move |k| (p, vi, time_of(*k))))).collect()
}

#[test]
fn beats_one_to_seven_hide_and_bring_back() {
    let mut u = User::new(Song::showcase());
    let before = u.app.song.clone();
    u.field(Field::Meter);
    u.key(&[Key::D], &[Key::J, Key::J, Key::J]);              // 4 → 1 beat
    assert_eq!(u.app.song.beats_per_bar, 1);
    u.key(&[Key::D], &[Key::J]);
    assert_eq!(u.app.song.beats_per_bar, 1, "no fewer than one");
    assert!(u.app.song.patterns.iter().flatten().all(|v| v.end == key(4.0) && v.rows.iter().all(|r| *r < key(4.0))));
    // the text keeps what is hidden
    let back = Song::from_text(&u.app.song.to_text()).unwrap();
    assert_eq!(back, u.app.song);
    u.frame("130_one_beat");
    u.key(&[Key::D], &[Key::Semicolon; 6]);                   // up to 7
    assert_eq!(u.app.song.beats_per_bar, 7);
    u.key(&[Key::D], &[Key::Semicolon]);
    assert_eq!(u.app.song.beats_per_bar, 7, "no more than seven");
    assert_eq!(u.app.song.bar_end(), key(28.0));
    assert_eq!(notes_at(&u.app.song), notes_at(&before), "every note back, nothing new");
    assert!(u.app.song.patterns.iter().flatten().all(|v| v.end == key(28.0) && v.rows.contains(&key(27.0))));
    u.app.go_to(Area::Pattern);
    u.frame("131_seven_beats");
    u.field(Field::Meter);
    u.key(&[Key::D], &[Key::J, Key::J, Key::J]);
    for (p, (a, b)) in u.app.song.patterns.iter().zip(&before.patterns).enumerate() {
        for (vi, (x, y)) in a.iter().zip(b).enumerate() { assert_eq!(x, y, "pattern {p} column {vi}: back to 4/4 as it was"); }
    }
}

#[test]
fn new_ticks_move_notes_to_the_nearest_one_and_undo_brings_them_back() {
    let mut s = Song::showcase();
    // a nudged note: it goes to the tick nearest where it is heard, its nudge gone
    let n = s.patterns[0][2].notes.values_mut().next().unwrap();
    n.off = key(0.45);
    let mut u = User::new(s);
    let before = u.app.song.clone();
    u.field(Field::Ticks);
    u.key(&[Key::D], &[Key::J]);                              // 4 → 3 ticks a beat
    assert_eq!(u.app.song.ticks, 3);
    let g = 4.0 / 3.0;
    for v in u.app.song.patterns.iter().flatten() {
        assert_eq!(v.rows.len(), 12, "three a beat");
        assert!(v.splits.is_empty());
        for k in v.notes.keys() {
            let t = time_of(*k);
            assert!(((t / g).round() * g - t).abs() < 1e-3, "{t} on a tick");
        }
    }
    // each note went to the tick nearest its time (one per tick: the first there keeps it)
    let near = |t: f64| (t / g).round() * g;
    let nudged = before.patterns.iter().flatten().flat_map(|v| v.notes.values()).filter(|n| n.off != 0).count();
    assert!(nudged > 0);
    for (p, vi, t0) in notes_at(&before) {
        let t = t0 + time_of(before.patterns[p][vi].notes[&key(t0)].off);       // where it is heard
        let v = &u.app.song.patterns[p][vi];
        assert!(v.notes.keys().any(|k| (time_of(*k) - near(t).min(time_of(v.end) - g)).abs() < 1e-3), "{t} → {}", near(t));
    }
    assert!(u.app.song.patterns.iter().flatten().flat_map(|v| v.notes.values()).all(|n| n.off == 0), "no nudges added");
    let back = Song::from_text(&u.app.song.to_text()).unwrap();
    assert_eq!(back, u.app.song);
    u.app.go_to(Area::Pattern);
    u.frame("132_three_ticks");
    u.app.undo();
    assert_eq!(u.app.song.patterns, before.patterns, "undo: every note back where it was");
    assert_eq!(u.app.song.ticks, 4);
    // nine ticks a beat in 7/4: 63 rows squeezed into the room 16 take
    u.app.set_meter(7);
    u.app.set_ticks(9);
    u.app.go_to(Area::Pattern);
    u.frame("133_seven_by_nine");
}

#[test]
fn a_tick_keeps_its_height_up_to_sixteen_then_the_bar_fits_their_room() {
    let mut u = User::new(Song::metal_demo());
    u.draw();
    let row = view::step_y(&u.app.song, 1.0) - view::step_y(&u.app.song, 0.0);
    let room = view::step_y(&u.app.song, 16.0) - view::step_y(&u.app.song, 0.0);
    assert!((row - 30.0).abs() < 1e-3);
    // 3 × 3: nine ticks of the same height, in the middle of the room
    u.app.set_meter(3);
    u.app.set_ticks(3);
    u.draw();
    let g = 4.0 / 3.0;
    assert!((view::step_y(&u.app.song, g) - view::step_y(&u.app.song, 0.0) - row).abs() < 1e-3, "a tick as high as before");
    let mid = (view::step_y(&u.app.song, 0.0) + view::step_y(&u.app.song, 12.0)) / 2.0;
    u.app.set_meter(4);
    u.app.set_ticks(4);
    u.draw();
    assert!((mid - (view::step_y(&u.app.song, 0.0) + view::step_y(&u.app.song, 16.0)) / 2.0).abs() < 1e-3, "centred");
    // 7 × 9 = 63 ticks: the whole bar in the room 16 take
    let top = view::step_y(&u.app.song, 0.0);
    u.app.set_meter(7);
    u.app.set_ticks(9);
    u.draw();
    assert!((view::step_y(&u.app.song, 0.0) - top).abs() < 1e-3);
    assert!((view::step_y(&u.app.song, 28.0) - view::step_y(&u.app.song, 0.0) - room).abs() < 1e-3);
}

#[test]
fn a_new_song_is_one_pattern_in_four_four() {
    let mut s = Song::showcase();
    s.set_meter(3);
    s.set_ticks(6, false);
    let mut u = User::new(s);
    u.app.go_to(Area::Files);
    u.app.files.cur = 2;                                       // SAVE · SAVE AS NEW · NEW SONG
    u.key(&[], &[Key::Enter]);
    if u.app.song.seq.len() != 1 { u.key(&[], &[Key::Enter]); } // unsaved changes: ENTER again
    assert_eq!((u.app.song.beats_per_bar, u.app.song.ticks, u.app.song.seq.len(), u.app.song.patterns.len()), (4, 4, 1, 1));
    assert!(u.app.song.patterns[0].iter().all(|v| v.rows.len() == 16 && v.notes.is_empty() && v.hidden.is_none()));
}

#[test]
fn exact_keeps_every_note_where_it_is_heard() {
    let mut u = User::new(Song::showcase());
    let before = u.app.song.clone();
    u.field(Field::Snap);
    u.key(&[Key::D], &[Key::Semicolon]);
    assert!(u.app.tick_exact);
    u.frame("134_exact_field");
    u.field(Field::Ticks);
    u.key(&[Key::D], &[Key::J]);                              // 4 → 3 ticks a beat
    let g = 4.0 / 3.0;
    let heard = |s: &Song| -> Vec<(usize, usize, i64)> { s.patterns.iter().enumerate().flat_map(|(p, pat)| pat.iter().enumerate()
        .flat_map(move |(vi, v)| v.notes.iter().map(move |(k, n)| (p, vi, ((time_of(*k + n.off)) * 1000.0).round() as i64)))).collect() };
    let (mut a, mut b) = (heard(&u.app.song), heard(&before));
    a.sort(); b.sort();
    assert_eq!(a, b, "every note heard when it was");
    for v in u.app.song.patterns.iter().flatten() {
        for (k, n) in &v.notes {
            let t = time_of(*k);
            let on_tick = ((t / g).round() * g - t).abs() < 1e-3;
            assert!(on_tick || n.off == 0, "on a tick, or on a row of its own (no tick near it free)");
            assert!(v.rows.contains(k));
            assert!(time_of(n.off.abs()) <= g, "nudged at most a tick");
        }
    }
    let back = Song::from_text(&u.app.song.to_text()).unwrap();
    assert_eq!(back, u.app.song);
    // the session keeps the choice
    let text = u.app.session_text();
    let mut w = App::new(Song::metal_demo());
    w.restore_session(&text, 1.0, &|_| None);
    assert!(w.tick_exact);
    u.app.go_to(Area::Pattern);
    u.frame("135_three_ticks_exact");
}

#[test]
fn the_drum_grid_follows_the_ticks() {
    let mut u = User::new(Song::drum_demo());
    u.app.show_drums();
    u.app.set_ticks(3);
    u.frame("136_drums_three_ticks");
    u.app.set_meter(7);
    u.app.set_ticks(9);
    u.frame("137_drums_seven_by_nine");
    u.key(&[], &[Key::K, Key::K, Key::L]);                    // walking still works
}
