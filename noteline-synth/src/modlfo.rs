//! Modulation as on Elektron's Digitakt II (2026-11-25): three LFOs and three envelopes a voice, each sent to one of the voice's settings
//! (DEST) with a SHAPE, a MODE (how it starts with a note), a SPEED (a note value of the song's tempo or Hz), a DEPTH
//! (either way) and a FADE (in or out from the note's start); velocity and aftertouch sent to a setting too. What can
//! be sent to is what moves while a note plays (`DESTS`); BITS, RATE and OVERDRIVE before the filter are the voice's
//! own, after it the channel's (the newest voice's modulation drives them).

/// Where an LFO, the velocity or the aftertouch goes (append only: songs keep the place).
pub const DESTS: [&str; 34] = [
    "off", "pitch", "fine pitch", "pulse width", "detune", "osc 3", "noise", "ring", "sync", "fm", "cutoff",
    "resonance", "base", "width", "level", "pan", "bits", "rate", "overdrive", "lfo 1 depth", "lfo 2 depth", "lfo 3 depth",
    // 2026-11-25: the level envelope's times (× 16 or ÷ 16 at full depth), FM 2 and FM's feedback, TIMBRE
    "attack", "decay", "release", "fm 2", "feedback", "fold", "pd", "sub",
    // the channel's WAH (its pedal: 0..1 up the range) and ROTARY speed (the newest note's modulation drives them)
    "wah", "rotary",
    // FORMANT's vowel (±1: two vowels on) and BREATH's level
    "vowel", "breath",
];
pub const N_DEST: usize = DESTS.len();
pub const PITCH: usize = 1;
pub const FINE: usize = 2;
pub const PW: usize = 3;
pub const DETUNE: usize = 4;
pub const OSC3: usize = 5;
pub const NOISE: usize = 6;
pub const RING: usize = 7;
pub const SYNC: usize = 8;
pub const FM: usize = 9;
pub const CUTOFF: usize = 10;
pub const RESO: usize = 11;
pub const BASE: usize = 12;
pub const WIDTH: usize = 13;
pub const LEVEL: usize = 14;
pub const PAN: usize = 15;
pub const BITS: usize = 16;
pub const RATE: usize = 17;
pub const DRIVE: usize = 18;
/// "lfo 1 depth": LFO k's depth is `LFO_DEPTH + k` (an LFO can move the depth of one numbered below it; the
/// velocity and the aftertouch any of them).
pub const LFO_DEPTH: usize = 19;
/// The level envelope's ATTACK, DECAY, RELEASE (× 2^(4 · the modulation): 16 times longer or shorter at full depth).
pub const ATTACK: usize = 22;
pub const DECAY: usize = 23;
pub const RELEASE: usize = 24;
pub const FM2: usize = 25;
pub const FEEDBACK: usize = 26;
pub const FOLD: usize = 27;
pub const PD: usize = 28;
pub const SUB: usize = 29;
pub const WAH: usize = 30;
pub const ROTARY: usize = 31;
pub const VOWEL: usize = 32;
pub const BREATH: usize = 33;
/// Whether LFO `k` (0-2) may go to `d`: not to its own depth or a later LFO's.
pub fn lfo_may(k: usize, d: usize) -> bool { !(LFO_DEPTH + k..LFO_DEPTH + 3).contains(&d) }

/// The LFO's SHAPE: sine, triangle, square and saw (falling) swing both ways; ramp (rising) and exp (an exponential
/// fall) go from 0 one way, so with MODE one they are an extra envelope; random holds a new value each cycle.
pub const SHAPES: [&str; 7] = ["sine", "triangle", "square", "saw", "ramp", "exp", "random"];
/// MODE: free runs on its own, never restarted (all the notes share it); trig starts each note's at the top; hold
/// runs free but each note keeps the value it had when the note started; one starts with the note and stops after a
/// cycle; half the same after half a cycle.
pub const MODES: [&str; 5] = ["free", "trig", "hold", "one", "half"];
pub const FREE: u8 = 0;
pub const HOLD: u8 = 2;
pub const ONE: u8 = 3;
pub const HALF: u8 = 4;

/// SPEED: a cycle of a note value of the song's tempo (beats a cycle), slow to fast, then a rate in Hz.
pub const SPEEDS: [&str; 27] = [
    "4 bars", "2 bars", "1/1", "1/2", "dot 1/4", "1/4", "dot 1/8", "1/4 t", "1/8", "1/8 t", "1/16", "1/16 t", "1/32",
    "0.1 Hz", "0.2 Hz", "0.5 Hz", "1 Hz", "2 Hz", "3 Hz", "4 Hz", "5 Hz", "6 Hz", "8 Hz", "10 Hz", "15 Hz", "20 Hz", "30 Hz",
];
/// Each SPEED: (beats a cycle, 0 when in Hz; Hz).
const SPEED_VALS: [(f32, f32); 27] = [
    (16.0, 0.0), (8.0, 0.0), (4.0, 0.0), (2.0, 0.0), (1.5, 0.0), (1.0, 0.0), (0.75, 0.0), (2.0 / 3.0, 0.0), (0.5, 0.0),
    (1.0 / 3.0, 0.0), (0.25, 0.0), (1.0 / 6.0, 0.0), (0.125, 0.0),
    (0.0, 0.1), (0.0, 0.2), (0.0, 0.5), (0.0, 1.0), (0.0, 2.0), (0.0, 3.0), (0.0, 4.0), (0.0, 5.0), (0.0, 6.0), (0.0, 8.0),
    (0.0, 10.0), (0.0, 15.0), (0.0, 20.0), (0.0, 30.0),
];
/// A setting's ROUTE (BITS, RATE, OVERDRIVE): post (after the filter, on the channel) or pre (before it, on each voice).
pub const ROUTES: [&str; 2] = ["post", "pre"];

/// One LFO's settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lfo {
    pub dest: u8, pub shape: u8, pub mode: u8, pub speed: u8,
    /// -1..1 (at 1 the destination's whole swing, `apply`)
    pub depth: f32,
    /// seconds, from the note's start: < 0 fades in over that long, > 0 fades out; 0 none
    pub fade: f32,
}
pub const LFO_OFF: Lfo = Lfo { dest: 0, shape: 0, mode: 1, speed: 8, depth: 0.0, fade: 0.0 };

impl Lfo {
    /// Cycles a second at this tempo (a beat lasting `beat` s).
    pub fn hz(&self, beat: f32) -> f32 {
        let (b, hz) = SPEED_VALS[(self.speed as usize).min(SPEED_VALS.len() - 1)];
        if b > 0.0 { 1.0 / (beat * b) } else { hz }
    }
    /// How much of it is let through `t` s after the note started (FADE).
    pub fn fade_gain(&self, t: f32) -> f32 {
        if self.fade < 0.0 { (t / -self.fade).min(1.0) } else if self.fade > 0.0 { (1.0 - t / self.fade).max(0.0) } else { 1.0 }
    }
}

/// FADE's setting (-100..100) as seconds: 4 s at 100, a quarter of that at 50.
pub fn fade_secs(v: f32) -> f32 { v.signum() * 4.0 * (v / 100.0).powi(2) }

/// The shape's value at phase `p` (0..1; 1 = the end of a cycle), `rnd` the cycle's random value (-1..1).
pub fn shape(s: u8, p: f32, rnd: f32) -> f32 {
    match s {
        1 => if p < 0.25 { 4.0 * p } else if p < 0.75 { 2.0 - 4.0 * p } else { 4.0 * p - 4.0 },
        2 => if p < 0.5 { 1.0 } else { -1.0 },
        3 => 1.0 - 2.0 * p,
        4 => p,
        5 => { const E: f32 = 0.018_315_64; ((-4.0 * p).exp() - E) / (1.0 - E) }
        6 => rnd,
        _ => (p * std::f32::consts::TAU).sin(),
    }
}

/// One step of a phase at `inc` a sample in `mode`; true when a new cycle starts (a new random value).
pub fn advance(p: &mut f64, inc: f32, mode: u8) -> bool {
    let inc = inc as f64;
    match mode {
        ONE => { *p = (*p + inc).min(1.0); false }
        HALF => { *p = (*p + inc).min(0.5); false }
        _ => { *p += inc; if *p >= 1.0 { *p = p.fract(); true } else { false } }
    }
}

/// One of the three modulation envelopes (ENV 1-3): an ADSR (`dsp::Adsr`, struck and let go with the note) sent to a
/// DEST of `DESTS`, DEPTH either way (the envelope itself goes 0..1). LOOP: while the note is held, reaching its sustain
/// starts the attack again (an envelope that cycles: a one-way LFO with its own shape).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Env { pub dest: u8, pub a: f32, pub d: f32, pub s: f32, pub r: f32, pub depth: f32, pub lp: bool }
pub const ENV_OFF: Env = Env { dest: 0, a: 0.002, d: 0.3, s: 0.0, r: 0.2, depth: 0.0, lp: false };

/// The voice's modulation now: by destination, -1..1-ish (sums of several sources go past).
pub type Mods = [f32; N_DEST];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shapes_and_modes() {
        for s in 0..SHAPES.len() as u8 {
            for i in 0..=100 { let v = shape(s, i as f32 / 100.0, 0.3); assert!((-1.0..=1.0).contains(&v), "{s} {i} {v}"); }
        }
        assert_eq!((shape(4, 0.0, 0.0), shape(4, 1.0, 0.0)), (0.0, 1.0));   // ramp: 0 → 1
        assert!((shape(5, 0.0, 0.0) - 1.0).abs() < 1e-6 && shape(5, 1.0, 0.0).abs() < 1e-6);   // exp: 1 → 0
        let mut p = 0.9;
        assert!(advance(&mut p, 0.2, 1) && (p - 0.1).abs() < 1e-6);
        let mut p = 0.9;
        assert!(!advance(&mut p, 0.2, ONE) && p == 1.0);
        let mut p = 0.4;
        assert!(!advance(&mut p, 0.2, HALF) && p == 0.5);
        assert_eq!(SPEEDS.len(), SPEED_VALS.len());
        let l = Lfo { speed: 5, ..LFO_OFF };
        assert!((l.hz(0.5) - 2.0).abs() < 1e-6);   // a quarter note at 120 bpm: 2 Hz
        let f = Lfo { fade: fade_secs(-50.0), ..LFO_OFF };
        assert!((f.fade_gain(0.5) - 0.5).abs() < 1e-6 && f.fade_gain(2.0) == 1.0);
        let f = Lfo { fade: fade_secs(50.0), ..LFO_OFF };
        assert!(f.fade_gain(0.0) == 1.0 && f.fade_gain(1.0) == 0.0);
    }
    #[test]
    fn the_sounds_page_draws_the_shapes_the_engine_plays() {
        // noteline_core's copy for the drawing (the core knows no engine); random (6) has no shape of its own
        for s in 0..6u8 { for i in 0..=200 { let p = i as f32 / 200.0; assert!((noteline_core::sound::lfo_shape(s, p) - shape(s, p, 0.0)).abs() < 1e-6, "{s} {p}"); } }
    }
}
