//! HOLD (2026-12-15) as heard: a chord looped on a built-in sound keeps its level through the loop's end, where without it
//! every voice is struck again.
use noteline_core::{model::{Song, SOUNDS}, player::PlayMode, App};
use noteline_synth::Synth;

const SR: f64 = 48000.0;
const BLOCK: usize = 256;

/// Bar `slot` of a song looped for `secs` on the built-in sounds: the left channel, and how many notes were struck.
fn looped(s: Song, slot: usize, hold: bool, secs: f64) -> (Vec<f32>, usize) {
    let mut app = App::new(s);
    app.shell.sound_on = true;
    app.player.hold = hold;
    let mut synth = Synth::new(SR as f32);
    synth.follow(&app.song);
    app.player.start(&app.song, slot, 0, PlayMode::LoopBar, 0, 0.0);
    let (mut out, mut struck) = (vec![], 0);
    while out.len() < (secs * SR) as usize {
        let t0 = out.len() as f64 / SR;
        app.update(t0);
        let ev: Vec<(usize, [u8; 3])> = app.player.drain(t0 + (BLOCK as f64 - 0.5) / SR).iter().map(|e| ((((e.t - t0) * SR).round().max(0.0) as usize).min(BLOCK - 1), e.msg)).collect();
        struck += ev.iter().filter(|e| e.1[0] & 0xF0 == 0x90 && e.1[2] > 0).count();
        let (mut l, mut r) = ([0.0f32; BLOCK], [0.0f32; BLOCK]);
        synth.render_events(&mut l, &mut r, &ev);
        out.extend_from_slice(&l);
    }
    (out, struck)
}

/// The level (rms over 50 ms: eleven cycles) around the loop's end against the one before it: (lowest, highest).
fn swing(hold: bool) -> (f32, f32) {
    let mut t = String::from("tracker 1\ntk 63000\nbpm 120\nloop -\nseq 0\ntrack 0 0 0 sound lead\npattern\nvoice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n");
    t += "note 0 57 80 100 0\n";
    let mut s = Song::from_text(&t).unwrap();
    s.tracks[0].sound = SOUNDS.iter().position(|x| *x == "lead").unwrap() as u8;
    // a plain sine that falls to 30 % after its strike: struck again, its level jumps back up
    for (k, v) in [("wave", 4.0), ("unison", 1.0), ("detune", 0.0), ("square", 0.0), ("fm", 0.0), ("cutoff", 12000.0), ("env", 0.0), ("drive", 1.0),
        ("attack", 5.0), ("decay", 300.0), ("sustain", 30.0), ("release", 5.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("reverb", 0.0), ("comp", 0.0), ("vibrato", 0.0)] {
        s.sound_set.insert((0, format!("lead.{k}")), v);
    }
    let (out, _) = looped(s, 0, hold, 5.0);
    let rms = |a: f64| { let i = (a * SR) as usize; let x = &out[i..i + 2400]; (x.iter().map(|v| v * v).sum::<f32>() / 2400.0).sqrt() };
    let before = rms(3.5);                                     // the second pass, settled (its end: 0.05 + 4 s)
    assert!(before > 0.01, "it sounds");
    (0..80).map(|i| rms(3.9 + i as f64 * 0.01) / before).fold((f32::MAX, 0.0), |(lo, hi), x| (lo.min(x), hi.max(x)))
}

#[test]
fn the_level_stays_through_the_loop() {
    let (_, hi) = swing(false);
    assert!(hi > 2.0, "without it the strike is heard: {hi}");
    let (lo, hi) = swing(true);
    assert!(lo > 0.97 && hi < 1.03, "with it the level stays: {lo} {hi}");
}

/// The shipped 2-5-1: any of its bars looped, bass and chord are struck once and stay at one level, pass after pass.
#[test]
fn the_2_5_1_demo_holds_every_bar() {
    for slot in 0..3 {
        let mut s = Song::two_five_one();
        for t in s.tracks.iter_mut().filter(|t| t.ch == 9) { t.mute = true; }
        let (out, struck) = looped(s, slot, true, 24.0);
        assert_eq!(struck, 5, "bar {}: four voices and the bass, once", slot + 1);
        let level: Vec<f32> = (4..24).map(|i| &out[i * SR as usize..(i + 1) * SR as usize]).map(|x| 10.0 * (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).log10()).collect();
        let (lo, hi) = level.iter().fold((f32::MAX, f32::MIN), |(a, b), x| (a.min(*x), b.max(*x)));
        assert!(lo > -30.0 && hi - lo < 0.6, "bar {}: {lo:.2}..{hi:.2} dB", slot + 1);
    }
}

/// Round the three bars, what two chords share rings through: from Dm9 to G13 the bass moves and C goes to B.
#[test]
fn the_2_5_1_demo_rings_through_its_changes() {
    let s = Song::two_five_one();
    let chord = |slot: usize| -> Vec<i32> { (1..5).map(|c| s.patterns[s.seq[slot]][c].notes[&0].midi).collect() };
    assert_eq!((chord(0), chord(1), chord(2)), (vec![53, 57, 60, 64], vec![53, 57, 59, 64], vec![52, 55, 59, 62]));
    let mut p = noteline_core::player::Player::new();
    p.hold = true;
    p.start(&s, 0, 0, PlayMode::BarStart, 0, 0.0);
    let mut struck = vec![];
    for i in 0..(3.0 * s.bar_dur() * 60.0) as usize { let t = i as f64 / 60.0; p.schedule(&s, t); struck.extend(p.drain(t).iter().filter(|e| e.is_on() && e.msg[0] & 15 != 9).map(|e| (((e.t - 0.04) / s.bar_dur()) as usize, e.msg[1]))); }
    for b in 0..3 { struck.sort(); println!("bar {}: {:?}", b + 1, struck.iter().filter(|x| x.0 == b).collect::<Vec<_>>()); }
    assert_eq!(struck.iter().filter(|x| x.0 == 1).map(|x| x.1).collect::<Vec<_>>(), [31, 59], "into G13");
    assert_eq!(struck.iter().filter(|x| x.0 == 2).map(|x| x.1).collect::<Vec<_>>(), [36, 52, 55, 62], "into Cmaj9 the B stays");
}
