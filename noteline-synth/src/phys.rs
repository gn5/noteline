//! Bowed strings and reeds that are played rather than read (2026-12-23): WAVES "bowed violin" … "reed pipe". `inst.rs`'s violin
//! is one cycle, the same at every moment; here the string (or the air in the pipe) is there, as two waves running up and
//! down a delay line, and the bow (or the reed) lets go and catches again as they come by. So a note starts by catching,
//! a slur bends the string that already sounds, the plate's vibrato moves the harmonics through the body's resonances (each
//! gets louder and softer by itself: what makes a cello sing), and more breath presses harder and not only louder.
//!
//! The bow: a digital waveguide with a friction curve between the bow and the string (McIntyre, Schumacher and Woodhouse
//! 1983, Smith 1986), into a body of six resonances that stay where they are whatever is played. The reeds: the same with
//! a pressure valve at the mouth, on a closed pipe (odd harmonics) or a cone (all of them). The level hardly follows the
//! pressure here: WIND's LEVEL and the amp envelope do that, as for every other wave.

use crate::dsp::Svf;
use std::f32::consts::{PI, TAU};

/// The waves' names, in WAVES after the instruments (`params::PHYS0`).
#[cfg(test)]
pub const NAMES: [&str; 6] = ["bowed violin", "bowed viola", "bowed cello", "bowed bass", "reed cone", "reed pipe"];
/// The still wave (`inst::NAMES`) nearest each: what OSC 3, an articulation's layer and the drawings take for it.
pub(crate) const STILL: [u8; 6] = [0, 0, 1, 1, 4, 3];
/// The lowest note the lines hold.
const LOW_HZ: f32 = 24.0;
/// How long a slur takes to give the string (or the pipe) its new length (s).
const FADE: f32 = 0.004;

/// A body: (Hz, level, how narrow) of its six resonances, how much passes by them, where the string's own losses start (Hz,
/// lightly bowed and with all the weight), and where along it the bow sits.
struct Body { peaks: [(f32, f32, f32); 6], past: f32, soft: (f32, f32), at: f32, level: f32 }
/// (from measured instruments, rounded: the air in the box, two of the wood, two groups higher up, the bridge). The last is a
/// saxophone's: a reed on a cone lets go and catches as a bow does (Dalmont, Ollivier 2000), nearer the middle, into a horn.
static BODIES: [Body; 5] = [
    Body { peaks: [(280.0, 0.5, 4.5), (460.0, 0.5, 5.0), (550.0, 0.45, 5.0), (900.0, 0.4, 3.5), (1400.0, 0.35, 3.0), (2400.0, 0.5, 2.0)], past: 0.4, soft: (2500.0, 4600.0), at: 0.13, level: 0.95 },
    Body { peaks: [(220.0, 0.5, 4.5), (360.0, 0.5, 5.0), (430.0, 0.45, 5.0), (720.0, 0.4, 3.5), (1100.0, 0.4, 3.0), (1900.0, 0.4, 2.0)], past: 0.4, soft: (1900.0, 3900.0), at: 0.135, level: 0.95 },
    Body { peaks: [(100.0, 0.5, 4.0), (185.0, 0.5, 4.5), (225.0, 0.45, 4.5), (400.0, 0.45, 3.5), (680.0, 0.4, 3.0), (1350.0, 0.4, 1.8)], past: 0.4, soft: (1500.0, 3200.0), at: 0.14, level: 1.0 },
    Body { peaks: [(62.0, 0.5, 4.0), (105.0, 0.5, 4.5), (150.0, 0.45, 4.5), (260.0, 0.45, 3.5), (450.0, 0.4, 3.0), (850.0, 0.35, 1.8)], past: 0.42, soft: (1100.0, 2400.0), at: 0.145, level: 1.1 },
    Body { peaks: [(330.0, 0.35, 2.0), (650.0, 0.6, 2.2), (1150.0, 0.55, 2.4), (1900.0, 0.35, 2.5), (2700.0, 0.2, 2.5), (3600.0, 0.1, 2.5)], past: 0.35, soft: (1700.0, 4200.0), at: 0.22, level: 1.0 },
];

/// One voice's string or pipe: two delay lines in one buffer (none: a voice that never plays one), and the body.
#[derive(Clone, Default)]
pub(crate) struct Phys {
    buf: Vec<f32>, w: usize,
    /// the losses' filter, the bow's speed (or the breath's pressure) on its way up, what is even in the output
    lp: f32, go: f32, dc: f32,
    body: [Svf; 6],
    /// what the coefficients were worked out for: the wave (+ 1) and the note's Hz; the how hard, the losses' share, their delay at that note,
    /// the body's (g, k)
    of: u8, /** the note the lines are as long as, the one they come from and how much of that is still read (`FADE`) */ len: f32, was: f32, x: f32, hz: f32, hard: f32, a: f32, late: f32, co: [(f32, f32); 6],
}

impl Phys {
    pub fn new(sr: f32) -> Phys { Phys { buf: vec![0.0; 2 * ((sr / LOW_HZ) as usize + 8)], ..Default::default() } }
    /// Silent, the lines kept.
    pub fn reset(&mut self) { let mut buf = std::mem::take(&mut self.buf); buf.fill(0.0); *self = Phys { buf, ..Default::default() }; }
    /// A note starts: on a voice that was silent, from rest (one that still sounds goes on, the string only gets another length).
    pub fn strike(&mut self, fresh: bool) { if fresh { self.reset(); } }

    /// The share a one-pole filter at `f` Hz takes a sample, and how many samples late it is at `hz`.
    fn losses(f: f32, hz: f32, sr: f32) -> (f32, f32) {
        let a = 1.0 - (-TAU * f / sr).exp();
        let w = TAU * hz / sr;
        (a, ((1.0 - a) * w.sin()).atan2(1.0 - (1.0 - a) * w.cos()) / w)
    }
    /// Line `k` (0, 1) as far back as a share of the period says (`far(hz)` samples), a new note's fading in over the one before.
    fn along(&self, k: usize, far: impl Fn(f32) -> f32) -> f32 {
        let y = self.read(k, far(self.len));
        if self.x > 0.0 { y + (self.read(k, far(self.was)) - y) * self.x } else { y }
    }
    /// Line `k` (0, 1), `d` samples ago.
    fn read(&self, k: usize, d: f32) -> f32 {
        let n = self.buf.len() / 2;
        let d = d.clamp(1.0, (n - 3) as f32);
        let (i, f) = (d as usize, d.fract());
        let at = |i: usize| self.buf[k * n + (self.w + n - i) % n];
        at(i) * (1.0 - f) + at(i + 1) * f
    }
    fn write(&mut self, x: f32, y: f32) {
        let n = self.buf.len() / 2;
        (self.buf[self.w], self.buf[n + self.w]) = (x, y);
        self.w = (self.w + 1) % n;
    }

    /// One sample of wave `k` (`NAMES`) at `hz`; `press`: how hard (0..1: the bow's weight, the breath); `noise`: -1..1.
    pub fn tick(&mut self, k: usize, hz: f32, sr: f32, press: f32, noise: f32) -> f32 {
        if self.buf.len() < 16 { return 0.0; }
        let press = press.clamp(0.0, 1.0);
        if self.of != k as u8 + 1 || (self.hz / hz - 1.0).abs() > 0.01 || (self.hard - press).abs() > 0.02 {
            // (the losses' delay hardly moves within a vibrato: worked out again only for another note)
            let (dull, bright) = BODIES.get(k).map_or((1600.0, 3000.0), |b| b.soft);
            let soft = (dull * (bright / dull).powf(press)).max(hz * (2.6 + 2.0 * press)).min(sr * 0.3);   // (the small strings of the high notes lose less: else only the note itself was left up there)
            (self.a, self.late) = Phys::losses(soft, hz, sr);
            if self.of != k as u8 + 1 { if let Some(b) = BODIES.get(k) { self.co = b.peaks.map(|(f, _, q)| ((PI * f / sr).tan(), 1.0 / q)); } }
            (self.of, self.hz, self.hard) = (k as u8 + 1, hz, press);
        }
        // the lines' length: with the pitch as it bends or glides; another note: over to it within FADE (in one sample, the wave
        // running along the string was cut in two: a click); one more while it goes over waits for that
        if self.x > 0.0 { self.x = (self.x - 1.0 / (FADE * sr)).max(0.0); }
        if self.len <= 0.0 { self.len = hz; }
        if (hz / self.len - 1.0).abs() < 0.02 { self.len = hz; }
        else if self.x <= 0.0 { (self.was, self.len, self.x) = (self.len, hz, 1.0); }
        let late = self.late;
        let x = match BODIES.get(k) {
            Some(b) => {
                // the bow gets moving within 15 ms, a little unevenly (the hair)
                self.go += (1.0 - self.go) * (1.0 / (0.015 * sr));
                let speed = 0.2 * self.go * (1.0 + 0.02 * noise);
                // the string either side of the bow (the quarter sample: what the friction takes off a period)
                let len = |hz: f32| sr / hz - late + 0.25;
                let to_bridge = |hz: f32| (len(hz) * b.at).max(1.0);
                let (at_bridge, at_nut) = (self.along(0, to_bridge), self.along(1, |hz| len(hz) - to_bridge(hz)));
                self.lp += self.a * (at_bridge - self.lp);
                let (from_bridge, from_nut) = (-0.96 * self.lp, -at_nut);
                // friction: the string sticks to the bow while they move nearly alike, else slips (lighter: it slips sooner; never so light
                // that it slips twice in a period, which loses the note)
                let dv = speed - (from_bridge + from_nut);
                let grip = ((dv * (1.45 - 0.1 * press)).abs() + 0.75).powi(-4).clamp(0.01, 0.98);
                let push = dv * grip;
                self.write(from_nut + push, from_bridge + push);
                let mut y = b.past * at_bridge;
                for ((s, (g, k)), (_, lv, _)) in self.body.iter_mut().zip(&self.co).zip(&b.peaks) { y += lv * s.run(at_bridge, *g, *k, 1); }
                y * b.level * 3.0
            }
            None => {
                // the breath gets up within 12 ms, with some air in it
                self.go += (1.0 - self.go) * (1.0 / (0.012 * sr));
                let p = (0.79 + 0.06 * press) * self.go * (1.0 + 0.03 * noise);
                let reed = |x: f32| (0.7 + x).clamp(-1.0, 1.0);
                let a = self.along(0, |hz| 0.5 * sr / hz - late);
                self.lp += self.a * (a - self.lp);
                let d = -0.95 * self.lp - p;
                self.write(p + d * reed(-0.3 * d), 0.0);
                a
            }
        };
        self.dc += (x - self.dc) * (TAU * 12.0 / sr);
        x - self.dc
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SR: f32 = 48000.0;
    /// `secs` of wave `k` at `hz`.
    fn play(k: usize, hz: f32, press: f32, secs: f32) -> Vec<f32> {
        let mut p = Phys::new(SR);
        p.strike(true);
        let mut n = crate::dsp::Noise(7);
        (0..(secs * SR) as usize).map(|_| p.tick(k, hz, SR, press, n.next())).collect()
    }
    fn at(x: &[f32], f: f32) -> f32 {
        let (mut a, mut b) = (0.0f64, 0.0f64);
        for (i, v) in x.iter().enumerate() { let (h, w) = (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / x.len() as f64).cos(), std::f64::consts::TAU * i as f64 * f as f64 / SR as f64); a += *v as f64 * h * w.cos(); b += *v as f64 * h * w.sin(); }
        (4.0 * (a * a + b * b).sqrt() / x.len() as f64) as f32
    }
    /// How far off `hz` its first harmonics are (cents).
    pub(crate) fn cents(x: &[f32], hz: f32) -> f32 {
        let of = |c: i32| (1..=4).map(|h| at(x, hz * h as f32 * 2f32.powf(c as f32 / 1200.0)).powi(2)).sum::<f32>();
        (-30..=30).max_by(|a, b| of(*a).total_cmp(&of(*b))).unwrap() as f32
    }
    #[test]
    fn they_speak_in_tune_at_a_steady_level() {
        let mut bad = vec![];
        for (k, name) in NAMES.iter().enumerate() {
            for note in (36..=88).step_by(4).filter(|n| *n < [90, 86, 86, 76, 82, 84][k]) {
                let hz = 440.0 * 2f32.powf((note as f32 - 69.0) / 12.0);
                for press in [0.15f32, 0.5, 1.0] {
                    let x = play(k, hz, press, 0.6);
                    let tail = &x[(0.35 * SR) as usize..(0.6 * SR) as usize];
                    let rms = (tail.iter().map(|v| v * v).sum::<f32>() / tail.len() as f32).sqrt();
                    let c = cents(tail, hz);
                    let own = at(tail, hz * 2f32.powf(c / 1200.0)) / rms;
                    if std::env::var("SHOW").is_ok() { println!("{name:<13} {note} {press:.2}: rms {rms:.3} {c:>4} cents, first harmonic {own:.2}"); }
                    if !(0.15..1.4).contains(&rms) || c.abs() > 9.0 { bad.push(format!("{name} {note} {press}: rms {rms:.3}, {c} cents")); }
                }
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
