//! Bug hunt 3 (2026-11-21): today's screen changes: meters × ticks in every layout, the PLAY line, the left strip.
use noteline_core::app::{Area, Field, Focus, Layout};
use noteline_core::model::*;
use noteline_core::player::PlayMode;
use noteline_core::{view, App, Canvas};

fn render(app: &mut App, now: f64) -> Canvas {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    app.update(now);
    view::draw(&mut c, app, now);
    c
}
fn save(c: &Canvas, name: &str) {
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write(format!("../target/frames/hunt3_{name}.png"), c.to_png()).unwrap();
}
fn try_render(app: &mut App) -> Result<(), String> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { render(app, 1.0); })).map_err(|e| {
        e.downcast_ref::<String>().cloned().or_else(|| e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default()
    })
}

#[test]
fn every_meter_and_tick_count_in_every_layout_draws() {
    let mut fails = vec![];
    for song in [Song::showcase(), Song::metal_demo(), Song::demo()] {
        for beats in 1..=7 {
            for ticks in 1..=9 {
                let mut app = App::new(song.clone());
                app.set_meter(beats);
                app.set_ticks(ticks);
                for layout in Layout::ALL {
                    for seam in [false, true] {
                        for cur_s in [0usize, 1, 5, 1000] {
                            app.layout = layout; app.seam = seam; app.focus = Focus::Pattern;
                            let n = app.voice(app.cur_v).rows.len();
                            app.set_row(cur_s.min(n - 1));
                            if let Err(e) = try_render(&mut app) { fails.push(format!("{beats}/4 ·{ticks} {layout:?} seam={seam} row {cur_s}: {e}")); }
                        }
                    }
                }
            }
        }
    }
    assert!(fails.is_empty(), "{} panics:\n{}", fails.len(), fails.join("\n"));
}

/// The seam view shows half a bar + half the next. With an odd number of ticks in the bar (3/4 ·3, 1/4 ·1, 7/4 ·5…)
/// the half falls between two ticks, so every row of the shown voice is moved off its tick: the rows no longer sit on
/// the dots and every note draws the off-grid (nudge) ring.
#[test]
fn seam_rows_stay_on_the_ticks_with_an_odd_tick_count() {
    let mut bad = vec![];
    for (beats, ticks) in [(3u32, 3u32), (1, 1), (1, 3), (7, 5), (5, 3), (3, 4), (7, 4), (4, 3)] {
        let mut app = App::new(Song::metal_demo());
        app.set_meter(beats);
        app.set_ticks(ticks);
        app.seam = true;
        app.focus = Focus::Pattern;
        let g = 4.0 / ticks as f64;
        render(&mut app, 1.0);   // sets the view's bar and ticks
        for cur_s in 0..app.voice(0).rows.len() {
            app.set_row(cur_s);
            render(&mut app, 1.0);
            let (v, _) = view::shown(&app, 0);
            for r in v.rows.iter().map(|r| time_of(*r)) {
                if ((r / g).round() * g - r).abs() > 1e-6 { bad.push(format!("{beats}/4 ·{ticks}: cursor row {cur_s}: shown row at {r:.3} (tick {:.2})", r / g)); break; }
            }
        }
        render(&mut app, 1.0);
        if beats == 3 && ticks == 3 { app.set_row(0); save(&render(&mut app, 1.0), "seam_3_by_3"); }
    }
    bad.dedup_by(|a, b| a[..10] == b[..10]);
    assert!(bad.is_empty(), "seam rows off the ticks:\n{}", bad.join("\n"));
}

/// The PLAY line at its widest: the controller's step, locks mode with both locks on tuplet rows of far slots, a host's
/// tempo, 7/4 ·9 exact, in and out of the PLAY fields.
#[test]
fn play_line_at_its_widest() {
    let mut s = Song::showcase();
    let p = s.seq[0];
    while s.seq.len() < 40 { s.seq.push(p); }
    let mut app = App::new(s);
    app.set_meter(7);
    app.set_ticks(9);
    app.tick_exact = true;
    app.shell.bpm_editable = false;
    app.song.bpm = 140.0;
    app.pad.seen = true;
    app.play_mode = PlayMode::Locks;
    app.player.lock_start = Some((12, key(4.0 / 9.0 * 23.0)));
    app.player.lock_end = Some((37, key(4.0 / 9.0 * 61.0 + 0.123)));
    save(&render(&mut app, 1.0), "play_wide_pattern");
    app.go_to(Area::Play);
    for f in [Field::Mode, Field::Follow, Field::Snap] {
        app.seq_field = Some(f);
        save(&render(&mut app, 1.0), &format!("play_wide_{f:?}"));
    }
}

/// x where the tempo block (bpm … snap) starts, as `draw_tempo` lays it out.
fn tempo_x(c: &Canvas, app: &App) -> f32 {
    use noteline_core::canvas::Face;
    let bpm = app.song.bpm.round() as i64;
    let items = [if app.tick_exact { "exact".to_string() } else { "snap".into() }, format!("·{}", app.song.ticks),
        format!("{}/4", app.song.beats_per_bar), if app.shell.bpm_editable { bpm.to_string() } else { format!("{bpm} host") }];
    let mut x = view::W as f32 - 24.0;
    for (i, t) in items.iter().enumerate() { x -= c.measure(t, Face::B13) + if i == 1 { 2.0 } else { 14.0 }; }
    x - c.measure("bpm", Face::R12)
}
/// Is anything drawn on the PLAY line in logical x [x0, x1)?
fn lit(c: &Canvas, x0: f32, x1: f32) -> bool {
    let s = c.scale;
    let (ya, yb) = (((view::PLAY_Y - 9.0) * s) as usize, ((view::PLAY_Y + 9.0) * s) as usize);
    ((x0 * s) as usize..(x1 * s) as usize).any(|x| (ya..yb).any(|y| c.buf[y * c.w + x] & 0xffffff > 0x101010))
}

/// Every combination of the PLAY line's widest values: the fields never run into the tempo at the right end.
#[test]
fn play_fields_never_run_into_the_tempo() {
    use noteline_core::app::{Advance, Audition};
    let mut s = Song::showcase();
    let p = s.seq[0];
    while s.seq.len() < 40 { s.seq.push(p); }
    let mut bad = vec![];
    for mode in PlayMode::ALL {
        for (listen, advance) in [(Audition::Above, Advance::Column), (Audition::Chord, Advance::Stay)] {
            for host in [false, true] {
                for pad in [false, true] {
                    for field in [None, Some(Field::Mode), Some(Field::Listen), Some(Field::Advance), Some(Field::Follow)] {
                        let mut app = App::new(s.clone());
                        app.set_meter(7); app.set_ticks(9); app.tick_exact = true;
                        app.shell.bpm_editable = !host; app.song.bpm = 140.0; app.pad.seen = pad;
                        app.play_mode = mode; app.listen = listen; app.advance = advance; app.follow = false;
                        app.pre_beats = 8;
                        app.player.lock_start = Some((12, key(4.0 / 9.0 * 23.0)));
                        app.player.lock_end = Some((37, key(4.0 / 9.0 * 61.0 + 0.123)));
                        if let Some(f) = field { app.go_to(Area::Play); app.seq_field = Some(f); }
                        let c = render(&mut app, 1.0);
                        let tx = tempo_x(&c, &app);
                        if lit(&c, tx - 12.0, tx - 1.0) {
                            let name = format!("overlap_{mode:?}_{listen:?}_{host}_{pad}_{field:?}");
                            bad.push(name.clone());
                            if name.contains("Locks_Above_true_true_Some(Listen)") || bad.len() <= 1 { save(&c, &name); }
                        }
                    }
                }
            }
        }
    }
    assert!(bad.is_empty(), "{} PLAY lines run into the tempo:\n{}", bad.len(), bad.join("\n"));
}

/// The left strip at its fullest: a long sequence with sections (one folded), 12 views with two-digit columns, the
/// cursor on view 11, with and without the SND row, on the pattern and the pages.
#[test]
fn left_strip_at_its_fullest() {
    for sound in [true, false] {
        let mut s = Song::showcase();
        while s.tracks.len() < 64 { if s.add_track(s.tracks.len() - 1).is_none() { break; } }
        let p = s.seq[0];
        while s.seq.len() < 60 { s.seq.push(p); }
        s.sections = vec![Section { start: 0, color: 0, fold: false }, Section { start: 4, color: 1, fold: true },
            Section { start: 20, color: 2, fold: false }, Section { start: 22, color: 3, fold: true }];
        s.views = (0..12).map(|i| (0..7).map(|k| (50 + i + k) % 64).collect()).collect();
        let mut app = App::new(s);
        app.shell.sound_on = sound;
        app.view = 10;
        app.seq_cur = 30;
        app.song.loop_range = Some((25, 40));
        app.player.lock_start = Some((28, key(2.0))); app.player.lock_end = Some((33, key(5.0)));
        for (name, area) in [("pattern", Area::Pattern), ("seq", Area::Sequence), ("tracks", Area::Tracks), ("files", Area::Files)] {
            app.go_to(area);
            let c = render(&mut app, 1.0);
            save(&c, &format!("strip_{name}_{}", if sound { "snd" } else { "nosnd" }));
        }
    }
}

#[test]
fn frames_of_odd_grids() {
    for (beats, ticks) in [(5u32, 7u32), (1, 1), (7, 9), (3, 5)] {
        for layout in Layout::ALL {
            let mut app = App::new(if layout == Layout::Drums { Song::drum_demo() } else { Song::showcase() });
            if layout == Layout::Drums { app.show_drums(); }
            app.set_meter(beats); app.set_ticks(ticks);
            app.layout = layout; app.focus = Focus::Pattern;
            let n = app.voice(app.cur_v).rows.len();
            app.set_row(n / 2);
            let c = render(&mut app, 1.0);
            save(&c, &format!("grid_{beats}x{ticks}_{layout:?}"));
        }
    }
}

/// The PLAY fields' popups (X held) at the line's widest.
#[test]
fn play_popups_at_the_widest() {
    use noteline_core::{Key, Mods};
    let mut app = App::new(Song::showcase());
    app.set_meter(7); app.set_ticks(9); app.tick_exact = true; app.shell.bpm_editable = false; app.pad.seen = true;
    app.play_mode = PlayMode::BeforeCursor; app.pre_beats = 8; app.follow = false;
    app.listen = noteline_core::app::Audition::Above; app.advance = noteline_core::app::Advance::Column;
    for f in [Field::Mode, Field::Listen, Field::Advance, Field::Follow] {
        app.go_to(Area::Play); app.seq_field = Some(f);
        app.act_down(Key::X, Mods::default(), false, 1.0);
        let c = render(&mut app, 1.0);
        app.act_up(Key::X);
        save(&c, &format!("popup_{f:?}"));
    }
}

/// A folded section of 150 slots, the cursor on it, a lock inside it, and the sequence long enough for the scroll bar.
#[test]
fn seq_fold_with_a_three_digit_count() {
    let mut s = Song::showcase();
    let p = s.seq[0];
    while s.seq.len() < 200 { s.seq.push(p); }
    s.sections = (0..14).map(|i| Section { start: i, color: (i % 8) as u8, fold: false }).collect();
    s.sections.push(Section { start: 14, color: 3, fold: true });
    s.sections.push(Section { start: 164, color: 4, fold: false });
    let mut app = App::new(s);
    app.seq_cur = 100;
    app.go_to(Area::Sequence);
    app.seq_cur = 100;
    app.play_mode = PlayMode::Locks;
    app.player.lock_start = Some((50, key(0.0))); app.player.lock_end = Some((60, key(4.0)));
    let c = render(&mut app, 1.0);
    save(&c, "seq_fold_150");
    // the fold row (the cursor's, 5 rows down the list): its count, in the section's pink, must stop before the lock
    // brackets at SEQ_X + 86 = 91
    let s = c.scale;
    let pink = |p: u32| ((p >> 16) & 255) > 0xc0 && ((p >> 8) & 255) < 0x90 && (p & 255) > 0x90;
    let hits = ((91.0 * s) as usize..(100.0 * s) as usize).filter(|x| ((177.0 * s) as usize..(193.0 * s) as usize).any(|y| pink(c.buf[y * c.w + x]))).count();
    assert_eq!(hits, 0, "the folded section's count \"150\" runs into the lock brackets (and its cursor box) at x 91");
}

#[test]
fn strip_map_labels_fit_their_cells() {
    use noteline_core::canvas::Face;
    let c = Canvas::new(view::W, view::H, 2.0);
    let w: Vec<(String, f32)> = ["MULTI", "SPLIT", "MONO", "HARM", "DRUM", "HELP", "FILE", "SEQ", "PLAY"].iter().map(|l| (l.to_string(), c.measure(l, Face::B11))).collect();
    // MULTI and SPLIT sit side by side in cells MAP_CW = 38 px apart: the space between the two words
    let gap = 38.0 - (w[0].1 + w[1].1) / 2.0;
    assert!(gap >= 4.0, "MULTI | SPLIT: {gap} px between the words (they read as MULTISPLIT; the lit cell touches the next word)");
}

/// Every page, help page, theme and the SND row on / off, at 7/4 ·9 and 1/4 ·1: no panic, no debug assert.
#[test]
fn every_page_draws_at_odd_meters() {
    let mut fails = vec![];
    for (b, t) in [(7u32, 9u32), (1, 1), (3, 5)] {
        for sound in [false, true] {
            for paper in [false, true] {
                let mut app = App::new(Song::showcase());
                app.set_meter(b); app.set_ticks(t); app.shell.sound_on = sound; app.paper = paper; app.pad.seen = true;
                for area in [Area::Pattern, Area::Sequence, Area::Play, Area::Tracks, Area::Files, Area::Sounds, Area::Mixer] {
                    app.go_to(area);
                    if let Err(e) = try_render(&mut app) { fails.push(format!("{b}/{t} snd={sound} paper={paper} {area:?}: {e}")); }
                }
                for page in 0..3 {
                    app.help.open = true; app.help.page = page;
                    if let Err(e) = try_render(&mut app) { fails.push(format!("{b}/{t} help page {page}: {e}")); }
                    app.help.open = false;
                }
            }
        }
    }
    assert!(fails.is_empty(), "{}", fails.join("\n"));
}
