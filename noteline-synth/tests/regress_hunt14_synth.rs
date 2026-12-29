//! Bug hunt 14 (2026-12-28), the engine: its clocks against the song's.
use noteline_core::model::{Song, SOUNDS};
use noteline_core::player::{PlayMode, Player};
use noteline_synth::Synth;

const SR: f32 = 48000.0;
// a bare sine, nothing after it
const SINE: [(&str, f32); 19] = [("wave", 4.0), ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("square", 0.0), ("fm", 0.0), ("cutoff", 12000.0), ("env", 0.0), ("reso", 0.0),
    ("drive", 1.0), ("attack", 0.0), ("sustain", 100.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("reverb", 0.0), ("comp", 0.0), ("cabinet", 16000.0), ("release", 5.0)];

fn song_on(sound: &str, bpm: f64, set: &[(&str, f32)]) -> Song {
    let mut s = Song::metal_demo();
    for t in &mut s.tracks { t.sound = 0; }
    s.tracks[0].sound = SOUNDS.iter().position(|x| *x == sound).unwrap() as u8;
    s.tracks[0].ch = 0;
    s.bpm = bpm;
    s.sound_set.clear();
    for (k, v) in set { s.sound_set.insert((0, format!("{sound}.{k}")), *v); }
    s
}
fn lead(bpm: f64, set: &[(&'static str, f32)]) -> Song {
    let mut all = SINE.to_vec();
    all.extend_from_slice(set);
    song_on("lead", bpm, &all)
}
fn render(s: &mut Synth, secs: f32, ev: &[(usize, [u8; 3])]) -> (Vec<f32>, Vec<f32>) {
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    s.render_events(&mut l, &mut r, ev);
    (l, r)
}
fn peak(x: &[f32]) -> f32 { x.iter().fold(0.0, |m, v| m.max(v.abs())) }
const ON: [u8; 3] = [0x90, 69, 110];
const OFF: [u8; 3] = [0x80, 69, 0];

/// A tempo column at 60 bpm in a 120 bpm song: the notes are a second a beat apart, a 1/4 echo must be too.
#[test]
fn echoes_follow_a_tempo_column() {
    let mut song = lead(120.0, &[("d_mix", 100.0), ("d_mode", 2.0), ("d_time", 3.0), ("d_fb", 0.0)]);
    let k = song.tracks.len() - 1;
    song.tracks[k].kind = noteline_core::model::TrackKind::Tempo;
    let p0 = song.seq[0];
    song.patterns[p0][k].points = [(0, noteline_core::model::Point { val: 60, smooth: 0 })].into();
    let mut p = Player::new();
    p.start(&song, 0, 0, PlayMode::BarStart, 0, 0.0);
    p.schedule(&song, 0.1);
    let bpm = p.tempo_changes().last().unwrap().1;
    assert!((bpm - 60.0).abs() < 1e-6, "the player plays at {bpm}");
    let run = |mix: f32| {
        let mut s = Synth::new(SR);
        let mut song = song.clone();
        song.sound_set.insert((0, "lead.d_mix".into()), mix);
        s.follow_at(&song, p.bpm_at(&song, 0.1));         // as the shells tell it
        render(&mut s, 1.5, &[(0, ON), (480, OFF)]).0
    };
    let (dry, wet) = (run(0.0), run(100.0));
    let at = dry.iter().zip(&wet).position(|(a, b)| (a - b).abs() > 1e-3).unwrap() as f32 / SR;
    assert!((at - 1.0).abs() < 0.01, "a 1/4 echo comes after {at} s, a beat is 1 s");
}

/// A square LFO on PAN at "4 bars" (8 s a cycle at 120 bpm) flips every 4 s, for as long as it plays.
#[test]
fn a_slow_lfo_stays_on_the_bars() {
    for (speed, half) in [(0.0, 4.0f64), (1.0, 2.0), (2.0, 1.0)] {
        let mut s = Synth::new(SR);
        s.follow(&lead(120.0, &[("l1_dest", 15.0), ("l1_shape", 2.0), ("l1_mode", 1.0), ("l1_speed", speed), ("l1_depth", 100.0)]));
        let (l, r) = render(&mut s, 33.0, &[(0, ON)]);
        // (which side, over 5 ms)
        let side: Vec<bool> = l.chunks(240).zip(r.chunks(240)).map(|(a, b)| peak(a) > peak(b)).collect();
        let flips: Vec<f64> = side.windows(2).enumerate().filter(|(_, w)| w[0] != w[1]).map(|(i, _)| (i + 1) as f64 * 0.005).collect();
        let n = flips.len();
        let last = flips[n - 1];
        assert!((last - n as f64 * half).abs() < 0.012, "flip {n} at {last} s, due {}", n as f64 * half);
    }
}

/// A bell's pitch must not step while it rings (4200 Hz, over 6 s).
#[test]
fn a_ringing_bell_keeps_its_pitch() {
    let mut s = Synth::new(SR);
    s.follow(&song_on("drums", 120.0, &[("reverb", 0.0), ("bell_decay", 200.0)]));
    let (l, _) = render(&mut s, 5.5, &[(0, [0x99 & 0xF0, 70, 120])]);
    // (the phase of 4200 Hz over a second's window start and end)
    let phase = |at: f32| {
        let i0 = (at * SR) as usize;
        let (mut a, mut b) = (0.0f64, 0.0f64);
        for i in i0..i0 + 480 { let w = std::f64::consts::TAU * 4200.0 * i as f64 / SR as f64; a += l[i] as f64 * w.cos(); b += l[i] as f64 * w.sin(); }
        a.atan2(b)
    };
    let hz = |at: f32| {
        // turns gained over 40 steps of 1 ms
        let mut sum = 0.0;
        for k in 0..40 { let d = phase(at + (k + 1) as f32 * 0.001) - phase(at + k as f32 * 0.001); sum += (d + std::f64::consts::PI).rem_euclid(std::f64::consts::TAU) - std::f64::consts::PI; }
        4200.0 + sum / std::f64::consts::TAU / 0.04
    };
    let got: Vec<f64> = [0.3, 0.7, 1.5, 3.0, 4.5].iter().map(|t| 1200.0 * (hz(*t) / hz(0.3)).log2()).collect();
    assert!(got.iter().all(|c| c.abs() < 1.0), "cents against its pitch at 0.3 s: {got:.1?}");
}

/// BBD SPREAD makes the right side's time up to half as long again: in ping-pong that is longer than a channel stays awake.
#[test]
fn a_long_spread_echo_is_not_lost_to_sleep() {
    let run = |bpm: f64| {
        let mut s = Synth::new(SR);
        s.follow(&lead(bpm, &[("d_mix", 100.0), ("d_mode", 0.0), ("d_time", 15.0), ("d_ms", 1300.0), ("d_fb", 70.0), ("bbd_spread", 100.0)]));
        let (_, r) = render(&mut s, 4.0, &[(0, ON), (480, OFF)]);
        peak(&r[(3.1 * SR) as usize..(3.5 * SR) as usize])
    };
    // (FREE: the same echo whatever the tempo; a slow tempo keeps the channel awake longer)
    let (slow, fast) = (run(40.0), run(120.0));
    assert!(slow > 0.001 && (fast - slow).abs() < 0.1 * slow, "the right side's echo at 3.25 s: {slow} at 40 bpm, {fast} at 120");
}

/// The tempo moved by 1 bpm under a held note: a synced LFO goes on from where it is (no jump of the level, no click).
#[test]
fn a_tempo_change_under_a_held_note_does_not_jump() {
    {
        let (what, set) = ("tremolo", vec![("tremolo", 100.0), ("lfo_sync", 3.0)]);
        let mut s = Synth::new(SR);
        s.follow(&lead(120.0, &set));
        let level = |x: &[f32]| (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt();
        // (A4: windows of 5 turns)
        let w = (5.0 * SR / 440.0) as usize;
        let mut l = render(&mut s, 30.1, &[(0, ON)]).0;
        let at = l.len();
        s.follow(&lead(121.0, &set));
        l.extend(render(&mut s, 2.0, &[]).0);
        let lv: Vec<f32> = l[at - 48000..].chunks(w).map(level).collect();
        let k = 48000 / w;
        let step = |r: std::ops::Range<usize>| r.map(|i| (lv[i + 1] - lv[i]).abs()).fold(0.0, f32::max);
        let (there, usual) = (step(k - 2..k + 2), step(4..k - 4).max(step(k + 4..k + 80)));
        assert!(there < 1.5 * usual, "{what}: the level steps by {there} at the change, {usual} at most otherwise");
    }
}

/// A synced echo stays on the beat at a slow tempo too (the line is 2 s long: 1/2 at 50 bpm is 2.4 s).
#[test]
fn a_synced_echo_is_on_the_beat_at_a_slow_tempo() {
    let run = |mix: f32| {
        let mut s = Synth::new(SR);
        s.follow(&lead(50.0, &[("d_mix", mix), ("d_mode", 1.0), ("d_time", 5.0), ("d_fb", 0.0)]));
        render(&mut s, 3.0, &[(0, ON), (480, OFF)]).0
    };
    let (dry, wet) = (run(0.0), run(100.0));
    let at = dry.iter().zip(&wet).position(|(a, b)| (a - b).abs() > 1e-3).unwrap() as f64 / SR as f64;
    // (a time that fits, on the grid: half of it would do)
    let beats = at / 1.2 * 4.0;
    assert!((beats - beats.round()).abs() < 0.02, "the 1/2 echo comes after {at:.3} s: {:.3} beats", at / 1.2);
}

/// The delay switched off and on again while the channel plays: what was in it then doesn't come back.
#[test]
fn a_delay_turned_on_again_starts_empty() {
    let on = lead(120.0, &[("d_mix", 100.0), ("d_mode", 1.0), ("d_time", 5.0), ("d_fb", 0.0)]);
    let mut off = on.clone();
    off.sound_set.insert((0, "lead.d_on".into()), 0.0);
    let mut s = Synth::new(SR);
    s.follow(&on);
    render(&mut s, 0.3, &[(0, [0x90, 81, 127]), (4800, [0x80, 81, 0]), (4800, [0x90, 45, 5])]);      // a loud note, then a soft one held
    s.follow(&off);
    let quiet = peak(&render(&mut s, 10.0, &[]).0[4800..]);
    s.follow(&on);
    let back = peak(&render(&mut s, 2.0, &[]).0);
    assert!(back < 3.0 * quiet, "ten seconds later the loud note's echo comes: {back} over {quiet}");
}
