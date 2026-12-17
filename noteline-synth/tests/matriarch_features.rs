//! The Matriarch's features (2026-11-25) through the real engine: OSC 4 (a fourth oscillator an interval from the note),
//! PARA (the voices through the channel's one filter, which the newest note opens again), SPACING (the left filter lower,
//! the right higher) and the delay as a bucket-brigade chip (BBD: darker repeats, a longer right side, wow). All off by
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
// one bare wave, nothing after it moving the sound
const BARE: [(&str, f32); 19] = [("wave", 4.0), ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("square", 0.0), ("fm", 0.0), ("cutoff", 12000.0), ("env", 0.0),
    ("reso", 0.0), ("drive", 1.0), ("attack", 0.0), ("sustain", 100.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("reverb", 0.0), ("comp", 0.0),
    ("cabinet", 16000.0), ("tight", 20.0)];
fn with(extra: &[(&'static str, f32)]) -> Vec<(&'static str, f32)> { let mut v = BARE.to_vec(); v.extend_from_slice(extra); v }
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
fn win(x: &[f32], a: f32, b: f32) -> &[f32] { &x[(a * SR) as usize..(b * SR) as usize] }
fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len().max(1) as f32).sqrt() }
/// How bright: the rms of the sample-to-sample change against the rms.
fn bright(x: &[f32]) -> f32 { rms(&x.windows(2).map(|p| p[1] - p[0]).collect::<Vec<_>>()) / rms(x).max(1e-9) }
/// How much of `hz` there is (one DFT bin over the whole window, as an amplitude).
fn tone_at(x: &[f32], hz: f32) -> f32 {
    let w = std::f32::consts::TAU * hz / SR;
    let (c, s) = x.iter().enumerate().fold((0.0f32, 0.0f32), |(c, s), (i, v)| (c + v * (w * i as f32).cos(), s + v * (w * i as f32).sin()));
    2.0 * (c * c + s * s).sqrt() / x.len() as f32
}
/// When the loudest moment in [a, b) is, seconds.
fn peak_at(x: &[f32], a: f32, b: f32) -> f32 {
    let w = win(x, a, b);
    let i = (0..w.len()).max_by(|&i, &j| w[i].abs().total_cmp(&w[j].abs())).unwrap();
    a + i as f32 / SR
}

const A3: [u8; 3] = [0x90, 57, 100];   // 220 Hz

#[test]
fn osc_4_adds_a_wave_an_interval_away() {
    let (plain, _) = play2(&with(&[]), 0.6, &[(0.0, A3)]);
    let (oct, _) = play2(&with(&[("o4_level", 100.0), ("o4_wave", 4.0), ("o4_st", 12.0)]), 0.6, &[(0.0, A3)]);
    let (fifth, _) = play2(&with(&[("o4_level", 100.0), ("o4_wave", 4.0), ("o4_st", 7.0)]), 0.6, &[(0.0, A3)]);
    let w = |x: &[f32]| win(x, 0.1, 0.5).to_vec();
    let (p, o, f) = (w(&plain), w(&oct), w(&fifth));
    let fifth_hz = 220.0 * 2f32.powf(7.0 / 12.0);
    assert!(tone_at(&p, 440.0) < 0.1 * tone_at(&p, 220.0), "a bare sine has no octave");
    assert!(tone_at(&o, 440.0) > 0.4 * tone_at(&o, 220.0), "OSC 4 an octave up: {} vs {}", tone_at(&o, 440.0), tone_at(&o, 220.0));
    assert!(tone_at(&f, fifth_hz) > 0.4 * tone_at(&f, 220.0), "a fifth up: {}", tone_at(&f, fifth_hz));
    assert!(tone_at(&f, 440.0) < 0.1 * tone_at(&f, fifth_hz), "and not the octave");
}

#[test]
fn spacing_puts_the_left_filter_lower_and_the_right_higher() {
    let saw = [("wave", 0.0), ("cutoff", 800.0)];
    let (l, r) = play2(&with(&saw), 0.6, &[(0.0, A3)]);
    let (bl, br) = (bright(win(&l, 0.1, 0.5)), bright(win(&r, 0.1, 0.5)));
    assert!((bl / br - 1.0).abs() < 0.02, "no spacing: both sides alike ({bl} {br})");
    let mut spaced = saw.to_vec();
    spaced.push(("f_space", 2.0));
    let (l, r) = play2(&with(&spaced), 0.6, &[(0.0, A3)]);
    let (sl, sr) = (bright(win(&l, 0.1, 0.5)), bright(win(&r, 0.1, 0.5)));
    assert!(sr > sl * 1.3, "two octaves apart: the right brighter ({sl} {sr})");
    assert!(sl < bl && sr > br, "the left darker than unspaced, the right brighter");
}

#[test]
fn para_runs_the_voices_through_one_filter_the_newest_note_opens() {
    // a dark saw whose filter only opens on its envelope's strike
    let set = [("wave", 0.0), ("cutoff", 150.0), ("env", 6000.0), ("fdecay", 80.0)];
    let events = [(0.0, [0x90, 45, 100]), (1.0, [0x90, 64, 100])];
    let (poly, _) = play2(&with(&set), 1.3, &events);
    let mut p = set.to_vec();
    p.push(("para", 1.0));
    let (para, _) = play2(&with(&p), 1.3, &events);
    // one note alone: the same sound either way
    let (a, b) = (win(&poly, 0.5, 0.95), win(&para, 0.5, 0.95));
    assert!((rms(a) / rms(b) - 1.0).abs() < 0.1 && (bright(a) / bright(b) - 1.0).abs() < 0.1, "one note: {} {} / {} {}", rms(a), rms(b), bright(a), bright(b));
    // the second note (E4): on its own filter the first (A2) stays dark; through the one filter it opens again: A2's 13th
    // harmonic (1430 Hz, well away from E4's 1318 and 1648)
    let (a, b) = (win(&poly, 1.0, 1.06), win(&para, 1.0, 1.06));
    let (ha, hb) = (tone_at(a, 1430.0), tone_at(b, 1430.0));
    assert!(hb > 3.0 * ha, "para: the first note opens again with the second ({hb} vs {ha})");
    // and before the second note it had closed in both
    assert!(tone_at(win(&para, 0.9, 0.96), 1430.0) < 0.3 * hb);
}

#[test]
fn the_bbd_delay_darkens_spreads_and_wobbles() {
    // a short saw blip, the delay all wet in stereo, one repeat (no feedback) a quarter note (0.5 s) later
    let blip = [("wave", 0.0), ("decay", 5.0), ("sustain", 0.0), ("release", 5.0), ("d_mix", 100.0), ("d_fb", 0.0), ("d_time", 3.0), ("d_mode", 1.0)];
    let run = |extra: &[(&'static str, f32)]| { let mut v = blip.to_vec(); v.extend_from_slice(extra); play2(&with(&v), 1.2, &[(0.0, A3), (0.02, [0x80, 57, 0])]) };
    let (cl, cr) = run(&[]);
    assert!((peak_at(&cl, 0.3, 1.1) - 0.5).abs() < 0.02 && (peak_at(&cr, 0.3, 1.1) - 0.5).abs() < 0.02, "clean: both sides at 0.5 s");
    // TONE down: the repeat darker
    let (dl, _) = run(&[("bbd_tone", 0.0)]);
    let (rc, rd) = (win(&cl, 0.48, 0.6), win(&dl, 0.48, 0.6));
    assert!(bright(rd) < bright(rc) * 0.6, "dark repeats: {} vs {}", bright(rd), bright(rc));
    // SPREAD: the right side's repeat half as late again
    let (sl, sr) = run(&[("bbd_spread", 100.0)]);
    assert!((peak_at(&sl, 0.3, 1.1) - 0.5).abs() < 0.02, "left at 0.5 s: {}", peak_at(&sl, 0.3, 1.1));
    assert!((peak_at(&sr, 0.3, 1.1) - 0.75).abs() < 0.02, "right at 0.75 s: {}", peak_at(&sr, 0.3, 1.1));
    // WOW: the time moves (a few ms), the repeat still there
    let (wl, _) = run(&[("bbd_wow", 100.0)]);
    let t = peak_at(&wl, 0.3, 1.1);
    assert!((t - 0.5).abs() < 0.01 && (t - 0.5).abs() > 0.0002, "wow moves the repeat a little: {t}");
    assert!(rms(win(&wl, 0.48, 0.6)) > 0.5 * rms(rc));
}
