//! The master reverb, fed by every channel's send. TYPE (`params::REVERB_TYPES`):
//! - room: Freeverb (Jezar at Dreampoint's public-domain design): 8 damped comb filters and 4 all-passes per side, the
//!   right side's delays a little longer for width. The reverb as it was before TYPE (2026-11-25): old songs unchanged.
//! - plate: the figure-eight tank of Jon Dattorro's "Effect Design, Part 1" (1997, after Griesinger): four input
//!   diffusers, then two halves each a modulated all-pass, a delay, damping, an all-pass and a delay, feeding each other;
//!   the outputs tapped from both halves. Dense at once, bright, smooth.
//! - hall, chamber, cathedral: a feedback delay network: eight delay lines mixed into each other by a Hadamard matrix
//!   after every pass (each line's sound spreads to all), each line damped and shortened by its own gain so the whole
//!   decays in its RT60; four of them modulated (slowly moving read points: no metallic ringing); short input diffusers
//!   before. The three differ in their lines' lengths and how long and dark they ring.
//!
//! Shared: PREDELAY (the dry sound first, the room after), LOW CUT on what goes in, WIDTH (mid / side). Every buffer is
//! made in `new`: changing TYPE on the audio thread allocates nothing.

use std::f32::consts::TAU;

/// The reverb's settings (`params::master_from`).
#[derive(Clone, Copy)]
pub struct RevSet {
    /// TYPE (0 room, 1 plate, 2 hall, 3 chamber, 4 cathedral); SIZE and DAMPING 0..1; PREDELAY seconds; MOVEMENT (the
    /// modulation) and WIDTH 0..1; LOW CUT Hz
    pub kind: u8, pub size: f32, pub damp: f32, pub pre: f32, pub movement: f32, pub width: f32, pub low: f32,
}

struct Comb { buf: Vec<f32>, i: usize, store: f32 }
impl Comb {
    fn run(&mut self, x: f32, fb: f32, damp: f32) -> f32 {
        let out = self.buf[self.i];
        self.store = out * (1.0 - damp) + self.store * damp;
        self.buf[self.i] = x + self.store * fb;
        self.i = (self.i + 1) % self.buf.len();
        out
    }
}
struct AllPass { buf: Vec<f32>, i: usize }
impl AllPass {
    fn run(&mut self, x: f32) -> f32 {
        let b = self.buf[self.i];
        self.buf[self.i] = x + b * 0.5;
        self.i = (self.i + 1) % self.buf.len();
        b - x
    }
}

const COMBS: [usize; 8] = [1116, 1188, 1277, 1356, 1422, 1491, 1557, 1617];
const ALLPASSES: [usize; 4] = [556, 441, 341, 225];
const SPREAD: usize = 23;

/// Freeverb: the room.
struct Room { combs: [Vec<Comb>; 2], aps: [Vec<AllPass>; 2] }
impl Room {
    fn new(sr: f32) -> Room {
        let k = sr / 44100.0;
        let len = |n: usize, side: usize| (((n + side * SPREAD) as f32 * k) as usize).max(1);
        let combs = [0, 1].map(|s| COMBS.iter().map(|n| Comb { buf: vec![0.0; len(*n, s)], i: 0, store: 0.0 }).collect());
        let aps = [0, 1].map(|s| ALLPASSES.iter().map(|n| AllPass { buf: vec![0.0; len(*n, s)], i: 0 }).collect());
        Room { combs, aps }
    }
    fn tick(&mut self, input: f32, fb: f32, damp: f32) -> (f32, f32) {
        let mut out = [0.0f32; 2];
        for s in 0..2 {
            let mut acc = 0.0;
            for c in &mut self.combs[s] { acc += c.run(input, fb, damp); }
            for a in &mut self.aps[s] { acc = a.run(acc); }
            out[s] = acc * 1.6;
        }
        (out[0], out[1])
    }
    fn clear(&mut self) {
        for c in self.combs.iter_mut().flatten() { c.buf.fill(0.0); c.store = 0.0; }
        for a in self.aps.iter_mut().flatten() { a.buf.fill(0.0); }
    }
}

/// A delay line read anywhere (between samples too) behind where it writes.
struct Line { buf: Vec<f32>, w: usize }
impl Line {
    fn new(n: usize) -> Line { Line { buf: vec![0.0; n.max(4)], w: 0 } }
    fn push(&mut self, x: f32) { self.buf[self.w] = x; self.w = (self.w + 1) % self.buf.len(); }
    /// The sample written `d` samples ago (1 = the last one).
    fn at(&self, d: usize) -> f32 { let n = self.buf.len(); self.buf[(self.w + n - d.clamp(1, n - 1)) % n] }
    fn frac(&self, d: f32) -> f32 {
        let n = self.buf.len();
        let d = d.clamp(1.0, (n - 2) as f32);
        let (i, f) = (d as usize, d.fract());
        self.at(i) * (1.0 - f) + self.at(i + 1) * f
    }
    fn clear(&mut self) { self.buf.fill(0.0); }
}

/// An all-pass on a `Line` of `len` samples (read `len` back, plus `m` for the modulated ones).
fn allpass(l: &mut Line, x: f32, len: f32, g: f32) -> f32 {
    let d = l.frac(len);
    let v = x + g * d;
    l.push(v);
    d - g * v
}

/// Dattorro's lengths at 29761 Hz: input diffusers, then each half's modulated all-pass, delay, all-pass, delay.
const PLATE_IN: [f32; 4] = [142.0, 107.0, 379.0, 277.0];
const PLATE_TANK: [[f32; 4]; 2] = [[672.0, 4453.0, 1800.0, 3720.0], [908.0, 4217.0, 2656.0, 3163.0]];
/// The output taps: (half, which line: 1 first delay, 2 all-pass, 3 second delay, its tap, sign), left then right.
const PLATE_TAPS: [[(usize, usize, f32, f32); 7]; 2] = [
    [(1, 1, 266.0, 1.0), (1, 1, 2974.0, 1.0), (1, 2, 1913.0, -1.0), (1, 3, 1996.0, 1.0), (0, 1, 1990.0, -1.0), (0, 2, 187.0, -1.0), (0, 3, 1066.0, -1.0)],
    [(0, 1, 353.0, 1.0), (0, 1, 3627.0, 1.0), (0, 2, 1228.0, -1.0), (0, 3, 2673.0, 1.0), (1, 1, 2111.0, -1.0), (1, 2, 335.0, -1.0), (1, 3, 121.0, -1.0)],
];

struct Plate { k: f32, inp: [Line; 4], tank: [[Line; 4]; 2], bw: f32, damp: [f32; 2], last: [f32; 2], ph: f32 }
impl Plate {
    fn new(sr: f32) -> Plate {
        let k = sr / 29761.0;
        let mk = |n: f32| Line::new((n * k) as usize + 64);
        Plate { k, inp: PLATE_IN.map(mk), tank: PLATE_TANK.map(|h| h.map(mk)), bw: 0.0, damp: [0.0; 2], last: [0.0; 2], ph: 0.0 }
    }
    fn clear(&mut self) {
        for l in &mut self.inp { l.clear(); }
        for h in &mut self.tank { for l in h { l.clear(); } }
        (self.bw, self.damp, self.last) = (0.0, [0.0; 2], [0.0; 2]);
    }
    fn tick(&mut self, x: f32, decay: f32, damp: f32, movement: f32, sr: f32) -> (f32, f32) {
        let k = self.k;
        // the input's band limit, then four diffusers
        self.bw += 0.9995 * (x - self.bw);
        let mut v = self.bw;
        for (i, l) in self.inp.iter_mut().enumerate() { v = allpass(l, v, PLATE_IN[i] * k, if i < 2 { 0.75 } else { 0.625 }); }
        // the tank: each half's modulated all-pass wanders up to 16 samples (at 29.8 kHz) about 1 Hz, a quarter turn apart
        self.ph = (self.ph + 1.0 / sr).fract();
        let ex = 16.0 * k * movement;
        for h in 0..2 {
            let feed = v + self.last[1 - h] * decay;
            let m = ex * (TAU * (self.ph + 0.25 * h as f32)).sin();
            let t = &mut self.tank[h];
            let a = allpass(&mut t[0], feed, PLATE_TANK[h][0] * k + m, -0.7);
            t[1].push(a);
            let d = t[1].frac(PLATE_TANK[h][1] * k);
            self.damp[h] += (1.0 - damp) * (d - self.damp[h]);
            let b = allpass(&mut t[2], self.damp[h] * decay, PLATE_TANK[h][2] * k, 0.5);
            t[3].push(b);
            self.last[h] = t[3].frac(PLATE_TANK[h][3] * k);
        }
        let out = |side: usize| PLATE_TAPS[side].iter().map(|&(h, li, tap, s)| s * self.tank[h][li].at((tap * k) as usize)).sum::<f32>() * 0.6;
        (out(0), out(1))
    }
}

/// The network's lines at 48 kHz (mutually prime-ish, 21–61 ms), × the type's scale.
const FDN: [f32; 8] = [1031.0, 1327.0, 1523.0, 1801.0, 2053.0, 2311.0, 2633.0, 2909.0];
/// By type (hall, chamber, cathedral): the lines' scale, RT60 at SIZE 0 and 100 (s), how much darker its tail.
const FDN_KINDS: [(f32, f32, f32, f32); 3] = [(1.0, 1.2, 7.0, 0.0), (0.55, 0.5, 2.5, 0.0), (1.7, 3.5, 16.0, 0.25)];
const FDN_MAX: f32 = 1.7;

/// `gain`: each line's decay a pass, for the (TYPE, SIZE) in `at` (worked out again only when they change).
struct Net { lines: [Line; 8], lp: [f32; 8], diff: [Line; 4], ph: [f32; 4], k: f32, gain: [f32; 8], at: Option<(usize, f32)> }
impl Net {
    fn new(sr: f32) -> Net {
        let k = sr / 48000.0;
        Net { lines: FDN.map(|n| Line::new((n * k * FDN_MAX) as usize + 64)), lp: [0.0; 8], diff: PLATE_IN.map(|n| Line::new((n * k * 1.7) as usize + 8)), ph: [0.0, 0.31, 0.57, 0.83], k, gain: [0.0; 8], at: None }
    }
    fn clear(&mut self) {
        for l in &mut self.lines { l.clear(); }
        for l in &mut self.diff { l.clear(); }
        self.lp = [0.0; 8];
    }
    fn tick(&mut self, x: f32, kind: usize, size: f32, damp: f32, movement: f32, sr: f32) -> (f32, f32) {
        let (scale, rt0, rt1, dark) = FDN_KINDS[kind.min(2)];
        let k = self.k * scale;
        if self.at != Some((kind, size)) {
            self.at = Some((kind, size));
            let rt = rt0 * (rt1 / rt0).powf(size);
            for (i, g) in self.gain.iter_mut().enumerate() { *g = 10f32.powf(-3.0 * FDN[i] * k / (sr * rt)); }
        }
        // short diffusers smear the input into a cloud first (no flutter of the first echoes)
        let mut v = x;
        for (i, l) in self.diff.iter_mut().enumerate() { v = allpass(l, v, PLATE_IN[i] * self.k * 1.6 * scale.min(1.0), 0.6); }
        // read every line (four of them moving slowly, up to 12 samples), damp it, give it its decay
        let mut y = [0.0f32; 8];
        let rates = [0.31, 0.43, 0.57, 0.71];
        let damp = (damp + dark).min(0.95);
        for (i, yi) in y.iter_mut().enumerate() {
            let len = FDN[i] * k;
            let m = if i < 4 {
                self.ph[i] = (self.ph[i] + rates[i] / sr).fract();
                12.0 * self.k * movement * (TAU * self.ph[i]).sin()
            } else { 0.0 };
            let d = self.lines[i].frac(len + m);
            self.lp[i] += (1.0 - damp) * (d - self.lp[i]);
            *yi = self.lp[i] * self.gain[i];
        }
        // the Hadamard mix (each line into all, energy kept), then the input in with alternating signs
        let mut h = y;
        let mut len = 1;
        while len < 8 {
            for s in (0..8).step_by(len * 2) {
                for j in s..s + len { let (a, b) = (h[j], h[j + len]); (h[j], h[j + len]) = (a + b, a - b); }
            }
            len *= 2;
        }
        for (i, l) in self.lines.iter_mut().enumerate() { l.push(h[i] * 0.353_553_4 + v * if i % 2 == 0 { 1.0 } else { -1.0 }); }
        let l = y[0] - y[2] + y[4] - y[6] + 0.5 * (y[1] + y[5]);
        let r = y[1] - y[3] + y[5] - y[7] + 0.5 * (y[2] + y[6]);
        (l * 0.35, r * 0.35)
    }
}

pub struct Reverb {
    room: Room, plate: Plate, net: Net, pre: Line,
    hp: (f32, f32), hp_k: f32, fb: f32, set: RevSet,
}

impl Reverb {
    pub fn new(sr: f32) -> Reverb {
        let set = RevSet { kind: 0, size: 0.82, damp: 0.25, pre: 0.0, movement: 0.3, width: 1.0, low: 180.0 };
        Reverb { room: Room::new(sr), plate: Plate::new(sr), net: Net::new(sr), pre: Line::new((sr * 0.21) as usize),
            hp: (0.0, 0.0), hp_k: (-TAU * 180.0 / sr).exp(), fb: 0.82 * 0.28 + 0.7, set }
    }
    /// Empty, its settings kept.
    pub(crate) fn clear(&mut self) { self.room.clear(); self.plate.clear(); self.net.clear(); self.pre.clear(); self.hp = (0.0, 0.0); }
    /// New settings (a new TYPE starts from silence, the room too: going back to it never plays its old tail; PREDELAY
    /// turned on starts empty, not with what went through it before it was turned off).
    pub fn set(&mut self, s: RevSet, sr: f32) {
        if s.kind != self.set.kind { self.room.clear(); self.plate.clear(); self.net.clear(); }
        if s.pre > 0.0 && self.set.pre <= 0.0 { self.pre.clear(); }
        self.fb = s.size.clamp(0.0, 1.0) * 0.28 + 0.7;
        self.hp_k = (-TAU * s.low.clamp(10.0, 2000.0) / sr).exp();
        self.set = RevSet { damp: s.damp.clamp(0.0, 0.95), ..s };
    }
    /// Its settings as last set (the SOUNDS page's drawing).
    pub fn settings(&self) -> RevSet { self.set }
    /// The send in, the wet stereo out.
    pub fn tick(&mut self, l: f32, r: f32, sr: f32) -> (f32, f32) {
        let s = self.set;
        // a gentle high-pass on what goes in (LOW CUT), so the low end stays dry and tight
        let x = (l + r) * 0.5;
        let (px, py) = self.hp;
        let y = self.hp_k * (py + x - px);
        self.hp = (x, y);
        // (each type's input level brings its first half second to about the room's at the default size)
        // PREDELAY
        let y = if s.pre > 0.0 { self.pre.push(y); self.pre.at((s.pre * sr) as usize) } else { y };
        let (a, b) = match s.kind {
            0 => self.room.tick(y * 0.03, self.fb, s.damp),
            1 => self.plate.tick(y, 0.3 + 0.67 * s.size, s.damp * 0.8, s.movement, sr),
            k => self.net.tick(y * [0.84, 1.14, 0.78][(k as usize - 2).min(2)], k as usize - 2, s.size, s.damp * 0.8, s.movement, sr),
        };
        if s.width >= 1.0 { return (a, b); }
        let (m, d) = ((a + b) * 0.5, (a - b) * 0.5 * s.width);
        (m + d, m - d)
    }
}

/// How long TYPE `kind` at SIZE `size` (0..1) rings: seconds for its tail to fall 60 dB (the SOUNDS page draws it). The
/// halls' from their design (`FDN_KINDS`); the room's and the plate's measured (2026-11-27, an impulse, DAMPING 25 %) at
/// SIZE 0, 25, 50, 75, 100 % and taken between them.
pub fn rt60(kind: u8, size: f32) -> f32 {
    const MEASURED: [[f32; 5]; 2] = [[0.70, 0.95, 1.35, 2.50, 11.15], [1.30, 1.95, 3.20, 6.35, 29.95]];
    let s = size.clamp(0.0, 1.0);
    if kind >= 2 { let (_, a, b, _) = FDN_KINDS[(kind as usize - 2).min(2)]; return a * (b / a).powf(s); }
    let t = &MEASURED[kind as usize];
    let (i, f) = (((s * 4.0) as usize).min(3), (s * 4.0 - ((s * 4.0) as usize).min(3) as f32));
    t[i] * (t[i + 1] / t[i]).powf(f)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tail(kind: u8, size: f32) -> (f32, f32, f32) {
        let sr = 48000.0;
        let mut r = Reverb::new(sr);
        r.set(RevSet { kind, size, damp: 0.25, pre: 0.0, movement: 0.3, width: 1.0, low: 180.0 }, sr);
        let n = (sr * 3.0) as usize;
        let mut out = Vec::with_capacity(n);
        for i in 0..n { let x = if i < 480 { 0.5 } else { 0.0 }; out.push(r.tick(x, x, sr)); }
        let rms = |a: usize, b: usize| (out[a..b].iter().map(|(l, r)| l * l + r * r).sum::<f32>() / (b - a) as f32).sqrt();
        assert!(out.iter().all(|(l, r)| l.is_finite() && r.is_finite() && l.abs() < 2.0 && r.abs() < 2.0));
        let wide = out[4800..48000].iter().map(|(l, r)| (l - r).abs()).sum::<f32>() / out[4800..48000].iter().map(|(l, r)| (l + r).abs()).sum::<f32>().max(1e-9);
        (rms(4800, 24000), rms(96000, 144000), wide)
    }

    #[test]
    fn every_type_rings_decays_and_is_stereo() {
        for kind in 0..5u8 {
            let (early, late, wide) = tail(kind, 0.5);
            assert!(early > 1e-3, "type {kind} rings: {early}");
            assert!(late < early * 0.5, "type {kind} decays: {early} then {late}");
            assert!(wide > 0.2, "type {kind} has width: {wide}");
        }
        // a bigger SIZE rings longer
        for kind in 1..5u8 { assert!(tail(kind, 1.0).1 > tail(kind, 0.0).1 * 2.0, "type {kind}"); }
    }

    #[test]
    fn nothing_old_comes_back_after_a_change_of_type_or_predelay() {
        let sr = 48000.0;
        let set = |kind: u8, pre: f32| RevSet { kind, size: 0.9, damp: 0.25, pre, movement: 0.3, width: 1.0, low: 180.0 };
        let loud = |r: &mut Reverb, n: usize| (0..n).map(|i| { let x = if i < 4800 { 0.5 } else { 0.0 }; let (a, b) = r.tick(x, x, sr); a.abs().max(b.abs()) }).fold(0.0f32, f32::max);
        // the room ringing, then the hall, then back to the room: silence, not the room's old tail
        let mut r = Reverb::new(sr);
        r.set(set(0, 0.0), sr);
        assert!(loud(&mut r, 9600) > 1e-3);
        r.set(set(2, 0.0), sr);
        r.set(set(0, 0.0), sr);
        let quiet = |r: &mut Reverb| (0..4800).map(|_| { let (a, b) = r.tick(0.0, 0.0, sr); a.abs().max(b.abs()) }).fold(0.0f32, f32::max);
        assert!(quiet(&mut r) < 1e-6, "the room's old tail came back");
        // something into the predelay, PREDELAY off, then on again: it starts empty
        let mut r = Reverb::new(sr);
        r.set(set(2, 0.2), sr);
        for _ in 0..2400 { r.tick(0.5, 0.5, sr); }
        r.set(set(2, 0.0), sr);
        r.set(set(1, 0.0), sr);
        r.set(set(2, 0.2), sr);
        assert!(quiet(&mut r) < 1e-6, "PREDELAY turned on played what went into it before");
    }
}
