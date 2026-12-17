//! The wave sound: orchestral and vocal presets played from wavetables, written from scratch.
//!
//! - The tables are built in code the first time a wave sound plays (no files): seven spectra (strings,
//!   brass, flute, clarinet, oboe, glass, a voice's source), each in `FRAMES` frames from dark to bright,
//!   each frame summed from its harmonics once per octave with only the harmonics that stay under the
//!   Nyquist frequency there (`MIPS` levels), so high notes don't alias.
//! - A note reads its frame by MORPH (plus the preset's swell over the note and a slow drift), with one
//!   to five detuned copies spread across the stereo field (ENSEMBLE): a section rather than a player.
//! - Voices and choirs go through formant filters (four band-passes at a vowel's resonances, a o u e i,
//!   moving between vowels); VOWEL moves them, and on the other presets fades the same filters in.
//! - Breath: a little filtered noise at the start of a flute's or a voice's note.
//!
//! The presets (`PRESETS`) are fixed; the SOUNDS page picks one and plays it with a few settings.

use crate::dsp::{Biquad, TAU};
use std::sync::OnceLock;

/// Samples in one cycle.
const N: usize = 1024;
/// Frames of each spectrum, dark to bright (MORPH reads between them).
const FRAMES: usize = 4;
/// Octave levels: level m holds harmonics up to 512 >> m.
const MIPS: usize = 10;
const KINDS: usize = 7;
const STRINGS: u8 = 0;
const BRASS: u8 = 1;
const FLUTE: u8 = 2;
const CLARINET: u8 = 3;
const OBOE: u8 = 4;
const GLASS: u8 = 5;
const SOURCE: u8 = 6;

/// The k-th harmonic's level in spectrum `kind` at brightness `f` (0..1).
fn spectrum(kind: u8, k: usize, f: f32) -> f32 {
    let kf = k as f32;
    match kind {
        // a bowed string: a saw, dimmed by where the bow is (a comb), darker at f = 0
        STRINGS => (1.0 / kf) * (-kf * 0.07 * (1.0 - f)).exp() * (0.55 + 0.45 * (std::f32::consts::PI * kf * 0.13).sin().abs()),
        // brass: few harmonics when soft, many when blown hard
        BRASS => (-(kf - 1.0) / (0.8 + 11.0 * f)).exp() / kf.powf(0.3),
        // flute: nearly a sine, a little 2nd and 3rd
        FLUTE => match k { 1 => 1.0, 2 => 0.2 + 0.25 * f, 3 => 0.06 + 0.14 * f, 4 => 0.04 * f, 5 => 0.02 * f, _ => 0.0 },
        // clarinet: the odd harmonics, the even ones faint low down
        CLARINET => (1.0 / kf) * (-kf * 0.14 * (1.0 - f)).exp() * if k % 2 == 1 { 1.0 } else if k > 9 { 0.3 } else { 0.03 },
        // oboe: a nasal peak that climbs with brightness
        OBOE => (0.25 + (-(kf - (3.0 + 4.0 * f)).powi(2) / 5.0).exp()) / kf.powf(0.8) * (-kf * 0.04).exp(),
        // glass: octaves (an organ's), the other harmonics fading in
        GLASS => if k > 16 { 0.0 } else { kf.powf(-1.1) * if k.is_power_of_two() { 1.0 } else { 0.7 * f } },
        // a voice's source (the glottis): every harmonic, falling off, brighter with f
        _ => kf.powf(-(1.7 - 0.6 * f)),
    }
}

/// Make the tables now (`Synth::new`), not on the audio thread the first time a wave note plays (a few ms).
pub(crate) fn prepare() { let _ = tables(); }

fn tables() -> &'static [f32] {
    static T: OnceLock<Vec<f32>> = OnceLock::new();
    T.get_or_init(|| {
        let sine: Vec<f32> = (0..N).map(|i| (TAU * i as f32 / N as f32).sin()).collect();
        let mut out = vec![0.0f32; KINDS * FRAMES * MIPS * N];
        for kind in 0..KINDS {
            for fr in 0..FRAMES {
                let f = fr as f32 / (FRAMES - 1) as f32;
                let amps: Vec<f32> = (0..=512).map(|k| if k == 0 { 0.0 } else { spectrum(kind as u8, k, f) }).collect();
                let mut scale = 1.0;
                for m in 0..MIPS {
                    let h = 512 >> m;
                    let at = ((kind * FRAMES + fr) * MIPS + m) * N;
                    let t = &mut out[at..at + N];
                    for (k, a) in amps.iter().enumerate().take(h + 1).skip(1) {
                        if *a == 0.0 { continue; }
                        for (i, s) in t.iter_mut().enumerate() { *s += a * sine[(k * i) % N]; }
                    }
                    // every level of a frame at the scale that brings its fullest one to a peak of 1
                    if m == 0 { scale = 1.0 / t.iter().fold(1e-6f32, |p, v| p.max(v.abs())); }
                    for s in t.iter_mut() { *s *= scale; }
                }
            }
        }
        out
    })
}

/// One sample of spectrum `kind` at frame position `pos` (0..1), phase `p`, for a note at `hz`.
fn read(t: &[f32], kind: u8, pos: f32, p: f32, hz: f32, sr: f32) -> f32 {
    // the level whose top harmonic stays under Nyquist
    let m = (((1024.0 * hz / sr).log2().floor() + 1.0).max(0.0) as usize).min(MIPS - 1);
    let x = pos.clamp(0.0, 1.0) * (FRAMES - 1) as f32;
    let f0 = (x as usize).min(FRAMES - 2);
    let w = x - f0 as f32;
    let idx = p * N as f32;
    let (i, fr) = (idx as usize % N, idx.fract());
    let at = |frame: usize| {
        let base = ((kind as usize * FRAMES + frame) * MIPS + m) * N;
        t[base + i] * (1.0 - fr) + t[base + (i + 1) % N] * fr
    };
    at(f0) * (1.0 - w) + at(f0 + 1) * w
}

/// A preset: which spectrum, how it moves, its ensemble, envelope, vibrato, filter, vowel and breath.
pub struct Preset {
    #[cfg_attr(not(test), allow(dead_code))]
    pub name: &'static str,
    kind: u8,
    /// frame position; how far it swells over the note and how fast (s); a slow drift's depth
    morph: f32, swell: f32, swell_t: f32, drift: f32,
    /// copies, their spread (cents) and stereo width (0..1)
    uni: u8, det: f32, width: f32,
    pub a: f32, pub d: f32, pub s: f32, pub r: f32,
    pub vib: f32, pub vib_hz: f32,
    pub cutoff: f32, pub fenv: f32, pub fdecay: f32,
    /// a vowel (0 a, 1 o, 2 u, 3 e, 4 i; negative: none) and how far it moves over the note
    vowel: f32, vowel_move: f32,
    breath: f32,
    pub gain: f32, pub chorus: f32,
}

#[allow(clippy::too_many_arguments)]
const fn pr(name: &'static str, kind: u8, morph: f32, swell: f32, swell_t: f32, drift: f32, uni: u8, det: f32, width: f32,
    adsr: (f32, f32, f32, f32), vib: (f32, f32), filt: (f32, f32, f32), vowel: (f32, f32), breath: f32, gain: f32, chorus: f32) -> Preset {
    Preset { name, kind, morph, swell, swell_t, drift, uni, det, width, a: adsr.0, d: adsr.1, s: adsr.2, r: adsr.3, vib: vib.0, vib_hz: vib.1,
        cutoff: filt.0, fenv: filt.1, fdecay: filt.2, vowel: vowel.0, vowel_move: vowel.1, breath, gain, chorus }
}

/// The wave sound's presets, in the order the SOUNDS page lists them (`NAMES`).
pub static PRESETS: [Preset; 12] = [
    pr("strings", STRINGS, 0.55, 0.2, 0.4, 0.08, 5, 14.0, 0.8, (0.35, 1.0, 0.9, 0.6), (12.0, 5.0), (6000.0, 1500.0, 0.6), (-1.0, 0.0), 0.0, 0.47, 0.0),
    pr("slow strings", STRINGS, 0.35, 0.4, 1.5, 0.1, 5, 18.0, 0.9, (1.6, 2.0, 0.9, 1.8), (10.0, 4.6), (4000.0, 1200.0, 1.5), (-1.0, 0.0), 0.0, 0.58, 0.2),
    pr("pizzicato", STRINGS, 0.8, -0.4, 0.15, 0.0, 3, 6.0, 0.6, (0.002, 0.3, 0.0, 0.3), (0.0, 5.0), (2500.0, 6000.0, 0.08), (-1.0, 0.0), 0.0, 0.36, 0.0),
    pr("brass", BRASS, 0.15, 0.65, 0.25, 0.04, 3, 7.0, 0.5, (0.06, 0.6, 0.8, 0.25), (8.0, 5.2), (1500.0, 4000.0, 0.5), (-1.0, 0.0), 0.0, 0.41, 0.0),
    pr("soft horn", BRASS, 0.05, 0.3, 0.5, 0.03, 2, 4.0, 0.3, (0.15, 1.0, 0.85, 0.4), (6.0, 4.8), (1200.0, 1200.0, 0.8), (-1.0, 0.0), 0.0, 0.38, 0.0),
    pr("flute", FLUTE, 0.3, 0.2, 0.3, 0.05, 1, 0.0, 0.0, (0.08, 1.0, 0.85, 0.2), (15.0, 5.0), (8000.0, 2000.0, 0.3), (-1.0, 0.0), 0.12, 0.38, 0.15),
    pr("clarinet", CLARINET, 0.4, 0.15, 0.3, 0.03, 1, 0.0, 0.0, (0.04, 1.0, 0.9, 0.15), (6.0, 5.0), (4000.0, 1500.0, 0.3), (-1.0, 0.0), 0.03, 0.28, 0.0),
    pr("oboe", OBOE, 0.5, 0.15, 0.25, 0.03, 1, 0.0, 0.0, (0.03, 1.0, 0.9, 0.15), (10.0, 5.5), (6000.0, 1500.0, 0.3), (-1.0, 0.0), 0.03, 0.60, 0.0),
    pr("choir aah", SOURCE, 0.7, 0.1, 0.6, 0.05, 5, 16.0, 0.9, (0.4, 1.5, 0.9, 0.9), (10.0, 5.0), (7000.0, 0.0, 1.0), (0.0, 0.3), 0.05, 0.54, 0.2),
    pr("choir ooh", SOURCE, 0.5, 0.1, 0.6, 0.05, 5, 14.0, 0.9, (0.5, 1.5, 0.9, 1.0), (10.0, 5.0), (5000.0, 0.0, 1.0), (2.0, -0.3), 0.04, 0.28, 0.2),
    pr("voice", SOURCE, 0.6, 0.15, 0.4, 0.04, 1, 0.0, 0.0, (0.12, 1.0, 0.85, 0.35), (25.0, 5.5), (7000.0, 0.0, 1.0), (0.0, 0.9), 0.06, 0.40, 0.0),
    pr("glass pad", GLASS, 0.0, 0.8, 3.0, 0.15, 4, 10.0, 0.9, (1.2, 2.0, 0.8, 2.5), (5.0, 4.0), (9000.0, 0.0, 1.0), (-1.0, 0.0), 0.0, 0.52, 0.3),
];

/// The presets' names (the SOUNDS page's PRESET choice).
pub const NAMES: [&str; 12] = ["strings", "slow strings", "pizzicato", "brass", "soft horn", "flute", "clarinet", "oboe", "choir aah", "choir ooh", "voice", "glass pad"];

/// Formants by vowel (a o u e i): (Hz, level) × 4, an alto's (bandwidths below).
pub(crate) const VOWELS: [[(f32, f32); 4]; 5] = [
    [(800.0, 1.0), (1150.0, 0.63), (2800.0, 0.1), (3500.0, 0.016)],
    [(450.0, 1.0), (800.0, 0.35), (2830.0, 0.16), (3500.0, 0.04)],
    [(325.0, 1.0), (700.0, 0.25), (2530.0, 0.032), (3500.0, 0.01)],
    [(400.0, 1.0), (1600.0, 0.063), (2700.0, 0.032), (3300.0, 0.018)],
    [(350.0, 1.0), (1700.0, 0.1), (2700.0, 0.032), (3700.0, 0.016)],
];
pub(crate) const BANDWIDTH: [f32; 4] = [80.0, 90.0, 120.0, 130.0];

/// What the SOUNDS page sets on top of the preset: MORPH (an offset, -0.6..0.6), VOWEL (-1..1), ENSEMBLE (×).
#[derive(Clone, Copy, Default)]
pub struct WaveCtl { pub morph: f32, pub vowel: f32, pub ens: f32 }

/// One voice's oscillators and formant filters.
#[derive(Clone, Copy, Default)]
pub struct WaveState {
    ph: [f32; 5],
    /// the formant band-passes, left and right; samples until they are retuned
    bands: [[Biquad; 4]; 2], retune: u32,
    /// the breath's low-pass, the drift's phase
    breath_lp: f32, drift_ph: f32,
}

impl WaveState {
    /// A note starts: the copies from spread phases (unless it still sounds), the filters from rest.
    pub fn strike(&mut self, fresh: bool, seed: u32) {
        if !fresh { return; }
        for (k, p) in self.ph.iter_mut().enumerate() { *p = ((seed.wrapping_mul(2654435761).wrapping_add(k as u32 * 40503)) >> 8) as f32 / 16777216.0; }
        self.bands = Default::default();
        self.retune = 0;
        self.breath_lp = 0.0;
        self.drift_ph = (seed % 1000) as f32 / 1000.0;
    }

    /// One stereo sample of preset `p` at `hz`, `t` seconds into the note; `noise` a white-noise sample.
    pub fn tick(&mut self, p: usize, ctl: &WaveCtl, hz: f32, sr: f32, t: f32, noise: f32) -> (f32, f32) {
        let pr = &PRESETS[p.min(PRESETS.len() - 1)];
        let tb = tables();
        self.drift_ph = (self.drift_ph + 0.23 / sr).fract();
        let pos = pr.morph + ctl.morph + pr.swell * (1.0 - (-t / pr.swell_t.max(0.01)).exp()) + pr.drift * (self.drift_ph * TAU).sin();
        // the ensemble: copies spread evenly in pitch and across the field
        let n = if ctl.ens <= 0.01 { 1 } else { pr.uni.max(1) as usize };
        let (mut l, mut r) = (0.0f32, 0.0f32);
        for (k, ph) in self.ph.iter_mut().take(n).enumerate() {
            let off = if n == 1 { 0.0 } else { k as f32 / (n - 1) as f32 * 2.0 - 1.0 };
            let f = hz * 2f32.powf(off * pr.det * ctl.ens * 0.5 / 1200.0);
            let s = read(tb, pr.kind, pos, *ph, f, sr);
            *ph = (*ph + f / sr).fract();
            let side = (off * pr.width * ctl.ens.min(1.5)).clamp(-1.0, 1.0);
            l += s * (1.0 - side) * 0.5; r += s * (1.0 + side) * 0.5;
        }
        let g = 1.6 / (n as f32).sqrt();
        let (mut l, mut r) = (l * g, r * g);
        // breath: noise, low-passed near the note, strongest as the note starts
        if pr.breath > 0.0 {
            let a = (TAU * (hz * 4.0).min(sr * 0.4) / sr).min(1.0);
            self.breath_lp += (noise - self.breath_lp) * a;
            let b = self.breath_lp * pr.breath * (0.35 + 0.65 * (-t / 0.15).exp()) * 3.0;
            l += b; r += b;
        }
        // formants: the vocal presets always; the others as VOWEL moves off the centre
        let (vowel, wet) = if pr.vowel >= 0.0 {
            (pr.vowel + pr.vowel_move * (1.0 - (-t / 0.8).exp()) + ctl.vowel * 2.0, 1.0)
        } else { (2.0 + ctl.vowel * 2.0, ctl.vowel.abs()) };
        if wet > 0.0 {
            if self.retune == 0 {
                let v = vowel.clamp(0.0, 4.0);
                let (i, w) = ((v as usize).min(3), v - (v as usize).min(3) as f32);
                for (b, bw) in BANDWIDTH.iter().enumerate() {
                    let fq = VOWELS[i][b].0 * (1.0 - w) + VOWELS[i + 1][b].0 * w;
                    let q = Biquad::bandpass(fq, fq / bw, sr);
                    for side in &mut self.bands { side[b].take(&q); }
                }
                self.retune = 32;
            }
            self.retune -= 1;
            let v = vowel.clamp(0.0, 4.0);
            let (i, w) = ((v as usize).min(3), v - (v as usize).min(3) as f32);
            let mut out = [0.0f32; 2];
            for (s, x) in [l, r].into_iter().enumerate() {
                for b in 0..4 {
                    let lv = VOWELS[i][b].1 * (1.0 - w) + VOWELS[i + 1][b].1 * w;
                    out[s] += self.bands[s][b].run(x) * lv;
                }
            }
            let fg = 3.2;
            l = l * (1.0 - wet) + out[0] * fg * wet;
            r = r * (1.0 - wet) + out[1] * fg * wet;
        }
        (l, r)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_preset_sounds_stays_finite_and_doesnt_alias_up_high() {
        let sr = 48000.0;
        for (p, pr) in PRESETS.iter().enumerate() {
            for hz in [55.0f32, 440.0, 3000.0] {
                let mut w = WaveState::default();
                w.strike(true, 3);
                let ctl = WaveCtl { morph: 0.0, vowel: 0.0, ens: 1.0 };
                let x: Vec<f32> = (0..9600).map(|i| { let (a, b) = w.tick(p, &ctl, hz, sr, i as f32 / sr, 0.0); a.abs().max(b.abs()) }).collect();
                let peak = x.iter().fold(0.0f32, |m, v| m.max(*v));
                assert!(x.iter().all(|v| v.is_finite()) && peak < 4.0, "{} at {hz}: {peak}", pr.name);
                assert!(peak > 0.02, "{} at {hz} is silent: {peak}", pr.name);
            }
        }
        // the levels' top harmonics stay under Nyquist: at 3 kHz only harmonics 1–7 are left
        let m = ((1024.0 * 3000.0 / sr).log2().floor() + 1.0) as usize;
        assert!((512 >> m) as f32 * 3000.0 < sr / 2.0);
    }

    #[test]
    fn names_match_the_presets() { for (p, n) in PRESETS.iter().zip(NAMES) { assert_eq!(p.name, n); } }
}
