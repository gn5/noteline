//! A synthesized drum kit: twelve kinds of drum, one on each note of the octave (so the tracker's degrees
//! type them in a C chromatic column), and on each kind four variations by octave: the octave below the
//! kit's (MIDI 24–35), the kit's own (36–47), one up (48–59) and two up (60–71); notes further out play
//! the nearest. `KINDS` / `VARIATIONS` name them all.
//!
//! The recipes are textbook ones: swept sines (kicks, toms, congas), tones plus filtered noise (snares,
//! claps), six square waves at the 808's inharmonic ratios plus noise (hats, cymbals) and two squares
//! through a band-pass (the 808's cowbell). A kind has two voices, so a crash rings on under a splash;
//! the hi-hat has one, so a closed hat chokes an open one.

use crate::dsp::*;
use crate::params::KitSet;
use crate::presets::Art;

use noteline_core::sound::drum_of as kind_of;
#[cfg(test)]
use noteline_core::sound::drum_name as hit_name;

/// A sounding hit; `dm` / `tm`: its articulation's decay and tuning (× the kind's), `click` a transient on top.
#[derive(Clone, Copy, Default)]
/// `cg`: its level while CHOKE cuts it short (1 until another cymbal comes, then falling fast).
struct Hit { on: bool, kind: usize, var: usize, n: u32, t: f32, vel: f32, p: [f32; 3], ph: [f32; 6], bq: [Biquad; 2], age: u64, dm: f32, tm: f32, click: f32, choked: bool, cg: f32 }

/// A hit still to come (a flam's or drag's): samples to wait, its note, velocity, decay, tuning, click.
#[derive(Clone, Copy, Default)]
struct Later { wait: u32, note: u8, vel: f32, dm: f32, tm: f32, click: f32 }

/// The kinds CHOKE cuts short: ride, china, crash.
const CYMBALS: [usize; 3] = [6, 9, 11];

/// How long a hit struck over (the same drum again before it died away, a closed hat over an open one) takes to fade out under the new
/// one, in seconds: cut dead it clicked (2026-12-27).
const OVER: f32 = 0.004;
/// The last part of a hit's life, over which it goes to nothing: its envelope is still at 1-2 % there (a driven kick's much
/// louder), and stopping it was a tick a second after the drum.
const TAIL: f32 = 0.25;

const METAL: [f32; 6] = [205.3, 304.4, 369.6, 522.7, 540.0, 800.0];

fn metal(ph: &mut [f32; 6], mult: f32, sr: f32) -> f32 {
    let mut s = 0.0;
    for (k, p) in ph.iter_mut().enumerate() {
        s += if *p < 0.5 { 1.0 } else { -1.0 };
        *p = (*p + METAL[k] * mult / sr).fract();
    }
    s / 6.0
}
fn env(t: f32, d: f32) -> f32 { (-t / d.max(1e-4)).exp() }
fn att(t: f32, a: f32) -> f32 { 1.0 - (-t / a.max(1e-5)).exp() }
fn sine(t: f32, f: f32) -> f32 { (t * f * TAU).sin() }
/// A sine whose pitch falls from f·(1 + depth) to f with time constant `tau` (phase kept in `p`).
fn sweep(p: &mut f32, t: f32, f: f32, depth: f32, tau: f32, sr: f32) -> f32 {
    *p = (*p + f * (1.0 + depth * env(t, tau)) / sr).fract();
    (*p * TAU).sin()
}
fn square(p: &mut f32, f: f32, sr: f32) -> f32 { *p = (*p + f / sr).fract(); if *p < 0.5 { 1.0 } else { -1.0 } }

/// Pan and reverb send of each kind.
const PAN: [f32; 12] = [0.0, 0.05, 0.0, 0.1, -0.3, 0.35, 0.45, 0.35, -0.4, 0.5, -0.2, -0.4];
const SEND: [f32; 12] = [0.03, 0.1, 0.25, 0.3, 0.2, 0.15, 0.08, 0.04, 0.06, 0.12, 0.08, 0.12];

pub struct Kit {
    sr: f32,
    /// the drums' settings (the SOUNDS page)
    pub(crate) set: KitSet,
    hits: [Hit; 24],
    /// hits struck over, fading out (`OVER`)
    over: [Hit; 6],
    later: [Later; 8],
    clock: u64,
    /// the kit's delay, fed by each kind's DELAY send
    echo: Delay,
}

impl Kit {
    pub fn new(sr: f32) -> Kit {
        Kit { sr, set: crate::params::kit_from(&crate::params::values("drums", 0, &|_| None)), hits: [Hit::default(); 24], over: [Hit::default(); 6], later: [Later::default(); 8], clock: 0, echo: Delay::new(sr) }
    }
    /// Silent, at the default settings, its delay empty (its buffer kept).
    /// The newest sounding hit of `kind` (`DRUM_KINDS`): seconds since it, its velocity (the SOUNDS page's drawings).
    pub fn newest(&self, kind: usize) -> Option<(f32, f32)> {
        self.hits.iter().filter(|h| h.on && h.kind == kind).max_by_key(|h| h.age).map(|h| (h.t, h.vel))
    }
    /// Its echo emptied (the channel went to sleep).
    pub fn echo_clear(&mut self) { self.echo.clear(); }
    pub fn reset(&mut self) {
        self.set = crate::params::kit_from(&crate::params::values("drums", 0, &|_| None));
        self.hits = [Hit::default(); 24];
        self.over = [Hit::default(); 6];
        self.later = [Later::default(); 8];
        self.clock = 0;
        self.echo.clear();
    }

    /// The filters a hit starts with (cut-offs depend on the kind and variation).
    fn filters(&self, kind: usize, var: usize, tm: f32) -> [Biquad; 2] {
        let (sr, tn) = (self.sr, self.set.tune[kind] * tm);
        let top = sr * 0.45;
        // tuned with the kind
        let (hp, lp) = (|f: f32| Biquad::highpass((f * tn).min(top), 0.7, sr), |f: f32| Biquad::lowpass((f * tn).min(top), 0.7, sr));
        let bp = |f: f32, q| Biquad::bandpass((f * tn).min(top), q, sr);
        match kind {
            2 => [hp([900.0, 1400.0, 2000.0, 2500.0][var]), lp(if var == 3 { 7000.0 } else { 15000.0 })],
            3 => [bp([900.0, 1200.0, 2400.0, 1600.0][var], 1.2), hp(400.0)],
            6 => [hp(if var == 0 { 2200.0 } else { 2800.0 }), lp(15000.0)],
            7 => [hp(if var == 0 { 5000.0 } else { 7500.0 }), lp(16000.0)],
            8 => [hp(if var < 2 { 4500.0 } else { 6000.0 }), lp(14000.0)],
            9 => [hp([1600.0, 2200.0, 3200.0, 3000.0][var]), lp(14000.0)],
            10 => [bp(if var == 0 { 1900.0 } else { 2640.0 }, 2.0), hp(300.0)],
            11 => [hp([2500.0, 4200.0, 6000.0, 4200.0][var]), lp([8500.0, 13000.0, 15000.0, 13000.0][var])],
            _ => [hp(30.0), lp(16000.0)],
        }
    }

    /// A hit with an articulation (`presets::Art`: velocity already in `vel`; decay, pitch, click; a flam / drag
    /// plays its grace hits first, the hit itself after them).
    pub fn hit(&mut self, note: u8, vel: f32, _noise: &mut Noise, art: &Art) {
        let (dm, tm, click) = (art.decay, 2f32.powf(art.pitch / 12.0), art.click);
        if art.flam > 0 {
            let gap = (art.flam_ms / 1000.0 * self.sr) as u32;
            for g in 0..art.flam as u32 {
                // the grace hits a little lower and softer, each a little louder than the last
                let gv = vel * art.flam_vel * (0.8 + 0.2 * g as f32 / art.flam as f32);
                if g == 0 { self.strike(note, gv, dm * 0.6, tm * 0.98, 0.0); } else { self.queue(Later { wait: gap * g, note, vel: gv, dm: dm * 0.6, tm: tm * 0.98, click: 0.0 }); }
            }
            self.queue(Later { wait: gap * art.flam as u32, note, vel, dm, tm, click });
            return;
        }
        self.strike(note, vel, dm, tm, click);
    }
    fn queue(&mut self, l: Later) {
        // a free place, else the one due soonest goes now
        let i = self.later.iter().position(|x| x.vel == 0.0).unwrap_or_else(|| self.later.iter().enumerate().min_by_key(|(_, x)| x.wait).map_or(0, |(i, _)| i));
        if self.later[i].vel > 0.0 { let x = self.later[i]; self.strike(x.note, x.vel, x.dm, x.tm, x.click); }
        self.later[i] = l;
    }
    fn strike(&mut self, note: u8, vel: f32, dm: f32, tm: f32, click: f32) {
        let (kind, var) = kind_of(note);
        self.clock += 1;
        // the hat has one voice (a closed hat chokes an open one); the others two: the same variation
        // starts over, else a free voice, else the older one
        let pair = [kind * 2, kind * 2 + 1];
        let i = if kind == 7 { pair[0] } else {
            pair.iter().copied().find(|i| self.hits[*i].on && self.hits[*i].var == var)
                .or_else(|| pair.iter().copied().find(|i| !self.hits[*i].on))
                .unwrap_or_else(|| if self.hits[pair[0]].age < self.hits[pair[1]].age { pair[0] } else { pair[1] })
        };
        let bq = self.filters(kind, var, tm);
        // CHOKE: a cymbal cuts the other cymbals short (a hand grabbing them)
        if self.set.choke && CYMBALS.contains(&kind) {
            for (j, h) in self.hits.iter_mut().enumerate() { if j != i && h.on && CYMBALS.contains(&h.kind) { h.choked = true; } }
        }
        // the kick's beater click on top of the hit
        let click = if kind == 0 { click + self.set.kick_click * 0.6 } else { click };
        if self.hits[i].on {
            // a free place, else the one furthest into its fade
            let o = self.over.iter().position(|h| !h.on).unwrap_or_else(|| self.over.iter().enumerate().min_by(|a, b| a.1.cg.total_cmp(&b.1.cg)).map_or(0, |(o, _)| o));
            self.over[o] = self.hits[i];
        }
        let h = &mut self.hits[i];
        *h = Hit { on: true, kind, var, n: 0, t: 0.0, vel, p: [0.0; 3], ph: h.ph, bq, age: self.clock, dm, tm, click, choked: false, cg: 1.0 };
    }
    pub fn silence(&mut self) { for h in self.hits.iter_mut().chain(&mut self.over) { h.on = false; } self.later = [Later::default(); 8]; }
    pub fn active(&self) -> bool { self.hits.iter().chain(&self.over).any(|h| h.on) || self.later.iter().any(|l| l.vel > 0.0) }

    /// One sample: (left, right, reverb send); `beat` = a beat in seconds (the delay's time).
    pub fn tick(&mut self, nz: &mut Noise, beat: f32) -> (f32, f32, f32) {
        for k in 0..self.later.len() {
            let x = self.later[k];
            if x.vel == 0.0 { continue; }
            if x.wait == 0 { self.later[k].vel = 0.0; self.strike(x.note, x.vel, x.dm, x.tm, x.click); } else { self.later[k].wait -= 1; }
        }
        let (sr, ks) = (self.sr, self.set);
        let (mut l, mut r, mut send, mut echo) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let n = self.hits.len();
        for (i, h) in self.hits.iter_mut().chain(&mut self.over).enumerate() {
            if !h.on { continue; }
            let (s, life) = voice(h, &ks, nz, sr);
            // an articulation's click (a rim, a harder stick)
            let s = if h.click > 0.0 && h.t < 0.02 { s + h.click * nz.next() * (-h.t / 0.0015).exp() } else { s };
            // its own drive: harder into the clipper, a little quieter so it doesn't just get louder
            let d = ks.drive[h.kind];
            let s = if d > 0.0 { sat(s * (1.0 + 14.0 * d)) * (1.0 - 0.45 * d) } else { s };
            if h.choked { h.cg *= (-1.0 / (0.012 * sr)).exp(); if h.cg < 1e-4 { h.on = false; } }
            if i >= n { h.cg -= 1.0 / (OVER * sr); if h.cg <= 0.0 { h.on = false; continue; } }
            let s = s * h.vel * ks.level[h.kind] * h.cg * ((life - h.t) / (TAIL * life)).clamp(0.0, 1.0).powi(2);
            echo += s * ks.delay[h.kind];
            let (a, b) = pan_gains(PAN[h.kind]);
            l += s * a; r += s * b; send += s * SEND[h.kind];
            h.n += 1; h.t = h.n as f32 / sr;
            if h.t > life { h.on = false; }
        }
        let (a, b) = self.echo.tick(echo, echo, crate::params::delay_secs(ks.delay_beats, ks.delay_free, beat), ks.delay_fb, sr, ks.delay_mode);
        (l + a, r + b, send + (a + b) * 0.1)
    }
}

/// A kind's own variation (its octave, 36–47) for the SOUNDS page's drawings, as `voice` plays it: its body's pitch (Hz,
/// 0 = noise or metal), how long it rings (s, the time its level falls to a third) and how far its pitch falls at the
/// strike (octaves).
pub(crate) fn body(kind: usize) -> (f32, f32, f32) {
    match kind {
        0 => (46.0, 0.3, (1.0f32 + 3.3).log2()),
        1 => (620.0, 0.02, 0.0),
        2 => (185.0, 0.16, 0.0),
        3 => (0.0, 0.15, 0.0),
        4 => (95.0, 0.38, 1.5f32.log2()),
        5 => (280.0, 0.18, 1.25f32.log2()),
        6 => (0.0, 0.9, 0.0),
        7 => (0.0, 0.04, 0.0),
        8 => (0.0, 0.05, 0.0),
        9 => (0.0, 1.3, 0.0),
        10 => (800.0, 0.25, 0.0),
        _ => (0.0, 1.0, 0.0),
    }
}

/// White noise a sample is spread up to half the rate: as loud where it is heard at any rate as at 48 kHz.
fn noise_level(sr: f32) -> f32 { (sr / 48000.0).sqrt() }

/// One sample of a hit (before its velocity and level), and how long it lasts in all.
fn voice(h: &mut Hit, ks: &KitSet, nz: &mut Noise, sr: f32) -> (f32, f32) {
    let (t, v) = (h.t, h.var);
    let nk = noise_level(sr);
    // the kind's TUNE (a ratio) and DECAY (a factor), and the hit's articulation's
    let (tn, dc) = (ks.tune[h.kind] * h.tm, ks.decay[h.kind] * h.dm);
    let [b0, b1] = &mut h.bq;
    match h.kind {
        // kick: a sine swept down onto its note, a click on top
        0 => {
            let (f, depth, tau, dec, click, drive) = [
                (36.0, 1.2, 0.04, 2.6, 0.3, 1.4),     // sub: low, long, a soft attack
                (46.0, 3.3, 0.022, 1.0, 0.8, 1.8),    // kick
                (58.0, 4.0, 0.012, 0.55, 1.1, 2.0),   // tight: higher, short, more click (double-kick runs)
                (70.0, 2.0, 0.008, 0.25, 1.6, 1.6),   // beater: mostly the click
            ][v];
            let d = 0.3 * dc * dec;
            let body = sweep(&mut h.p[0], t, f * tn, depth * ks.kick_punch, tau, sr) * env(t, d);
            h.p[1] = (h.p[1] + 3200.0 * tn / sr).fract();
            let c = ((nz.next() * nk) * 0.5 + (h.p[1] * TAU).sin() * 0.5) * env(t, 0.0025);
            (sat((body + c * click) * drive) * 0.6, (d * 4.0).max(0.15))
        }
        // stick: wood and rim, short resonant clicks
        1 => {
            let s = match v {
                0 => sine(t, 540.0 * tn) * 0.7 * env(t, 0.06 * dc) + sine(t, 1480.0 * tn) * 0.3 * env(t, 0.03 * dc),
                1 => sine(t, 1700.0 * tn) * 0.6 * env(t, 0.007 * dc) + sine(t, 620.0 * tn) * 0.5 * env(t, 0.02 * dc),
                2 => sine(t, 1050.0 * tn) * 0.7 * env(t, 0.045 * dc) + sine(t, 2900.0 * tn) * 0.3 * env(t, 0.02 * dc),
                _ => sine(t, 2500.0 * tn) * 0.8 * env(t, 0.06 * dc),
            };
            (s * 0.7, 0.4 * dc.max(1.0))
        }
        // snare: two tones and band of noise; rimshot rings higher with a crack; brush is noise only
        2 => {
            let (st, sd) = (tn, 0.16 * dc);
            let (f1, f2, bd, nd, nl) = [(150.0, 260.0, 0.07, 1.5, 0.9), (185.0, 330.0, 0.045, 1.0, 0.9), (480.0, 920.0, 0.05, 0.6, 0.8), (0.0, 0.0, 0.0, 0.8, 0.5)][v];
            let body = if f1 > 0.0 { sine(t, f1 * st) * 0.6 * env(t, bd) + sine(t, f2 * st) * 0.35 * env(t, bd * 0.6) } else { 0.0 };
            let n = b1.run(b0.run(nz.next() * nk)) * env(t, sd * nd) * nl * ks.snare_snap * if v == 3 { att(t, 0.008) } else { 1.0 };
            let g = if v == 2 { 1.6 } else { 1.3 };
            (sat((body + n) * g) * if v == 3 { 0.9 } else { 0.7 }, (sd * nd * 4.5).max(0.3))
        }
        // clap: a few quick bursts of band-passed noise, then a tail
        3 => {
            let (gap, bursts, tail) = [(0.011, 3, 0.35), (0.01, 3, 0.15), (0.0, 1, 0.045), (0.006, 3, 0.06)][v];
            let tail = tail * dc;
            let mut e = 0.0f32;
            for k in 0..bursts { let tk = t - k as f32 * gap; if tk >= 0.0 { e = e.max(env(tk, 0.004)); } }
            let tl = t - gap * (bursts - 1) as f32;
            if tl > 0.0 { e = e.max(0.5 * env(tl, tail)); }
            let n = b1.run(b0.run(nz.next() * nk)) * e * 2.2;
            let s = if v == 2 { n + sine(t, 2200.0 * tn) * 0.4 * env(t, 0.02) } else { n };
            (sat(s) * 0.8, gap * bursts as f32 + tail * 6.0)
        }
        // tom: a swept sine, four heights
        4 => {
            let (f, dm) = [(65.0, 1.3), (95.0, 1.0), (125.0, 0.9), (160.0, 0.8)][v];
            let d = 0.38 * dc * dm;
            let s = sweep(&mut h.p[0], t, f * tn, 0.5, 0.05, sr) * env(t, d) * 0.8 + (nz.next() * nk) * env(t, 0.01) * 0.1;
            (s, d * 4.0)
        }
        // conga / bongo / timbale: a short sine with a slap; the timbale rings metallic
        5 => {
            let tt = tn;
            let s = match v {
                3 => (sine(t, 600.0 * tt) * 0.35 + sine(t, 1040.0 * tt) * 0.2) * env(t, 0.3 * dc) + (nz.next() * nk) * env(t, 0.006) * 0.3,
                _ => {
                    let (f, d) = [(190.0, 0.22), (280.0, 0.18), (420.0, 0.1)][v];
                    sweep(&mut h.p[0], t, f * tt, 0.25, 0.012, sr) * env(t, d * dc) * 0.55 + (nz.next() * nk) * env(t, 0.004) * 0.2
                }
            };
            (s, 1.2 * dc.max(1.0))
        }
        // ride: the metal low and long; the bell with two clear tones; the ping dry
        6 => {
            let s = match v {
                0 => b0.run(metal(&mut h.ph, 1.05 * tn, sr) * 0.6 + (nz.next() * nk) * 0.6) * env(t, 1.6 * dc) * att(t, 0.003) * 0.32,
                1 => b0.run(metal(&mut h.ph, 1.05 * tn, sr) * 0.6 + (nz.next() * nk) * 0.25) * env(t, 0.9 * dc) * 0.3 + sine(t, 2650.0 * tn) * env(t, 0.25 * dc) * 0.1,
                2 => b0.run(metal(&mut h.ph, 1.7 * tn, sr) * 0.35 + sine(t, 1180.0 * tn) * 0.45 + sine(t, 2720.0 * tn) * 0.25) * env(t, 1.3 * dc) * att(t, 0.001) * 0.35,
                _ => b0.run(metal(&mut h.ph, 1.2 * tn, sr) * 0.4) * env(t, 0.4 * dc) * 0.3 + sine(t, 3100.0 * tn) * env(t, 0.5 * dc) * 0.12,
            };
            (b1.run(s), 5.0 * dc.max(1.0))
        }
        // hi-hat: closed, open, half-open; the pedal a soft chick
        7 => {
            let dec = [0.018, 0.04, 0.32, 0.112][v] * dc;
            let x = metal(&mut h.ph, 1.6 * tn, sr) * 0.7 + (nz.next() * nk) * 0.5;
            (b1.run(b0.run(x)) * env(t, dec) * if v == 0 { 0.3 } else { 0.5 }, dec * 6.0)
        }
        // shaker / tambourine: noise with a soft attack; the tambourine with jingles
        8 => {
            let (a, d, jingle) = [(0.025, 0.12, 0.0), (0.008, 0.05, 0.0), (0.001, 0.18, 0.6), (0.003, 0.5, 0.6)][v];
            let d = d * dc;
            let trem = if v == 3 { 0.65 + 0.35 * (t * 14.0 * TAU).sin() } else { 1.0 };
            let x = (nz.next() * nk) * 0.6 + metal(&mut h.ph, 2.3 * tn, sr) * jingle;
            (b1.run(b0.run(x)) * env(t, d) * att(t, a) * trem * 0.7, d * 6.0)
        }
        // china: metal and noise driven hard; the stack short and trashy
        9 => {
            let (m, len, drive) = [(1.3, 1.8, 2.5), (1.42, 1.3, 2.5), (1.9, 0.5, 2.5), (1.6, 0.15, 3.5)][v];
            let x = metal(&mut h.ph, m * tn, sr) * 0.6 + (nz.next() * nk) * 0.7;
            let e = env(t, dc * len) * att(t, 0.002);
            (b1.run(sat(b0.run(x) * drive)) * e * 0.3, dc * len * 6.0)
        }
        // bell: the 808 cowbell (two squares through a band-pass), lower; agogo and triangle are sines
        10 => {
            let s = match v {
                0 | 1 => {
                    let k = if v == 0 { 0.75 } else { 1.0 };
                    let x = square(&mut h.p[0], 540.0 * k * tn, sr) + square(&mut h.p[1], 800.0 * k * tn, sr);
                    b1.run(b0.run(x)) * (0.6 * env(t, 0.015) + 0.4 * env(t, 0.25 * dc)) * 0.5
                }
                2 => (sine(t, 1400.0 * tn) + sine(t, 3800.0 * tn) * 0.3) * env(t, 0.25 * dc) * 0.3,
                _ => (sine(t, 4200.0 * tn) + sine(t, 6800.0 * tn) * 0.4 + sine(t, 9800.0 * tn) * 0.2) * env(t, 1.5 * dc) * 0.25,
            };
            (s, if v == 3 { 6.0 } else { 1.5 } * dc.max(1.0))
        }
        // crash: metal and noise between a high- and a low-pass; the splash small; the choked one stopped short
        _ => {
            let (m, len) = [(1.15, 1.8), (1.27, 1.0), (1.9, 0.4), (1.27, 1.0)][v];
            let x = metal(&mut h.ph, m * tn, sr) * 0.5 + (nz.next() * nk) * 0.8;
            let mut e = env(t, dc * len) * att(t, 0.002);
            if v == 3 && t > 0.12 { e *= env(t - 0.12, 0.02); }
            (b1.run(b0.run(x)) * e * 0.45, if v == 3 { 0.4 } else { dc * len * 5.0 })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_and_variation_sounds_and_stays_in_range() {
        let sr = 48000.0;
        for note in 24u8..72 {
            let mut k = Kit::new(sr);
            let mut nz = Noise(99);
            k.hit(note, 1.0, &mut nz, &crate::presets::PLAIN);
            let x: Vec<f32> = (0..9600).map(|_| { let (a, b, _) = k.tick(&mut nz, 0.5); a.abs().max(b.abs()) }).collect();
            let peak = x.iter().fold(0.0f32, |m, v| m.max(*v));
            assert!(x.iter().all(|v| v.is_finite()) && peak < 1.5, "{} ({note}): peak {peak}", hit_name(note));
            assert!(peak > 0.03, "{} ({note}) is silent: {peak}", hit_name(note));
        }
    }

    #[test]
    fn notes_name_their_kind_and_variation() {
        assert_eq!(hit_name(36), "kick");
        assert_eq!(hit_name(55), "open hat");
        assert_eq!(hit_name(31), "pedal hat");
        assert_eq!(hit_name(59), "splash");
        assert_eq!(hit_name(10), "low cowbell");     // below the lowest octave: its variation
        assert_eq!(hit_name(119), "choked crash");   // above: the highest
    }

    #[test]
    fn a_closed_hat_chokes_an_open_one_and_a_splash_leaves_the_crash_ringing() {
        let sr = 48000.0;
        let mut nz = Noise(1);
        let mut k = Kit::new(sr);
        k.hit(55, 1.0, &mut nz, &crate::presets::PLAIN);                     // open hat
        k.hit(43, 1.0, &mut nz, &crate::presets::PLAIN);                     // closed: the same voice
        assert_eq!(k.hits.iter().filter(|h| h.on).count(), 1);
        k.hit(47, 1.0, &mut nz, &crate::presets::PLAIN);                     // crash
        k.hit(59, 1.0, &mut nz, &crate::presets::PLAIN);                     // splash
        assert_eq!(k.hits.iter().filter(|h| h.on && h.kind == 11).count(), 2);
    }

    /// A drum's end and a drum struck over (2026-12-27: the kick ticked 1.2 s after each hit, and again when struck while it rang).
    #[test]
    fn no_hit_is_cut_dead_at_its_end_or_by_the_next() {
        let sr = 48000.0;
        let run = |k: &mut Kit, n: usize| -> Vec<f32> { let mut nz = Noise(0); (0..n).map(|_| k.tick(&mut nz, 0.5).0).collect() };   // (0 stays 0: "noise" is always -1, every run the same)
        let step = |x: &[f32]| x.windows(2).fold(0.0f32, |m, w| m.max((w[1] - w[0]).abs()));
        for (note, drive) in [(24, 0.0), (36, 0.0), (36, 0.8), (48, 0.0), (60, 0.0), (28, 0.0), (40, 0.0), (52, 0.0), (41, 0.0), (38, 0.0)] {
            let kit = || { let mut k = Kit::new(sr); k.set.drive = [drive; 12]; k };
            let mut nz = Noise(0);
            // its end: the last 2 ms are next to nothing
            let mut k = kit();
            k.hit(note, 1.0, &mut nz, &crate::presets::PLAIN);
            let x = run(&mut k, 48000 * 6);
            let end = x.iter().rposition(|v| *v != 0.0).unwrap();
            assert!(!k.active() && end > 2000);
            let last = x[end - 96..=end].iter().fold(0.0f32, |m, v| m.max(v.abs()));
            assert!(last < 3e-4, "{} drive {drive} ends at {last}", hit_name(note));
            // struck again while it rings: what the first adds goes down smoothly
            for at in [1000usize, 1777, 4321, 9000] {
                let mut k = kit();
                k.hit(note, 1.0, &mut nz, &crate::presets::PLAIN);
                let before = run(&mut k, at);
                k.hit(note, 1.0, &mut nz, &crate::presets::PLAIN);
                let both = run(&mut k, 1000);
                let mut k = kit();
                k.hit(note, 1.0, &mut nz, &crate::presets::PLAIN);
                let alone = run(&mut k, 1000);
                let mut first = before[at - 1000..].to_vec();              // (a turn of the lowest kick)
                first.extend(both.iter().zip(&alone).map(|(a, b)| a - b));
                let (s, own) = (step(&first[995..]), step(&first[..1000]));
                assert!(s < own + 0.01, "{} drive {drive} struck again after {at}: a step of {s}, its own {own}", hit_name(note));
                assert!(first[1200..].iter().all(|v| v.abs() < 1e-5), "gone after 4 ms");
            }
        }
    }
}
