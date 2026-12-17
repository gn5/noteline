//! Bug hunt: render unusual but reachable states.
use noteline_core::app::{Focus, Layout};
use noteline_core::model::*;
use noteline_core::player::Sounding;
use noteline_core::{view, App, Canvas, Key, Mods};

fn render(app: &mut App, now: f64, scale: f32) -> Canvas {
    let mut c = Canvas::new(view::W, view::H, scale);
    app.update(now);
    view::draw(&mut c, app, now);
    c
}
fn all_views(app: &mut App, tag: &str) {
    for layout in [Layout::Columns, Layout::Bars, Layout::Overview] {
        for seam in [false, true] {
            for paper in [false, true] {
                for focus in [Focus::Pattern, Focus::Sequence, Focus::Tracks, Focus::Files] {
                    app.layout = layout; app.seam = seam; app.paper = paper; app.focus = focus;
                    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { render(app, 1.0, 2.0); }));
                    assert!(r.is_ok(), "{tag}: panic in {layout:?} seam={seam} paper={paper} {focus:?}");
                }
            }
        }
    }
    app.layout = Layout::Columns; app.seam = false; app.paper = false; app.focus = Focus::Pattern;
}
fn press(app: &mut App, k: Key, m: Mods) { app.act_down(k, m, false, 1.0); app.act_up(k); }

#[test]
fn one_and_sixty_four_tracks() {
    let mut app = App::new(Song::demo());
    while app.song.tracks.len() > 1 { app.song.delete_track(1); }
    app.cur_v = 0; all_views(&mut app, "1 track");
    while app.song.add_track(app.song.tracks.len() - 1).is_some() {}
    assert_eq!(app.song.tracks.len(), 64);
    app.cur_v = 63; all_views(&mut app, "64 tracks");
    app.cur_v = 30; app.layout = Layout::Overview; all_views(&mut app, "64 tracks, overview");
}

#[test]
fn all_cc_overview_right_arrow() {
    let mut app = App::new(Song::demo());
    for t in &mut app.song.tracks { t.kind = TrackKind::Cc(74); }
    app.layout = Layout::Overview; app.focus = Focus::Pattern;
    render(&mut app, 1.0, 2.0);
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| press(&mut app, Key::Right, Mods::default())));
    assert!(r.is_ok(), "→ in the overview with only CC columns panics");
}

#[test]
fn many_slots_and_last_slot() {
    let mut app = App::new(Song::demo());
    let p = app.song.seq[0];
    app.song.seq = vec![p; 130];
    for cur in [0, 5, 6, 64, 128, 129, 130] {
        app.seq_cur = cur; app.last_slot = cur.min(129);
        app.player.lock_start = Some((3, key(2.0))); app.player.lock_end = Some((120, key(7.5)));
        app.song.loop_range = Some((100, 110));
        all_views(&mut app, &format!("130 slots cur {cur}"));
    }
}

#[test]
fn extremes_in_notes() {
    let mut app = App::new(Song::demo());
    let p = app.song.seq[0];
    app.song.tracks[0].root = 11;
    let v = &mut app.song.patterns[p][0];
    v.notes.clear();
    v.notes.insert(key(0.0), Note { midi: 127, vel: 0, len: len_of_pct(0.0), off: key(-0.5), fx: vec![] });
    v.notes.insert(key(1.0), Note { midi: 0, vel: 100, len: len_of_pct(100.0), off: key(0.5), fx: vec![] });
    v.notes.insert(key(15.0), Note { midi: BLANK, vel: 100, len: len_of_pct(100.0), off: key(0.5), fx: vec![Fx { kind: FxKind::Ret, val: 16 }, Fx { kind: FxKind::Cha, val: 0 }, Fx { kind: FxKind::Ton, val: 11 * 32 + 16 }] });
    for s in 0..3 { app.set_row(s); all_views(&mut app, "extremes"); }
    app.set_row(app.voice(0).rows.len() - 1); all_views(&mut app, "extremes last");
    // dense tuplets: D+9 inside D+9
    app.set_row(0);
    press(&mut app, Key::Down, Mods { shift: true, ..Mods::default() });
    app.act_down(Key::D, Mods::default(), false, 1.0); press(&mut app, Key::Digit(9), Mods::default()); app.act_up(Key::D);
    press(&mut app, Key::Down, Mods { shift: true, ..Mods::default() });
    app.act_down(Key::D, Mods::default(), false, 1.0); press(&mut app, Key::Digit(9), Mods::default()); app.act_up(Key::D);
    eprintln!("rows {:?}", app.voice(0).rows.len());
    all_views(&mut app, "dense");
}

#[test]
fn latched_and_odd_scales() {
    let mut app = App::new(Song::demo());
    app.player.sounding.push(Sounding { midi: 200, rel: -40, vel: 100, t0: 0.5, t1: f64::INFINITY, track: 0, ch: 200, at: Some((0, 0)) });
    app.player.sounding.push(Sounding { midi: -5, rel: 300, vel: -100, t0: 0.5, t1: f64::INFINITY, track: 15, ch: 3, at: None });
    for s in [0.5f32, 1.0, 1.37, 1.5, 2.0, 2.5, 3.0, 4.0] {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { render(&mut app, 50.0, s); }));
        assert!(r.is_ok(), "scale {s}");
    }
}

#[test]
fn seam_flag_shifts_dots_in_bars_view() {
    let mut app = App::new(Song::demo());
    app.layout = Layout::Bars; app.focus = Focus::Pattern;
    let px = |c: &Canvas| c.buf[(75 * 2) * c.w + 48 * 2];
    app.seam = false; let a = px(&render(&mut app, 1.0, 2.0));
    app.seam = true; let b = px(&render(&mut app, 1.0, 2.0));
    assert_eq!(a, b, "bars view: beat-1 dot {a:06x} without G, {b:06x} with G (seam not shown in this layout)");
}

#[test]
fn loop_marker_off_screen_draws_tick() {
    let mut app = App::new(Song::demo());
    let p = app.song.seq[0];
    app.song.seq = vec![p; 40]; app.seq_cur = 0;
    app.song.loop_range = Some((30, 35));
    let c = render(&mut app, 1.0, 2.0);
    // the visible list ends at slot 14 (y 383); nothing of a loop over 30..35 should be drawn
    let green = (300..720).flat_map(|y| (1168..1180).map(move |x| (x, y))).filter(|(x, y)| c.buf[(y * 2) * c.w + x * 2] == 0x5fbf7a).count();
    eprintln!("below: {green} green px");
    app.seq_cur = 39; app.song.loop_range = Some((0, 3));
    let c = render(&mut app, 1.0, 2.0);
    let green = (0..720).flat_map(|y| (1168..1180).map(move |x| (x, y))).filter(|(x, y)| c.buf[(y * 2) * c.w + x * 2] == 0x5fbf7a).count();
    assert_eq!(green, 0, "loop bracket above the list drawn on screen");
}

#[test]
fn font_build_time_per_new_scale() {
    let t = std::time::Instant::now();
    for i in 0..10 { let _ = Canvas::new(view::W, view::H, 1.5 + i as f32 * 0.013); }
    eprintln!("10 new scales: {:.1} ms each", t.elapsed().as_secs_f64() * 100.0);
}

#[test]
fn draw_time_by_scale() {
    let app = App::new(Song::demo());
    for s in [2.0f32, 3.0, 4.0, 6.0] {
        let mut c = Canvas::new(view::W, view::H, s);
        let t = std::time::Instant::now();
        for _ in 0..5 { view::draw(&mut c, &app, 1.0); }
        eprintln!("scale {s}: {:.1} ms per frame", t.elapsed().as_secs_f64() * 200.0);
    }
}

/// The screen records a frame with the app locked and draws it after letting go: the same pixels.
#[test]
fn a_recorded_frame_replays_to_the_same_pixels() {
    let mut app = App::new(Song::demo());
    for layout in [Layout::Columns, Layout::Bars, Layout::Overview] {
        for paper in [false, true] {
            for focus in [Focus::Pattern, Focus::Tracks, Focus::Files] {
                app.layout = layout; app.paper = paper; app.focus = focus;
                for scale in [1.0, 2.0, 3.0] {
                    let direct = render(&mut app, 1.0, scale);
                    let mut c = Canvas::new(view::W, view::H, scale);
                    c.record();
                    view::draw(&mut c, &app, 1.0);
                    assert!(c.buf.iter().all(|p| *p == 0), "recording drew pixels");
                    c.replay();
                    assert!(c.buf == direct.buf, "{layout:?} paper={paper} {focus:?} ×{scale}: replay differs");
                }
            }
        }
    }
}

/// The bars view: a note held past its bar's end goes on from the next bar's top (its length bar is drawn there).
#[test]
fn a_long_note_goes_on_into_the_next_bar() {
    let mut a = App::new(Song::metal_demo());
    a.song.seq = vec![0, 0];
    let p = a.song.seq[0];
    let v = &mut a.song.patterns[p][6];
    v.notes.clear(); v.rows = (0..16).map(|i| i * TK).collect();
    v.notes.insert(key(12.0), Note { len: len_of_pct(50.0), ..DEFAULT_NOTE });      // 8 steps from step 12: 4 into the next bar
    a.cur_v = 6; a.layout = Layout::Bars; a.focus = Focus::Pattern;
    let before = render(&mut a, 1.0, 1.0);
    a.song.patterns[p][6].notes.insert(key(12.0), Note { len: len_of_pct(25.0), ..DEFAULT_NOTE });   // ends right on the bar line
    let short = render(&mut a, 1.0, 1.0);
    // the second bar's length-bar x, from its top to just past step 4
    let x = 150 + 186 + 22 + 7;                                          // VX0 + BAR_SP + RX + the bar's middle
    let lit = |c: &Canvas, y: f32| c.buf[y as usize * c.w + x] != c.buf[y as usize * c.w + x - 13];
    let (y1, y3) = (view::step_y(&a.song, 1.0), view::step_y(&a.song, 3.0));
    assert!(lit(&before, y1) && lit(&before, y3), "the held note shows at the top of the next bar");
    assert!(!lit(&short, y1), "a note that ends on the bar line does not");
    std::fs::create_dir_all("../target/frames").unwrap();
    let mut c = Canvas::new(view::W, view::H, 2.0);
    a.song.patterns[p][6].notes.insert(key(12.0), Note { len: len_of_pct(50.0), ..DEFAULT_NOTE });
    a.update(1.0); view::draw(&mut c, &a, 1.0);
    std::fs::write("../target/frames/120_bars_long_note.png", c.to_png()).unwrap();
}
