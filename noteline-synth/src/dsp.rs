//! Oscillators, filters, envelopes and the per-channel amp and delay.

use noteline_core::delays;
pub const TAU: f32 = std::f32::consts::TAU;

pub fn midi_hz(n: f32) -> f32 { 440.0 * 2f32.powf((n - 69.0) / 12.0) }

/// PolyBLEP: smooths a waveform's jump at phase 0 so it doesn't alias.
fn blep(t: f32, dt: f32) -> f32 {
    if t < dt { let t = t / dt; t + t - t * t - 1.0 }
    else if t > 1.0 - dt { let t = (t - 1.0) / dt; t * t + t + t + 1.0 }
    else { 0.0 }
}
pub fn saw(p: f32, dt: f32) -> f32 { 2.0 * p - 1.0 - blep(p, dt) }
pub fn square(p: f32, dt: f32) -> f32 {
    let s = if p < 0.5 { 1.0 } else { -1.0 };
    s + blep(p, dt) - blep((p + 0.5).fract(), dt)
}
/// One sample of wave `w` (`params::WAVES`: saw, square, pulse, triangle, sine, nes tri, noise, metal, saw+tri,
/// pulse+tri) at phase `p`, step `dt`; `pw` the pulse's width (0..1). The two noises need their shift register
/// (`lfsr_step`): here they are a stand-in (a hash of the phase) for the places that have none.
pub fn wave(w: u8, p: f32, dt: f32, pw: f32) -> f32 {
    match w {
        0 => saw(p, dt),
        1 => square(p, dt),
        2 => saw(p, dt) - saw((p + 1.0 - pw).fract(), dt) - (1.0 - 2.0 * pw),   // two saws, the DC taken out
        3 => 4.0 * (p - 0.5).abs() - 1.0,
        // the NES triangle: 32 steps a cycle (16 levels up, 16 down), its stairs left raw
        5 => { let i = (p * 32.0) as u32 % 32; let lvl = if i < 16 { 15 - i } else { i - 16 }; (lvl as f32 - 7.5) / 7.5 }
        6 | 7 => { let h = ((p * 65536.0) as u32).wrapping_mul(2654435761); (h >> 16) as f32 / 32768.0 - 1.0 }
        // the C64's combined waves: the oscillator's digital values ANDed, thin and gritty
        8 => { let (s, t) = sid_saw_tri(p); and12(s, t) }
        9 => { let t = sid_saw_tri(p).1; if p < 1.0 - pw { and12(4095, t) } else { -1.0 } }
        _ => (p * TAU).sin(),
    }
}
/// The C64's saw and triangle as its 12-bit values at phase `p`.
fn sid_saw_tri(p: f32) -> (u16, u16) {
    let acc = (p.clamp(0.0, 0.99999) * 16777216.0) as u32;   // the 24-bit phase accumulator
    let saw = (acc >> 12) as u16;
    let tri = (((if acc & 0x80_0000 != 0 { !acc } else { acc }) >> 11) & 0xFFF) as u16;
    (saw, tri)
}
fn and12(a: u16, b: u16) -> f32 { (a & b) as f32 / 2047.5 - 1.0 }

/// The noise waves (`WAVES` 6 and 7) play a shift register clocked by the oscillator's phase (each turn one
/// clock), as the NES noise channel does: `noise` its 15-bit long mode (a hiss), `metal` its short one (93 steps
/// that repeat: a pitched, metallic buzz). How many times a turn the register is clocked, so the note's pitch
/// sets the noise's colour: long mode 64 clocks a turn (middle C: about 17 kHz, a hiss), short mode so its 93-step loop sounds the note.
pub fn is_noise(w: u8) -> bool { w == 6 || w == 7 }
pub fn noise_clocks(w: u8) -> f32 { if w == 7 { 93.0 } else { 64.0 } }
/// The register after `n` clocks: bit 0 out (±1). Starts from 1 (never 0).
pub fn lfsr_step(reg: &mut u16, n: u32, short: bool) -> f32 {
    for _ in 0..n {
        let tap = if short { 6 } else { 1 };
        let fb = (*reg ^ (*reg >> tap)) & 1;
        *reg = (*reg >> 1) | (fb << 14);
    }
    if *reg & 1 == 1 { 1.0 } else { -1.0 }
}
/// A frequency as the NES can play it: its 11-bit timer's nearest period (the CPU's 1.79 MHz / 16), so high notes
/// come out of tune as on the console.
pub fn nes_hz(f: f32) -> f32 {
    const CPU: f32 = 1_789_773.0;
    let t = (CPU / (16.0 * f.max(1.0)) - 1.0).round().clamp(8.0, 2047.0);
    CPU / (16.0 * (t + 1.0))
}
/// Equal-power pan, -1 left .. 1 right.
pub fn pan_gains(pan: f32) -> (f32, f32) {
    let a = (pan.clamp(-1.0, 1.0) + 1.0) * std::f32::consts::FRAC_PI_4;
    (a.cos(), a.sin())
}
/// A soft clipper (a rational tanh): ±1 at ±3 and beyond.
pub fn sat(x: f32) -> f32 { let x = x.clamp(-3.0, 3.0); x * (27.0 + x * x) / (27.0 + 9.0 * x * x) }

/// White noise (xorshift).
pub struct Noise(pub u32);
impl Noise {
    pub fn next(&mut self) -> f32 {
        let mut x = self.0; x ^= x << 13; x ^= x >> 17; x ^= x << 5; self.0 = x;
        (x as f32 / u32::MAX as f32) * 2.0 - 1.0
    }
}

/// Cytomic's trapezoidal state-variable filter (low, band or high pass): stable at any cutoff and resonance.
#[derive(Clone, Copy, Default)]
pub struct Svf { ic1: f32, ic2: f32 }
impl Svf {
    /// Low (0), band (1), high (2) pass, notch (3), peak (4). `g` = tan(pi fc / sr), `k` = 2 - 2 resonance.
    pub fn run(&mut self, x: f32, g: f32, k: f32, mode: u8) -> f32 {
        let (v1, v2) = self.tick(x, g, k);
        // low, band, high, notch (low + high), peak (low − high)
        match mode { 0 => v2, 1 => v1 * k.max(0.3), 2 => x - k * v1 - v2, 3 => x - k * v1, _ => 2.0 * v2 - x + k * v1 }
    }
    /// A bell (the filter's EQ type): `db` up or down around the cutoff, about an octave wide.
    pub fn bell(&mut self, x: f32, g: f32, db: f32) -> f32 {
        let a = 10f32.powf(db / 40.0);
        let k = 1.0 / (0.9 * a);
        let (v1, _) = self.tick(x, g, k);
        x + k * (a * a - 1.0) * v1
    }
    /// One step: the band and low outputs.
    fn tick(&mut self, x: f32, g: f32, k: f32) -> (f32, f32) {
        let a1 = 1.0 / (1.0 + g * (g + k));
        let (a2, a3) = (g * a1, g * g * a1);
        let v3 = x - self.ic2;
        let v1 = a1 * self.ic1 + a2 * v3;
        let v2 = self.ic2 + a2 * self.ic1 + a3 * v3;
        self.ic1 = 2.0 * v1 - self.ic1;
        self.ic2 = 2.0 * v2 - self.ic2;
        (v1, v2)
    }
}

/// The filter's LADDER type: four one-pole low passes in a row with the last fed back to the first, as Moog's (24 dB an octave,
/// already 12 dB down at the cutoff: rounder than two state-variable filters). Solved without a delay in the loop, so the
/// resonance stays on the cutoff; only what is fed back saturates, so with no resonance the sound goes through clean. `a`, `b`
/// hold its four states; `res` 0..0.95 (its top just short of ringing by itself). The level lost to the resonance is half given back.
pub fn ladder(a: &mut Svf, b: &mut Svf, x: f32, g: f32, res: f32) -> f32 {
    let k = 4.1 * res;
    let (i, h) = (1.0 / (1.0 + g), g / (1.0 + g));
    let s = [&mut a.ic1, &mut a.ic2, &mut b.ic1, &mut b.ic2];
    // what the last stage gives with nothing coming in; then the loop solved for this sample
    let y0 = i * (h * (h * (h * *s[0] + *s[1]) + *s[2]) + *s[3]);
    let h4 = h * h * h * h;
    let x = x * (1.0 + 0.5 * k);
    let u = if k > 0.0 { x - sat(k * (h4 * x + y0) / (1.0 + k * h4)) } else { x };
    let mut y = u;
    for z in s { let v = (y - *z) * h; y = v + *z; *z = y + v; }
    y
}

/// RBJ biquad (transposed direct form II).
#[derive(Clone, Copy, Default)]
pub struct Biquad { b0: f32, b1: f32, b2: f32, a1: f32, a2: f32, z1: f32, z2: f32 }
impl Biquad {
    fn norm(b0: f32, b1: f32, b2: f32, a0: f32, a1: f32, a2: f32) -> Biquad {
        Biquad { b0: b0 / a0, b1: b1 / a0, b2: b2 / a0, a1: a1 / a0, a2: a2 / a0, z1: 0.0, z2: 0.0 }
    }
    fn w(f: f32, sr: f32) -> (f32, f32) { let w = TAU * f.min(sr * 0.45) / sr; (w.cos(), w.sin()) }
    pub fn lowpass(f: f32, q: f32, sr: f32) -> Biquad {
        let (c, s) = Self::w(f, sr); let al = s / (2.0 * q);
        Self::norm((1.0 - c) / 2.0, 1.0 - c, (1.0 - c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn highpass(f: f32, q: f32, sr: f32) -> Biquad {
        let (c, s) = Self::w(f, sr); let al = s / (2.0 * q);
        Self::norm((1.0 + c) / 2.0, -(1.0 + c), (1.0 + c) / 2.0, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    /// Band-pass, 0 dB at the centre.
    pub fn bandpass(f: f32, q: f32, sr: f32) -> Biquad {
        let (c, s) = Self::w(f, sr); let al = s / (2.0 * q);
        Self::norm(al, 0.0, -al, 1.0 + al, -2.0 * c, 1.0 - al)
    }
    pub fn peak(f: f32, q: f32, db: f32, sr: f32) -> Biquad {
        let (c, s) = Self::w(f, sr); let al = s / (2.0 * q); let a = 10f32.powf(db / 40.0);
        Self::norm(1.0 + al * a, -2.0 * c, 1.0 - al * a, 1.0 + al / a, -2.0 * c, 1.0 - al / a)
    }
    /// RBJ shelves (slope 1): `db` of gain under (`low_shelf`) or over (`high_shelf`) `f` (the master's EQ).
    pub fn low_shelf(f: f32, db: f32, sr: f32) -> Biquad {
        let (c, s) = Self::w(f, sr); let a = 10f32.powf(db / 40.0); let k = 2.0 * a.sqrt() * s / 2.0 * std::f32::consts::SQRT_2;
        Self::norm(a * ((a + 1.0) - (a - 1.0) * c + k), 2.0 * a * ((a - 1.0) - (a + 1.0) * c), a * ((a + 1.0) - (a - 1.0) * c - k),
                   (a + 1.0) + (a - 1.0) * c + k, -2.0 * ((a - 1.0) + (a + 1.0) * c), (a + 1.0) + (a - 1.0) * c - k)
    }
    pub fn high_shelf(f: f32, db: f32, sr: f32) -> Biquad {
        let (c, s) = Self::w(f, sr); let a = 10f32.powf(db / 40.0); let k = 2.0 * a.sqrt() * s / 2.0 * std::f32::consts::SQRT_2;
        Self::norm(a * ((a + 1.0) + (a - 1.0) * c + k), -2.0 * a * ((a - 1.0) + (a + 1.0) * c), a * ((a + 1.0) + (a - 1.0) * c - k),
                   (a + 1.0) - (a - 1.0) * c + k, 2.0 * ((a - 1.0) - (a + 1.0) * c), (a + 1.0) - (a - 1.0) * c - k)
    }
    /// A high shelf that turns sharply (Q 2): a little more just under `f`, a little less just over it, as a speaker's edge.
    pub fn knee(f: f32, db: f32, sr: f32) -> Biquad {
        let (c, s) = Self::w(f, sr); let a = 10f32.powf(db / 40.0); let k = 2.0 * a.sqrt() * s / 4.0;
        Self::norm(a * ((a + 1.0) + (a - 1.0) * c + k), -2.0 * a * ((a - 1.0) + (a + 1.0) * c), a * ((a + 1.0) + (a - 1.0) * c - k),
                   (a + 1.0) - (a - 1.0) * c + k, 2.0 * ((a - 1.0) - (a + 1.0) * c), (a + 1.0) - (a - 1.0) * c - k)
    }
    /// Another filter's coefficients, keeping this one's state.
    pub fn take(&mut self, o: &Biquad) { let (z1, z2) = (self.z1, self.z2); *self = *o; self.z1 = z1; self.z2 = z2; }
    pub fn run(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

#[derive(Clone, Copy, Default, PartialEq)]
enum Stage { #[default] Idle, Attack, Decay, Release }

/// Attack (linear), decay to sustain and release (exponential). Retriggering starts from where it is.
#[derive(Clone, Copy, Default)]
pub struct Adsr { stage: Stage, pub(crate) level: f32, from: f32 }
impl Adsr {
    pub fn active(&self) -> bool { self.stage != Stage::Idle }
    pub fn trigger(&mut self) { self.stage = Stage::Attack; }
    pub fn release(&mut self) { if self.active() { if self.stage != Stage::Release { self.from = self.level; } self.stage = Stage::Release; } }
    /// Held again without a new attack (a legato note taking over a sounding voice): back to its sustain.
    pub fn hold(&mut self) { if self.active() { self.stage = Stage::Decay; } }
    /// Held, and at its sustain `s` already (a sound taking over notes that were held: CROSSFADE).
    pub fn settle(&mut self, s: f32) { (self.stage, self.level) = (Stage::Decay, s); }
    /// In its decay and within 1 % of the sustain `s` (LOOP starts it again from there).
    pub fn settled(&self, s: f32) -> bool { self.stage == Stage::Decay && (self.level - s).abs() < 0.01 }
    /// Where it is, for the SOUNDS page's drawing: its level and stage (0 idle, 1 attack, 2 decay / sustain, 3 release).
    pub fn now(&self) -> (f32, u8) { (self.level, self.stage as u8) }
    /// The level its release started from (a note let go before its sustain falls from higher up).
    pub fn released_from(&self) -> f32 { self.from }
    pub fn tick(&mut self, a: f32, d: f32, s: f32, r: f32, sr: f32) -> f32 {
        let toward = |level: f32, target: f32, time: f32| level + (target - level) * (1.0 - (-3.0 / (time.max(1e-4) * sr)).exp());
        match self.stage {
            Stage::Idle => {}
            Stage::Attack => { self.level += 1.0 / (a.max(1e-4) * sr); if self.level >= 1.0 { self.level = 1.0; self.stage = Stage::Decay; } }
            Stage::Decay => self.level = toward(self.level, s, d),
            Stage::Release => { self.level = toward(self.level, 0.0, r); if self.level < 1e-4 { self.level = 0.0; self.stage = Stage::Idle; } }
        }
        self.level
    }
}

/// A channel's amp, stereo: high-pass (tightens the low end before the gain), drive into an asymmetric
/// soft clipper run at twice the sample rate, a DC blocker, mid scoop, presence and a two-stage
/// low-pass (the speaker cabinet).
pub struct Amp { hp: [Biquad; 2], scoop: [Biquad; 2], pres: [Biquad; 2], lp1: [Biquad; 2], lp2: [Biquad; 2], /** BODY: its knee, two sharp shelves a side (off: not run) */ body: [[Biquad; 2]; 2], pub(crate) body_set: super::Bell, /** where the knee is now (Hz; 0: nowhere yet), samples until it is looked at again */ knee: f32, knee_n: u8, /** the DC blocker's coefficient (38 Hz at any rate) */ dck: f32, dc: [(f32, f32); 2], prev: [f32; 2], drive: f32 }

impl Amp {
    pub(crate) fn new(sr: f32, t: &super::Tone) -> Amp {
        Amp {
            hp: [Biquad::highpass(t.pre_hp, 0.7, sr); 2],
            scoop: [Biquad::peak(t.scoop.hz, 0.8, t.scoop.db, sr); 2],
            pres: [Biquad::peak(t.presence.hz, 1.0, t.presence.db, sr); 2],
            lp1: [Biquad::lowpass(t.cab_lp, 0.7, sr); 2],
            lp2: [Biquad::lowpass(t.cab_lp * 1.4, 0.6, sr); 2],
            body: [[Biquad::knee(t.x.body.hz, -0.5 * t.x.body.db, sr); 2]; 2], body_set: t.x.body, knee: 0.0, knee_n: 0,
            dck: 0.995f32.powf(48000.0 / sr), dc: [(0.0, 0.0); 2], prev: [0.0; 2], drive: t.drive,
        }
    }
    /// New settings, the filters keeping their state.
    pub(crate) fn retune(&mut self, sr: f32, t: &super::Tone) {
        let n = Amp::new(sr, t);
        for i in 0..2 { self.hp[i].take(&n.hp[i]); self.scoop[i].take(&n.scoop[i]); self.pres[i].take(&n.pres[i]); self.lp1[i].take(&n.lp1[i]); self.lp2[i].take(&n.lp2[i]); }
        if self.body_set.db != n.body_set.db { self.knee_n = 0; if self.body_set.db <= 0.0 { self.body = n.body; self.knee = 0.0; } }
        self.body_set = n.body_set;
        self.drive = n.drive;
    }
    /// BODY with `hz` the note played: the knee stays where BODY TOP puts it, but never under 1.3 times the note, so the highest
    /// notes keep their fundamental (they would go 15 dB down past it). It gets there in about 10 ms, looked at every 16 samples.
    pub(crate) fn body_for(&mut self, hz: f32, sr: f32) {
        if self.knee_n > 0 { self.knee_n -= 1; return; }
        self.knee_n = 15;
        let to = self.body_set.hz.max(1.3 * hz).min(12000.0);
        let k = if self.knee <= 0.0 { to } else { self.knee * (to / self.knee).powf(1.0 - (-16.0 / (0.01 * sr)).exp()) };
        let k = if (k / to - 1.0).abs() < 1e-3 { to } else { k };
        let b = Biquad::knee(k, -0.5 * self.body_set.db, sr);
        if k != self.knee || b.b0 != self.body[0][0].b0 { self.knee = k; for s in &mut self.body { for f in s { f.take(&b); } } }
    }
    pub fn tick(&mut self, x: f32, y: f32) -> (f32, f32) {
        let mut out = [x, y];
        for (i, o) in out.iter_mut().enumerate() {
            let s = self.hp[i].run(*o) * self.drive;
            let shape = |v: f32| sat(v + 0.12) - sat(0.12);
            let mid = 0.5 * (self.prev[i] + s);                    // the in-between sample: 2x oversampling
            let v = 0.5 * (shape(mid) + shape(s));
            self.prev[i] = s;
            let (px, py) = self.dc[i];
            let d = v - px + self.dck * py;                         // DC blocker
            self.dc[i] = (v, d);
            let d = if self.body_set.db > 0.0 { let [a, b] = &mut self.body[i]; b.run(a.run(d)) } else { d };
            *o = self.lp2[i].run(self.lp1[i].run(self.pres[i].run(self.scoop[i].run(d))));
        }
        (out[0], out[1])
    }
}

/// Delays under this (ms) make one note wide rather than repeat it: STEP BACK leaves them.
const NEAR: f32 = 150.0;

/// A delay time that fits in a line of `n` samples: half of it (a quarter …) when it is longer, so it stays on the beat.
fn fits(mut secs: f32, n: usize, sr: f32) -> f32 { while (secs * sr) as usize >= n { secs *= 0.5; } secs }

/// A stereo delay, up to 2 s: ping-pong (`mode` 0: in on the left, each repeat bouncing across), stereo (1: each
/// side repeats on its own side) or mono (2: both sides summed, the repeats in the middle).
pub struct Delay { /** something went in since it was emptied */ used: bool, l: Vec<f32>, r: Vec<f32>, w: usize, z: (f32, f32), ph: (f32, f32), hp: [f32; 4], cur: f32, /** the plain delay's length (samples; 0: none yet), the one before it and how much of that is left (1..0) */ len: (usize, usize, f32), /** a patch's place (`tick_bands`), its MIX, and what they make of the note and of the delays (`Patch::balance`) */ bal: (u8, f32, f32, f32), /** each of its eight delays' loop filter */ bz: [f32; 8], /** and how loud it is left and right */ side: [(f32, f32); 8], /** the eight lines' input (their short ones read it), its place, each line's sweep, each long line's loop filter, the mode it was last in */ near: Vec<f32>, nw: usize, sweep: [f32; 8], lz: [f32; 4], was: u8 }
impl Delay {
    /// Not on now: emptied once, so what was in it doesn't come back when it is on again.
    pub fn empty(&mut self) { if self.used { self.clear(); } }
    pub fn new(sr: f32) -> Delay { let n = (sr * 2.0) as usize + 1; Delay { used: false, l: vec![0.0; n], r: vec![0.0; n], w: 0, z: (0.0, 0.0), ph: (0.0, 0.0), hp: [0.0; 4], cur: 0.0, len: (0, 0, 0.0), near: vec![0.0; (sr * 0.13) as usize + 2], nw: 0, sweep: [0.0; 8], lz: [0.0; 4], was: 0, bal: (0, 0.0, 1.0, 0.0), bz: [0.0; 8], side: [(0.0, 0.0); 8] } }
    /// Empty again (its buffers kept).
    pub fn clear(&mut self) { if self.used { self.near.fill(0.0); self.l.fill(0.0); self.r.fill(0.0); self.used = false; } self.bz = [0.0; 8]; self.lz = [0.0; 4]; self.w = 0; self.z = (0.0, 0.0); self.hp = [0.0; 4]; self.cur = 0.0; self.nw = 0; self.len = (0, 0, 0.0); }
    pub fn tick(&mut self, x: f32, y: f32, secs: f32, fb: f32, sr: f32, mode: u8) -> (f32, f32) {
        if self.was != 0 { self.clear(); self.was = 0; }
        self.used = true;
        let fb = fb.min(0.95);   // FEEDBACK goes to 105 % for the BBD's DRIVE; the clean delay stops short of running away
        let n = self.l.len();
        let secs = fits(secs, n, sr);
        let d = ((secs * sr) as usize).clamp(1, n - 1);
        // a new length (TIME, the tempo): what is read crosses over to it in 15 ms (it jumped: a click); another one waits for that
        if self.len.0 == 0 { self.len = (d, d, 0.0); }
        if self.len.2 <= 0.0 && d != self.len.0 { self.len = (d, self.len.0, 1.0); }
        let ri = (self.w + n - self.len.0) % n;
        let (mut ol, mut or) = (self.l[ri], self.r[ri]);
        if self.len.2 > 0.0 {
            let (k, was) = (self.len.2 * self.len.2 * (3.0 - 2.0 * self.len.2), (self.w + n - self.len.1) % n);
            (ol, or) = (ol + k * (self.l[was] - ol), or + k * (self.r[was] - or));
            self.len.2 -= 1.0 / (0.015 * sr);
        }
        match mode {
            1 => { self.l[self.w] = x + ol * fb; self.r[self.w] = y + or * fb; }
            2 => { let m = (x + y) * 0.5 + ol * fb; self.l[self.w] = m; self.r[self.w] = m; }
            _ => { self.l[self.w] = x * 0.5 + y * 0.5 + or * fb; self.r[self.w] = ol * fb; }   // in on the left, bouncing across
        }
        self.w = (self.w + 1) % n;
        match mode { 1 => (ol * 0.7, or * 0.7), _ => (ol, or) }   // stereo: both sides repeat, about as loud as the others
    }
    /// The same delay as a bucket-brigade chip plays it (the Matriarch's, a Memory Man's): `(tone, spread, wow, drive)`.
    /// What goes in is band-limited, so each repeat is darker (`tone` 1: clear, 0: about 800 Hz) and a little thinner (a
    /// low cut at 80 Hz); the right side's time is longer by up to half (`spread` 0..1); the time wobbles (`wow` 0..1: up to
    /// ±2.5 ms at 0.6 Hz and ±1.5 ms at 0.13 Hz), read between samples; a new TIME glides there in about 0.15 s, the repeats
    /// bending in pitch as a turned knob does; the repeats saturate (`drive` 0..1), so FEEDBACK up to 105 % (more with more
    /// drive) builds up and sings instead of running away.
    #[allow(clippy::too_many_arguments)]
    pub fn tick_bbd(&mut self, x: f32, y: f32, secs: f32, fb: f32, sr: f32, mode: u8, bbd: crate::Bbd) -> (f32, f32) {
        if self.was != 0 { self.clear(); self.was = 0; }
        self.used = true;
        let crate::Bbd { tone, spread, wow, drive } = bbd;
        let n = self.l.len();
        let secs = fits(secs, n, sr);
        let fb = fb.min(0.95 + 0.1 * drive);
        self.cur = if self.cur <= 0.0 { secs } else { self.cur + (secs - self.cur) * (1.0 - (-1.0 / (0.15 * sr)).exp()) };
        self.ph = ((self.ph.0 + 0.6 / sr).fract(), (self.ph.1 + 0.13 / sr).fract());
        let wob = if wow > 0.0 { wow * (0.0025 * (TAU * self.ph.0).sin() + 0.0015 * (TAU * self.ph.1).sin()) } else { 0.0 };
        let top = (n - 2) as f32;
        let dl = ((self.cur + wob) * sr).clamp(1.0, top);
        let dr = ((self.cur * (1.0 + 0.5 * spread) + wob) * sr).clamp(1.0, top);
        let w = self.w;
        let (ol, or) = (read_back(&self.l, w, dl), read_back(&self.r, w, dr));
        let (il, ir) = match mode {
            1 => (x + ol * fb, y + or * fb),
            2 => { let m = (x + y) * 0.5 + ol * fb; (m, m) }
            _ => (x * 0.5 + y * 0.5 + or * fb, ol * fb),
        };
        // the chip's band: a low pass by TONE, a low cut at 80 Hz, then its saturation (always a little; DRIVE more)
        let a = if tone >= 1.0 { 1.0 } else { 1.0 - (-TAU * 800.0 * 16f32.powf(tone) / sr).exp() };
        self.z = (self.z.0 + a * (il - self.z.0), self.z.1 + a * (ir - self.z.1));
        let hk = (-TAU * 80.0 / sr).exp();
        let (hl, hr) = (hk * (self.hp[1] + self.z.0 - self.hp[0]), hk * (self.hp[3] + self.z.1 - self.hp[2]));
        self.hp = [self.z.0, hl, self.z.1, hr];
        let k = 0.05 + 1.95 * drive;
        let sat = |v: f32| v / (1.0 + k * v.abs());
        self.l[w] = sat(hl);
        self.r[w] = sat(hr);
        self.w = (w + 1) % n;
        match mode { 1 => (ol * 0.7, or * 0.7), _ => (ol, or) }
    }
    /// Eight delay lines side by side, none feeding another, as Allan Holdsworth set his: four short ones (no repeats)
    /// that make one note wide, four long ones that each repeat on their own, left and right in turn. `chorus` false: his
    /// lead patches (the lines still; two at the note's own level, two softer and later); true: his chorus patches (four
    /// short ones, all swept slowly). TIME is the longest line (his: 461 ms), the other three keep their share of it;
    /// FEEDBACK is the first long line's, the others a little less; `tone` darkens the repeats, `wow` sweeps deeper.
    /// Each long line has half of one of the two buffers: a second at most. `far`: how loud the long ones are (STEP BACK).
    #[allow(clippy::too_many_arguments)]
    pub fn tick_eight(&mut self, x: f32, y: f32, secs: f32, fb: f32, sr: f32, chorus: bool, tone: f32, wow: f32, far: f32) -> (f32, f32) {
        let mode = 3 + chorus as u8;
        if self.was != mode { self.clear(); self.was = mode; }
        self.used = true;
        let e = &EIGHT[chorus as usize];
        let m = (x + y) * 0.5;
        let nn = self.near.len();
        self.near[self.nw] = m;
        self.cur = if self.cur <= 0.0 { secs } else { self.cur + (secs - self.cur) * (1.0 - (-1.0 / (0.15 * sr)).exp()) };
        let mut out = [0.0f32; 2];
        let deep = e.deep + wow * 0.0015;
        for i in 0..8 { self.sweep[i] = (self.sweep[i] + e.rate[i] / sr).fract(); }
        let swept = |ph: f32| if deep > 0.0 { deep * (0.5 - 0.5 * (TAU * ph).cos()) } else { 0.0 };
        for i in 0..4 {
            let (ms, side, level) = e.short[i];
            let d = ((ms / 1000.0 + swept(self.sweep[i])) * sr).min((nn - 2) as f32);
            let v = read_back(&self.near, self.nw, d) * level;
            out[0] += v * (0.5 + 0.5 * side).min(1.0);
            out[1] += v * (0.5 - 0.5 * side).min(1.0);
        }
        let half = self.l.len() / 2;
        let a = if tone >= 1.0 { 1.0 } else { 1.0 - (-TAU * 800.0 * 16f32.powf(tone) / sr).exp() };
        for i in 0..4 {
            let (share, back, level) = e.long[i];
            let d = ((self.cur * share + swept(self.sweep[4 + i])) * sr).clamp(1.0, (half - 2) as f32);
            let side = i & 1;
            let buf = if side == 0 { &mut self.l } else { &mut self.r };
            let buf = if i < 2 { &mut buf[..half] } else { &mut buf[half..2 * half] };
            let v = read_back(buf, self.w % half, d);
            self.lz[i] += a * (m + v * (fb * back).min(0.95) - self.lz[i]);
            buf[self.w % half] = self.lz[i];
            out[side] += v * level * far;
        }
        self.nw = (self.nw + 1) % nn;
        self.w = (self.w + 1) % half;
        (out[0], out[1])
    }
    /// How much of the note is in what `tick_bands` puts out (0..1).
    pub fn note(&self) -> f32 { self.bal.2 }
    /// One of the published patches (`noteline_core::delays`, DELAY MODE `mode`), the note included: up to eight delays side
    /// by side, each with its own time, feedback, tap, sweep, side and level. The time gets longer by its sine; the sound is
    /// taken out at TAP of it, the feedback at all of it. `mix` 1: the note and the delays as loud against each other as
    /// there, all in all as loud as the note was. `tone` darkens the repeats (1: not at all, as there), `wow` sweeps deeper.
    /// Each delay has a quarter of one of the two buffers: half a second. `far`: how loud the late ones are (STEP BACK). `sides`:
    /// what goes in is wide already (another patch's echoes): each delay takes it as it is at its own PAN, else the middle of it.
    #[allow(clippy::too_many_arguments)]
    pub fn tick_bands(&mut self, x: f32, y: f32, mode: u8, p: &delays::Patch, mix: f32, sr: f32, tone: f32, wow: f32, far: f32, sides: bool) -> (f32, f32) {
        if self.was != mode { self.clear(); self.was = mode; for (s, b) in self.side.iter_mut().zip(p.bands) { *s = b.sides(); } }
        self.used = true;
        if (self.bal.0, self.bal.1) != (mode, mix) { let (d, w) = p.balance(mix); self.bal = (mode, mix, d, w); }
        let m = (x + y) * 0.5;
        let part = self.l.len() / 4;
        let w = self.w % part;
        let a = if tone >= 1.0 { 1.0 } else { 1.0 - (-TAU * 800.0 * 16f32.powf(tone) / sr).exp() };
        let mut out = [0.0f32; 2];
        for (i, b) in p.bands.iter().enumerate() {
            let deep = b.depth * delays::SWEEP + wow * 0.0015;
            let mut secs = b.ms / 1000.0;
            if deep > 0.0 {
                // (a still delay sways by WOW at the pace of a middling one)
                let speed = if b.speed > 0.0 { b.speed } else { 4.0 };
                self.sweep[i] = (self.sweep[i] + speed * delays::HZ / sr).fract();
                secs += deep * (0.5 - 0.5 * (TAU * (self.sweep[i] + i as f32 * 0.37)).cos());
            }
            let d = (secs * sr).clamp(1.0, (part - 2) as f32);
            let buf = if i & 1 == 0 { &mut self.l } else { &mut self.r };
            let buf = &mut buf[(i / 2) * part..(i / 2 + 1) * part];
            let back = if b.back > 0.0 { read_back(buf, w, d) * (b.back / 10.0).min(0.95) } else { 0.0 };
            let v = read_back(buf, w, (d * b.tap / 100.0).max(1.0));
            let m = if sides { m + (x - y) * 0.05 * b.pan } else { m };
            self.bz[i] += a * (m + back - self.bz[i]);
            buf[w] = self.bz[i];
            let v = if b.ms * b.tap < NEAR * 100.0 { v } else { v * far };
            out[0] += v * self.side[i].0;
            out[1] += v * self.side[i].1;
        }
        self.w = (w + 1) % part;
        let (_, _, dry, wet) = self.bal;
        (x * dry + out[0] * wet, y * dry + out[1] * wet)
    }
}

/// The eight lines' settings: the four short (ms, side 1 left … -1 right, level), the four long (share of TIME, share of
/// FEEDBACK, level; left right left right), each line's sweep (Hz) and how far it sweeps (s). The times, levels, sides and
/// feedbacks are those of two of the patches Holdsworth made for the UD Stomp, read in its maker's patch list.
struct Eight { short: [(f32, f32, f32); 4], long: [(f32, f32, f32); 4], rate: [f32; 8], deep: f32 }
static EIGHT: [Eight; 2] = [
    Eight { short: [(29.7, 1.0, 1.0), (40.0, -1.0, 1.0), (96.0, 0.5, 0.4), (110.0, -0.5, 0.4)],
        long: [(300.0 / 461.0, 1.0, 0.5), (400.0 / 461.0, 0.89, 0.5), (355.0 / 461.0, 0.78, 0.5), (1.0, 0.67, 0.5)],
        rate: [0.31, 0.37, 0.41, 0.34, 0.29, 0.33, 0.43, 0.27], deep: 0.0 },
    Eight { short: [(23.6, 1.0, 1.0), (30.0, -1.0, 1.0), (38.1, -1.0, 1.0), (47.6, 1.0, 1.0)],
        long: [(300.0 / 450.0, 1.0, 0.65), (400.0 / 450.0, 0.78, 0.65), (341.0 / 450.0, 0.96, 0.65), (1.0, 0.76, 0.65)],
        rate: [0.35, 0.41, 0.44, 0.38, 0.33, 0.39, 0.49, 0.31], deep: 0.0011 }];

/// A stereo chorus: two delay taps 5–20 ms, swept by a slow sine (a quarter turn apart left / right).
pub struct Chorus { l: Vec<f32>, r: Vec<f32>, w: usize, ph: f32 }
impl Chorus {
    pub fn new(sr: f32) -> Chorus { let n = (sr * 0.03) as usize + 2; Chorus { l: vec![0.0; n], r: vec![0.0; n], w: 0, ph: 0.0 } }
    /// Empty again (its buffers kept).
    pub fn clear(&mut self) { self.l.fill(0.0); self.r.fill(0.0); self.w = 0; self.ph = 0.0; }
    /// Its sweep's phase (0..1), for the SOUNDS page.
    pub fn phase(&self) -> f32 { self.ph.rem_euclid(1.0) }
    /// `mix` 0..1, `rate` Hz, `depth` 0..1.
    pub fn tick(&mut self, x: f32, y: f32, mix: f32, rate: f32, depth: f32, sr: f32) -> (f32, f32) {
        let n = self.l.len();
        self.l[self.w] = x; self.r[self.w] = y;
        self.ph = (self.ph + rate / sr).fract();
        let tap = |buf: &[f32], w: usize, ph: f32| {
            let d = (0.007 + 0.006 * depth * (1.0 + (ph * TAU).sin())) * sr;
            let pos = (w as f32 - d).rem_euclid(n as f32);
            let (i, f) = (pos as usize % n, pos.fract());
            buf[i] * (1.0 - f) + buf[(i + 1) % n] * f
        };
        let (wl, wr) = (tap(&self.l, self.w, self.ph), tap(&self.r, self.w, (self.ph + 0.25).fract()));
        self.w = (self.w + 1) % n;
        (x * (1.0 - mix * 0.5) + wl * mix, y * (1.0 - mix * 0.5) + wr * mix)
    }
}

/// A stereo-linked compressor: peak follower (3 ms attack, 150 ms release), 4:1. `amount` 0..1 sets how
/// far the threshold comes down (to -30 dB) and half of the gain it takes is given back.
#[derive(Default)]
pub struct Comp { env: f32 }
impl Comp {
    /// Its gain now (dB) at `amount`, for the SOUNDS page: what `tick` multiplies by.
    pub fn gain_db(&self, amount: f32) -> f32 {
        if amount <= 0.0 { return 0.0; }
        let over = (20.0 * self.env.max(1e-6).log10() + 30.0 * amount).max(0.0);
        -over * 0.75 + 30.0 * amount * 0.75 * 0.5
    }
    /// The level it follows (linear), for the SOUNDS page.
    pub fn level(&self) -> f32 { self.env }
    /// As `tick` with its times as coefficients (`coef(attack)`, `coef(release)`) and its `slope` (1 - 1 / ratio): the
    /// master's GLUE. At 3 ms, 150 ms and 4:1 it is `tick`, sample for sample.
    pub fn tick_with(&mut self, x: f32, y: f32, amount: f32, att: f32, rel: f32, slope: f32) -> (f32, f32) {
        if amount <= 0.0 { return (x, y); }
        let peak = x.abs().max(y.abs());
        self.env += (peak - self.env) * if peak > self.env { att } else { rel };
        let thr_db = -30.0 * amount;
        let env_db = 20.0 * self.env.max(1e-6).log10();
        let over = (env_db - thr_db).max(0.0);
        let g = 10f32.powf((-over * slope + 30.0 * amount * slope * 0.5) / 20.0);
        (x * g, y * g)
    }
    /// A follower's coefficient for a time of `secs`.
    pub fn coef(secs: f32, sr: f32) -> f32 { 1.0 - (-1.0 / (secs * sr)).exp() }
    pub fn tick(&mut self, x: f32, y: f32, amount: f32, sr: f32) -> (f32, f32) {
        if amount <= 0.0 { return (x, y); }
        let peak = x.abs().max(y.abs());
        let coef = if peak > self.env { 1.0 - (-1.0 / (0.003 * sr)).exp() } else { 1.0 - (-1.0 / (0.15 * sr)).exp() };
        self.env += (peak - self.env) * coef;
        let thr_db = -30.0 * amount;
        let env_db = 20.0 * self.env.max(1e-6).log10();
        let over = (env_db - thr_db).max(0.0);
        let gain_db = -over * 0.75 + 30.0 * amount * 0.75 * 0.5;   // 4:1, then half the reduction at the threshold back
        let g = 10f32.powf(gain_db / 20.0);
        (x * g, y * g)
    }
}

/// A noise gate (AMP's GATE, on a channel after its amp): it opens at once when the level passes the threshold and,
/// once it has stayed 6 dB under it for 15 ms, closes in about 20 ms, so a high-gain part stops dead between notes.
/// `amount` 0..1: the threshold from -70 dB (just the tails) to -20 dB (only loud playing gets through).
#[derive(Default)]
pub struct Gate { env: f32, g: f32, hold: f32 }
impl Gate {
    /// How open it is now (0 shut .. 1), for the SOUNDS page.
    pub fn gain(&self) -> f32 { self.g }
    pub fn tick(&mut self, x: f32, y: f32, amount: f32, sr: f32) -> (f32, f32) {
        if amount <= 0.0 { return (x, y); }
        let peak = x.abs().max(y.abs());
        self.env = peak.max(self.env * (-1.0 / (0.01 * sr)).exp());
        let thr = 10f32.powf((-70.0 + 50.0 * amount) / 20.0);
        if self.env > thr { self.hold = 0.015; } else if self.env < thr * 0.5 { self.hold -= 1.0 / sr; }
        let target = if self.hold > 0.0 { 1.0 } else { 0.0 };
        let tau = if target > self.g { 0.0002 } else { 0.007 };
        self.g += (target - self.g) * (1.0 - (-1.0 / (tau * sr)).exp());
        (x * self.g, y * self.g)
    }
}

/// A double-tracker (OSC's DOUBLE, on a channel after its amp): the part as played on the left, a second take on the
/// right, 10–22 ms late, its delay drifting slowly (a few cents of pitch, never quite in time), as two takes are.
/// `amount` 0..1 how far the two go apart (0: as it was).
pub struct Double { buf: Vec<f32>, w: usize, ph: f32, walk: f32, aim: f32, till: f32, nz: Noise }
impl Double {
    pub fn new(sr: f32) -> Double { Double { buf: vec![0.0; (sr * 0.05) as usize + 4], w: 0, ph: 0.0, walk: 0.0, aim: 0.0, till: 0.0, nz: Noise(0x2468_ace1) } }
    pub fn clear(&mut self) { self.buf.fill(0.0); self.w = 0; self.ph = 0.0; self.walk = 0.0; self.aim = 0.0; self.till = 0.0; }
    pub fn tick(&mut self, x: f32, y: f32, amount: f32, sr: f32) -> (f32, f32) {
        if amount <= 0.0 { return (x, y); }
        let n = self.buf.len();
        let m = 0.5 * (x + y);
        self.buf[self.w] = m;
        // the second take's lag: 16 ms, a slow sway and a drift towards a new random lag every 0.4 s (smooth: the read
        // position never jitters, which would be noise)
        self.ph = (self.ph + 0.21 / sr).fract();
        self.till -= 1.0 / sr;
        if self.till <= 0.0 { self.till = 0.4; self.aim = self.nz.next() * 0.002; }
        self.walk += (self.aim - self.walk) / (0.15 * sr);
        let d = ((0.016 + 0.003 * (self.ph * TAU).sin() + self.walk) * sr).clamp(1.0, (n - 2) as f32);
        let pos = (self.w as f32 - d).rem_euclid(n as f32);
        let (i, f) = (pos as usize % n, pos.fract());
        let take = self.buf[i] * (1.0 - f) + self.buf[(i + 1) % n] * f;
        self.w = (self.w + 1) % n;
        (x + (m - x) * amount, y + (take - y) * amount)
    }
}

/// The comb filters (FILTER COMB + / COMB −): the voice fed back on itself one period of the cutoff later, so it rings
/// at the cutoff and its harmonics (+: all of them; −: the odd ones, an octave down, hollow); the resonance is how much.
/// Its buffer holds a period of 20 Hz, made with the voice (nothing allocated while playing).
#[derive(Clone, Default)]
pub struct Comb { buf: Vec<f32>, w: usize }
impl Comb {
    pub fn new(sr: f32) -> Comb { Comb { buf: vec![0.0; 2 * ((sr / 20.0) as usize + 4)], w: 0 } }
    pub fn clear(&mut self) { self.buf.fill(0.0); self.w = 0; }
    /// One stereo sample through a comb tuned to `hz`, feedback `fb` (0..1), `sign` +1 or -1.
    pub fn tick(&mut self, x: f32, y: f32, hz: f32, fb: f32, sign: f32, sr: f32) -> (f32, f32) {
        let n = self.buf.len() / 2;
        if n < 4 { return (x, y); }
        let d = (sr / hz.max(20.0)).clamp(1.0, (n - 2) as f32);
        let pos = (self.w as f32 - d).rem_euclid(n as f32);
        let (i, f) = (pos as usize % n, pos.fract());
        let j = (i + 1) % n;
        let rl = self.buf[2 * i] * (1.0 - f) + self.buf[2 * j] * f;
        let rr = self.buf[2 * i + 1] * (1.0 - f) + self.buf[2 * j + 1] * f;
        let (ol, or) = (x + sign * fb * rl, y + sign * fb * rr);
        self.buf[2 * self.w] = ol;
        self.buf[2 * self.w + 1] = or;
        self.w = (self.w + 1) % n;
        let g = 1.0 - 0.85 * fb;   // the ringing louder the more it feeds back: about level
        (ol * g, or * g)
    }
}

/// BITS (0..1): rounded to fewer bits, 16 at 0 down to 2.
pub fn bits(x: f32, b: f32) -> f32 { if b <= 0.0 { return x; } let q = 2f32.powf(15.0 - 14.0 * b); (x * q).round() / q }
/// OVERDRIVE (0..1): into a soft clipper, up to 25 times; loud parts stay about as loud, quiet ones come up.
pub fn overdrive(x: f32, o: f32) -> f32 { if o <= 0.0 { return x; } let g = 1.0 + 24.0 * o * o; sat(x * g) / (1.0 + 0.15 * (g - 1.0)) }
/// RATE (0..1): each sample held longer, down to 1 kHz (48 samples at 48 kHz) whatever the sample rate: `n` counts in 48 kHz
/// samples (`step` = 48000 / the rate, `hold_step`), keeping the fraction, `v` the sample held.
pub fn hold_rate(n: &mut f32, v: &mut (f32, f32), x: f32, y: f32, r: f32, step: f32) -> (f32, f32) {
    if r <= 0.0 { return (x, y); }
    if *n < step { *v = (x, y); }
    *n += step;
    let h = (1.0 + r * r * 47.0).ceil();
    if *n >= h { *n -= h; }
    *v
}
/// `d` samples (1 .. len - 2) back from `w` in the ring `b`, between two: the whole part as an index and the fraction apart
/// (one f32 position near w + len, hundreds of thousands, would keep only a 32nd of a sample: zipper noise once WOW moves it).
pub fn read_back(b: &[f32], w: usize, d: f32) -> f32 {
    let n = b.len();
    let (di, f) = (d.floor(), d - d.floor());
    let j = w + n - di as usize;
    b[j % n] * (1.0 - f) + b[(j + n - 1) % n] * f
}
/// What CRUSH and RATE count by: a 48 kHz sample, in samples at `sr`.
pub fn hold_step(sr: f32) -> f32 { 48000.0 / sr }

/// FOLD: the wave driven into a sine folder, `amount` 0..1 (0: left alone; 1: driven 7 times, folding over and over:
/// the West-Coast "more harmonics as it opens"). A sine, so the folds are round (fewer aliases than a triangle folder).
pub fn fold(x: f32, amount: f32) -> f32 { (x * (1.0 + 6.0 * amount) * std::f32::consts::FRAC_PI_2).sin() }

/// PD (phase distortion, as on Casio's CZ): the phase `p` (0..1) runs faster through the first part of the cycle and
/// slower through the rest, so a sine leans over into a saw-like wave; `amount` 0..1. Returns the bent phase and how
/// much faster it runs at the start (for the oscillator's anti-aliasing).
pub fn pd(p: f32, amount: f32) -> (f32, f32) {
    let d = 0.5 - 0.47 * amount;
    if p < d { (p * 0.5 / d, 0.5 / d) } else { (0.5 + (p - d) * 0.5 / (1.0 - d), 0.5 / (1.0 - d)) }
}

/// The phaser (a channel effect, 2026-11-25): six first-order all-pass stages a side, their corner swept between
/// ~150 Hz and ~4 kHz by a sine LFO (the right side a quarter cycle on: wide), the last stage fed back.
#[derive(Default)]
pub struct Phaser { z: [[f32; 6]; 2], fb: [f32; 2], ph: f32 }
impl Phaser {
    pub fn clear(&mut self) { *self = Phaser::default(); }
    /// Its sweep's phase (0..1), for the SOUNDS page.
    pub fn phase(&self) -> f32 { self.ph }
    /// `mix` 0..1, `rate` Hz, `depth` 0..1, `feedback` -1..1.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, x: f32, y: f32, mix: f32, rate: f32, depth: f32, feedback: f32, sr: f32) -> (f32, f32) {
        self.ph = (self.ph + rate / sr).fract();
        let mut out = [0.0f32; 2];
        for (s, inp) in [x, y].into_iter().enumerate() {
            let lfo = 0.5 + 0.5 * ((self.ph + 0.25 * s as f32) * TAU).sin();
            let f = 600.0 * 2f32.powf(2.7 * depth * (2.0 * lfo - 1.0));
            let t = (std::f32::consts::PI * f.min(sr * 0.45) / sr).tan();
            let a = (t - 1.0) / (t + 1.0);
            let mut v = inp + self.fb[s] * feedback * 0.9;
            for z in &mut self.z[s] {
                let o = a * v + *z;
                *z = v - a * o;
                v = o;
            }
            self.fb[s] = v;
            out[s] = inp * (1.0 - 0.5 * mix) + v * 0.5 * mix;   // at full mix half and half: the notches
        }
        (out[0], out[1])
    }
}

/// The flanger (a channel effect): a short delay (`time` s plus up to 5 ms more swept by a triangle LFO, the right side
/// half a cycle on) added to the sound and fed back (negative: the hollow "jet" one).
pub struct Flanger { l: Vec<f32>, r: Vec<f32>, w: usize, ph: f32, fb: (f32, f32) }
impl Flanger {
    pub fn new(sr: f32) -> Flanger { let n = (sr * 0.02) as usize + 4; Flanger { l: vec![0.0; n], r: vec![0.0; n], w: 0, ph: 0.0, fb: (0.0, 0.0) } }
    /// Empty again (its buffers kept).
    pub fn clear(&mut self) { self.l.fill(0.0); self.r.fill(0.0); self.w = 0; self.ph = 0.0; self.fb = (0.0, 0.0); }
    /// Its sweep's phase (0..1), for the SOUNDS page.
    pub fn phase(&self) -> f32 { self.ph }
    /// `mix` 0..1, `rate` Hz, `depth` 0..1, `feedback` -1..1, `time` s (0.0005..0.01).
    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, x: f32, y: f32, mix: f32, rate: f32, depth: f32, feedback: f32, time: f32, sr: f32) -> (f32, f32) {
        let n = self.l.len();
        let fb = feedback.clamp(-0.95, 0.95);
        self.l[self.w] = x + self.fb.0 * fb;
        self.r[self.w] = y + self.fb.1 * fb;
        self.ph = (self.ph + rate / sr).fract();
        let tri = |p: f32| if p < 0.5 { 2.0 * p } else { 2.0 - 2.0 * p };
        let tap = |buf: &[f32], w: usize, p: f32| {
            let d = ((time + 0.005 * depth * tri(p)) * sr).clamp(1.0, (n - 2) as f32);
            let pos = (w as f32 - d).rem_euclid(n as f32);
            let (i, f) = (pos as usize % n, pos.fract());
            buf[i] * (1.0 - f) + buf[(i + 1) % n] * f
        };
        let (wl, wr) = (tap(&self.l, self.w, self.ph), tap(&self.r, self.w, (self.ph + 0.5).fract()));
        self.fb = (wl, wr);
        self.w = (self.w + 1) % n;
        (x * (1.0 - 0.5 * mix) + wl * mix * 0.5, y * (1.0 - 0.5 * mix) + wr * mix * 0.5)
    }
}

/// WAH (a channel effect, 2026-11-25): a resonant filter whose cutoff follows how loud the channel plays (an envelope
/// filter, the Mu-Tron's funk on clav and bass) and / or a pedal (`pedal` 0..1 from the modulation: the mod wheel, a
/// CC column). The cutoff goes from `base` Hz up `range` octaves (down, `down`); low pass (mode 0) or band pass (1).
#[derive(Default)]
pub struct Wah { f: [Svf; 2], env: f32 }
impl Wah {
    pub fn clear(&mut self) { *self = Wah::default(); }
    /// Its follower's level now (the channel's loudness, smoothed), for the SOUNDS page.
    pub fn level(&self) -> f32 { self.env }
    /// `mix` 0..1, `sens` 0..1 (0: the pedal alone), `res` 0..0.95.
    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, x: f32, y: f32, mix: f32, sens: f32, base: f32, range: f32, res: f32, mode: u8, down: bool, pedal: f32, sr: f32) -> (f32, f32) {
        // the follower: quick up (2 ms), slower down (90 ms), as the Mu-Tron's
        let p = x.abs().max(y.abs());
        let c = if p > self.env { 1.0 - (-1.0 / (0.002 * sr)).exp() } else { 1.0 - (-1.0 / (0.09 * sr)).exp() };
        self.env += (p - self.env) * c;
        let amt = ((self.env * 6.0 * sens).min(1.0) + pedal).clamp(0.0, 1.0);
        let oct = range * if down { 1.0 - amt } else { amt };
        let fc = (base * 2f32.powf(oct)).clamp(30.0, sr * 0.45);
        let g = (std::f32::consts::PI * fc / sr).tan();
        let k = 2.0 - 2.0 * res;
        let m = if mode == 0 { 0 } else { 1 };
        // the band pass is quieter: made up so on and off sit level
        let mk = if m == 1 { 1.0 + 1.5 * res } else { 1.0 };
        let (wl, wr) = (self.f[0].run(x, g, k, m) * mk, self.f[1].run(y, g, k, m) * mk);
        (x + (wl - x) * mix, y + (wr - y) * mix)
    }
}

/// ROTARY (a channel effect): a rotating speaker. Highs from a horn that spins (pitch wobble as it comes and goes, level
/// swinging, the two mics on opposite sides), lows from a drum that spins slower; `speed` 0..1 slow (chorale) .. fast
/// (tremolo), and the rotors take their time to get there (the horn about a second, the drum several), as a real one.
pub struct Rotary { buf: Vec<f32>, w: usize, lp: f32, hph: f32, dph: f32, hs: f32, ds: f32 }
impl Rotary {
    pub fn new(sr: f32) -> Rotary { Rotary { buf: vec![0.0; (sr * 0.004) as usize + 4], w: 0, lp: 0.0, hph: 0.0, dph: 0.0, hs: 0.8, ds: 0.7 } }
    /// Empty again (its buffer kept).
    pub fn clear(&mut self) { self.buf.fill(0.0); self.w = 0; self.lp = 0.0; self.hph = 0.0; self.dph = 0.0; self.hs = 0.8; self.ds = 0.7; }
    /// The horn's and the drum's phases (0..1), for the SOUNDS page.
    pub fn phases(&self) -> (f32, f32) { (self.hph, self.dph) }
    /// `mix` 0..1, `speed` 0..1, `depth` 0..1, `width` 0..1 (how far apart the mics sound).
    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, x: f32, y: f32, mix: f32, speed: f32, depth: f32, width: f32, sr: f32) -> (f32, f32) {
        let s = speed.clamp(0.0, 1.0);
        let (ht, dt) = (0.8 + 5.9 * s, 0.7 + 5.1 * s);
        self.hs += (ht - self.hs) / (0.5 * sr);
        self.ds += (dt - self.ds) / (2.0 * sr);
        self.hph = (self.hph + self.hs / sr).fract();
        self.dph = (self.dph + self.ds / sr).fract();
        // the crossover at ~800 Hz
        let m = 0.5 * (x + y);
        self.lp += (m - self.lp) * (1.0 - (-TAU * 800.0 / sr).exp());
        let (lo, hi) = (self.lp, m - self.lp);
        let n = self.buf.len();
        self.buf[self.w] = hi;
        let tap = |buf: &[f32], w: usize, ph: f32| {
            let d = ((0.0015 + 0.0011 * depth * (ph * TAU).sin()) * sr).clamp(1.0, (n - 2) as f32);
            let pos = (w as f32 - d).rem_euclid(n as f32);
            let (i, f) = (pos as usize % n, pos.fract());
            buf[i] * (1.0 - f) + buf[(i + 1) % n] * f
        };
        let (hp, dp) = (self.hph * TAU, self.dph * TAU);
        let side = 0.5 * width;
        let hl = tap(&self.buf, self.w, self.hph) * (1.0 + 0.45 * depth * hp.cos());
        let hr = tap(&self.buf, self.w, (self.hph + side).fract()) * (1.0 + 0.45 * depth * (hp + side * TAU).cos());
        let dl = lo * (1.0 + 0.25 * depth * dp.cos());
        let dr = lo * (1.0 + 0.25 * depth * (dp + side * TAU).cos());
        self.w = (self.w + 1) % n;
        (x + (hl + dl - x) * mix, y + (hr + dr - y) * mix)
    }
}

#[cfg(test)]
mod read_back_tests {
    use super::read_back;

    #[test]
    fn a_read_between_samples_is_exact_far_into_a_long_line() {
        // a line of 400 000 (8 s at 48 kHz), written up to near its end: a ramp, so between two samples is a known value
        let n = 400_000;
        let b: Vec<f32> = (0..n).map(|i| (i % 1000) as f32 / 1000.0).collect();
        let w = n - 10;
        for k in 0..100 {
            let d = 2.0 + 0.0137 * k as f32;
            let want = ((w as f64 - d as f64).rem_euclid(1000.0) / 1000.0) as f32;
            assert!((read_back(&b, w, d) - want).abs() < 1e-6, "{d}: {} vs {want}", read_back(&b, w, d));
        }
    }
}

/// FILTER 2: a high pass at BASE and a low pass WIDTH octaves above it, each side; their `tan`s worked out again only when
/// BASE, WIDTH or the rate changes (they were per voice-sample).
#[derive(Clone, Copy)]
pub struct BaseWidth { f: [Svf; 4], at: (f32, f32, f32), g: (f32, f32) }
impl Default for BaseWidth {
    fn default() -> Self { BaseWidth { f: [Svf::default(); 4], at: (f32::NAN, 0.0, 0.0), g: (0.0, 0.0) } }
}
impl BaseWidth {
    pub fn run(&mut self, (l, r): (f32, f32), base: f32, width: f32, sr: f32) -> (f32, f32) {
        if self.at != (base, width, sr) {
            let hp = base.clamp(20.0, sr * 0.45);
            let lp = (base * 2f32.powf(width)).clamp(20.0, sr * 0.45);
            self.g = ((std::f32::consts::PI * hp / sr).tan(), (std::f32::consts::PI * lp / sr).tan());
            self.at = (base, width, sr);
        }
        let (gh, gl) = self.g;
        const BK: f32 = std::f32::consts::SQRT_2;
        let f = &mut self.f;
        let (hl, hr) = (f[0].run(l, gh, BK, 2), f[2].run(r, gh, BK, 2));
        (f[1].run(hl, gl, BK, 0), f[3].run(hr, gl, BK, 0))
    }
}

#[cfg(test)]
mod band_tests {
    use super::*;
    const SR: f32 = 48000.0;
    /// What comes out of patch `mode` for one click, `secs` long, all of the patch (MIX 100 %), nothing darkened.
    fn click(mode: usize, secs: f32) -> (Vec<f32>, Vec<f32>) {
        let mut d = Delay::new(SR);
        let p = delays::patch(mode).unwrap();
        (0..(secs * SR) as usize).map(|i| { let x = if i == 0 { 1.0 } else { 0.0 }; d.tick_bands(x, x, mode as u8, p, 1.0, SR, 1.0, 0.0, 1.0, false) }).unzip()
    }
    /// What there is within `ms` of `at` (ms): a click between two samples is in both.
    fn around(x: &[f32], at: f32, ms: f32) -> f32 {
        let i = |t: f32| ((t / 1000.0 * SR).max(0.0) as usize).min(x.len());
        x[i(at - ms)..i(at + ms) + 1].iter().sum()
    }
    /// Every patch: each delay's first repeat at TAP of its time, the next ones its whole time apart, FEEDBACK as loud
    /// each, on its side, at its level against the note.
    #[test]
    fn every_patch_repeats_when_and_as_loud_as_published() {
        for (k, p) in delays::PATCHES.iter().enumerate() {
            let (l, r) = click(delays::PLAIN + k, 1.6);
            let (dry, wet) = p.balance(1.0);
            assert!((l[0] - dry).abs() < 1e-6 && (dry * p.effect - wet * p.direct).abs() < 1e-4, "{}: the note against the delays", p.name);
            // what should be there, all delays together (some fall on the same moment)
            let still = |b: &delays::Band| b.depth == 0.0;
            let sway = |b: &delays::Band| b.depth * delays::SWEEP * 1000.0;
            let due: Vec<(f32, f32, f32, f32)> = p.bands.iter().flat_map(|b| (0..12).map(move |n| {
                let g = b.sides();
                let a = (b.back / 10.0).powi(n) * wet;
                (b.ms * (b.tap / 100.0 + n as f32), g.0 * a, g.1 * a, if still(b) { 0.03 } else { sway(b) * (b.tap / 100.0 + n as f32) })
            })).collect();
            let mut seen = 0;
            for (at, gl, gr, reach) in &due {
                if *at > 1500.0 || gl.hypot(*gr) == 0.0 { continue; }
                // alone in its moment: those of the others close to it left out
                if due.iter().filter(|o| (o.0 - at).abs() < reach + o.3 + 0.2 && o.1.hypot(o.2) > 0.0).count() > 1 { continue; }
                let mid = at + reach / 2.0 * f32::from(*reach > 0.1);
                let w = reach / 2.0 + 0.1;
                let (a, b) = (around(&l, mid, w), around(&r, mid, w));
                assert!((a - gl).abs() < 0.02 && (b - gr).abs() < 0.02, "{} at {at} ms: {a:.3} {b:.3}, published {gl:.3} {gr:.3}", p.name);
                seen += 1;
            }
            assert!(seen >= p.bands.len().min(4), "{}: {seen} looked at", p.name);
        }
    }
    /// Read off Yamaha's list by eye, not through the table: lead 1, chorus 10 (TAP), two mics (one turned over).
    #[test]
    fn a_few_checked_by_hand() {
        let find = |n: &str| delays::PLAIN + delays::PATCHES.iter().position(|p| p.name == n).unwrap();
        let (l, r) = click(find("lead 1"), 1.0);
        for (x, y, at) in [(&l, &r, 29.7), (&r, &l, 40.0), (&l, &r, 300.0), (&r, &l, 400.0), (&l, &r, 355.0), (&r, &l, 461.0)] {
            assert!(around(x, at, 0.1) > 0.1 && around(y, at, 0.1).abs() < 1e-4, "{at} ms");
        }
        assert!((around(&l, 300.0, 0.1) / around(&l, 29.7, 0.1) - 0.5).abs() < 0.01, "LEVEL 5 against 10");
        assert!((around(&l, 600.0, 0.1) / around(&l, 300.0, 0.1) - 0.45).abs() < 0.01, "FEEDBACK 4.5");
        let (l, _) = click(find("chorus 10"), 0.1);
        assert!(around(&l, 19.4 * 0.254 + 0.3, 0.5) > 0.1 && around(&l, 19.4, 1.3).abs() < 1e-4, "TAP 25.4: taken out early, once");
        let (l, r) = click(find("two mics"), 0.1);
        assert!(around(&l, 5.25, 0.1) > 0.1 && around(&r, 5.48, 0.1) < -0.1);
        assert!(click(find("swell 2"), 0.01).0[0] == 0.0, "no note of its own");
    }
}
#[cfg(test)]
mod adsr_tests {
    use super::Adsr;
    #[test]
    fn a_release_remembers_where_it_started() {
        // let go during the attack, at about half way: the release falls from there, not from the sustain
        let mut e = Adsr::default();
        e.trigger();
        for _ in 0..240 { e.tick(0.01, 0.2, 0.3, 0.3, 48000.0); }
        e.release();
        assert!((e.released_from() - 0.5).abs() < 0.01, "{}", e.released_from());
        assert_eq!(e.now().1, 3);
        // a second release (already releasing) keeps it
        e.tick(0.01, 0.2, 0.3, 0.3, 48000.0);
        e.release();
        assert!((e.released_from() - 0.5).abs() < 0.01);
    }
}

#[cfg(test)]
mod eight_tests {
    use super::*;
    /// A click through the eight lines (TIME 461 ms): each line's answer at its time and side, the long ones coming round again
    /// quieter, none through another (nothing at the sum of two different lines' times).
    #[test]
    fn eight_lines_answer_side_by_side_and_repeat_only_themselves() {
        let sr = 48000.0;
        let mut d = Delay::new(sr);
        let out: Vec<(f32, f32)> = (0..sr as usize * 2).map(|i| { let x = if i == 0 { 1.0 } else { 0.0 }; d.tick_eight(x, x, 0.461, 0.45, sr, false, 1.0, 0.0, 1.0) }).collect();
        let at = |ms: f32| { let k = (ms * sr / 1000.0) as usize; out[k - 60..k + 60].iter().fold((0.0f32, 0.0f32), |m, v| (m.0.max(v.0.abs()), m.1.max(v.1.abs()))) };
        for (ms, left) in [(29.7, true), (40.0, false), (300.0, true), (400.0, false), (355.0, true), (461.0, false)] {
            let (l, r) = at(ms);
            let (near, far) = if left { (l, r) } else { (r, l) };
            assert!(near > 0.1 && far < near * 0.1, "{ms} ms: {l} {r}");
        }
        // round again, by its feedback
        for (ms, back) in [(300.0, 0.45), (461.0, 0.45 * 0.67)] {
            let (a, b) = (at(ms), at(ms * 2.0));
            let k = b.0.max(b.1) / a.0.max(a.1);
            assert!((k - back).abs() < 0.12, "{ms} ms repeats at {k}");
        }
        for ms in [700.0, 655.0, 755.0, 861.0] { let (l, r) = at(ms); assert!(l.max(r) < 0.01, "{ms} ms: no line feeds another ({l} {r})"); }
    }
}
