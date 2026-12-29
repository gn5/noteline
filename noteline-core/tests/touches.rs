//! The pattern screen's drawn touches (2026-12-28): the beats as green triangles, the colour a struck note leaves, the playhead's ray, the open cursor (frames 305–308).
use noteline_core::app::Area;
use noteline_core::model::*;
use noteline_core::{view, App, Canvas, Key, Layout, Mods};

fn app() -> App {
    let mut a = App::new(Song::demo());
    a.go_to(Area::Pattern);
    a.cur_v = 0; a.set_row(0);
    a
}
fn draw(a: &App, now: f64) -> Canvas { let mut c = Canvas::new(view::W, view::H, 2.0); view::draw(&mut c, a, now); c }
fn frame(a: &App, now: f64, name: &str) {
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write(format!("../target/frames/{name}.png"), draw(a, now).to_png()).unwrap();
}
/// How many pixels differ in the pattern (above the PLAY line).
fn moved(a: &Canvas, b: &Canvas) -> usize { a.buf.iter().zip(&b.buf).take(a.w * 1120).filter(|(p, q)| p != q).count() }

#[test]
fn the_screen_moves_only_while_a_struck_note_leaves_its_colour() {
    let mut a = app();
    assert_eq!(moved(&draw(&a, 1.0), &draw(&a, 1.05)), 0, "nothing sounds: a still screen");
    a.key_down(Key::Enter, Mods::default(), false, 1.0); a.key_up(Key::Enter);
    a.player.drain(1.1);
    assert!(a.animating(1.2) && moved(&draw(&a, 1.1), &draw(&a, 1.3)) > 50, "its colour spreads");
    frame(&a, 1.3, "305_struck");
    a.key_down(Key::Space, Mods::default(), false, 5.0); a.key_up(Key::Space);
    a.player.drain(5.5);
    a.update(6.0);
    assert!(!a.animating(6.5), "at rest: no more frames");
    assert_eq!(moved(&draw(&a, 6.5), &draw(&a, 6.55)), 0);
}

#[test]
fn every_layout_and_the_paper_theme_draw_them() {
    let mut a = app();
    a.toggle_play(1.0);
    for i in 0..60 { a.update(1.0 + i as f64 * 0.016); a.player.drain(1.0 + i as f64 * 0.016 + 0.02); }
    for (layout, name) in [(Layout::Columns, "306_touches_columns"), (Layout::Bars, "307_touches_bars"), (Layout::Overview, "308_touches_overview")] {
        a.layout = layout;
        frame(&a, 1.96, name);
        a.paper = true;
        frame(&a, 1.96, &format!("{name}_paper"));
        a.paper = false;
    }
}

#[test]
fn a_struck_note_leaves_its_colour_even_a_short_one_then_the_screen_rests() {
    let mut a = App::new(Song::drum_demo());        // (its hits are short: gone before their colour is)
    a.go_to(Area::Pattern);
    a.layout = Layout::Columns; a.cur_v = 0; a.set_row(0);
    a.toggle_play(1.0);
    let mut now = 1.0;
    while now < 1.4 { now += 0.01; a.update(now); a.player.drain(now); }
    a.toggle_play(now);
    a.update(now + 0.01);
    assert!(a.animating(now + 0.3), "the last colour is still melting away");
    assert!(!a.animating(now + 2.0), "then nothing moves");
}

#[test]
fn the_ground_stays_black() {
    // the empty right side of the bars view (four bars: two cells free) shows nothing, stopped or playing
    let mut a = app();
    a.layout = Layout::Bars;
    let empty = |a: &App, now: f64| { let c = draw(a, now); (0..1100).all(|y| c.buf[y * c.w + 1100 * 2 - 200..y * c.w + 1270 * 2].iter().all(|p| *p == view::col::BG)) };
    assert!(empty(&a, 1.0));
    a.key_down(Key::Space, Mods::default(), false, 1.0);
    a.update(3.0);
    assert!(empty(&a, 3.0));
}

#[test]
fn a_chord_group_is_a_constellation() {
    let mut a = App::new(Song::two_five_one());
    a.go_to(Area::Pattern);
    a.cur_v = 0; a.set_row(0);
    a.toggle_play(1.0);
    let mut now = 1.0;
    while now < 1.42 { now += 0.01; a.update(now); a.player.drain(now); }
    for (layout, seam, score, name) in [(Layout::Columns, false, false, "columns"), (Layout::Bars, false, false, "bars"), (Layout::Overview, false, false, "overview"), (Layout::Columns, true, false, "seam"), (Layout::Columns, false, true, "score")] {
        (a.layout, a.seam, a.score) = (layout, seam, score);
        frame(&a, now, &format!("309_sky_{name}"));
    }
    (a.layout, a.seam, a.score) = (Layout::Columns, false, false);
    // a thread runs between PAD-1's and PAD-2's notes, above them; none between BASS and PAD-1 (not a group)
    let c = draw(&a, now);
    let thread = |x: usize| (45 * 2..72 * 2).any(|y| { let p = c.buf[y * c.w + x]; (p & 255) > 0x60 && (p >> 16 & 255) > 0x50 });
    assert!(thread((150 + 160 + 160) * 2 - 20) , "PAD-1 to PAD-2");
    assert!(!thread((150 + 160) * 2 - 20), "BASS to PAD-1");
    a.paper = true;
    frame(&a, now, "309_sky_paper");
}

#[test]
fn the_playhead_is_a_thin_line_the_same_all_along() {
    let mut a = app();
    let still = draw(&a, 1.0);
    a.toggle_play(1.0); a.update(1.3); a.player.drain(1.3);
    let c = draw(&a, 1.3);
    frame(&a, 1.3, "337_playhead");
    // column 2's (its timeline at x 310): cyan pixels, how many in each pixel column
    let cyan = |c: &Canvas, x: usize| (60 * 2..570 * 2).filter(|y| c.buf[y * c.w + x] == view::col::CYAN).count();
    let tall: Vec<usize> = (296 * 2..326 * 2).map(|x| cyan(&c, x)).collect();
    assert_eq!(tall.iter().filter(|n| **n == 4).count(), 24 * 2 - 4, "24 px long, 2 px thin, round at its ends: {tall:?}");
    assert!((296 * 2..326 * 2).all(|x| cyan(&still, x) == 0));
}
