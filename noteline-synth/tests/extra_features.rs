//! The cheap engine additions (2026-11-25) through the real engine: FM's FEEDBACK and a second FM operator (FM 2,
//! stacked or beside), TIMBRE (FOLD, PD, a sub oscillator), MOD 2 (the note, a random value per note, the mod wheel),
//! the level envelope's times as destinations, ENV 1-3's LOOP, and a phaser and a flanger after the amp. All off by
//! default: older songs are unchanged.

use noteline_core::model::{Song, SOUNDS};
use noteline_synth::Synth;

const SR: f32 = 48000.0;

fn song(set: &[(&str, f32)]) -> Song {
    let mut s = Song::metal_demo();
    for t in &mut s.tracks { t.sound = 0; }
    s.tracks[0].sound = SOUNDS.iter().position(|x| *x == "lead").unwrap() as u8;
    s.tracks[0].ch = 0;
    s.bpm = 120 as _;
    s.sound_set.clear();
    for (k, v) in set { s.sound_set.insert((0, format!("lead.{k}")), *v); }
    s
}
// a bare sine, nothing after it moving the sound
const SINE: [(&str, f32); 18] = [("wave", 4.0), ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("square", 0.0), ("fm", 0.0), ("cutoff", 12000.0), ("env", 0.0), ("reso", 0.0),
    ("drive", 1.0), ("attack", 0.0), ("sustain", 100.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("reverb", 0.0), ("comp", 0.0), ("cabinet", 16000.0)];
fn with(extra: &[(&'static str, f32)]) -> Vec<(&'static str, f32)> { let mut v = SINE.to_vec(); v.extend_from_slice(extra); v }
fn play2(set: &[(&str, f32)], secs: f32, events: &[(f32, [u8; 3])]) -> (Vec<f32>, Vec<f32>) {
    let mut s = Synth::new(SR);
    s.follow(&song(set));
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    let ev: Vec<(usize, [u8; 3])> = events.iter().map(|(t, m)| ((t * SR) as usize, *m)).collect();
    s.render_events(&mut l, &mut r, &ev);
    assert!(l.iter().chain(&r).all(|v| v.is_finite() && v.abs() <= 1.0));
    (l, r)
}
fn play(set: &[(&str, f32)], secs: f32, events: &[(f32, [u8; 3])]) -> Vec<f32> { play2(set, secs, events).0 }
fn win(x: &[f32], a: f32, b: f32) -> &[f32] { &x[(a * SR) as usize..(b * SR) as usize] }
fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt() }
/// How bright: the rms of the sample-to-sample change against the rms.
fn bright(x: &[f32]) -> f32 { rms(&x.windows(2).map(|p| p[1] - p[0]).collect::<Vec<_>>()) / rms(x).max(1e-9) }
/// The pitch over [a, b) by autocorrelation (the shortest lag nearly as alike as the best: not an octave down).
fn pitch(x: &[f32], a: f32, b: f32) -> f32 {
    let w = win(x, a, b);
    let c = |d: usize| w.iter().zip(&w[d..]).map(|(p, q)| p * q).sum::<f32>() / (w.len() - d) as f32;
    let cs: Vec<f32> = (24..1000).map(c).collect();
    let best = cs.iter().cloned().fold(f32::MIN, f32::max);
    let i = (1..cs.len() - 1).find(|&i| cs[i] > 0.9 * best && cs[i] >= cs[i - 1] && cs[i] >= cs[i + 1]).unwrap();
    let (l, m, r) = (cs[i - 1], cs[i], cs[i + 1]);
    SR / ((i + 24) as f32 + 0.5 * (l - r) / (l - 2.0 * m + r))
}
fn near(f: f32, want: f32) -> bool { (f / want - 1.0).abs() < 0.03 }

const ON: [u8; 3] = [0x90, 57, 100];   // A3, 220 Hz
// places in modlfo::DESTS
const PITCH: f32 = 1.0;
const FINE: f32 = 2.0;
const LEVEL: f32 = 14.0;
const ATTACK: f32 = 22.0;
const DECAY: f32 = 23.0;
const FOLD: f32 = 27.0;

#[test]
fn fm_feedback_and_a_second_operator() {
    let plain = play(&with(&[]), 0.5, &[(0.0, ON)]);
    let fm = play(&with(&[("fm", 40.0), ("fm_ratio", 1.0)]), 0.5, &[(0.0, ON)]);
    let fb = play(&with(&[("fm", 40.0), ("fm_ratio", 1.0), ("fm_fb", 90.0)]), 0.5, &[(0.0, ON)]);
    let b = |x: &[f32]| bright(win(x, 0.1, 0.4));
    // the high harmonics (second differences): feedback turns FM's sine into a saw-like wave
    let hi = |x: &[f32]| { let w = win(x, 0.1, 0.4); rms(&w.windows(3).map(|p| p[2] - 2.0 * p[1] + p[0]).collect::<Vec<_>>()) / rms(w) };
    assert!(hi(&fb) > hi(&fm) * 5.0, "feedback brightens FM's sine: {} vs {}", hi(&fb), hi(&fm));
    assert!(near(pitch(&fb, 0.1, 0.4), 220.0), "{}", pitch(&fb, 0.1, 0.4));
    // FM 2 stacked on FM: brighter still; stacked with FM off: nothing to bend, the plain note
    let st = play(&with(&[("fm", 40.0), ("fm_ratio", 1.0), ("fm2", 60.0), ("fm2_ratio", 2.0)]), 0.5, &[(0.0, ON)]);
    assert!(b(&st) > b(&fm) * 1.1, "{} vs {}", b(&st), b(&fm));
    let idle = play(&with(&[("fm2", 60.0), ("fm2_ratio", 2.0)]), 0.5, &[(0.0, ON)]);
    assert_eq!(idle, plain);
    // beside it (parallel): FM 2 bends the oscillators itself
    let par = play(&with(&[("fm2", 60.0), ("fm2_ratio", 2.0), ("fm2_route", 1.0)]), 0.5, &[(0.0, ON)]);
    assert!(b(&par) > b(&plain) * 1.3, "{} vs {}", b(&par), b(&plain));
    // its envelope: bright at the strike, plain once it has gone
    let env = play(&with(&[("fm2_route", 1.0), ("fm2_ratio", 3.0), ("fm2_env", 100.0), ("fm2_decay", 30.0)]), 0.6, &[(0.0, ON)]);
    assert!(bright(win(&env, 0.0, 0.03)) > bright(win(&env, 0.4, 0.5)) * 1.3);
    assert!((bright(win(&env, 0.4, 0.5)) / bright(win(&plain, 0.4, 0.5)) - 1.0).abs() < 0.05);
}

#[test]
fn fold_pd_and_the_sub_oscillator() {
    let plain = play(&with(&[]), 0.5, &[(0.0, ON)]);
    let b = |x: &[f32]| bright(win(x, 0.1, 0.4));
    for k in ["fold", "pd"] {
        let lo = play(&with(&[(k, 30.0)]), 0.5, &[(0.0, ON)]);
        let hi = play(&with(&[(k, 90.0)]), 0.5, &[(0.0, ON)]);
        assert!(b(&lo) > b(&plain) * 1.05 && b(&hi) > b(&lo) * 1.2, "{k}: {} {} {}", b(&plain), b(&lo), b(&hi));
        assert!(near(pitch(&hi, 0.1, 0.4), 220.0), "{k} keeps the pitch: {}", pitch(&hi, 0.1, 0.4));
    }
    // an LFO on FOLD: the brightness moves
    let m = play(&with(&[("fold", 50.0), ("l1_dest", FOLD), ("l1_speed", 16.0), ("l1_depth", 50.0), ("l1_shape", 2.0)]), 1.0, &[(0.0, ON)]);
    assert!(bright(win(&m, 0.05, 0.45)) > bright(win(&m, 0.55, 0.95)) * 1.2);
    // SUB: an octave or two under the note
    let s1 = play(&with(&[("sub", 100.0)]), 0.5, &[(0.0, ON)]);
    assert!(near(pitch(&s1, 0.1, 0.4), 110.0), "{}", pitch(&s1, 0.1, 0.4));
    let s2 = play(&with(&[("sub", 100.0), ("sub_oct", -2.0)]), 0.5, &[(0.0, ON)]);
    assert!(near(pitch(&s2, 0.1, 0.4), 55.0), "{}", pitch(&s2, 0.1, 0.4));
}

#[test]
fn the_note_a_random_value_and_the_mod_wheel_are_sources() {
    // KEY on pitch, full depth: four octaves from middle C = an octave, so C5 sounds three semitones higher
    let x = play(&with(&[("key_dest", PITCH), ("key_depth", 100.0)]), 0.5, &[(0.0, [0x90, 72, 100])]);
    assert!(near(pitch(&x, 0.1, 0.4), 523.25 * 2f32.powf(3.0 / 12.0)), "{}", pitch(&x, 0.1, 0.4));
    let x = play(&with(&[("key_dest", PITCH), ("key_depth", 100.0)]), 0.5, &[(0.0, [0x90, 60, 100])]);
    assert!(near(pitch(&x, 0.1, 0.4), 261.63), "middle C stays: {}", pitch(&x, 0.1, 0.4));
    // RND on fine pitch: each note its own, held for the whole note
    let x = play(&with(&[("rnd_dest", FINE), ("rnd_depth", 100.0), ("release", 5.0)]), 2.0, &[(0.0, ON), (0.45, [0x80, 57, 0]), (0.5, ON), (0.95, [0x80, 57, 0]), (1.0, ON)]);
    let ps = [pitch(&x, 0.1, 0.4), pitch(&x, 0.6, 0.9), pitch(&x, 1.1, 1.4)];
    assert!(ps.iter().all(|p| (p / 220.0 - 1.0).abs() < 0.06), "{ps:?}");
    assert!((ps[0] - ps[1]).abs() > 0.3 || (ps[1] - ps[2]).abs() > 0.3, "{ps:?}");
    assert!((pitch(&x, 0.1, 0.2) - pitch(&x, 0.3, 0.4)).abs() < 0.5);
    // WHEEL: CC 1 drives it (and not VIBRATO) when it has a destination
    let x = play(&with(&[("mw_dest", PITCH), ("mw_depth", 100.0)]), 1.0, &[(0.0, ON), (0.5, [0xB0, 1, 127])]);
    assert!(near(pitch(&x, 0.1, 0.4), 220.0) && near(pitch(&x, 0.6, 0.9), 440.0), "{} {}", pitch(&x, 0.1, 0.4), pitch(&x, 0.6, 0.9));
}

#[test]
fn the_level_envelope_s_times_as_destinations_and_looping_envelopes() {
    // velocity on ATTACK: the harder, the slower in (× 16 at full)
    let base = with(&[("attack", 20.0)]);
    let a = play(&base, 0.5, &[(0.0, ON)]);
    let mut slow = base.clone();
    slow.extend_from_slice(&[("vel_dest", ATTACK), ("vel_depth", 100.0)]);
    let s = play(&slow, 0.5, &[(0.0, ON)]);
    assert!(rms(win(&s, 0.02, 0.04)) < 0.5 * rms(win(&a, 0.02, 0.04)));
    // velocity on DECAY, negative: shorter
    let base = with(&[("sustain", 0.0), ("decay", 300.0)]);
    let d = play(&base, 0.6, &[(0.0, ON)]);
    let mut short = base.clone();
    short.extend_from_slice(&[("vel_dest", DECAY), ("vel_depth", -100.0)]);
    let s = play(&short, 0.6, &[(0.0, ON)]);
    assert!(rms(win(&s, 0.15, 0.25)) < 0.3 * rms(win(&d, 0.15, 0.25)));
    // LOOP: ENV 1 dipping the level, held: again and again; without it, once
    let env = [("e1_dest", LEVEL), ("e1_attack", 40.0), ("e1_decay", 40.0), ("e1_sustain", 0.0), ("e1_depth", -100.0)];
    let once = play(&with(&env), 1.0, &[(0.0, ON)]);
    let mut lp = with(&env);
    lp.push(("e1_loop", 1.0));
    let looped = play(&lp, 1.0, &[(0.0, ON)]);
    let swing = |x: &[f32]| {
        let w: Vec<f32> = (0..20).map(|i| rms(win(x, 0.5 + i as f32 * 0.02, 0.52 + i as f32 * 0.02))).collect();
        w.iter().cloned().fold(0.0, f32::max) / w.iter().cloned().fold(1.0, f32::min).max(1e-6)
    };
    assert!(swing(&once) < 1.1, "{}", swing(&once));
    assert!(swing(&looped) > 3.0, "{}", swing(&looped));
}

#[test]
fn the_phaser_and_the_flanger_sweep_and_stay_stable() {
    // a steady sine: as the notches sweep past it, its level rises and falls
    let n = [(0.0, [0x90, 74, 100])];
    let swing = |x: &[f32]| {
        let w: Vec<f32> = (0..40).map(|i| rms(win(x, 0.2 + i as f32 * 0.05, 0.25 + i as f32 * 0.05))).collect();
        w.iter().cloned().fold(0.0, f32::max) / w.iter().cloned().fold(1.0, f32::min).max(1e-6)
    };
    let dry = play(&with(&[]), 2.2, &n);
    assert!(swing(&dry) < 1.05);
    let ph = play(&with(&[("ph_mix", 100.0), ("ph_rate", 1.0), ("ph_depth", 100.0)]), 2.2, &n);
    assert!(swing(&ph) > 2.0, "phaser {}", swing(&ph));
    let fl = play(&with(&[("fl_mix", 100.0), ("fl_rate", 1.0), ("fl_depth", 100.0), ("fl_fb", 0.0)]), 2.2, &n);
    assert!(swing(&fl) > 2.0, "flanger {}", swing(&fl));
    // the most feedback either way on a bright chord: in range, no runaway (play2 checks every sample)
    let saw: Vec<(&str, f32)> = with(&[("wave", 0.0), ("unison", 3.0), ("detune", 10.0)]);
    for fb in [-95.0, 95.0] {
        let mut s = saw.clone();
        s.extend_from_slice(&[("ph_mix", 100.0), ("ph_fb", fb), ("fl_mix", 100.0), ("fl_fb", fb), ("fl_time", 0.5)]);
        let x = play(&s, 2.0, &[(0.0, [0x90, 48, 127]), (0.0, [0x90, 55, 127]), (0.0, [0x90, 64, 127])]);
        assert!(rms(win(&x, 1.5, 2.0)) > 0.01);
    }
}


#[test]
fn the_wah_follows_the_playing_or_the_pedal() {
    // a saw that dies away: with the envelope wah, it darkens as it gets quieter, much more than the dry one does
    let saw = [("wave", 0.0), ("sustain", 0.0), ("decay", 600.0)];
    let dry = with(&saw);
    let mut wah = with(&saw);
    wah.extend_from_slice(&[("wah_mix", 100.0), ("wah_sens", 100.0), ("wah_base", 200.0), ("wah_range", 4.0)]);
    let (d, w) = (play(&dry, 1.2, &[(0.0, ON)]), play(&wah, 1.2, &[(0.0, ON)]));
    let fall = |x: &[f32]| bright(win(x, 0.02, 0.1)) / bright(win(x, 0.8, 1.0));
    assert!(fall(&w) > fall(&d) * 1.5, "wah {} dry {}", fall(&w), fall(&d));
    // DOWN: the other way round, it opens as it dies
    let mut down = wah.clone();
    down.push(("wah_mode", 2.0));
    let x = play(&down, 1.2, &[(0.0, ON)]);
    assert!(fall(&x) < fall(&d), "down {} dry {}", fall(&x), fall(&d));
    // the pedal: SENS 0, the mod wheel moving it; CC 1 down then up
    let pedal = with(&[("wave", 0.0), ("wah_mix", 100.0), ("wah_sens", 0.0), ("mw_dest", 30.0), ("mw_depth", 100.0)]);
    let x = play(&pedal, 1.0, &[(0.0, ON), (0.5, [0xB0, 1, 127])]);
    assert!(bright(win(&x, 0.6, 0.9)) > bright(win(&x, 0.1, 0.4)) * 1.5, "{} {}", bright(win(&x, 0.1, 0.4)), bright(win(&x, 0.6, 0.9)));
}

#[test]
fn the_rotary_spins_slow_or_fast_and_takes_its_time() {
    let n = [(0.0, [0x90, 74, 100])];
    // how fast the level swings over [a, a + 1) s: how often it crosses its mean (10 ms windows, smoothed, with some hysteresis)
    let rate = |x: &[f32], a: f32| {
        let w: Vec<f32> = (0..100).map(|i| rms(win(x, a + i as f32 * 0.01, a + 0.01 + i as f32 * 0.01))).collect();
        let s: Vec<f32> = (1..99).map(|i| (w[i - 1] + w[i] + w[i + 1]) / 3.0).collect();
        let m = s.iter().sum::<f32>() / s.len() as f32;
        let (mut above, mut n) = (s[0] > m, 0);
        for v in &s { if above && *v < m * 0.97 { above = false; n += 1; } else if !above && *v > m * 1.03 { above = true; n += 1; } }
        n
    };
    let dry = play(&with(&[]), 3.0, &n);
    assert!(rate(&dry, 2.0) <= 1);
    let slow = play(&with(&[("rot_mix", 100.0)]), 3.0, &n);
    let fast = play(&with(&[("rot_mix", 100.0), ("rot_speed", 100.0)]), 3.0, &n);
    assert!(rate(&fast, 2.0) >= 8 && rate(&fast, 2.0) > 2 * rate(&slow, 2.0), "fast {} slow {}", rate(&fast, 2.0), rate(&slow, 2.0));
    // the wheel switches it: the rotors get up to speed over a second or more, not at once
    let w = play(&with(&[("rot_mix", 100.0), ("mw_dest", 31.0), ("mw_depth", 100.0)]), 4.0, &[(0.0, [0x90, 74, 100]), (1.0, [0xB0, 1, 127])]);
    let (before, during, after) = (rate(&w, 0.0), rate(&w, 1.0), rate(&w, 3.0));
    assert!(after > 2 * before && during < after, "{before} {during} {after}");
}
