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
