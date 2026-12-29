//! A chord group shows down its whole linked span, empty rows too: a purple bracket right of the follower's dot line
//! (columns, bars, seam), a thin line between the two columns (harmonic view) or on the lanes' boundary (drum grid).

use noteline_core::app::Layout;
use noteline_core::model::*;
use noteline_core::{view, App, Canvas};

fn draw(a: &mut App, name: &str) -> Canvas {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    a.update(1.0);
    view::draw(&mut c, a, 1.0);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    c
}
/// Purple pixels (the link colour, any brightness) in a box of screen px.
fn purple(c: &Canvas, x0: f32, y0: f32, x1: f32, y1: f32) -> usize {
    let s = c.scale;
    let mut n = 0;
    for y in (y0 * s) as usize..(y1 * s) as usize { for x in (x0 * s) as usize..(x1 * s) as usize {
        let p = c.buf[y * c.w + x];
        let (r, g, b) = ((p >> 16) & 255, (p >> 8) & 255, p & 255);
        if b > 90 && r > 60 && g < r && b > g + 40 { n += 1; }
    } }
    n
}

/// Column 2 linked to column 1 over the first 16th only, nothing typed there: the user's case.
fn one_row_link() -> Song {
    let mut s = Song::demo();
    for v in s.patterns[0].iter_mut() { v.notes.clear(); v.links.clear(); }
    s.patterns[0][1].links = vec![(key(0.0), key(1.0))];
    s
}

#[test]
fn a_link_over_empty_rows_shows() {
    let mut a = App::new(one_row_link());
    a.cur_v = 0; a.set_row(8);
    let c = draw(&mut a, "150_link_one_row");
    // column 2's dots at x = 150 + 160; the bracket right of them, by the first row (y ≈ 75)
    assert!(purple(&c, 320.0, 60.0, 332.0, 100.0) > 10, "the bracket by row 0");
    assert_eq!(purple(&c, 320.0, 140.0, 332.0, 560.0), 0, "only over its span");
    a.layout = Layout::Overview;
    draw(&mut a, "151_link_one_row_harm");
}

#[test]
fn the_demo_chord_group_in_every_layout() {
    let mut a = App::new(Song::demo());
    draw(&mut a, "152_link_columns");
    a.layout = Layout::Overview;
    draw(&mut a, "153_link_harm");
    let mut d = App::new(Song::drum_demo());
    d.song.patterns[0][1].links = vec![(key(4.0), key(12.0))];
    d.show_drums();
    draw(&mut d, "154_link_drums");
}

/// Minimal: a chord's line only while the cursor is in that chord (2026-12-29).
#[test]
fn minimal_shows_a_chords_line_only_at_the_cursor() {
    // columns 2 + 3 linked over beats 1–2, 3 + 4 over beat 4, in both of two bars
    let mut s = Song::demo();
    for p in s.patterns.iter_mut() { for v in p.iter_mut() { v.notes.clear(); v.links.clear(); } }
    s.seq = vec![0, 0];
    s.patterns[0][2].links = vec![(key(0.0), key(8.0))];
    s.patterns[0][3].links = vec![(key(12.0), key(16.0))];
    // whether the lines of the first and of the second chord are there, over the whole width: beats 1–2, then beat 4
    let lines = |a: &mut App| { let c = draw(a, "340_link_minimal"); (purple(&c, 130.0, 60.0, 1270.0, 300.0) > 10, purple(&c, 130.0, 425.0, 1270.0, 560.0) > 10) };
    for l in [Layout::Columns, Layout::Overview] {
        for (v, row, want) in [(1, 0, (true, false)), (2, 7, (true, false)), (2, 8, (false, false)), (0, 0, (false, false)), (3, 0, (false, false)), (2, 12, (false, true)), (3, 15, (false, true)), (1, 12, (false, false))] {
            let mut a = App::new(s.clone());
            a.go_to(noteline_core::app::Area::Pattern);
            a.layout = l; a.cur_v = v; a.set_row(row);
            assert_eq!(lines(&mut a), (true, true), "{l:?}: both, as ever");
            a.minimal = true;
            assert_eq!(lines(&mut a), want, "{l:?}: column {v}, row {row}");
            // the harmonic view: the cursor's bar only, not the same pattern in the next one
            if l == Layout::Overview && want.0 { let c = draw(&mut a, "341_link_minimal_harm"); assert_eq!(purple(&c, 330.0, 60.0, 1270.0, 560.0), 0, "one bar"); }
        }
    }
    let mut d = App::new(Song::drum_demo());
    d.song.patterns[0][1].links = vec![(key(4.0), key(12.0))];
    d.show_drums(); d.go_to(noteline_core::app::Area::Pattern); d.minimal = true;
    let lane = |d: &mut App| { let c = draw(d, "342_link_minimal_drums"); purple(&c, 166.0, 200.0, 169.0, 420.0) > 10 };
    d.cur_v = 1; d.set_row(5); assert!(lane(&mut d), "in it");
    d.set_row(1); assert!(!lane(&mut d), "above it");
}
