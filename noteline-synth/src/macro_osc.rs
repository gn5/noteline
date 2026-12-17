//! The macro sound's oscillator: one model (`params::MODELS`) and two macros, TIMBRE and COLOR (0..1),
//! each moving the sound a long way, so a few steps on the SOUNDS page (or a CC column) change it
//! audibly. Textbook methods, written from scratch:
//!
//! - fold: a sine through a sine wavefolder. TIMBRE = how hard it is folded (soft → snarling),
//!   COLOR = its symmetry (hollow, odd harmonics, at 50 %; buzzier either side).
//! - phase: Casio-style phase distortion. TIMBRE bends a sine towards a saw, COLOR fades in the
//!   "resonant" shape (a sine at a higher ratio, restarted each cycle under a falling ramp), whose
//!   peak TIMBRE then sweeps up: a filter sweep without a filter.
//! - fm: two-operator FM. TIMBRE = the index (pure → metallic), COLOR picks the ratio (`RATIOS`).
//! - pluck: a plucked string (Karplus–Strong). TIMBRE = brightness, COLOR = where it is plucked (near
//!   the bridge: thin; the middle: hollow).
//! - sync: hard sync. TIMBRE = the hidden oscillator's ratio (the tearing sweep), COLOR = saw → square.
//! - swarm: seven detuned saws across the stereo field. TIMBRE = the detune, COLOR = an octave above
//!   fading in.

use crate::dsp::{sat, saw, TAU};

pub const FOLD: u8 = 0;
pub const PHASE: u8 = 1;
pub const FM: u8 = 2;
pub const PLUCK: u8 = 3;
pub const SYNC: u8 = 4;
pub const SWARM: u8 = 5;

/// The FM model's ratios, which COLOR steps through.
const RATIOS: [f32; 9] = [0.5, 1.0, 1.5, 2.0, 3.0, 3.5, 4.0, 5.0, 7.0];
/// The lowest note the string holds (its delay line's length): 20 Hz.
const STRING_HZ: f32 = 20.0;

/// One voice's oscillator state.
#[derive(Clone, Default)]
pub struct MacroState {
    /// the main phase, a second one (FM modulator, sync's hidden oscillator), the swarm's seven
    ph: f32, ph2: f32, sw: [f32; 7],
    /// the string: its delay line (empty unless the channel plays the macro sound), where it writes, the
    /// loop filter's last input
    ks: Vec<f32>, w: usize, last: f32,
}

/// Noise that is the same for the same number (so a pluck can read its noise twice for the comb).
fn hnoise(i: u32) -> f32 {
    let mut x = i.wrapping_mul(0x9E37_79B9) ^ 0x85EB_CA6B;
    x ^= x >> 15; x = x.wrapping_mul(0x2C1B_3C6D); x ^= x >> 12; x = x.wrapping_mul(0x297A_2D39); x ^= x >> 15;
    (x as f32 / u32::MAX as f32) * 2.0 - 1.0
}

impl MacroState {
    /// A voice of a macro channel (it gets the string's delay line).
    pub fn new(sr: f32) -> MacroState { MacroState { ks: vec![0.0; (sr / STRING_HZ) as usize + 4], ..Default::default() } }
    /// Silent and from the top, the string's delay line kept.
    pub fn reset(&mut self) {
        let mut ks = std::mem::take(&mut self.ks);
        ks.fill(0.0);
        *self = MacroState { ks, ..Default::default() };
    }

    /// A note starts: the oscillators from the top (unless still sounding), and the string plucked.
    #[allow(clippy::too_many_arguments)]
    pub fn strike(&mut self, model: u8, fresh: bool, hz: f32, sr: f32, timbre: f32, color: f32, seed: u32) {
        if fresh { self.ph = 0.0; self.ph2 = 0.0; for (k, p) in self.sw.iter_mut().enumerate() { *p = k as f32 * 0.137 % 1.0; } }
        if model != PLUCK || self.ks.len() < 8 { return; }
        // a burst of noise as long as one period, written just behind where the string reads next;
        // minus itself a little later (the pluck position, a comb), and softened (darker when TIMBRE is low)
        let n = self.ks.len();
        let d = (sr / hz).clamp(2.0, (n - 4) as f32);
        let len = d.ceil() as usize;
        let pos = (((0.03 + 0.47 * color) * d) as usize).max(1);
        let a = 0.1 + 0.9 * timbre * timbre;
        let mut lp = 0.0f32;
        for i in 0..len {
            let e = hnoise(seed.wrapping_add(i as u32)) - if i >= pos { hnoise(seed.wrapping_add((i - pos) as u32)) } else { 0.0 };
            lp += (e - lp) * a;
            let k = (self.w + n - len + i) % n;
            self.ks[k] = sat(lp) * 0.65;               // the comb can double a peak: kept round
        }
        self.last = 0.0;
    }

    /// One stereo sample of model `model` at `hz`, with the macros as they are now.
    pub fn tick(&mut self, model: u8, hz: f32, sr: f32, timbre: f32, color: f32) -> (f32, f32) {
        let dt = (hz / sr).min(0.45);
        let step = |p: &mut f32, dt: f32| { let old = *p; *p = (*p + dt).fract(); old };
        match model {
            FOLD => {
                let p = step(&mut self.ph, dt);
                let x = ((p * TAU).sin() + (color - 0.5) * 0.9) * (1.0 + timbre * timbre * 11.0);
                let s = (x * std::f32::consts::FRAC_PI_2).sin() * 0.8;
                (s, s)
            }
            PHASE => {
                let p = step(&mut self.ph, dt);
                let d = 0.5 - 0.47 * timbre;                       // the knee: 0.5 a sine, near 0 a saw
                let wp = if p < d { 0.5 * p / d } else { 0.5 + 0.5 * (p - d) / (1.0 - d) };
                let pd = -(wp * TAU).cos();
                let res = (1.0 - p) * (p * TAU * (1.0 + timbre * 14.0)).sin() * 1.4;   // zero at both ends: no click
                let s = (pd * (1.0 - color) + res * color) * 1.0;
                (s, s)
            }
            FM => {
                let ratio = RATIOS[((color * (RATIOS.len() - 1) as f32).round() as usize).min(RATIOS.len() - 1)];
                let m = step(&mut self.ph2, (dt * ratio).min(0.45));
                let p = step(&mut self.ph, dt);
                let s = (p * TAU + timbre * timbre * 7.0 * (m * TAU).sin()).sin() * 0.75;
                (s, s)
            }
            PLUCK => {
                let n = self.ks.len();
                if n < 8 { return (0.0, 0.0); }
                // the loop: a two-point filter (brighter with TIMBRE) delays by 1 - b samples, so the line
                // reads that much less than a period behind
                let b = 0.5 + 0.48 * timbre;
                let back = ((sr / hz) - (1.0 - b)).clamp(1.0, (n - 3) as f32);
                let pos = self.w as f32 + n as f32 - back;
                let (i, f) = (pos as usize % n, pos.fract());
                let cur = self.ks[i] * (1.0 - f) + self.ks[(i + 1) % n] * f;
                let out = b * cur + (1.0 - b) * self.last;
                self.last = cur;
                self.ks[self.w] = out * 0.9985;
                self.w = (self.w + 1) % n;
                let s = out * 2.8;
                (s, s)
            }
            SYNC => {
                let ratio = 1.0 + timbre * 7.0;
                let before = self.ph;
                step(&mut self.ph, dt);
                self.ph2 = if self.ph < before { self.ph * ratio % 1.0 } else { (self.ph2 + dt * ratio).fract() };   // the master went round: restart
                let q = self.ph2;
                let s = ((2.0 * q - 1.0) * (1.0 - color) + if q < 0.5 { color } else { -color }) * 1.1;
                (s, s)
            }
            SWARM => {
                // swarm: offsets spread evenly, alternate sides; the octave above from the same phase
                let (mut l, mut r) = (0.0f32, 0.0f32);
                for (k, p) in self.sw.iter_mut().enumerate() {
                    let off = (k as f32 - 3.0) / 3.0;
                    let d = (dt * 2f32.powf(off * timbre * 45.0 / 1200.0)).min(0.22);
                    let q = *p;
                    *p = (q + d).fract();
                    let s = saw(q, d) * (1.0 - 0.5 * color) + saw((2.0 * q).fract(), 2.0 * d) * 0.7 * color;
                    let side = off * 0.8;
                    l += s * (1.0 - side) * 0.5; r += s * (1.0 + side) * 0.5;
                }
                (l * 0.55, r * 0.55)
            }
            _ => (0.0, 0.0),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The string plays its note: the period read off the zero crossings is within a few cents.
    #[test]
    fn the_string_is_in_tune() {
        let sr = 48000.0;
        for hz in [110.0f32, 440.0, 1000.0] {
            let mut m = MacroState::new(sr);
            m.strike(PLUCK, true, hz, sr, 0.3, 0.5, 7);
            let x: Vec<f32> = (0..24000).map(|_| m.tick(PLUCK, hz, sr, 0.3, 0.5).0).collect();
            // autocorrelation peak near the period, past the first quarter second
            let tail = &x[12000..];
            let best = (((sr / hz) * 0.8) as usize..((sr / hz) * 1.25) as usize)
                .max_by(|a, b| {
                    let c = |lag: usize| tail[..8000].iter().zip(&tail[lag..]).map(|(u, v)| u * v).sum::<f32>();
                    c(*a).partial_cmp(&c(*b)).unwrap()
                }).unwrap();
            let cents = 1200.0 * ((sr / best as f32) / hz).log2();
            assert!(cents.abs() < 1200.0 * (1.0 + 1.0 / (sr / hz)).log2() + 3.0, "{hz} Hz: {cents} cents off");
        }
    }

    #[test]
    fn every_model_stays_finite_and_sounds_across_the_macros() {
        let sr = 44100.0;
        for model in FOLD..=SWARM {
            for (t, c) in [(0.0, 0.0), (0.5, 0.5), (1.0, 1.0), (1.0, 0.0), (0.0, 1.0)] {
                let mut m = MacroState::new(sr);
                m.strike(model, true, 220.0, sr, t, c, 1);
                let x: Vec<f32> = (0..4410).map(|_| { let (a, b) = m.tick(model, 220.0, sr, t, c); if a.abs() > b.abs() { a } else { b } }).collect();
                assert!(x.iter().all(|v| v.is_finite() && v.abs() < 2.0), "model {model} at {t} {c}: {}", x.iter().fold(0.0f32, |m, v| m.max(v.abs())));
                assert!(x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32 > 1e-4, "model {model} at {t} {c} is silent");
            }
        }
    }
}
