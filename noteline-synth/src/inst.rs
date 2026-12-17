//! Instrument waves for the tonal sounds' oscillators (2026-11-25): violin, cello, flute, clarinet, oboe, horn, trumpet and
//! three voices (aah, ooh, hum), made in code from how each instrument sounds, no samples.
//!
//! An instrument is a source (the string's saw, a reed's odd harmonics, the glottis) through a body (the violin's wood, the
//! bell of a horn, the mouth's formants). The body's resonances sit at fixed frequencies whatever note is played: that is
//! what makes a voice a voice and a violin a violin, and what a single wavetable gets wrong (its formants move with the
//! note: chipmunks up high). So each instrument has a table every half octave (`LEVELS`, from C0): its harmonics' levels
//! are the source's times the body's response at that note's harmonics. A note reads the two levels around it and fades
//! between them; each level holds only the harmonics that stay under 18 kHz up to the next level's note (no aliasing).
//!
//! The tables are summed by an inverse FFT once (`prepare`, in `Synth::new`): ten instruments × 19 levels × 2048 samples.

use std::f32::consts::{PI, TAU};
use std::sync::OnceLock;

/// The instruments' names, in WAVES after "string" (`params::INST0`).
pub const NAMES: [&str; 10] = ["violin", "cello", "flute", "clarinet", "oboe", "horn", "trumpet", "aah", "ooh", "hum"];
/// Samples in one cycle.
const N: usize = 2048;
/// Levels: one every `STEP` semitones from note `LOW`.
const LEVELS: usize = 19;
const LOW: f32 = 12.0;
const STEP: f32 = 6.0;
/// The highest harmonic a level holds is under this (Hz), at the next level's note.
const TOP_HZ: f32 = 18000.0;

fn note_hz(n: f32) -> f32 { 440.0 * 2f32.powf((n - 69.0) / 12.0) }

/// A resonance: a peak of level `g` at `f` Hz, `b` Hz wide (a Lorentzian).
fn peak(x: f32, f: f32, g: f32, b: f32) -> f32 { let d = (x - f) / b; g / (1.0 + d * d) }
/// A gentle roll-off above `f` Hz (`n`: how steep).
fn roll(x: f32, f: f32, n: i32) -> f32 { 1.0 / (1.0 + (x / f).powi(n)) }
/// Little below `f` Hz (a small body can't sound its lowest notes' fundamentals).
fn low_cut(x: f32, f: f32) -> f32 { x * x / (x * x + f * f) }

/// Harmonic `k`'s level for instrument `i` playing a note at `f0` Hz.
fn harmonic(i: usize, k: usize, f0: f32) -> f32 {
    let (kf, x) = (k as f32, k as f32 * f0);
    match i {
        // violin: a saw (the bow's stick-slip), a notch every 9th harmonic (where the bow sits), the body's air and wood
        // resonances and the bridge hill around 2.5 kHz, little above 5 kHz
        0 => (1.0 / kf) * (0.35 + 0.65 * (PI * kf / 9.0).sin().abs())
            * (0.15 + peak(x, 280.0, 1.0, 40.0) + peak(x, 460.0, 0.8, 80.0) + peak(x, 550.0, 0.9, 80.0) + peak(x, 1000.0, 0.4, 200.0) + peak(x, 2500.0, 1.1, 700.0))
            * roll(x, 5000.0, 4) * low_cut(x, 200.0),
        // cello: the same, a bigger body an octave and more down
        1 => (1.0 / kf) * (0.35 + 0.65 * (PI * kf / 8.0).sin().abs())
            * (0.15 + peak(x, 100.0, 1.0, 25.0) + peak(x, 200.0, 0.8, 50.0) + peak(x, 400.0, 0.6, 100.0) + peak(x, 600.0, 0.5, 150.0) + peak(x, 1500.0, 0.8, 500.0))
            * roll(x, 3500.0, 4) * low_cut(x, 70.0),
        // flute: nearly a sine, a little of the next few harmonics (the breath is BREATH's)
        2 => (match k { 1 => 1.0, 2 => 0.3, 3 => 0.12, 4 => 0.05, 5 => 0.03, _ => 0.02 / kf }) * roll(x, 3000.0, 3),
        // clarinet: the odd harmonics below about 1.5 kHz (a closed pipe), both above
        3 => {
            let odd = if x > 1500.0 { 0.5 } else if k % 2 == 1 { 1.0 } else { 0.05 };
            (1.0 / kf) * odd * roll(x, 4000.0, 3)
        }
        // oboe: a weak fundamental, the double reed's nasal formants at 1.1 and 2.9 kHz
        4 => kf.powf(-0.7) * (0.1 + peak(x, 1100.0, 1.0, 250.0) + peak(x, 2900.0, 0.5, 400.0)) * roll(x, 5000.0, 3) * low_cut(x, 500.0),
        // horn: round and dark, one broad formant near 400 Hz, little above 1.2 kHz
        5 => kf.powf(-0.8) * (0.15 + peak(x, 400.0, 1.0, 200.0)) * roll(x, 1200.0, 3),
        // trumpet: bright, formants at 1.2 and 2.5 kHz, a thin bottom
        6 => kf.powf(-0.6) * (0.3 + peak(x, 1200.0, 1.0, 500.0) + peak(x, 2500.0, 0.6, 600.0)) * roll(x, 4500.0, 3) * low_cut(x, 300.0),
        // voices: the glottis (falling 6 dB an octave with the lips) through an alto's formants: "a", "u", a hum
        7 => (1.0 / kf) * (0.01 + peak(x, 800.0, 1.0, 80.0) + peak(x, 1150.0, 0.5, 90.0) + peak(x, 2800.0, 0.15, 120.0) + peak(x, 3500.0, 0.1, 130.0)),
        8 => (1.0 / kf) * (0.01 + peak(x, 350.0, 1.0, 60.0) + peak(x, 600.0, 0.4, 80.0) + peak(x, 2400.0, 0.05, 100.0) + peak(x, 3300.0, 0.03, 120.0)),
        _ => kf.powf(-1.5) * (0.01 + peak(x, 250.0, 1.0, 60.0) + peak(x, 2200.0, 0.05, 200.0)),
    }
}

/// Make the tables now, not on the audio thread.
pub(crate) fn prepare() { let _ = tables(); }

fn tables() -> &'static [f32] {
    static T: OnceLock<Vec<f32>> = OnceLock::new();
    T.get_or_init(|| {
        let mut out = vec![0.0f32; NAMES.len() * LEVELS * N];
        let (mut re, mut im) = (vec![0.0f32; N], vec![0.0f32; N]);
        for i in 0..NAMES.len() {
            for j in 0..LEVELS {
                let f0 = note_hz(LOW + STEP * j as f32);
                let top = (TOP_HZ / note_hz(LOW + STEP * (j + 1) as f32)) as usize;
                re.fill(0.0);
                im.fill(0.0);
                for k in 1..=top.min(N / 2 - 1) {
                    // the same phase for a harmonic on every level (the levels fade into each other), spread so the
                    // wave's peaks stay low
                    let a = harmonic(i, k, f0) * 0.5;
                    let ph = TAU * (k as f32 * k as f32 * 0.381_966).fract();
                    (re[k], im[k]) = (a * ph.cos(), a * ph.sin());
                    (re[N - k], im[N - k]) = (re[k], -im[k]);
                }
                fft(&mut re, &mut im);
                // each level at the same loudness (rms 0.4, a saw's is 0.58)
                let rms = (re.iter().map(|v| v * v).sum::<f32>() / N as f32).sqrt().max(1e-9);
                let at = (i * LEVELS + j) * N;
                for (o, v) in out[at..at + N].iter_mut().zip(&re) { *o = v * 0.4 / rms; }
            }
        }
        out
    })
}

/// An in-place radix-2 FFT with a + sign in the exponent (so it sums harmonics into a wave).
fn fft(re: &mut [f32], im: &mut [f32]) {
    let n = re.len();
    let mut j = 0;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 { j ^= bit; bit >>= 1; }
        j |= bit;
        if i < j { re.swap(i, j); im.swap(i, j); }
    }
    let mut len = 2;
    while len <= n {
        let ang = TAU / len as f32;
        for s in (0..n).step_by(len) {
            for k in 0..len / 2 {
                let (c, sn) = ((ang * k as f32).cos(), (ang * k as f32).sin());
                let (a, b) = (s + k, s + k + len / 2);
                let (tr, ti) = (re[b] * c - im[b] * sn, re[b] * sn + im[b] * c);
                (re[b], im[b]) = (re[a] - tr, im[a] - ti);
                (re[a], im[a]) = (re[a] + tr, im[a] + ti);
            }
        }
        len <<= 1;
    }
}

/// One sample of instrument `i` at phase `p` (0..1) for a note at `hz`.
pub fn read(i: usize, p: f32, hz: f32) -> f32 {
    let t = tables();
    let x = ((12.0 * (hz.max(1.0) / 440.0).log2() + 69.0 - LOW) / STEP).clamp(0.0, (LEVELS - 1) as f32);
    let j = (x as usize).min(LEVELS - 2);
    let w = x - j as f32;
    let idx = p.rem_euclid(1.0) * N as f32;
    let (s, fr) = (idx as usize % N, idx.fract());
    let at = |l: usize| { let b = ((i.min(NAMES.len() - 1)) * LEVELS + l) * N; t[b + s] + (t[b + (s + 1) % N] - t[b + s]) * fr };
    at(j) * (1.0 - w) + at(j + 1) * w
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fft_sums_harmonics_into_a_wave() {
        let (mut re, mut im) = (vec![0.0f32; 64], vec![0.0f32; 64]);
        (re[3], re[61]) = (0.5, 0.5);
        fft(&mut re, &mut im);
        for (n, v) in re.iter().enumerate() { assert!((v - (TAU * 3.0 * n as f32 / 64.0).cos()).abs() < 1e-4); }
        assert!(im.iter().all(|v| v.abs() < 1e-4));
    }

    #[test]
    fn every_instrument_is_finite_at_a_steady_level_across_the_range() {
        #[allow(clippy::needless_range_loop)]
        for i in 0..NAMES.len() {
            for note in [24.0f32, 40.0, 57.0, 69.0, 84.0, 100.0] {
                let hz = note_hz(note);
                let xs: Vec<f32> = (0..2000).map(|n| read(i, n as f32 / 2000.0, hz)).collect();
                let rms = (xs.iter().map(|v| v * v).sum::<f32>() / xs.len() as f32).sqrt();
                assert!(xs.iter().all(|v| v.is_finite() && v.abs() < 3.0), "{} {note}", NAMES[i]);
                assert!(rms > 0.25 && rms < 0.55, "{} {note}: rms {rms}", NAMES[i]);
            }
        }
    }
}
