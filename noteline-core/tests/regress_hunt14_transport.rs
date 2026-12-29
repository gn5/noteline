//! Bug hunt 14, audio: the app busy for longer than STANDBY, and the audio starting again while a song plays.
use noteline_core::model::Song;
use noteline_core::transport::Transport;
use noteline_core::App;

const N: f64 = 256.0;
const SR: f64 = 48000.0;

/// The app locked for 0.8 s (a folder listed, a long song loaded): what comes in the first block after it.
#[test]
fn a_long_wait_for_the_app_ends_in_no_burst() {
    let mut app = App::new(Song::drum_demo());
    let mut tr: Transport<()> = Transport::new();
    let (mut t0, d, half) = (1.0, N / SR, 0.5 / SR);
    let mut most_before = 0;
    for i in 0..600 {
        if i == 3 { app.toggle_play(t0); }
        tr.block(&mut app, t0, t0 + d, half, None, Some(0.03), 0.0, |_| Some(()));
        most_before = most_before.max(tr.here.iter().filter(|(e, _)| e.is_on()).count());
        t0 += d;
    }
    let from = t0;
    let mut heard_busy = 0.0f64;
    for _ in 0..150 { tr.skip(t0, t0 + d, half, 0.0, |_| Some(())); for (e, _) in &tr.here { heard_busy = heard_busy.max(e.t - from); } t0 += d; }
    tr.block(&mut app, t0, t0 + d, half, None, Some(0.03), 0.0, |_| Some(()));
    // struck now though already over: its own note-off is in this block too
    let over = |i: usize| { let e = tr.here[i].0; tr.here[i + 1..].iter().any(|(o, _)| o.is_note() && !o.is_on() && o.msg[0] & 15 == e.msg[0] & 15 && o.msg[1] == e.msg[1]) };
    let late: Vec<f64> = (0..tr.here.len()).filter(|i| tr.here[*i].0.is_on() && t0 - tr.here[*i].0.t > 0.03 && over(*i)).map(|i| t0 - tr.here[i].0.t).collect();
    let worst = late.iter().fold(0.0f64, |a, b| a.max(*b));
    println!("busy 0.8 s: played up to {heard_busy:.3} s of it; most hits in a block before: {most_before}; late ones over already: {late:.3?}");
    assert!(late.is_empty(), "{} hits already over struck at once, up to {:.0} ms late", late.len(), worst * 1000.0);
}


/// The audio starts again while a song plays (another BUFFER on SETUP): the song waits meanwhile and goes on from there, nothing
/// is struck in a heap, and every note struck before is let go.
#[test]
fn a_song_goes_on_when_the_audio_starts_again() {
    let mut app = App::new(Song::drum_demo());
    let (d, half) = (N / SR, 0.5 / SR);
    let mut tr: Transport<()> = Transport::new();
    let (mut t0, mut on, mut most) = (1.0, std::collections::BTreeMap::new(), 0);
    let mut count = |tr: &Transport<()>, on: &mut std::collections::BTreeMap<(u8, u8), i32>| {
        for (e, _) in tr.here.iter().filter(|(e, _)| e.is_note()) { *on.entry((e.msg[0] & 15, e.msg[1])).or_insert(0) += if e.is_on() { 1 } else { -1 }; }
        most = most.max(tr.here.iter().filter(|(e, _)| e.is_on()).count());
    };
    app.toggle_play(t0);
    for _ in 0..400 { tr.block(&mut app, t0, t0 + d, half, None, Some(0.03), 0.0, |_| Some(())); count(&tr, &mut on); t0 += d; }
    let at = |a: &App, t: f64| a.player.beat_at(t).unwrap();
    let was = at(&app, t0);
    t0 += 0.7;                                                 // (no one drives the player while it starts)
    tr = Transport::new();
    for i in 0..400 {
        tr.block(&mut app, t0, t0 + d, half, None, Some(0.03), 0.0, |_| Some(()));
        if i == 0 { assert!((at(&app, t0) - was).abs() < 0.05, "on at beat {}, it was at {was}", at(&app, t0)); }
        count(&tr, &mut on);
        t0 += d;
    }
    app.toggle_play(t0);
    for _ in 0..100 { tr.block(&mut app, t0, t0 + d, half, None, Some(0.03), 0.0, |_| Some(())); count(&tr, &mut on); t0 += d; }
    assert!(on.values().all(|n| *n == 0), "left on: {on:?}");
    assert!(most <= 12, "{most} struck in one block");
}
