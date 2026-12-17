//! Oscillators, filters, envelopes and the per-channel amp and delay.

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
pub struct Adsr { stage: Stage, level: f32, from: f32 }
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
pub struct Amp { hp: [Biquad; 2], scoop: [Biquad; 2], pres: [Biquad; 2], lp1: [Biquad; 2], lp2: [Biquad; 2], dc: [(f32, f32); 2], prev: [f32; 2], drive: f32 }

impl Amp {
    pub(crate) fn new(sr: f32, t: &super::Tone) -> Amp {
        Amp {
            hp: [Biquad::highpass(t.pre_hp, 0.7, sr); 2],
            scoop: [Biquad::peak(t.scoop.hz, 0.8, t.scoop.db, sr); 2],
            pres: [Biquad::peak(t.presence.hz, 1.0, t.presence.db, sr); 2],
            lp1: [Biquad::lowpass(t.cab_lp, 0.7, sr); 2],
            lp2: [Biquad::lowpass(t.cab_lp * 1.4, 0.6, sr); 2],
            dc: [(0.0, 0.0); 2], prev: [0.0; 2], drive: t.drive,
        }
    }
    /// New settings, the filters keeping their state.
    pub(crate) fn retune(&mut self, sr: f32, t: &super::Tone) {
        let n = Amp::new(sr, t);
        for i in 0..2 { self.hp[i].take(&n.hp[i]); self.scoop[i].take(&n.scoop[i]); self.pres[i].take(&n.pres[i]); self.lp1[i].take(&n.lp1[i]); self.lp2[i].take(&n.lp2[i]); }
        self.drive = n.drive;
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
            let d = v - px + 0.995 * py;                            // DC blocker
            self.dc[i] = (v, d);
            *o = self.lp2[i].run(self.lp1[i].run(self.pres[i].run(self.scoop[i].run(d))));
        }
        (out[0], out[1])
    }
}

/// A stereo delay, up to 2 s: ping-pong (`mode` 0: in on the left, each repeat bouncing across), stereo (1: each
/// side repeats on its own side) or mono (2: both sides summed, the repeats in the middle).
pub struct Delay { l: Vec<f32>, r: Vec<f32>, w: usize, z: (f32, f32), ph: (f32, f32), hp: [f32; 4], cur: f32 }
impl Delay {
    pub fn new(sr: f32) -> Delay { let n = (sr * 2.0) as usize + 1; Delay { l: vec![0.0; n], r: vec![0.0; n], w: 0, z: (0.0, 0.0), ph: (0.0, 0.0), hp: [0.0; 4], cur: 0.0 } }
    /// Empty again (its buffers kept).
    pub fn clear(&mut self) { self.l.fill(0.0); self.r.fill(0.0); self.w = 0; self.z = (0.0, 0.0); self.hp = [0.0; 4]; self.cur = 0.0; }
    pub fn tick(&mut self, x: f32, y: f32, secs: f32, fb: f32, sr: f32, mode: u8) -> (f32, f32) {
        let fb = fb.min(0.95);   // FEEDBACK goes to 105 % for the BBD's DRIVE; the clean delay stops short of running away
        let n = self.l.len();
        let d = ((secs * sr) as usize).clamp(1, n - 1);
        let ri = (self.w + n - d) % n;
        let (ol, or) = (self.l[ri], self.r[ri]);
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
        let crate::Bbd { tone, spread, wow, drive } = bbd;
        let n = self.l.len();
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
}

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
