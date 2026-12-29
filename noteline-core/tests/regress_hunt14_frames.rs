//! Bug hunt 14, frames: what is seen is in step with what is heard, and frames come as often as meant.
use noteline_core::model::*;
use noteline_core::transport::Transport;
use noteline_core::App;

const BLOCK: f64 = 512.0 / 48000.0;

/// Plays `secs` as the shells do: audio blocks made `lat` ahead of what is heard, a frame every 1/60 s in between.
/// `frame(app, now)` for each frame once the first bar sounds.
fn play(app: &mut App, lat: f64, secs: f64, mut frame: impl FnMut(&App, f64)) {
    let mut tr: Transport<()> = Transport::new();
    let mut wall = 1.0;
    app.toggle_play(wall);
    let (mut next_block, mut next_frame) = (wall, wall);
    while wall < 1.0 + secs {
        if next_block <= next_frame {
            wall = next_block;
            tr.block(app, wall + lat, wall + lat + BLOCK, 0.5 / 48000.0, None, Some(lat + BLOCK + 0.003), 0.0, |_| Some(()));
            next_block += BLOCK;
        } else { wall = next_frame; frame(app, wall); next_frame += 1.0 / 60.0; }
    }
}

/// A: with a latency (Bluetooth: 150 ms), the page turned that much before its last notes were heard: no playhead, no glow.
#[test]
fn the_page_turns_when_the_next_bar_is_heard() {
    for lat in [0.03, 0.15] {
        let mut app = App::new(Song::demo());
        app.follow = true;
        let (mut bad, mut all) = (0, 0);
        play(&mut app, lat, 12.0, |app, now| if let Some(np) = app.player.now_playing(now) {
            all += 1;
            if np.slot != app.view_slot() { bad += 1; }
        });
        assert!(all > 500);
        assert!(bad <= 6, "latency {lat}: {bad} of {all} frames show a bar that isn't the one heard");
    }
}

/// One note column + a tempo column at `bpm` from the first row, the song itself at 120.
fn tempo_song(bpm: i32) -> Song {
    let rows = (0..16).map(|r| r.to_string()).collect::<Vec<_>>().join(" ");
    let notes = (0..16).map(|r| format!("note {r} 60 80 6.25 0\n")).collect::<String>();
    Song::from_text(&format!("tracker 1\nbpm 120\nmeter 4 4\nloop -\nseq 0\ntrack 0 0 0\ntrack 0 0 1 tempo\npattern\nvoice\nrows {rows}\n{notes}voice\nrows {rows}\npoint 0 {bpm} 0\n")).unwrap()
}

/// B: the playhead glides at the tempo heard, not at the song's: with a tempo column at 60 (the song at 120) it ran each
/// 16th in half its time and stood still for the rest; at 240 it got half way and jumped.
#[test]
fn the_playhead_glides_at_the_tempo_columns_speed() {
    for bpm in [60, 100, 240] {
        let mut app = App::new(tempo_song(bpm));
        let (mut still, mut most, mut off, mut last) = (0, 0.0f64, 0.0f64, None);
        let mut n = 0;
        play(&mut app, 0.01, 3.0, |app, now| if let (Some(np), Some((_, exact))) = (app.player.now_playing(now), app.player.place(now)) {
            let p = np.x;                                             // as view/mod.rs draws it
            off = off.max((p - exact).abs());
            if let Some(l) = last.replace(p) { if p >= l { n += 1; if p - l < 1e-6 { still += 1; } most = most.max(p - l); } }
        });
        let a_frame = bpm as f64 / 60.0 * 4.0 / 60.0;
        println!("tempo {bpm}: {still} of {n} frames still, biggest step {:.2} x a frame's, off by up to {off:.2} of a 16th", most / a_frame);
        assert!(off < 0.02, "tempo {bpm}: the playhead is up to {off:.2} of a 16th from what is heard ({still} of {n} frames it stands still)");
    }
}

/// C: the pages draw 20 frames a second while playing (`frame_due`), the timer ticking 60 times a second.
#[test]
fn a_page_draws_twenty_times_a_second() {
    let mut app = App::new(Song::demo());
    app.go_to(noteline_core::app::Area::Tracks);
    let (mut drawn, mut frames) = (1.0, vec![]);
    play(&mut app, 0.01, 4.0, |app, now| if app.frame_due(now, now - drawn) { drawn = now + 0.0003; frames.push(now); });   // (stamped as the drawing starts)
    let per_s = frames.len() as f64 / 4.0;
    assert!((19.0..=21.5).contains(&per_s), "{per_s} frames a second");
}

/// D: what a note leaves moves on smoothly: no jump where its clock wraps round (every 222 s).
#[test]
fn a_smear_moves_without_a_jump() {
    use noteline_core::{view, Canvas};
    let wrap = 200.0 / 0.9;
    let mut app = App::new(tempo_song(120));
    app.song.patterns[0][0].notes.retain(|k, _| *k == 0);
    app.song.patterns[0][0].notes.values_mut().for_each(|n| n.len = WHOLE);
    app.player.start_at(&app.song, 0, 0.0, wrap - 1.5);
    app.update(wrap - 1.5);
    let mut shot = |now: f64| { let mut c = Canvas::new(view::W, view::H, 1.0); app.player.schedule(&app.song, now); view::draw(&mut c, &app, now); c.buf[..200 * 1280].to_vec() };        // (above the playhead)
    let mut diff = |a: f64| { let (x, y) = (shot(a), shot(a + 0.002)); x.iter().zip(&y).map(|(p, q)| (0..3).map(|k| ((p >> (8 * k) & 255) as i32 - (q >> (8 * k) & 255) as i32).unsigned_abs() as u64).sum::<u64>()).sum::<u64>() };
    let (before, at) = (diff(wrap - 0.011), diff(wrap - 0.001));
    println!("changed by {before} in 2 ms, {at} at the wrap");
    assert!(at < before * 3 + 500, "the smear jumps: {at}, {before} just before");
}

/// E: an engine that stopped (a host that suspended the plugin mid-sound, a device gone) leaves its meters where they were:
/// the MIXER drew the same picture 60 times a second from then on (SOUNDS and its flow page know: they look at the blocks).
#[test]
fn a_mixer_with_a_stopped_engine_is_still() {
    let mut app = App::new(Song::metal_demo());
    app.shell.sound_on = true;
    app.go_to(noteline_core::app::Area::Mixer);
    app.shell.meters.peaks[0].store(0.5f32.to_bits(), std::sync::atomic::Ordering::Relaxed);
    app.shell.meters.peaks[16].store(0.5f32.to_bits(), std::sync::atomic::Ordering::Relaxed);
    let due = (60..600).filter(|i| app.frame_due(*i as f64 / 60.0, 1.0 / 60.0)).count();
    assert!(due < 30, "{due} of 540 frames drawn, nothing moving");
}
