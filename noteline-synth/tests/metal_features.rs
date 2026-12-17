//! The metal features (2026-11-24) through the real engine: the noise gate (GATE), double tracking (DOUBLE), the
//! plucked string (WAVE string), the whammy bar's dive and flutter, the kick's CLICK and the cymbals' CHOKE. Each is
//! off unless asked for: older songs sound the same.

use noteline_core::model::{Song, SOUNDS};
use noteline_synth::Synth;

const SR: f32 = 48000.0;

fn song(sound: &str, set: &[(&str, f32)]) -> Song {
    let mut s = Song::metal_demo();
    for t in &mut s.tracks { t.sound = 0; }
    s.tracks[0].sound = SOUNDS.iter().position(|x| *x == sound).unwrap() as u8;
    s.tracks[0].ch = 0;
    s.bpm = 120 as _;
    s.sound_set.clear();
    for (k, v) in set { s.sound_set.insert((0, format!("{sound}.{k}")), *v); }
    s
}
const SINE: [(&str, f32); 17] = [("wave", 4.0), ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("square", 0.0), ("fm", 0.0), ("cutoff", 12000.0), ("env", 0.0), ("reso", 0.0),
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
/// The periods between upward zero crossings over [a, b), in samples.
fn periods(x: &[f32], a: f32, b: f32) -> Vec<f32> {
    let w = win(x, a, b);
    let ups: Vec<f32> = w.windows(2).enumerate().filter(|(_, p)| p[0] <= 0.0 && p[1] > 0.0).map(|(i, p)| i as f32 + p[0] / (p[0] - p[1])).collect();
    ups.windows(2).map(|u| u[1] - u[0]).collect()
}
/// The pitch over [a, b) by autocorrelation (the shortest lag nearly as alike as the best: not an octave down).
fn pitch(x: &[f32], a: f32, b: f32) -> f32 {
    let w = win(x, a, b);
    let c = |d: usize| w.iter().zip(&w[d..]).map(|(p, q)| p * q).sum::<f32>() / (w.len() - d) as f32;
    let cs: Vec<f32> = (24..1000).map(c).collect();
    let best = cs.iter().cloned().fold(f32::MIN, f32::max);
    let i = (1..cs.len() - 1).find(|&i| cs[i] > 0.9 * best && cs[i] >= cs[i - 1] && cs[i] >= cs[i + 1]).unwrap();
    // between samples: a parabola through the peak
    let (l, m, r) = (cs[i - 1], cs[i], cs[i + 1]);
    SR / ((i + 24) as f32 + 0.5 * (l - r) / (l - 2.0 * m + r))
}
fn midi_hz(n: f32) -> f32 { 440.0 * 2f32.powf((n - 69.0) / 12.0) }
fn art(name: &str) -> [u8; 3] { [0xB0, 22, noteline_core::sound::art_index(name).unwrap() as u8 + 1] }

#[test]
fn the_gate_cuts_the_tail_and_leaves_the_note() {
    let ev = [(0.0, [0x90, 57, 100]), (0.3, [0x80, 57, 0])];
    // GATE 80: closes under -36 dB; the note (about -24 dB) passes, its long release is cut once it falls under that
    let plain = play(&song("lead", &with(&[("release", 2000.0)])), 2.0, &ev);
    let gated = play(&song("lead", &with(&[("release", 2000.0), ("gate", 80.0)])), 2.0, &ev);
    let (held, tail) = (|x: &[f32]| rms(win(x, 0.1, 0.28)), |x: &[f32]| rms(win(x, 1.5, 1.9)));
    assert!((held(&gated) / held(&plain) - 1.0).abs() < 0.02, "the note as it was: {} {}", held(&gated), held(&plain));
    assert!(tail(&plain) > 1e-3 && tail(&gated) < tail(&plain) * 0.01, "the tail gone: {} {}", tail(&gated), tail(&plain));
}

#[test]
fn double_puts_a_second_take_on_the_right_late_and_drifting() {
    // noise (no period to fool the lag): the left is the part, the right the same part about 16 ms later
    let ev = [(0.0, [0x90, 45, 100])];
    let (l, r) = play2(&song("lead", &with(&[("wave", 6.0), ("double", 100.0)])), 0.6, &ev);
    let corr = |d: usize| { let (a, b) = (win(&l, 0.2, 0.23), win(&r, 0.2, 0.23)); let s: f32 = a.iter().zip(&b[d..]).map(|(p, q)| p * q).sum(); s / (rms(a) * rms(b) * (a.len() - d) as f32) };
    let best = (0..1300).max_by(|a, b| corr(*a).partial_cmp(&corr(*b)).unwrap()).unwrap();
    let ms = best as f32 / SR * 1000.0;
    assert!((9.0..23.0).contains(&ms) && corr(best) > 0.6, "lag {ms} ms, {}", corr(best));
    assert!(corr(0).abs() < 0.3, "not the same take: {}", corr(0));
    // off: both sides the same (WIDTH 0)
    let (l0, r0) = play2(&song("lead", &with(&[("wave", 6.0)])), 0.6, &ev);
    assert!(l0.iter().zip(&r0).all(|(a, b)| (a - b).abs() < 1e-6));
}

#[test]
fn the_string_is_plucked_in_tune_and_rings_down() {
    let x = play(&song("lead", &with(&[("wave", 10.0)])), 2.0, &[(0.0, [0x90, 57, 110])]);
    assert!((pitch(&x, 0.1, 0.4) / midi_hz(57.0) - 1.0).abs() < 0.01, "{}", pitch(&x, 0.1, 0.4));
    assert!(rms(win(&x, 1.6, 1.9)) < rms(win(&x, 0.02, 0.2)) * 0.3, "it rings down though held");
    // picked harder: brighter
    let d = |x: &[f32]| rms(&win(x, 0.01, 0.1).windows(2).map(|p| p[1] - p[0]).collect::<Vec<_>>()) / rms(win(x, 0.01, 0.1));
    let soft = play(&song("lead", &with(&[("wave", 10.0)])), 0.3, &[(0.0, [0x90, 57, 30])]);
    assert!(d(&x) > d(&soft) * 1.2, "{} {}", d(&x), d(&soft));
}

#[test]
fn dive_sinks_two_octaves_and_whammy_wobbles() {
    for s in ["lead", "guitar"] {
        let x = play(&song(s, &with(&[])), 1.4, &[(0.0, art("dive")), (0.0, [0x90, 69, 100])]);
        assert!((hz(&x, 1.0, 1.3) - 110.0).abs() < 4.0, "{s}: {}", hz(&x, 1.0, 1.3));
        assert!((hz(&x, 0.0, 0.03) - 440.0).abs() < 70.0, "{s} starts on the note: {}", hz(&x, 0.0, 0.03));
    }
    let spread = |x: &[f32]| { let p = periods(x, 0.2, 0.8); p.iter().cloned().fold(0.0f32, f32::max) / p.iter().cloned().fold(f32::MAX, f32::min) };
    let w = play(&song("lead", &with(&[])), 1.0, &[(0.0, art("whammy")), (0.0, [0x90, 69, 100])]);
    let plain = play(&song("lead", &with(&[])), 1.0, &[(0.0, [0x90, 69, 100])]);
    assert!(spread(&w) > 1.04 && spread(&plain) < 1.01, "{} {}", spread(&w), spread(&plain));
}

#[test]
fn the_kick_clicks_and_cymbals_choke() {
    let bright = |x: &[f32]| rms(&win(x, 0.0, 0.004).windows(2).map(|p| p[1] - p[0]).collect::<Vec<_>>()) / rms(win(x, 0.0, 0.004));
    let kick = |c: f32| play(&song("drums", &[("kick_click", c), ("reverb", 0.0)]), 0.3, &[(0.0, [0x90, 36, 110])]);
    assert!(bright(&kick(100.0)) > bright(&kick(0.0)) * 1.5, "{} {}", bright(&kick(100.0)), bright(&kick(0.0)));
    // a crash, then a ride: with CHOKE the crash is cut, what rings after is the ride alone
    let ev = [(0.0, [0x90, 47, 110]), (0.3, [0x90, 42, 80])];
    let rings = |c: f32| rms(win(&play(&song("drums", &[("choke", c), ("reverb", 0.0)]), 1.2, &ev), 0.6, 1.1));
    assert!(rings(1.0) < rings(0.0) * 0.7, "{} {}", rings(1.0), rings(0.0));
    // a kick doesn't choke anything
    let ev2 = [(0.0, [0x90, 47, 110]), (0.3, [0x90, 36, 110])];
    let tail = |c: f32| rms(win(&play(&song("drums", &[("choke", c), ("reverb", 0.0)]), 1.2, &ev2), 0.7, 1.1));
    assert!((tail(1.0) / tail(0.0) - 1.0).abs() < 0.01);
}
