//! Bars on screen (2026-12-12, the PLAY line's BARS field): the columns layout shows that many patterns of the sequence
//! at once, one under the other (a 3/8 piece of six rows a bar reads two bars a page). Pages turn by whole pages, the
//! cursor and every edit stay on the real patterns, the seam view and the other layouts show one bar as before; the song
//! text keeps it (only when not 1); undo covers it.
use noteline_core::app::{Area, Field, Layout};
use noteline_core::model::*;
use noteline_core::{view, App, Canvas, Key, Mods};

/// A 3/8 piece as the tracker writes it (a beat = an 8th: three beats of two ticks), `n` bars, two note columns and a
/// CC column; each bar's notes start at a pitch of their own (bar k: 60 + k) so a test can tell the bars apart.
fn song(n: usize, shown: u32) -> Song {
    let mut s = format!("tracker 1\ntk 63000\nbpm 120\nmeter 3 2\nloop -\nseq {}\n", (0..n).map(|p| p.to_string()).collect::<Vec<_>>().join(" "));
    if shown != 1 { s += &format!("shown {shown}\n"); }
    s += "track 0 0 0\ntrack 0 0 0\ntrack 0 0 0 cc 74\n";
    for k in 0..n {
        let p = 60 + k as i32;
        s += "pattern\n";
        s += &format!("voice\nrows 0 2 4 6 8 10\nnote 0 {p} 40 12.5 0\nnote 4 {} 40 12.5 0\nnote 8 {} 40 12.5 0\n", p + 2, p + 4);
        s += &format!("voice\nrows 0 2 4 6 8 10 11\nsplit 10 12 2\nnote 2 {} 40 12.5 0\nnote 10 {} 40 6.25 0\nnote 11 {} 40 6.25 0\n", p + 12, p + 11, p + 12);
        s += &format!("voice\nrows 0 2 4 6 8 10\npoint 0 {} 100\npoint 6 {} 0\n", 20 * (k % 4), 120 - 20 * (k % 4));
    }
    Song::from_text(&s).unwrap_or_else(|| panic!("bad song:\n{s}"))
}

struct User { app: App, now: f64 }
impl User {
    fn new(song: Song) -> User { let mut u = User { app: App::new(song), now: 1.0 }; u.app.go_to(Area::Pattern); u }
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
    fn frame(&mut self, name: &str) {
        let mut c = Canvas::new(view::W, view::H, 2.0);
        self.app.update(self.now);
        view::draw(&mut c, &self.app, self.now);
        std::fs::create_dir_all("../target/frames").unwrap();
        std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    }
}

#[test]
fn the_song_text_keeps_it() {
    let s = song(3, 2);
    assert_eq!(s.bars_shown, 2);
    let t = s.to_text();
    assert!(t.lines().any(|l| l == "shown 2"), "{t}");
    assert_eq!(Song::from_text(&t).unwrap(), s);
    assert!(!song(3, 1).to_text().contains("shown"), "one bar is not written");
    assert_ne!(s, song(3, 1), "another song (the unsaved mark, undo)");
    assert_eq!(Song::from_text(&t.replace("shown 2", "shown 99")).unwrap().bars_shown, MAX_SHOWN);
    assert_eq!(Song::from_text(&t.replace("shown 2", "shown 0")).unwrap().bars_shown, 1);
}

#[test]
fn the_play_line_field_edits_and_undo_takes_it_back() {
    let mut u = User::new(song(4, 1));
    u.field(Field::Shown);
    u.key(&[Key::D], &[Key::Semicolon]);                        // D + →: two bars
    assert_eq!(u.app.song.bars_shown, 2);
    u.key(&[Key::D], &[Key::L, Key::L, Key::L, Key::L]);         // D + ↑: one more each
    assert_eq!(u.app.song.bars_shown, MAX_SHOWN, "four at most");
    u.key(&[Key::D], &[Key::J, Key::J, Key::J, Key::J, Key::J]);
    assert_eq!(u.app.song.bars_shown, 1, "one at least");
    u.key(&[Key::D], &[Key::Semicolon, Key::Semicolon]);
    assert_eq!(u.app.song.bars_shown, 3);
    u.key(&[], &[Key::Backspace]);
    assert_eq!(u.app.song.bars_shown, 1, "BKSP: one");
    u.undo();
    assert_eq!(u.app.song.bars_shown, 3, "undo brings it back");
    u.frame("221_bars_shown_field");
}

#[test]
fn the_screen_shows_consecutive_patterns_and_maps_rows_back() {
    let mut u = User::new(song(5, 2));
    u.app.cur_v = 0;
    u.app.set_row(0);
    assert_eq!(view::bars_on_screen(&u.app), 2);
    assert_eq!(view::first_shown(&u.app), 0);
    let (v, org) = view::shown(&u.app, 0);
    let bar = u.app.song.bar_end();
    assert_eq!(v.end, 2 * bar, "the screen spans two bars");
    assert_eq!(v.rows.len(), 12);
    assert_eq!(org[0], (0, 0));
    assert_eq!(org[6], (1, 0), "the seventh row on screen is the next pattern's first");
    assert_eq!(v.notes.get(&bar).map(|n| n.midi), Some(61), "the second bar's first note, a bar down the screen");
    let (v1, _) = view::shown(&u.app, 1);
    assert_eq!(v1.splits.len(), 2, "each bar's split, the second moved down a bar");
    assert_eq!(v1.splits[1].t0, bar + key(10.0));
    // the cursor walks down out of the first pattern into the second: same page; then into the third: the next page
    for _ in 0..6 { u.key(&[], &[Key::K]); }
    assert_eq!((u.app.view_slot(), u.app.cur_s()), (1, 0));
    assert_eq!(view::first_shown(&u.app), 0, "still the first page");
    u.frame("222_bars_shown");
    for _ in 0..6 { u.key(&[], &[Key::K]); }
    assert_eq!(u.app.view_slot(), 2);
    assert_eq!(view::first_shown(&u.app), 2, "a page turns by whole pages");
    // an edit lands on the real pattern under the cursor (bar 3, its first row: 62 → the degree typed)
    u.key(&[Key::D], &[Key::L]);                                // D + ↑: an octave up
    assert_eq!(u.app.song.patterns[u.app.song.seq[2]][0].notes.get(&0).map(|n| n.midi), Some(74));
    assert_eq!(u.app.song.patterns[u.app.song.seq[0]][0].notes.get(&0).map(|n| n.midi), Some(60), "the others untouched");
    // the last page is half empty: only the fifth bar
    for _ in 0..12 { u.key(&[], &[Key::K]); }
    assert_eq!((u.app.view_slot(), view::first_shown(&u.app)), (4, 4));
    let (v, org) = view::shown(&u.app, 0);
    assert_eq!(v.rows.len(), 6);
    assert!(org.iter().all(|o| o.0 == 4));
    u.frame("223_bars_shown_last");
}

#[test]
fn the_seam_view_and_the_drum_grid_show_one_bar() {
    let mut u = User::new(song(4, 3));
    assert_eq!(view::bars_on_screen(&u.app), 3);
    u.app.seam = true;
    assert_eq!(view::bars_on_screen(&u.app), 1, "the seam view is half a bar + half the next, as before");
    let (v, _) = view::shown(&u.app, 0);
    assert_eq!(v.end, u.app.song.bar_end(), "and its screen is one bar of this song's meter (it was a 4/4 bar)");
    u.app.seam = false;
    u.app.layout = Layout::Drums;
    assert_eq!(u.app.stacked(), 1, "the drum grid: one bar a cell");
}

#[test]
fn mono_and_harm_stack_the_bars_in_each_of_their_six_cells() {
    let mut u = User::new(song(30, 2));
    u.app.cur_v = 0; u.app.set_row(0);
    for (l, name) in [(Layout::Bars, "mono"), (Layout::Overview, "harm")] {
        u.app.layout = l;
        u.app.seq_cur = 3; u.app.set_row(0);
        assert_eq!(u.app.stacked(), 2);
        assert_eq!(u.app.bar_first(), 0, "six cells of two: slots 0–11 on the first page");
        u.frame(&format!("226_bars_shown_{name}"));
        // the cursor walks down out of a bar into the next one under it, then on into the next cell
        for _ in 0..6 { u.key(&[], &[Key::K]); }
        assert_eq!((u.app.view_slot(), u.app.cur_s()), (4, 0));
        assert_eq!(u.app.bar_first(), 0);
        u.app.seq_cur = 12;
        assert_eq!(u.app.bar_first(), 12, "the next page: twelve bars on");
        u.app.seq_cur = 29;
        assert_eq!(u.app.bar_first(), 24, "the last page, half full");
        u.frame(&format!("227_bars_shown_{name}_last"));
    }
    // one bar a cell: six bars a page as before
    u.app.song.bars_shown = 1;
    u.app.seq_cur = 7;
    assert_eq!(u.app.bar_first(), 6);
}

#[test]
fn playing_the_playhead_runs_down_the_bars_shown() {
    let mut u = User::new(song(4, 2));
    u.key(&[], &[Key::Space]);
    // three beats at 120 = 1.5 s a bar: a moment into the second bar
    let end = u.now + 1.9;
    while u.now < end { u.now += 1.0 / 60.0; u.app.update(u.now); }     // frames, as the app runs them
    assert_eq!(u.app.view_slot(), 1, "follow: the cursor on the playing bar");
    assert_eq!(view::first_shown(&u.app), 0, "on the same page as the first");
    u.frame("225_bars_shown_playing");
    u.key(&[], &[Key::Space]);
}
