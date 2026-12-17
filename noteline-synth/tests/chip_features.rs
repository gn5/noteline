//! The chip features (2026-11-24) and what came with them, through the real engine: step tables at SPEED, CHORD as an
//! arpeggio, the NES noise / triangle / pitch, the C64's ring and combined waves, the second filter on each voice
//! (FILTER 2, once BASE WIDTH; KEY), the delay's MODE. Each is off unless asked for: older songs sound the same.

use noteline_core::model::{Song, SOUNDS};
use noteline_synth::Synth;

const SR: f32 = 48000.0;

fn song(sound: &str, set: &[(&str, f32)], bpm: f64) -> Song {
    let mut s = Song::metal_demo();
    for t in &mut s.tracks { t.sound = 0; }
    s.tracks[0].sound = SOUNDS.iter().position(|x| *x == sound).unwrap() as u8;
    s.tracks[0].ch = 0;
    s.bpm = bpm as _;
    s.sound_set.clear();
    for (k, v) in set { s.sound_set.insert((0, format!("{sound}.{k}")), *v); }
    s
}
/// A plain sine, no effects, held at full level.
const SINE: [(&str, f32); 16] = [("wave", 4.0), ("unison", 1.0), ("detune", 0.0), ("square", 0.0), ("fm", 0.0), ("cutoff", 12000.0), ("env", 0.0), ("reso", 0.0),
    ("drive", 1.0), ("attack", 0.0), ("sustain", 100.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("reverb", 0.0), ("comp", 0.0)];
fn with(extra: &[(&'static str, f32)]) -> Vec<(&'static str, f32)> { let mut v = SINE.to_vec(); v.extend_from_slice(extra); v }

fn play2(song: &Song, secs: f32, events: &[(f32, [u8; 3])]) -> (Vec<f32>, Vec<f32>) {
    let mut s = Synth::new(SR);
    s.follow(song);
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    let ev: Vec<(usize, [u8; 3])> = events.iter().map(|(t, m)| ((t * SR) as usize, *m)).collect();
    s.render_events(&mut l, &mut r, &ev);
    assert!(l.iter().chain(&r).all(|v| v.is_finite() && v.abs() <= 1.0));
    (l, r)
}
fn play(song: &Song, secs: f32, events: &[(f32, [u8; 3])]) -> Vec<f32> { play2(song, secs, events).0 }
fn win(x: &[f32], a: f32, b: f32) -> &[f32] { &x[(a * SR) as usize..(b * SR) as usize] }
fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt() }
fn hz(x: &[f32], a: f32, b: f32) -> f32 { win(x, a, b).windows(2).filter(|p| p[0] <= 0.0 && p[1] > 0.0).count() as f32 / (b - a) }
fn midi_hz(n: f32) -> f32 { 440.0 * 2f32.powf((n - 69.0) / 12.0) }
const ON: fn(u8) -> [u8; 3] = |n| [0x90, n, 100];
const OFF: fn(u8) -> [u8; 3] = |n| [0x80, n, 0];

#[test]
fn a_table_steps_the_volume_while_the_note_is_held() {
    // "pluck": fifteen down to nothing in twelve 60 Hz frames, though the note is held at full sustain
    let x = play(&song("chip", &with(&[("table", 1.0)]), 120.0), 0.6, &[(0.0, ON(69))]);
    let early = rms(win(&x, 0.0, 0.03));
    assert!(early > 0.02 && rms(win(&x, 0.25, 0.5)) < early * 0.01, "{early} {}", rms(win(&x, 0.25, 0.5)));
    // SPEED 1/16 at 60 bpm (a step every quarter second): still sounding half a second in
    let slow = play(&song("chip", &with(&[("table", 1.0), ("speed", 3.0)]), 60.0), 1.0, &[(0.0, ON(69))]);
    assert!(rms(win(&slow, 0.4, 0.5)) > early * 0.5);
    // off (the default): held
    let plain = play(&song("chip", &SINE, 120.0), 0.6, &[(0.0, ON(69))]);
    assert!(rms(win(&plain, 0.25, 0.5)) > early * 0.8);
}

#[test]
fn a_table_steps_the_pitch_and_the_wave() {
    // "arp octave": the note and its octave, a step each; at SPEED 1/16 and 120 bpm a step is 0.125 s
    let x = play(&song("chip", &with(&[("table", 10.0), ("speed", 3.0)]), 120.0), 0.6, &[(0.0, ON(57))]);
    let a = midi_hz(57.0);
    assert!((hz(&x, 0.01, 0.12) - a).abs() < 12.0 && (hz(&x, 0.135, 0.245) - 2.0 * a).abs() < 20.0, "{} {}", hz(&x, 0.01, 0.12), hz(&x, 0.135, 0.245));
    // "hit bass": a noise hit, then the sine (its own wave, -1)
    let h = play(&song("chip", &with(&[("table", 20.0)]), 120.0), 0.5, &[(0.0, ON(45))]);
    assert!(hz(&h, 0.0, 0.016) > 1500.0, "noise first: {}", hz(&h, 0.0, 0.016));
    assert!((hz(&h, 0.2, 0.45) - midi_hz(45.0)).abs() < 5.0, "then the note: {}", hz(&h, 0.2, 0.45));
}

#[test]
fn chord_plays_the_held_notes_in_turn_on_one_voice() {
    let chord = [(0.0, ON(60)), (0.0, ON(64)), (0.0, ON(67)), (0.6, OFF(60)), (0.6, OFF(64)), (0.6, OFF(67))];
    let at = |x: &[f32], k: f32| hz(x, k * 0.125 + 0.012, k * 0.125 + 0.115);
    let (c, e, g) = (midi_hz(60.0), midi_hz(64.0), midi_hz(67.0));
    let near = |f: f32, want: f32| (f - want).abs() < 10.0;
    // up, in 16ths of 120 bpm: C E G C
    let up = play(&song("chip", &with(&[("chord", 1.0), ("speed", 3.0)]), 120.0), 1.0, &chord);
    assert!(near(at(&up, 0.0), c) && near(at(&up, 1.0), e) && near(at(&up, 2.0), g) && near(at(&up, 3.0), c), "{} {} {} {}", at(&up, 0.0), at(&up, 1.0), at(&up, 2.0), at(&up, 3.0));
    // one voice: no louder than a single note
    let one = play(&song("chip", &with(&[("chord", 1.0), ("speed", 3.0)]), 120.0), 1.0, &[(0.0, ON(60))]);
    assert!((rms(win(&up, 0.02, 0.5)) / rms(win(&one, 0.02, 0.5)) - 1.0).abs() < 0.1);
    // down: G E C
    let down = play(&song("chip", &with(&[("chord", 2.0), ("speed", 3.0)]), 120.0), 1.0, &chord);
    assert!(near(at(&down, 0.0), g) && near(at(&down, 1.0), e) && near(at(&down, 2.0), c));
    // up down: C E G E C
    let ud = play(&song("chip", &with(&[("chord", 3.0), ("speed", 3.0)]), 120.0), 1.0, &chord);
    assert!(near(at(&ud, 2.0), g) && near(at(&ud, 3.0), e) && near(at(&ud, 4.0), c));
    // let go of every key: it fades (the release), nothing hangs
    assert!(rms(win(&up, 0.85, 1.0)) < 0.001);
    // a key added while it plays joins the turns
    let added = play(&song("chip", &with(&[("chord", 1.0), ("speed", 3.0)]), 120.0), 0.6, &[(0.0, ON(60)), (0.13, ON(72))]);
    assert!(near(at(&added, 2.0), c) && near(at(&added, 3.0), midi_hz(72.0)), "{} {}", at(&added, 2.0), at(&added, 3.0));
    // off: a chord
    let poly = play(&song("chip", &SINE, 120.0), 1.0, &chord);
    assert!(rms(win(&poly, 0.02, 0.5)) > rms(win(&one, 0.02, 0.5)) * 1.3);
}

#[test]
fn the_articulations_arpeggio_follows_speed() {
    // ART "arp octave" at SPEED 1/16 of 120 bpm: a step each 0.125 s (at 60 Hz, as written, a frame each)
    let a = midi_hz(57.0);
    let ev = [(0.0, [0xB0, 22, noteline_core::sound::art_index("arp octave").unwrap() as u8 + 1]), (0.0, ON(57))];
    let x = play(&song("chip", &with(&[("speed", 3.0)]), 120.0), 0.6, &ev);
    assert!((hz(&x, 0.01, 0.12) - a).abs() < 12.0 && (hz(&x, 0.135, 0.245) - 2.0 * a).abs() < 20.0);
}

#[test]
fn nes_noise_hisses_metal_noise_plays_the_note() {
    // the long noise: no pitch (its zero crossings far above the note's)
    let n = play(&song("chip", &with(&[("wave", 6.0)]), 120.0), 0.5, &[(0.0, ON(60))]);
    assert!(rms(win(&n, 0.1, 0.4)) > 0.02 && hz(&n, 0.1, 0.4) > 1000.0);
    // the short noise repeats every 93 clocks: a cycle of the note. The sound a period later is the same one
    let m = play(&song("chip", &with(&[("wave", 7.0)]), 120.0), 0.5, &[(0.0, ON(60))]);
    let lag = |x: &[f32], d: usize| { let w = win(x, 0.1, 0.4); let a: f32 = w.iter().zip(&w[d..]).map(|(p, q)| p * q).sum(); a / w.iter().map(|p| p * p).sum::<f32>() };
    let per = (SR / midi_hz(60.0)).round() as usize;
    assert!(lag(&m, per) > 0.6, "metal repeats: {}", lag(&m, per));
    assert!(lag(&n, per) < 0.3, "the hiss doesn't: {}", lag(&n, per));
    // the stairs of the NES triangle: brighter than the smooth one
    let d = |x: &[f32]| rms(&win(x, 0.1, 0.4).windows(2).map(|p| p[1] - p[0]).collect::<Vec<_>>()) / rms(win(x, 0.1, 0.4));
    let stairs = play(&song("chip", &with(&[("wave", 5.0)]), 120.0), 0.5, &[(0.0, ON(45))]);
    let smooth = play(&song("chip", &with(&[("wave", 3.0)]), 120.0), 0.5, &[(0.0, ON(45))]);
    assert!(d(&stairs) > d(&smooth) * 1.5, "{} {}", d(&stairs), d(&smooth));
}

#[test]
fn every_wave_plays() {
    for w in 0..11 {
        let x = play(&song("chip", &with(&[("wave", w as f32), ("pw", 30.0)]), 120.0), 0.3, &[(0.0, ON(60))]);
        assert!(rms(win(&x, 0.05, 0.25)) > 0.01, "wave {w}");
    }
}

#[test]
fn nes_pitch_puts_high_notes_out_of_tune_as_the_console_did() {
    // C8: 4186 Hz asked; the NES timer's nearest period (26) plays 1789773 / (16 · 27) = 4143 Hz
    let x = play(&song("chip", &with(&[("nes", 1.0)]), 120.0), 0.5, &[(0.0, ON(108))]);
    let plain = play(&song("chip", &SINE, 120.0), 0.5, &[(0.0, ON(108))]);
    assert!((hz(&x, 0.1, 0.4) - 4143.0).abs() < 10.0, "{} (plain {})", hz(&x, 0.1, 0.4), hz(&plain, 0.1, 0.4));
    assert!((hz(&plain, 0.1, 0.4) - 4186.0).abs() < 10.0);
}

#[test]
fn ring_multiplies_the_main_wave_by_osc_3() {
    // two sines at the same pitch multiplied: twice the frequency
    let x = play(&song("chip", &with(&[("ring", 100.0), ("o3_wave", 4.0), ("square", 0.0), ("sq_oct", 0.0)]), 120.0), 0.5, &[(0.0, ON(57))]);
    assert!((hz(&x, 0.1, 0.4) - 2.0 * midi_hz(57.0)).abs() < 8.0, "{}", hz(&x, 0.1, 0.4));
}

#[test]
fn base_width_is_a_band_on_each_voice_and_key_moves_the_filters_with_the_note() {
    let level = |set: &[(&'static str, f32)], n: u8| rms(win(&play(&song("lead", &with(set), 120.0), 0.4, &[(0.0, ON(n))]), 0.1, 0.35));
    // a 110 Hz sine under a 1 kHz BASE: gone
    assert!(level(&[("base", 1000.0)], 45) < level(&[], 45) * 0.05, "{} {}", level(&[("base", 1000.0)], 45), level(&[], 45));
    // a 1.76 kHz sine over a band 200–400 Hz (WIDTH one octave): gone
    assert!(level(&[("base", 200.0), ("bw", 1.0)], 93) < level(&[], 93) * 0.1);
    // inside the band: through
    assert!(level(&[("base", 200.0), ("bw", 3.0)], 69) > level(&[], 69) * 0.8);
    // KEY: a low pass at 400 Hz darkens a C6; following the note (two octaves over middle C) it opens to 1.6 kHz
    let dark = level(&[("cutoff", 400.0)], 84);
    let kept = level(&[("cutoff", 400.0), ("key", 100.0)], 84);
    assert!(kept > dark * 2.5, "{kept} {dark}");
}

#[test]
fn the_delay_bounces_repeats_on_each_side_or_in_the_middle() {
    // a short note, then its repeat an 8th later (120 bpm: 0.25 s), no feedback, the repeat alone
    let set = |mode: f32| with(&[("d_mix", 100.0), ("d_fb", 0.0), ("d_time", 1.0), ("d_mode", mode), ("release", 5.0)]);
    let ev = [(0.0, ON(69)), (0.05, OFF(69))];
    let side = |mode: f32| { let (l, r) = play2(&song("lead", &set(mode), 120.0), 0.5, &ev); (rms(win(&l, 0.26, 0.29)), rms(win(&r, 0.26, 0.29))) };
    let (pl, pr) = side(0.0);
    assert!(pl > 0.01 && pr < pl * 0.05, "ping-pong: the first repeat on the left {pl} {pr}");
    let (sl, sr) = side(1.0);
    assert!(sl > 0.01 && (sr / sl - 1.0).abs() < 0.1, "stereo: both sides {sl} {sr}");
    let (ml, mr) = side(2.0);
    assert!(ml > 0.01 && (mr / ml - 1.0).abs() < 0.01, "mono: the middle {ml} {mr}");
    // ping-pong with feedback: the second repeat on the right
    let fb = |m: f32| with(&[("d_mix", 100.0), ("d_fb", 60.0), ("d_time", 1.0), ("d_mode", m), ("release", 5.0)]);
    let (l, r) = play2(&song("lead", &fb(0.0), 120.0), 0.8, &ev);
    assert!(rms(win(&r, 0.51, 0.54)) > rms(win(&l, 0.51, 0.54)) * 10.0);
    // the kit's delay takes a MODE too
    let kit = |m: f32| { let mut s = song("drums", &[("d_mode", m), ("snare_delay", 100.0), ("reverb", 0.0)], 120.0); s.bpm = 120 as _; play2(&s, 1.0, &[(0.0, [0x90, 38, 110])]) };
    let ((kl, kr), (ml2, mr2)) = (kit(0.0), kit(2.0));
    let rep = |x: &[f32]| rms(win(x, 0.76, 0.8));
    assert!((rep(&kl) - rep(&kr)).abs() > 0.001 && (rep(&ml2) - rep(&mr2)).abs() < 1e-4, "{} {} {} {}", rep(&kl), rep(&kr), rep(&ml2), rep(&mr2));
}
