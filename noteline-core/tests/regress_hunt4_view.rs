//! Bug hunt 4 (2026-11-22): the screen during playback: playhead, glow, follow, locks, seam, ticks.
use noteline_core::app::{Focus, Layout};
use noteline_core::model::*;
use noteline_core::player::PlayMode;
use noteline_core::{view, App, Canvas};

fn render(app: &mut App, now: f64) -> Canvas {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    app.update(now);
    view::draw(&mut c, app, now);
    c
}
#[allow(dead_code)]
fn save(c: &Canvas, name: &str) {
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write(format!("../target/frames/hunt4_{name}.png"), c.to_png()).unwrap();
}
/// The playhead's y (logical px) on column `col`'s dot line (the cyan marker drawn x - 12 .. x + 12), if drawn.
fn playhead_y(c: &Canvas, col: usize) -> Option<f32> {
    let x = ((150.0 + col as f32 * 160.0 - 10.0) * 2.0) as usize;
    (60 * 2..600 * 2).find(|y| c.buf[y * c.w + x] == view::col::CYAN).map(|y| y as f32 / 2.0)
}
/// The time (16ths) a playhead y stands for, in a bar of 16ths 30 px apart (4/4 ·4).
fn y_to_t(y: f32) -> f64 { ((y + 1.0 - 75.0) / 30.0) as f64 }

/// The glow of a note fades for ¼ s after it ends (`note_glow`), and `animating` keeps frames coming for 0.3 s after.
/// But `Player::drain` drops a sounding note as soon as the drained-up-to time (`until`, the end of the audio block
/// being made: now + the output's latency) passes its end + 0.05 s. With any latency the fade is cut off.
#[test]
fn glow_fades_out_after_the_note_with_output_latency() {
    let mut app = App::new(Song::demo());
    let lat = 0.02;                                      // a small USB interface: 20 ms from the block to the ear
    app.player.lead = 0.05;
    let mut now = 1.0;
    app.player.start(&app.song, 0, 0, PlayMode::BarStart, 0, now);
    type Tracked = (usize, Option<(usize, i64)>, f64);   // (the note's column, its (slot, key), when)
    let mut tracked: Option<Tracked> = None;
    let mut fails = vec![];
    while now < 4.0 {
        now += 0.001;
        app.update(now);
        app.player.drain(now + lat);                     // the audio callback: events up to when the block is heard
        if tracked.is_none() {
            if let Some(s) = app.player.sounding.iter().find(|s| s.t1.is_finite() && now >= s.t0 && now < s.t1) { tracked = Some((s.track, s.at, s.t1)); }
        }
        if let Some((tr, at, t1)) = tracked {
            if now > t1 + 0.1 && now < t1 + 0.2
                && !app.player.sounding.iter().any(|s| s.track == tr && s.at == at) { fails.push(now - t1); }
        }
    }
    assert!(tracked.is_some());
    assert!(fails.is_empty(), "a note's glow should still fade 0.1–0.2 s after it ends, but it is gone ({} frames; first at {:.3} s past its end)", fails.len(), fails[0]);
}

/// With a larger output latency (Bluetooth: ~0.15 s) short notes are dropped from `sounding` before they are even
/// heard: no glow, no key on the piano strip.
#[test]
fn short_notes_glow_at_all_with_a_large_output_latency() {
    let mut app = App::new(Song::demo());
    let lat = 0.15;
    app.player.lead = lat + 0.01;
    let mut now = 1.0;
    app.player.start(&app.song, 0, 0, PlayMode::BarStart, 0, now);
    let mut sent = 0; let mut seen: Vec<(usize, Option<(usize, i64)>)> = vec![];
    let mut all: Vec<(usize, Option<(usize, i64)>)> = vec![];
    while now < 3.0 {
        now += 0.001;
        app.update(now);
        for s in &app.player.sounding { if s.t1 < 2.9 && !all.contains(&(s.track, s.at)) { all.push((s.track, s.at)); } }   // heard within the run
        sent += app.player.drain(now + lat).iter().filter(|e| e.is_on()).count();
        for s in &app.player.sounding { if now >= s.t0 && now <= s.t1 && !seen.contains(&(s.track, s.at)) { seen.push((s.track, s.at)); } }
    }
    let never: Vec<_> = all.iter().filter(|a| !seen.contains(a)).collect();
    assert!(never.is_empty(), "{} of {} notes ({} note-ons sent) never showed while heard: {:?}", never.len(), all.len(), sent, &never[..never.len().min(5)]);
}

/// The seam view with follow on: playback pages the slot, but the seam keeps showing the cursor's half, so the playhead
/// is off screen for half of every bar.
#[test]
fn seam_view_follow_keeps_the_playhead_on_screen() {
    let mut app = App::new(Song::demo());
    app.song.seq = vec![0, 0, 0, 0];
    app.follow = true; app.seam = true; app.layout = Layout::Columns; app.focus = Focus::Pattern;
    app.set_row(0);
    app.player.lead = 0.05;
    let mut now = 1.0;
    app.player.start(&app.song, 0, 0, PlayMode::BarStart, 0, now);
    let sd = app.song.step_dur();
    let mut missing = 0; let mut total = 0;
    while now < 1.05 + 3.0 * 16.0 * sd {
        now += sd / 2.0;
        app.player.drain(now);
        let c = render(&mut app, now);
        if app.player.now_playing(now).is_some_and(|e| !e.pre) {
            total += 1;
            if playhead_y(&c, 0).is_none() { missing += 1; if missing == 1 { save(&c, "seam_follow_no_playhead"); } }
        }
    }
    assert_eq!(missing, 0, "the playhead is off screen in {missing} of {total} frames while following in the seam view");
}

/// An end lock between two 16ths: playback jumps back there, but the playhead (gliding from the last 16th event) runs
/// on past the end lock to the 16th's end, then jumps back. It should be at the start lock right after the jump.
#[test]
fn playhead_never_runs_past_the_end_lock() {
    let mut app = App::new(Song::demo());
    app.focus = Focus::Pattern; app.layout = Layout::Columns; app.seam = false;
    app.player.lock_start = Some((0, key(2.5)));
    app.player.lock_end = Some((0, key(9.5)));
    app.player.lead = 0.05;
    let mut now = 1.0;
    app.player.start(&app.song, 0, 0, PlayMode::Locks, 0, now);
    let sd = app.song.step_dur();
    let mut bad = vec![];
    while now < 1.05 + 20.0 * sd {
        now += sd / 10.0;
        app.player.drain(now);
        let c = render(&mut app, now);
        if let Some(y) = playhead_y(&c, 0) {
            let t = y_to_t(y);
            if t > 9.5 + 0.05 || t < 2.5 - 0.05 { bad.push(format!("{:.2}", t)); if bad.len() == 1 { save(&c, "past_end_lock"); } }
        }
    }
    assert!(bad.is_empty(), "the playhead is drawn outside the locks (2.5 .. 9.5) at 16ths {:?}", bad);
}

/// The cursor box's centre y on column `col` (its cyan outline left of the note), if drawn.
fn cursor_mid_y(c: &Canvas, col: usize) -> Option<f32> {
    let x = ((150.0 + col as f32 * 160.0 + 22.0 + 42.0 - 14.0 + 10.0) * 2.0) as usize;
    let ys: Vec<usize> = (60 * 2..600 * 2).filter(|y| c.buf[y * c.w + x] == view::col::CYAN).collect();
    Some((*ys.first()? + *ys.last()?) as f32 / 4.0)
}

/// Rows closer than 18 px are pushed apart (`layout`), so every row after them is drawn lower than its time; the
/// playhead is drawn at the true time (`time_y`), so it crosses a note's row when it is not heard. Ticks 4 → 2 in exact
/// mode gives rows of their own off the ticks.
#[test]
fn playhead_crosses_a_row_when_the_row_is_heard() {
    let mut app = App::new(Song::demo());
    app.focus = Focus::Pattern; app.layout = Layout::Columns; app.seam = false; app.halo_at = None;
    app.cur_v = 0;
    app.tick_exact = true;
    app.set_ticks(2);
    let rows = app.voice(0).rows.clone();
    eprintln!("rows {rows:?}");
    app.player.lead = 0.05;
    let sd = app.song.step_dur();
    let mut worst = (0.0f32, 0.0f64);
    for (r, rt) in rows.iter().enumerate() {
        let mut a = App::new(app.song.clone());
        a.focus = Focus::Pattern; a.layout = Layout::Columns; a.seam = false; a.cur_v = 0; a.set_row(r); a.halo_at = None;
        a.player.lead = 0.05;
        a.player.start(&a.song, 0, 0, PlayMode::BarStart, 0, 1.0);
        let now = 1.0 + 0.05 + time_of(*rt) * sd + 1e-6;     // the moment row r is heard
        let c = render(&mut a, now);
        let (Some(p), Some(m)) = (playhead_y(&c, 0), cursor_mid_y(&c, 0)) else { continue };
        // the playhead's marker is 2 px high from y - 1; the cursor box is centred 1 px above its row
        let d = (p + 1.0) - (m + 1.0);
        if d.abs() > worst.0.abs() { worst = (d, time_of(*rt)); if d.abs() > 4.0 { save(&c, "playhead_vs_row"); } }
    }
    assert!(worst.0.abs() <= 4.0, "when the row at 16th {:.2} is heard the playhead is {:.1} px off it", worst.1, worst.0);
}

/// The pages (tracks, files, SOUNDS) draw the SEQ list's play marker and the piano strip with the notes sounding, but
/// `animating` counts playback only on the pattern screen: while playing on those pages no frame is drawn, so the
/// piano strip and the SEQ marker freeze on whatever the last key left there.
#[test]
fn pages_keep_drawing_the_piano_while_playing() {
    for focus in [Focus::Tracks, Focus::Files, Focus::Sounds] {
        let mut app = App::new(Song::demo());
        app.halo_at = None;
        app.player.lead = 0.05;
        let mut now = 1.0;
        app.player.start(&app.song, 0, 0, PlayMode::BarStart, 0, now);
        app.focus = focus;
        let sd = app.song.step_dur();
        let mut frames = vec![];
        for _ in 0..6 {
            now += 3.0 * sd;
            app.update(now); app.player.drain(now);
            frames.push((app.frame_due(now, 0.05), render(&mut app, now).buf));
        }
        let changes = frames.windows(2).filter(|w| w[0].1 != w[1].1).count();
        let due = frames.iter().filter(|f| f.0).count();
        assert!(changes == 0 || due > 0, "{focus:?}: the screen changes {changes} times while playing, but frame_due is never true");
    }
}

/// The MIXER page counts as animating whatever its meters show: with nothing playing and every meter at 0 the screen
/// is still, yet `frame_due` stays true forever (60 frames a second of identical pixels).
#[test]
fn a_still_mixer_page_stops_drawing() {
    let mut app = App::new(Song::demo());
    app.halo_at = None;
    app.focus = Focus::Mixer;
    let a = render(&mut app, 10.0).buf;
    let b = render(&mut app, 20.0).buf;
    assert!(a == b, "the still MIXER page draws the same pixels");
    assert!(!app.frame_due(20.0, 1.0 / 60.0), "nothing moves (not playing, meters at 0), but frame_due is true");
}

