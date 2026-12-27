//! ←→ in the PLAY fields go the way they look (2026-12-16: → from follow went to hold, past cue, and back left to cue):
//! the box round the field the cursor is on is looked for in the picture, field after field.
mod scratch;
use noteline_core::{app::{Advance, Area, Audition, Field, Key, Mods}, model::Song, pad::Button, view, App, Canvas};

const SCALE: f32 = 2.0;
/// Where the cursor's box starts on the PLAY line: the first upright as tall as a box's side (a field filled cyan is lower).
fn box_x(a: &App) -> f32 {
    let mut c = Canvas::new(view::W, view::H, SCALE);
    view::draw(&mut c, a, 100.0);
    let cyan = |p: u32| { let (r, g, b) = (p >> 16 & 255, p >> 8 & 255, p & 255); g > 0x50 && b > 0x50 && r < g / 2 };
    let y0 = ((view::PLAY_Y - 16.0) * SCALE) as usize;
    let tall = |x: &usize| {
        let (mut run, mut best) = (0, 0);
        for y in y0..y0 + (32.0 * SCALE) as usize { run = if cyan(c.buf[y * c.w + x]) { run + 1 } else { 0 }; best = best.max(run); }
        best as f32 >= 21.0 * SCALE
    };
    (0..c.w).find(tall).unwrap_or_else(|| panic!("no box for {:?}", a.seq_field)) as f32 / SCALE
}
fn walk(a: &mut App, k: Key) -> Vec<(Field, f32)> {
    let mut seen: Vec<(Field, f32)> = vec![];
    loop {
        let f = a.seq_field.expect("in the PLAY fields");
        if seen.last().is_some_and(|l| l.0 == f) { return seen; }
        seen.push((f, box_x(a)));
        a.key_down(k, Mods::default(), false, 1.0); a.key_up(k);
    }
}

#[test]
fn the_arrows_go_the_way_the_fields_stand() {
    // as it starts, and with everything on and its longest
    for (full, long) in [(false, false), (true, false), (true, true)] {
        let mut a = App::new(Song::demo());
        a.set_library(scratch::scratch("play_line_order"));
        a.go_to(Area::Play);
        if full {
            a.pad_down(Button::LT, 1.0); a.pad_up(Button::LT, 1.0);      // a pad seen: the edit step first on the line
            a.go_to(Area::Play);
            a.ring = 1;
            (a.perform, a.names, a.score, a.score_written, a.tick_exact) = (true, true, true, true, true);
            a.toggle_hold(1.0); a.toggle_cue(1.0);
            a.song.transpose = -12; a.song.bars_shown = 4;
        }
        if long { (a.listen, a.advance, a.pre_beats) = (Audition::Above, Advance::Column, 16); }
        for _ in 0..30 { a.key_down(Key::J, Mods::default(), false, 1.0); a.key_up(Key::J); }
        let right = walk(&mut a, Key::Semicolon);
        println!("{right:?}");
        assert_eq!(right.len(), 19, "every field");
        for w in right.windows(2) { assert!(w[1].1 > w[0].1 + 4.0, "→ from {:?} at {} to {:?} at {}", w[0].0, w[0].1, w[1].0, w[1].1); }
        let mut left = walk(&mut a, Key::J);
        left.reverse();
        assert_eq!(left, right, "← the same way back");
    }
}
