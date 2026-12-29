//! What the bug hunt of 2026-12-29 found on the pattern screen after its new look (symbols, triangles, minimal): things over each
//! other where bars are stacked, tracks muted or tuplets dense, and what minimal left or lost.
use noteline_core::app::{Area, Layout};
use noteline_core::model::*;
use noteline_core::{view, App, Canvas, Key, Mods};
use view::col;

const M: Mods = Mods { shift: false, cmd: false, alt: false };
const ROWS: &str = "rows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n";
/// The screen's room for rows starts here, a plain row is this tall.
const TOP: f32 = 75.0;
const ROW: f32 = 30.0;

/// A song of `tracks` ("0 0 1 mute" …), every pattern with `voices`; the cursor on column `v`, row `r` of slot 0.
fn app(head: &str, tracks: &[&str], slots: usize, voices: &[String], v: usize, r: usize) -> App {
    let mut s = format!("tracker 1\ntk 63000\nbpm 120\n{head}loop -\nseq {}\n", vec!["0"; slots].join(" "));
    for t in tracks { s += &format!("track {t}\n"); }
    s += "pattern\n";
    for v in voices { s += &format!("voice\n{v}\n"); }
    let mut a = App::new(Song::from_text(&s).expect("the song"));
    a.go_to(Area::Pattern);
    a.cur_v = v;
    a.set_row(r);
    a.signs = true;
    a
}
fn plain(notes: &str) -> String { format!("{ROWS}{notes}") }
fn draw(a: &App) -> Canvas { draw_at(a, 50.0) }
fn draw_at(a: &App, now: f64) -> Canvas { let mut c = Canvas::new(view::W, view::H, 2.0); view::draw(&mut c, a, now); c }
/// The pixels of a part of the screen (x, y, width, height).
fn part(c: &Canvas, x: f32, y: f32, w: f32, h: f32) -> Vec<u32> {
    let i = |v: f32| (v * 2.0).round() as usize;
    (i(y)..i(y + h)).flat_map(|py| (i(x)..i(x + w)).map(move |px| (py, px))).map(|(py, px)| c.buf[py * c.w + px]).collect()
}
fn count(p: &[u32], c: u32) -> usize { p.iter().filter(|x| **x == c).count() }
fn all(c: &Canvas) -> Vec<u32> { part(c, 0.0, 0.0, 1280.0, 570.0) }

#[test]
fn no_beats_past_the_end_of_the_song() {
    for l in [Layout::Columns, Layout::Bars, Layout::Overview] {
        let mut a = app("shown 2\n", &["0 0 0"], 1, &[plain("note 0 60 80 100 0")], 0, 0);
        a.layout = l;
        let c = draw(&a);
        assert!(count(&part(&c, 140.0, 60.0, 16.0, 240.0), col::LOOP) > 50, "{l:?}: the bar's own");
        assert_eq!(count(&part(&c, 140.0, 308.0, 1100.0, 250.0), col::LOOP), 0, "{l:?}: none for a bar that isn't there");
    }
}

#[test]
fn a_stacked_bars_number_is_clear_of_its_first_beat() {
    for n in 2..=4 {
        let mut a = app(&format!("shown {n}\n"), &["0 0 0"], 8, &[plain("")], 0, 5);
        a.layout = Layout::Bars;
        let (c, bar) = (draw(&a), 480.0 / n as f32);
        // (under the line where the bar starts)
        let from = (bar / 32.0 - 1.5).min(6.0);
        let beat = |k: usize| part(&c, 140.5, TOP + k as f32 * bar - from, 15.5, from + 5.0);
        assert!(count(&beat(0), col::LOOP) > 20);
        assert!(beat(1) == beat(0), "{n} bars: the second bar's triangle whole");
        assert!(count(&part(&c, 124.0, TOP + bar - 16.0, 17.0, 20.0), 0) < 17 * 20 * 4, "{n} bars: its number left of it");
    }
}

#[test]
fn a_muted_track_dims_itself_alone() {
    let fx = "note 4 84 80 25 0 C 50 R 12";
    let make = |m: [&str; 3]| app("", &[&format!("0 0 0{}", m[0]), &format!("0 0 1{}", m[1]), &format!("0 0 2{}", m[2])], 1, &[plain(fx), plain(fx), plain(fx)], 2, 12);
    let (plain_, second, first) = (draw(&make(["", "", ""])), draw(&make(["", " mute", ""])), draw(&make([" mute", "", ""])));
    // the fx of the track left of it end just before it
    let fxs = |c: &Canvas| part(c, 250.0, TOP + 4.0 * ROW - 8.0, 50.0, 16.0);
    assert!(count(&fxs(&plain_), 0) < 50 * 16 * 4, "there are some");
    assert!(fxs(&second) == fxs(&plain_), "a muted track's neighbour keeps its fx whole");
    // the leftmost one: its notes dim, the beats (every track's) not
    let beats = |c: &Canvas| part(c, 140.0, 60.0, 16.0, 480.0);
    assert!(beats(&first) == beats(&plain_));
    let note = |c: &Canvas| part(c, 180.0, TOP + 4.0 * ROW - 12.0, 120.0, 24.0);
    let lit = |p: &[u32]| p.iter().map(|x| (x & 255) + (x >> 8 & 255) + (x >> 16 & 255)).sum::<u32>() as f32;
    let k = lit(&note(&first)) / lit(&note(&plain_));
    assert!((0.36..0.44).contains(&k), "all of it to 40 %: {k}");
}

#[test]
fn a_selection_runs_on_across_a_muted_track() {
    let mut a = app("", &["0 0 0", "0 0 1 mute", "0 0 2"], 1, &[plain(""), plain(""), plain("")], 0, 4);
    for k in [Key::Right, Key::Right, Key::Down, Key::Down, Key::Down] { a.key_down(k, Mods { shift: true, ..M }, false, 1.0); a.key_up(k); }
    // half way between two rows, from the first track's notes to the third's: one colour
    let p = part(&draw(&a), 170.0, TOP + 4.5 * ROW, 360.0, 1.0);
    assert!(p[0] != 0 && p.iter().all(|x| *x == p[0]), "one block");
}

#[test]
fn a_muted_blank_and_chord_line_are_dim_in_the_harmonic_view() {
    let v = format!("{}\nlink 0 16", plain("note 0 -1 80 25 0"));
    let make = |m: &str| { let mut a = app("", &["0 0 0", &format!("0 0 1{m}")], 1, &[plain("note 0 60 80 25 0"), v.clone()], 0, 9); a.layout = Layout::Overview; draw(&a) };
    let (on, off) = (all(&make("")), all(&make(" mute")));
    assert!(count(&on, col::LINKED) > 300);
    assert_eq!(count(&off, col::LINKED), 0);
    assert_eq!(count(&part(&make(" mute"), 183.0, 64.0, 14.0, 22.0), col::DIM), 0, "the blank's 0");
}

#[test]
fn the_last_note_before_an_empty_bar_is_as_big_as_the_others() {
    let notes: String = (0..16).map(|i| format!("note {i} 60 80 6.25 0\n")).collect();
    for n in [2, 3, 4] { for l in [Layout::Columns, Layout::Bars, Layout::Overview] { for signs in [true, false] {
        let mut a = app(&format!("shown {n}\n"), &["0 0 0"], 1, &[plain(&notes)], 0, 1);
        (a.layout, a.signs) = (l, signs);
        let (c, row) = (draw(&a), 480.0 / n as f32 / 16.0);
        // (its middle: with four bars the squares reach into the rows beside them)
        let at = |r: usize| part(&c, 156.0, TOP + r as f32 * row - row / 2.0 + 1.0, 80.0, row - 2.5);
        if (row * 2.0).fract() == 0.0 { assert!(at(15) == at(13), "{n} bars, {l:?}, signs {signs}"); }
    } } }
}

#[test]
fn a_length_being_changed_shows_its_end_past_the_bar_too() {
    let mut a = app("", &["0 0 0"], 2, &[plain("note 12 72 80 31.25 0")], 0, 12);
    let dot = |a: &App, x: f32, y: f32| count(&part(&draw(a), x - 3.0, y - 3.0, 6.0, 6.0), col::CYAN);
    a.key_down(Key::C, M, false, 1.0);
    assert!(dot(&a, 179.0, TOP + 16.0 * ROW) > 20, "the end is in the next bar: at the bottom");
    a.layout = Layout::Bars;
    assert!(dot(&a, 179.0 + 186.0, TOP + ROW) > 20, "where it is, in the next cell");
    a.key_up(Key::C);
    assert_eq!(dot(&a, 179.0 + 186.0, TOP + ROW), 0);
}

#[test]
fn minimal_has_no_numbers_where_bars_are_stacked_or_split() {
    for (l, seam) in [(Layout::Columns, false), (Layout::Columns, true), (Layout::Bars, false), (Layout::Overview, false)] {
        let mut a = app("shown 2\n", &["0 0 0"], 6, &[plain("")], 0, 9);
        (a.layout, a.seam) = (l, seam);
        // (the split view's faint line between its halves stays)
        let left = |a: &App| part(&draw(a), 110.0, 90.0, 28.0, 470.0).iter().filter(|x| (**x & 255) > (col::GUIDE & 255)).count();
        assert!(left(&a) > 0, "{l:?} {seam}: the numbers");
        a.minimal = true;
        assert_eq!(left(&a), 0, "{l:?} {seam}");
    }
}

#[test]
fn minimal_off_says_again_what_the_last_key_had_to_say() {
    let mut a = app("", &["0 0 0", "0 0 1"], 1, &[plain(""), plain("")], 0, 0);
    let mut now = 1.0;
    let mut f = |a: &mut App, k: Key| { for (k, down) in [(Key::F, true), (k, true), (k, false), (Key::F, false)] { now += 0.05; if down { a.key_down(k, M, false, now) } else { a.key_up(k) } } };
    f(&mut a, Key::H);
    f(&mut a, Key::M);
    let msg = a.ms_msg.clone().expect("a mute says so");
    f(&mut a, Key::H);
    assert!(!a.minimal);
    let m = a.ms_msg.clone().expect("still");
    assert_eq!((m.1, m.0), (msg.1, a.last_key_at), "on the status line now");
}

#[test]
fn eleven_slots_fit_the_minimal_list() {
    let mut a = app("", &["0 0 0"], 11, &[plain("")], 0, 0);
    a.minimal = true;
    a.seq_cur = 10;
    let c = draw(&a);
    assert_eq!(part(&c, 52.0, 60.0, 30.0, 300.0).iter().filter(|x| **x != 0).count(), 0, "no bar beside the dots");
    assert!(count(&part(&c, 30.0, TOP + 10.0 * 22.0 - 6.0, 14.0, 12.0), view_dot()) > 100, "the last slot's dot on the last row");
}
fn view_dot() -> u32 { 0xffe08a }

#[test]
fn a_held_note_draws_no_frames_where_nothing_moves() {
    for (l, still) in [(Layout::Overview, true), (Layout::Columns, false)] {
        let mut a = app("", &["0 0 0"], 1, &[plain("note 0 60 80 100 0")], 0, 0);
        (a.layout, a.minimal) = (l, true);
        a.key_down(Key::G, M, false, 1.0);
        a.key_up(Key::G);
        a.update(1.0);
        a.player.drain(1.1);
        assert!(!a.player.sounding.is_empty(), "held until Space");
        a.frame_due(1.05, 0.016);
        assert!(a.frame_due(1.1, 0.016), "{l:?}: struck");
        assert_eq!(a.frame_due(6.0, 0.016), !still, "{l:?}: held");
        a.key_down(Key::Space, M, false, 7.0);
        a.key_up(Key::Space);
        a.update(7.0);
        assert!(a.frame_due(7.1, 0.016), "{l:?}: let go, it fades");
        assert!(!a.frame_due(9.0, 0.016), "{l:?}: gone");
    }
}

#[test]
fn a_lock_in_the_harmonic_view_stays_between_the_bars() {
    let v: Vec<String> = (0..7).map(|_| plain("note 4 60 80 25 0")).collect();
    let mut a = app("", &["0 0 0"; 7], 3, &v, 0, 0);
    a.layout = Layout::Overview;
    let was = draw(&a);
    a.player.lock_start = Some((1, 4 * TK));
    let is = draw(&a);
    let x = 150.0 + 186.0;
    assert!(part(&was, x - 8.0, 180.0, 16.0, 30.0) != part(&is, x - 8.0, 180.0, 16.0, 30.0), "it is there");
    for (x, w) in [(x - 40.0, 31.0), (x + 9.0, 31.0)] { assert!(part(&was, x, 180.0, w, 30.0) == part(&is, x, 180.0, w, 30.0), "the notes beside it whole"); }
}

#[test]
fn a_chord_line_needs_both_its_tracks_in_the_harmonic_view() {
    let l = format!("{}\nlink 0 16", plain("note 0 60 80 25 0"));
    let mut a = app("view 1\nview 2 3\n", &["0 0 0", "0 0 1", "0 0 2"], 1, &[plain("note 0 60 80 25 0"), l.clone(), l], 1, 9);
    a.view = 1;
    a.layout = Layout::Overview;
    let c = draw(&a);
    assert_eq!(count(&part(&c, 156.0, 60.0, 6.0, 480.0), col::LINKED), 0, "track 1 isn't here");
    assert!(count(&part(&c, 180.0, 60.0, 6.0, 480.0), col::LINKED) > 100, "2 and 3 are");
}

#[test]
fn rings_are_whole_over_the_ticks_and_tuplets_stay_apart() {
    // two notes nudged round one tick: its dot is under both rings
    let v = plain("note 5 60 80 6.25 -2\nnote 6 60 80 6.25 -3");
    let ring = |n: &str| count(&part(&draw(&app("", &["0 0 0"], 1, &[plain(n)], 0, 0)), 140.0, 180.0, 20.0, 80.0), col::LINK);
    let both = count(&part(&draw(&app("", &["0 0 0"], 1, &[v], 0, 0)), 140.0, 180.0, 20.0, 80.0), col::LINK);
    assert_eq!(both, ring("note 5 60 80 6.25 -2") + ring("note 6 60 80 6.25 -3"));
    // two dense tuplets: a gap between their brackets
    let mut rows: Vec<f64> = (0..8).map(|i| i as f64 / 2.0).chain((0..8).map(|i| 4.0 + i as f64 / 2.0)).collect();
    rows.extend((8..16).map(f64::from));
    let v = format!("rows {}\nsplit 0 4 8\nsplit 4 8 8", rows.iter().map(|r| r.to_string()).collect::<Vec<_>>().join(" "));
    let c = draw(&app("", &["0 0 0"], 1, &[v], 0, 20));
    let line = part(&c, 139.0, TOP + 3.0 * ROW, 0.5, 40.0);
    assert!(line.contains(&0), "one bracket ends before the next starts");
}

#[test]
fn fx_end_clear_of_the_next_tracks_tuplet_number() {
    let split = "rows 0 1.333333333 2.666666667 4 5 6 7 8 9 10 11 12 13 14 15\nsplit 0 4 3";
    for fx in ["R 4 C 50 P 30", "R 4 C 50", "R 12 C 50", "R 12 C 50 P 30"] {
        // the notes on the row beside the number, the cursor away
        let v = format!("{split}\nnote 1.333333333 60 80 8.333333333 0 {fx}");
        let c = draw(&app("", &["0 0 0", "0 0 1"], 1, &[v, split.to_string()], 1, 12));
        let gap = part(&c, 295.0, 105.0, 2.0, 20.0);
        assert!(gap.iter().all(|x| *x == 0), "{fx}: a gap before the number");
        assert!(part(&c, 297.0, 105.0, 5.0, 20.0).iter().any(|x| *x != 0), "the number");
    }
}

#[test]
fn the_cursor_round_a_flat_leaves_its_octave_whole() {
    let mut a = app("", &["0 0 0"], 1, &[plain("note 4 61 80 25 0")], 0, 4);
    a.signs = false;
    let on = count(&all(&draw(&a)), col::OCT);
    a.set_row(12);
    assert_eq!(on, count(&all(&draw(&a)), col::OCT));
}

#[test]
fn the_cursor_and_the_playhead_have_the_same_colours_on_the_score() {
    let mut a = app("", &["0 0 0"], 2, &[plain("note 0 60 80 25 0\nnote 4 64 80 25 0\nnote 8 67 80 50 0")], 0, 4);
    a.score = true;
    a.score_written = false;
    let half = |c: &Canvas| part(c, 180.0, 330.0, 1000.0, 230.0);
    let c = draw(&a);
    assert!(count(&half(&c), col::LOOP) > 40 && count(&half(&c), col::CYAN) == 0, "stopped: the cursor's note green");
    // and a CC point's ring while its curve is changed, as a note's end
    let mut b = app("", &["0 0 0 cc 74"], 1, &[plain("point 4 64 0")], 0, 4);
    b.key_down(Key::C, M, false, 1.0);
    let c = draw(&b);
    assert_eq!(count(&all(&c), col::LEN), 0);
    assert!(count(&part(&c, 200.0, 180.0, 90.0, 30.0), col::CYAN) > 10);
}

fn light(p: &[u32]) -> f32 { p.iter().map(|x| (x & 255) + (x >> 8 & 255) + (x >> 16 & 255)).sum::<u32>() as f32 }
/// Right of the left strip, above the PLAY line.
fn body(c: &Canvas) -> Vec<u32> { part(c, 134.0, 64.0, 1140.0, 500.0) }
/// The drum demo on its grid, the cursor on row 1.
fn drums() -> App {
    let mut a = App::new(Song::drum_demo());
    a.shell.sound_on = true;
    a.go_to(Area::Pattern);
    a.layout = Layout::Drums;
    a.set_row(1);
    a
}
/// The same bar in each layout that has a timeline.
fn each_layout() -> Vec<(Layout, App)> {
    let mut v: Vec<(Layout, App)> = [Layout::Columns, Layout::Bars, Layout::Overview].map(|l| {
        let mut a = app("", &["0 0 0"], 1, &[plain("note 4 64 80 25 0")], 0, 1);
        a.layout = l;
        (l, a)
    }).into();
    v.push((Layout::Drums, drums()));
    v
}

#[test]
fn the_cursor_is_four_corners_open_between() {
    let c = draw(&app("", &["0 0 0"], 1, &[plain("")], 0, 10));
    let y = TOP + 10.0 * ROW;
    for (x, y) in [(199.0, y - 13.0), (241.0, y - 13.0), (199.0, y + 3.0), (241.0, y + 3.0)] { assert!(count(&part(&c, x, y, 10.0, 10.0), col::LOOP) > 8, "a corner at {x} {y}"); }
    for (x, y, w, h) in [(216.0, y - 13.0, 18.0, 5.0), (216.0, y + 8.0, 18.0, 5.0), (199.0, y - 1.0, 5.0, 2.0), (246.0, y - 1.0, 5.0, 2.0)] {
        assert!(light(&part(&c, x, y, w, h)) == 0.0, "open at {x} {y}");
    }
}

#[test]
fn the_locks_brackets_open_towards_each_other_in_every_layout() {
    for (l, mut a) in each_layout() {
        a.player.lock_start = Some((0, 4 * TK));
        let near = |c: &Canvas, row: f32| [-13.0, 2.0].map(|dy| count(&part(c, 134.0, TOP + row * ROW + dy, 1140.0, 11.0), col::PLAY_LOCK));
        let [up, down] = near(&draw(&a), 4.0);
        assert!(down > up + 8, "{l:?}: the start's goes down ({up} {down})");
        a.player.lock_start = None;
        a.player.lock_end = Some((0, 4 * TK));
        let [up, down] = near(&draw(&a), 4.0);
        assert!(up > down + 8, "{l:?}: the end's goes up ({up} {down})");
    }
}

#[test]
fn every_layout_has_its_playhead() {
    for (l, mut a) in each_layout() {
        let still = count(&body(&draw_at(&a, 0.6)), col::CYAN);
        a.player.start_at(&a.song, 0, 0.0, 0.0);
        a.update(0.6);
        assert!(count(&body(&draw_at(&a, 0.6)), col::CYAN) > still + 20, "{l:?}");
    }
}

#[test]
fn a_muted_track_is_dim_in_every_layout() {
    for (l, mut a) in each_layout() {
        // the note's own row (the grid: everything, less the lane's hits)
        let see = |a: &App| light(&if l == Layout::Drums { body(&draw(a)) } else { part(&draw(a), 157.0, TOP + 4.0 * ROW - 10.0, 90.0, 20.0) });
        let on = see(&a);
        a.song.tracks[0].mute = true;
        let k = see(&a) / on;
        assert!(if l == Layout::Drums { k < 0.99 } else { (0.3..0.5).contains(&k) }, "{l:?}: {k}");
    }
}

#[test]
fn the_grid_shows_its_hits() {
    let mut a = drums();
    let with = body(&draw(&a));
    for p in 0..a.song.patterns.len() { for v in a.song.patterns[p].iter_mut() { v.notes.clear(); } }
    let without = body(&draw(&a));
    assert!(with.iter().zip(&without).filter(|(p, q)| p != q).count() > 5000);
}

#[test]
fn a_plugin_that_isnt_installed_is_named_in_the_sound_list() {
    use noteline_core::app::TrkField;
    let mut a = App::new(Song::piano_demo());
    a.shell.sound_on = true;
    a.shell.au_effects = vec![("aufx:abcd:Efgh".into(), "OTHER".into())];
    a.go_to(Area::Tracks);
    let was = a.song.clone();
    for f in [TrkField::Sound, TrkField::Fx] {
        a.trk.field = f;
        let (sound, fx) = (a.sound_choice(0), a.fx_choice(0));
        assert_eq!((sound, fx), (SOUNDS.len(), 2), "past the ones there are");
        let before = all(&draw(&a));
        a.key_down(Key::D, M, false, 1.0);
        let c = draw(&a);                        // (it subtracted past zero)
        assert!(all(&c).iter().zip(&before).filter(|(p, q)| p != q).count() > 2000, "its list");
        assert_eq!(a.song, was, "looking changes nothing");
        a.key_down(Key::Right, M, false, 1.0);
        a.key_up(Key::Right);
        a.key_up(Key::D);
        if f == TrkField::Sound { assert_eq!(a.sound_choice(0), 0, "on to the first"); a.song = was.clone(); } else { assert_eq!(a.fx_choice(0), 0, "none"); }
    }
}
