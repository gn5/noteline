//! The Digitakt-style modulation, filters and FX (2026-11-25) through the real engine: three LFOs sent anywhere with
//! their shapes, modes and fades, an LFO moving another's depth, velocity and aftertouch as sources, the new filter
//! types and BITS / RATE / OVERDRIVE before or after the filter. All of it off by default: older songs are unchanged.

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
// places in the lists (modlfo): DESTS, SHAPES, MODES, SPEEDS
const PITCH: f32 = 1.0;
const FINE: f32 = 2.0;
const CUTOFF: f32 = 10.0;
const PAN: f32 = 15.0;
const LFO1_DEPTH: f32 = 19.0;
const SQUARE: f32 = 2.0;
const RAMP: f32 = 4.0;
const RANDOM: f32 = 6.0;
const FREE: f32 = 0.0;
const HOLD: f32 = 2.0;
const ONE: f32 = 3.0;
const HALF: f32 = 4.0;
const HZ1: f32 = 16.0;
const HZ2: f32 = 17.0;
const HZ10: f32 = 23.0;

#[test]
fn an_lfo_on_pitch_swings_it_by_its_shape_and_depth() {
    // a square at 1 Hz, depth 100: an octave up for half a second, an octave down the next
    let x = play(&with(&[("l1_dest", PITCH), ("l1_shape", SQUARE), ("l1_speed", HZ1), ("l1_depth", 100.0)]), 1.0, &[(0.0, ON)]);
    assert!(near(pitch(&x, 0.05, 0.45), 440.0), "{}", pitch(&x, 0.05, 0.45));
    assert!(near(pitch(&x, 0.55, 0.95), 110.0), "{}", pitch(&x, 0.55, 0.95));
    // negative depth: the other way round; LFO 3 the same as LFO 1
    let x = play(&with(&[("l3_dest", PITCH), ("l3_shape", SQUARE), ("l3_speed", HZ1), ("l3_depth", -50.0)]), 1.0, &[(0.0, ON)]);
    assert!(near(pitch(&x, 0.05, 0.45), 220.0 / 2f32.sqrt()), "{}", pitch(&x, 0.05, 0.45));
    // off by default: the plain note
    let x = play(&with(&[]), 0.5, &[(0.0, ON)]);
    assert!(near(pitch(&x, 0.05, 0.45), 220.0));
}

#[test]
fn modes_free_trig_hold_one_and_half() {
    let sq = |mode: f32| with(&[("l1_dest", PITCH), ("l1_shape", SQUARE), ("l1_speed", HZ1), ("l1_depth", 100.0), ("l1_mode", mode)]);
    // a note at 0.6 s: trig starts its own LFO at the top (up), free is where the channel's is (the second half: down)
    let ev = [(0.6, ON)];
    assert!(near(pitch(&play(&sq(1.0), 1.2, &ev), 0.62, 0.95), 440.0));
    let free = play(&sq(FREE), 1.3, &ev);
    assert!(near(pitch(&free, 0.62, 0.95), 110.0) && near(pitch(&free, 1.05, 1.25), 440.0), "free runs on");
    // hold: the value the free one had when the note started, all through the note
    let hold = play(&sq(HOLD), 1.3, &ev);
    assert!(near(pitch(&hold, 0.62, 0.95), 110.0) && near(pitch(&hold, 1.05, 1.25), 110.0), "held");
    // one: a ramp rising once (at 2 Hz: over half a second) and staying up; trig would start again
    let ramp = |mode: f32| with(&[("l1_dest", PITCH), ("l1_shape", RAMP), ("l1_speed", HZ2), ("l1_depth", 100.0), ("l1_mode", mode)]);
    assert!(near(pitch(&play(&ramp(ONE), 1.0, &[(0.0, ON)]), 0.7, 0.95), 440.0));
    assert!(!near(pitch(&play(&ramp(1.0), 1.0, &[(0.0, ON)]), 0.7, 0.95), 440.0));
    // half: a sine's first half (up and back), then it rests at 0
    let half = play(&with(&[("l1_dest", PITCH), ("l1_speed", HZ1), ("l1_depth", 100.0), ("l1_mode", HALF)]), 1.0, &[(0.0, ON)]);
    assert!(pitch(&half, 0.2, 0.3) > 400.0 && near(pitch(&half, 0.6, 0.95), 220.0), "{} {}", pitch(&half, 0.2, 0.3), pitch(&half, 0.6, 0.95));
}

#[test]
fn random_steps_once_a_cycle_and_fade_lets_it_in_or_out() {
    let x = play(&with(&[("l1_dest", PITCH), ("l1_shape", RANDOM), ("l1_speed", HZ10), ("l1_depth", 50.0)]), 0.8, &[(0.0, ON)]);
    let steps: Vec<f32> = (0..7).map(|k| pitch(&x, k as f32 * 0.1 + 0.02, k as f32 * 0.1 + 0.09)).collect();
    let mut distinct = steps.clone();
    distinct.dedup_by(|a, b| (*a / *b - 1.0).abs() < 0.02);
    assert!(distinct.len() >= 4, "{steps:?}");
    // fade in over a second: nothing at the start, the whole swing at the end
    let sq = |fade: f32| with(&[("l1_dest", PITCH), ("l1_shape", SQUARE), ("l1_speed", HZ1), ("l1_depth", 100.0), ("l1_fade", fade)]);
    let fin = play(&sq(-50.0), 1.6, &[(0.0, ON)]);
    assert!((pitch(&fin, 0.0, 0.06) / 220.0 - 1.0).abs() < 0.06, "{}", pitch(&fin, 0.0, 0.06));
    assert!(near(pitch(&fin, 1.05, 1.45), 440.0));
    // fade out: the whole swing at first, gone after a second
    let fout = play(&sq(50.0), 1.6, &[(0.0, ON)]);
    assert!(pitch(&fout, 0.0, 0.06) > 400.0 && near(pitch(&fout, 1.1, 1.45), 220.0));
}

#[test]
fn an_lfo_moves_another_s_depth_and_more_destinations() {
    // LFO 1 alone at depth 0 does nothing; LFO 2 (a square, up first) sends its depth to 100
    let base = [("l1_dest", PITCH), ("l1_shape", SQUARE), ("l1_speed", HZ1), ("l1_depth", 0.0)];
    let mut set = with(&base);
    assert!(near(pitch(&play(&set, 0.5, &[(0.0, ON)]), 0.05, 0.45), 220.0));
    set.extend_from_slice(&[("l2_dest", LFO1_DEPTH), ("l2_shape", SQUARE), ("l2_speed", 0.0), ("l2_depth", 100.0)]);
    assert!(near(pitch(&play(&set, 0.5, &[(0.0, ON)]), 0.05, 0.45), 440.0));
    // only downwards: LFO 1 sent to its own depth does nothing
    let own = with(&[("l1_dest", LFO1_DEPTH), ("l1_shape", SQUARE), ("l1_depth", 100.0)]);
    assert!(near(pitch(&play(&own, 0.5, &[(0.0, ON)]), 0.05, 0.45), 220.0));
    // pan: the voice to one side and back
    let (l, r) = play2(&with(&[("l1_dest", PAN), ("l1_shape", SQUARE), ("l1_speed", HZ1), ("l1_depth", 100.0)]), 1.0, &[(0.0, ON)]);
    assert!(rms(win(&l, 0.1, 0.4)) < 0.01 * rms(win(&r, 0.1, 0.4)) && rms(win(&r, 0.6, 0.9)) < 0.01 * rms(win(&l, 0.6, 0.9)));
    // cutoff: a saw darker at the bottom of the swing
    let x = play(&with(&[("wave", 0.0), ("cutoff", 1500.0), ("l1_dest", CUTOFF), ("l1_shape", SQUARE), ("l1_speed", HZ1), ("l1_depth", 50.0)]), 1.0, &[(0.0, ON)]);
    assert!(bright(win(&x, 0.1, 0.4)) > 2.0 * bright(win(&x, 0.6, 0.9)));
}

#[test]
fn velocity_and_aftertouch_are_sources() {
    // velocity on the cutoff: hard notes brighter than soft ones, much more than without
    let saw = |extra: &[(&'static str, f32)]| { let mut v = with(&[("wave", 0.0), ("cutoff", 800.0)]); v.extend_from_slice(extra); v };
    let spread = |set: &[(&str, f32)]| {
        let b = |vel: u8| bright(win(&play(set, 0.3, &[(0.0, [0x90, 57, vel])]), 0.1, 0.3));
        b(127) / b(30)
    };
    let (plain, moved) = (spread(&saw(&[])), spread(&saw(&[("vel_dest", CUTOFF), ("vel_depth", 100.0)])));
    assert!(moved > plain * 2.0, "{moved} {plain}");
    // channel pressure on the pitch: an octave up while pressed all the way
    let at = with(&[("at_dest", PITCH), ("at_depth", 100.0)]);
    let x = play(&at, 1.0, &[(0.0, ON), (0.5, [0xD0, 127, 0])]);
    assert!(near(pitch(&x, 0.1, 0.45), 220.0) && near(pitch(&x, 0.6, 0.95), 440.0));
    // poly pressure on that key: the same; on another key: nothing
    let x = play(&at, 1.0, &[(0.0, ON), (0.3, [0xA0, 60, 127]), (0.5, [0xA0, 57, 127])]);
    assert!(near(pitch(&x, 0.32, 0.48), 220.0) && near(pitch(&x, 0.6, 0.95), 440.0));
    // aftertouch on an LFO's depth: vibrato only while pressed
    let vib = with(&[("l1_dest", FINE), ("l1_speed", 21.0), ("l1_depth", 0.0), ("at_dest", LFO1_DEPTH), ("at_depth", 100.0)]);
    let x = play(&vib, 1.0, &[(0.0, ON), (0.5, [0xD0, 127, 0])]);
    let wobble = |a: f32| { let p: Vec<f32> = (0..4).map(|k| pitch(&x, a + k as f32 * 0.05, a + k as f32 * 0.05 + 0.04)).collect(); p.iter().cloned().fold(0.0, f32::max) / p.iter().cloned().fold(f32::MAX, f32::min) };
    assert!(wobble(0.2) < 1.01 && wobble(0.6) > 1.03, "{} {}", wobble(0.2), wobble(0.6));
}

#[test]
fn the_new_filter_types() {
    let noise = |ft: f32, cut: f32, reso: f32| play(&with(&[("wave", 6.0), ("ftype", ft), ("cutoff", cut), ("reso", reso)]), 0.6, &[(0.0, [0x90, 81, 100])]);
    // the combs ring at the cutoff: + alike one period later, − opposite
    let corr = |x: &[f32], d: usize| { let w = win(x, 0.2, 0.5); w.iter().zip(&w[d..]).map(|(a, b)| a * b).sum::<f32>() / w.iter().map(|a| a * a).sum::<f32>() };
    let d = (SR / 440.0).round() as usize;
    let (cp, cm) = (noise(8.0, 440.0, 90.0), noise(9.0, 440.0, 90.0));
    assert!(corr(&cp, d) > 0.5 && corr(&cm, d) < -0.5, "{} {}", corr(&cp, d), corr(&cm, d));
    // LOW 4 is steeper than LOW
    let (l2, l4) = (noise(0.0, 1000.0, 0.0), noise(5.0, 1000.0, 0.0));
    assert!(bright(win(&l4, 0.2, 0.5)) < 0.7 * bright(win(&l2, 0.2, 0.5)), "{} {}", bright(win(&l4, 0.2, 0.5)), bright(win(&l2, 0.2, 0.5)));
    // LEGACY LP / HP: low and high passes of their own
    let (lp, hp) = (noise(6.0, 1000.0, 30.0), noise(7.0, 1000.0, 30.0));
    assert!(bright(win(&hp, 0.2, 0.5)) > 3.0 * bright(win(&lp, 0.2, 0.5)));
    // EQ: RESONANCE is the gain at the cutoff, 50 % none
    let sine = |reso: f32| rms(win(&play(&with(&[("ftype", 10.0), ("cutoff", 440.0), ("reso", reso)]), 0.5, &[(0.0, [0x90, 69, 100])]), 0.2, 0.45));
    let (cut, flat, boost) = (sine(0.0), sine(50.0), sine(95.0));
    let plain = rms(win(&play(&with(&[]), 0.5, &[(0.0, [0x90, 69, 100])]), 0.2, 0.45));
    assert!((flat / plain - 1.0).abs() < 0.05 && boost > 2.0 * flat && cut < 0.5 * flat, "{cut} {flat} {boost} {plain}");
}

#[test]
fn bits_rate_and_overdrive_before_or_after_the_filter() {
    // a saw through a low pass at 600 Hz: what the FX add above it the filter takes away when they come first
    for (key, amount) in [("bits", 95.0), ("srr", 80.0), ("od", 100.0)] {
        let route = format!("{key}_pre");
        let route: &'static str = Box::leak(route.into_boxed_str());
        let set = |pre: f32| with(&[("wave", 0.0), ("cutoff", 600.0), (key, amount), (route, pre)]);
        let (post, pre) = (play(&set(0.0), 0.4, &[(0.0, ON)]), play(&set(1.0), 0.4, &[(0.0, ON)]));
        let plain = play(&with(&[("wave", 0.0), ("cutoff", 600.0)]), 0.4, &[(0.0, ON)]);
        let b = |x: &[f32]| bright(win(x, 0.1, 0.35));
        assert!(b(&post) > 1.5 * b(&pre) && b(&post) > 1.5 * b(&plain), "{key}: post {} pre {} plain {}", b(&post), b(&pre), b(&plain));
    }
}

#[test]
fn envelopes_are_sources_too() {
    // ENV 1 on pitch: up an octave at the strike, down to its SUSTAIN (half: half an octave) after DECAY
    let x = play(&with(&[("e1_dest", PITCH), ("e1_attack", 0.0), ("e1_decay", 100.0), ("e1_sustain", 50.0), ("e1_depth", 100.0)]), 0.8, &[(0.0, ON)]);
    assert!(pitch(&x, 0.0, 0.03) > 380.0, "{}", pitch(&x, 0.0, 0.03));
    assert!(near(pitch(&x, 0.5, 0.75), 220.0 * 2f32.sqrt()), "{}", pitch(&x, 0.5, 0.75));
    // a slow ATTACK rises; a negative DEPTH goes down
    let x = play(&with(&[("e2_dest", PITCH), ("e2_attack", 1000.0), ("e2_sustain", 100.0), ("e2_depth", 100.0)]), 1.5, &[(0.0, ON)]);
    assert!(pitch(&x, 0.05, 0.2) < 260.0 && near(pitch(&x, 1.2, 1.45), 440.0));
    let x = play(&with(&[("e3_dest", PITCH), ("e3_sustain", 100.0), ("e3_depth", -100.0)]), 0.5, &[(0.0, ON)]);
    assert!(near(pitch(&x, 0.1, 0.45), 110.0));
    // let go: its RELEASE, while the note rings on (a long release on the level)
    let x = play(&with(&[("release", 3000.0), ("e1_dest", PITCH), ("e1_sustain", 100.0), ("e1_release", 5.0), ("e1_depth", 100.0)]), 1.0, &[(0.0, ON), (0.5, [0x80, 57, 0])]);
    assert!(near(pitch(&x, 0.2, 0.45), 440.0) && near(pitch(&x, 0.6, 0.9), 220.0), "{} {}", pitch(&x, 0.2, 0.45), pitch(&x, 0.6, 0.9));
    // an envelope on an LFO's depth: the vibrato swells in
    let set = with(&[("l1_dest", PITCH), ("l1_shape", SQUARE), ("l1_speed", HZ1), ("l1_depth", 0.0),
                     ("e1_dest", LFO1_DEPTH), ("e1_sustain", 100.0), ("e1_depth", 100.0)]);
    assert!(near(pitch(&play(&set, 0.5, &[(0.0, ON)]), 0.05, 0.45), 440.0));
}

#[test]
fn the_filter_envelope_s_delay_and_reset() {
    // a dark saw opened by the filter envelope; ENV DELAY keeps it shut that long first
    let saw = |extra: &[(&'static str, f32)]| { let mut v = with(&[("wave", 0.0), ("cutoff", 300.0), ("env", 8000.0), ("fdecay", 400.0)]); v.extend_from_slice(extra); v };
    let now = play(&saw(&[]), 1.0, &[(0.0, ON)]);
    let late = play(&saw(&[("f_delay", 500.0)]), 1.0, &[(0.0, ON)]);
    let b = |x: &[f32], a: f32, z: f32| bright(win(x, a, z));
    assert!(b(&late, 0.05, 0.4) < 0.6 * b(&now, 0.05, 0.4), "{} {}", b(&late, 0.05, 0.4), b(&now, 0.05, 0.4));
    assert!(b(&late, 0.52, 0.7) > 1.5 * b(&late, 0.05, 0.4));
    // ENV RESET off: a note played while another sounds carries on its envelope (dark), on: starts it again (bright)
    let two = [(0.0, ON), (0.6, [0x90, 64, 100])];
    let (on, off) = (play(&saw(&[]), 0.8, &two), play(&saw(&[("f_reset", 0.0)]), 0.8, &two));
    assert!(b(&on, 0.62, 0.75) > 1.4 * b(&off, 0.62, 0.75), "{} {}", b(&on, 0.62, 0.75), b(&off, 0.62, 0.75));
    // the defaults: the same as before these settings (delay 0, reset on)
    assert_eq!(play(&saw(&[("f_delay", 0.0), ("f_reset", 1.0)]), 0.8, &two), on);
}

#[test]
fn filter_2_before_or_after_the_filter() {
    // FILTER 2 a high pass at 400 Hz, the main filter a driven LEGACY LP: before it, the lows never reach the drive
    // (cleaner); after it, the drive's added harmonics are bounded too. Linear filters in a row sound the same
    // either way round, so with LOW the route hardly matters.
    let set = |ft: f32, pre: f32| with(&[("wave", 0.0), ("ftype", ft), ("cutoff", 3000.0), ("reso", 60.0), ("base", 400.0), ("bw_pre", pre)]);
    let diff = |ft: f32| {
        let (a, b) = (play(&set(ft, 0.0), 0.4, &[(0.0, [0x90, 45, 120])]), play(&set(ft, 1.0), 0.4, &[(0.0, [0x90, 45, 120])]));
        let d: Vec<f32> = win(&a, 0.1, 0.35).iter().zip(win(&b, 0.1, 0.35)).map(|(x, y)| x - y).collect();
        rms(&d) / rms(win(&a, 0.1, 0.35))
    };
    let (legacy, low) = (diff(6.0), diff(0.0));
    assert!(legacy > 0.05 && low < 0.02, "legacy {legacy} low {low}");
}
