//! VIBRATO's HUMAN (2026-11-26): at 0 the plain vibrato (each note the same, nothing for a quarter second); turned up, each
//! note's vibrato its own, at about RATE, and a legato line keeps it going from note to note (as the plain one does). Measured on a plain
//! sine, its pitch cycle by cycle.

use noteline_core::model::{Song, SOUNDS};
use noteline_synth::Synth;

const SR: f32 = 48000.0;

fn song(set: &[(&str, f32)]) -> Song {
    let mut s = Song::metal_demo();
    for t in &mut s.tracks { t.sound = 0; }
    s.tracks[0].sound = SOUNDS.iter().position(|x| *x == "lead").unwrap() as u8;
    s.tracks[0].ch = 0;
    s.sound_set.clear();
    for (k, v) in set { s.sound_set.insert((0, format!("lead.{k}")), *v); }
    s
}

/// A plain sine with a 50-cent vibrato at 5 Hz, and these settings on top.
fn sine(extra: &[(&'static str, f32)]) -> Vec<(&'static str, f32)> {
    let mut v = vec![("wave", 4.0), ("unison", 1.0), ("detune", 0.0), ("square", 0.0), ("fm", 0.0), ("cutoff", 12000.0), ("env", 0.0), ("reso", 0.0),
        ("drive", 1.0), ("attack", 0.0), ("sustain", 100.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("reverb", 0.0), ("comp", 0.0),
        ("vibrato", 50.0), ("vib_rate", 5.0), ("glide", 0.0)];
    v.extend_from_slice(extra);
    v
}

fn play(set: &[(&str, f32)], secs: f32, events: &[(f32, [u8; 3])]) -> Vec<f32> {
    let mut s = Synth::new(SR);
    s.follow(&song(set));
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    let ev: Vec<(usize, [u8; 3])> = events.iter().map(|(t, m)| ((t * SR) as usize, *m)).collect();
    s.render_events(&mut l, &mut r, &ev);
    l
}

/// The pitch cycle by cycle over [a, b) seconds: (time, cents from `note`), by upward zero crossings found between samples.
fn cents(x: &[f32], a: f32, b: f32, note: f32) -> Vec<(f32, f32)> {
    let f0 = 440.0 * 2f32.powf((note - 69.0) / 12.0);
    let (i0, i1) = ((a * SR) as usize, (b * SR) as usize);
    let ups: Vec<f32> = (i0..i1 - 1).filter(|&i| x[i] <= 0.0 && x[i + 1] > 0.0).map(|i| i as f32 + x[i] / (x[i] - x[i + 1])).collect();
    ups.windows(2).map(|w| (w[1] / SR, 1200.0 * (SR / (w[1] - w[0]) / f0).log2())).collect()
}
fn swing(c: &[(f32, f32)]) -> f32 {
    let (lo, hi) = c.iter().fold((f32::MAX, f32::MIN), |(lo, hi), (_, x)| (lo.min(*x), hi.max(*x)));
    hi - lo
}
/// The vibrato's rate: how often the pitch crosses its middle going up.
fn rate(c: &[(f32, f32)]) -> f32 {
    let mid = c.iter().map(|(_, x)| x).sum::<f32>() / c.len() as f32;
    let ups = c.windows(2).filter(|w| w[0].1 <= mid && w[1].1 > mid).count();
    ups as f32 / (c.last().unwrap().0 - c[0].0)
}

#[test]
fn off_every_note_vibrates_alike_and_only_after_a_quarter_second() {
    let ev = [(0.0, [0x90, 69, 100]), (1.5, [0x80, 69, 0]), (2.0, [0x90, 69, 100]), (3.5, [0x80, 69, 0])];
    let x = play(&sine(&[]), 3.6, &ev);
    let (one, two) = (cents(&x, 0.02, 1.4, 69.0), cents(&x, 2.02, 3.4, 69.0));
    let n = one.len().min(two.len());
    let most = (0..n).map(|i| (one[i].1 - two[i].1).abs()).fold(0.0, f32::max);
    assert!(most < 3.0, "the plain vibrato is the same each note: {most} cents apart");
    assert!(swing(&cents(&x, 0.02, 0.22, 69.0)) < 1.0, "nothing before a quarter second");
    assert!(swing(&cents(&x, 0.9, 1.4, 69.0)) > 80.0, "then ±50 cents: {}", swing(&cents(&x, 0.9, 1.4, 69.0)));
}

#[test]
fn human_gives_each_note_its_own_vibrato_at_about_the_rate() {
    let ev = [(0.0, [0x90, 69, 100]), (2.5, [0x80, 69, 0]), (3.0, [0x90, 69, 100]), (5.5, [0x80, 69, 0])];
    let x = play(&sine(&[("vib_human", 100.0)]), 5.6, &ev);
    let (one, two) = (cents(&x, 0.02, 2.4, 69.0), cents(&x, 3.02, 5.4, 69.0));
    let n = one.len().min(two.len());
    let most = (0..n).map(|i| (one[i].1 - two[i].1).abs()).fold(0.0, f32::max);
    assert!(most > 10.0, "two notes, two vibratos: only {most} cents apart");
    for c in [cents(&x, 1.0, 2.4, 69.0), cents(&x, 4.0, 5.4, 69.0)] {
        let r = rate(&c);
        assert!((r - 5.0).abs() < 0.75, "about RATE: {r} Hz");
        let s = swing(&c);
        assert!(s > 50.0 && s < 160.0, "about DEPTH: {s} cents peak to peak");
    }
}

#[test]
fn a_mono_legato_note_keeps_the_vibrato_going() {
    // A held, E struck over it (legato, the same voice): the E's first 150 ms already vibrate, HUMAN or not
    let ev = [(0.0, [0x90, 57, 100]), (1.5, [0x90, 64, 100]), (2.2, [0x80, 64, 0]), (2.2, [0x80, 57, 0])];
    for human in [0.0, 100.0] {
        let x = play(&sine(&[("mono_on", 1.0), ("vib_human", human)]), 2.3, &ev);
        let s = swing(&cents(&x, 1.52, 1.68, 64.0));
        assert!(s > 20.0, "HUMAN {human}: {s} cents");
    }
}
