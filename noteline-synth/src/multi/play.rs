//! A voice playing a multisample: the zone and layer its note and velocity pick, the next of the layer's samples (round
//! robin, the Tonverk's five ways), read at the note's pitch (bends, glide, vibrato included) with 4-point Hermite
//! interpolation. Its part of the sample (START .. END) and its loop (the file's points moved / resized by MOVE and
//! LENGTH, crossfaded over XFADE, equal power) are worked out once at the strike, on zero crossings where SNAP is on;
//! the voice fades in over a moment where it starts inside the sound (START, reverse) and out before it stops (END, the
//! file's end), so nothing clicks. Allocates nothing: it reads the channel's `Multi`.

use super::{LoopMode, Multi, Slot};
pub use noteline_core::multis::{part, Part, PartSet, LOOP_FILE, LOOP_HOLD, LOOP_OFF, LOOP_ON};

/// The SAMPLE / LOOP / PLAY groups' settings (the "multi" sound).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmpSet {
    /// the sound plays samples (only the multi sound)
    pub on: bool,
    /// semitones up or down (TUNE + FINE)
    pub tune: f32,
    /// the part of each sample that plays, 0..1 of its length (START < END)
    pub start: f32, pub end: f32,
    /// LOOP: as the file says (`LOOP_FILE`), never, as the file says and on past the release (`LOOP_HOLD`), or always
    /// (`LOOP_ON`: a sample the file doesn't loop loops its second half)
    pub looping: u8,
    /// the loop moved by `mov` of its length (-0.5..0.5), its length × `len` (from its start), its crossfade × `xfade`
    /// (of the file's; a loop the file gives none: of 5 % of the loop)
    pub mov: f32, pub len: f32, pub xfade: f32,
    /// points the settings moved go to the nearest zero crossing
    pub snap: bool,
    pub reverse: bool,
    /// ROBIN: which of a layer's samples plays (`ROBIN_*`)
    pub robin: u8,
    /// KEY TRACK off: every key plays its zone's sample at the pitch it was recorded (drum kits, effects)
    pub track: bool,
    /// how much the velocity changes the level (0..1; the layers already change the sound)
    pub vel_level: f32,
}
pub const ROBIN_TURN: u8 = 0;
pub const ROBIN_RANDOM: u8 = 1;
pub const ROBIN_PINGPONG: u8 = 2;
pub const ROBIN_REVERSE: u8 = 3;
pub const ROBIN_NO_REPEAT: u8 = 4;
pub const NO_SMP: SmpSet = SmpSet { on: false, tune: 0.0, start: 0.0, end: 1.0, looping: LOOP_FILE, mov: 0.0, len: 1.0, xfade: 1.0, snap: true,
    reverse: false, robin: ROBIN_TURN, track: true, vel_level: 1.0 };

/// The fades that keep a start or a stop inside the sound from clicking (seconds).
const DECLICK: f64 = 0.002;
/// What a voice was at when its sample was cut (struck again, its loop's crossfade let go of) fades out in this long, seconds.
const TAIL: f32 = 0.006;

/// What one voice plays now.
#[derive(Clone, Copy, Debug, Default)]
pub struct SmpVoice {
    /// a sample was picked (zone, layer, slot)
    pub on: bool, pub zone: u16, pub layer: u16, pub slot: u16,
    /// where it reads (frames, from the sample's start) and the key it was struck at
    pub pos: f64, pub note: u8,
    /// let go (a loop not held ends), ran off its part
    pub released: bool, pub done: bool,
    /// its part of the sample [begin, stop), its loop [ls, le) with crossfade `xf` (frames; `loops` false: none)
    pub begin: f64, pub stop: f64, pub ls: f64, pub le: f64, pub xf: f64, pub loops: bool, pub keep: bool,
    /// frames read since the strike (the fade-in)
    pub n: f64, pub fade_in: bool,
    /// its last sample, whether it looped then, what is left of a cut one, and how much of its fade is left (1..0)
    last: (f32, f32), looped: bool, tail: (f32, f32), left: f32,
    /// the voice's envelope now (its voice says), and as it was when the sample was struck over (0: not): what is left of the old
    /// note keeps its own level while the envelope climbs again
    pub env: f32, cut_env: f32,
}

/// The note `n`'s frequency against which a zone's `center` key is the recorded pitch.
fn hz(n: f32) -> f32 { 440.0 * 2f32.powf((n - 69.0) / 12.0) }

/// The zero crossing nearest frame `at` within `reach` frames (none: `at`).
fn zero_near(slot: &Slot, at: f64, reach: usize) -> f64 {
    let a = &slot.audio;
    let i = at.round() as isize;
    let crosses = |k: isize| { let (x, y) = (a.at(k - 1), a.at(k)); let (x, y) = (x.0 + x.1, y.0 + y.1); (x <= 0.0 && y > 0.0) || (x >= 0.0 && y < 0.0) || y == 0.0 };
    for d in 0..reach as isize {
        if crosses(i + d) { return (i + d) as f64; }
        if d > 0 && crosses(i - d) { return (i - d) as f64; }
    }
    at
}

/// A voice's part and loop for `slot` under `set` (`noteline_core::multis::part`, the screen's rule too, with the points
/// the settings moved snapped onto zero crossings where SNAP is on), and whether its loop goes on past the release.
pub fn bounds(slot: &Slot, set: &SmpSet) -> (Part, bool) {
    let reach = (slot.audio.rate as usize / 100).max(1);   // 10 ms
    let file = (slot.looping != LoopMode::Off).then_some((slot.loop_start as f64, slot.loop_end as f64, slot.xfade as f64));
    let ps = PartSet { start: set.start, end: set.end, looping: set.looping, mov: set.mov, len: set.len, xfade: set.xfade, reverse: set.reverse };
    let pt = part(slot.audio.frames() as f64, slot.audio.rate, file, &ps, &mut |at, moved| if set.snap && moved { zero_near(slot, at, reach) } else { at });
    let keep = pt.loops && (file.is_some() && slot.keep || set.looping == LOOP_HOLD);
    (pt, keep)
}

impl SmpVoice {
    /// Struck while it still sounded: where it was goes on under the new sample for a moment (`g`: the old note's level over the new).
    pub fn cut_from(&mut self, old: &SmpVoice, g: f32) {
        if old.on { (self.tail, self.left, self.last, self.cut_env) = ((old.last.0 * g, old.last.1 * g), 1.0, old.last, old.env); }
    }
    /// `out` over what is left of a cut one, which goes to nothing.
    #[inline]
    fn over_tail(&mut self, mut out: (f32, f32), sr: f32) -> (f32, f32) {
        if self.left > 0.0 {
            let w = self.left * self.left * (3.0 - 2.0 * self.left);
            let w = if self.cut_env > 0.0 { w * (self.cut_env / self.env.max(1e-4)).min(1.0) } else { w };
            out = (out.0 + self.tail.0 * w, out.1 + self.tail.1 * w);
            self.left -= 1.0 / (TAIL * sr);
        }
        self.last = out;
        out
    }
    /// Pick the sample for `note` at `vel` (0..1): its zone, layer and which of its samples by ROBIN. `turn` is the
    /// channel's round-robin state (a count, and the last sample + 1 in its high half), `rnd` a random -1..1.
    pub fn strike(&mut self, m: &Multi, note: u8, vel: f32, set: &SmpSet, turn: &mut u32, rnd: f32) {
        *self = SmpVoice::default();
        let Some(z) = m.zone_of(note) else { return };
        let Some(l) = m.layer_of(z, vel) else { return };
        let n = m.zones[z].layers[l].slots.len().max(1);
        let (count, last) = ((*turn & 0xFFFF) as usize, (*turn >> 16) as usize);
        let r = (((rnd * 0.5 + 0.5) * n as f32) as usize).min(n - 1);
        let s = match set.robin {
            ROBIN_RANDOM => r,
            ROBIN_REVERSE => n - 1 - count % n,
            ROBIN_PINGPONG if n > 1 => { let k = count % (2 * n - 2); if k < n { k } else { 2 * n - 2 - k } }
            ROBIN_NO_REPEAT if n > 1 => { let r = (((rnd * 0.5 + 0.5) * (n - 1) as f32) as usize).min(n - 2); if last > 0 && r >= last - 1 { r + 1 } else { r } }
            ROBIN_PINGPONG | ROBIN_NO_REPEAT => 0,
            _ => count % n,
        };
        *turn = ((count as u32 + 1) & 0xFFFF) | ((s as u32 + 1) << 16);
        let slot = &m.zones[z].layers[l].slots[s];
        let (Part { begin, stop, ls, le, xf, loops }, keep) = bounds(slot, set);
        // a start inside the sound fades in (reverse always starts inside it)
        let fade_in = set.reverse || begin > 0.0;
        *self = SmpVoice { on: true, zone: z as u16, layer: l as u16, slot: s as u16, pos: if set.reverse { stop - 1.0 } else { begin }, note,
            released: false, done: false, begin, stop, ls, le, xf, loops, keep, n: 0.0, fade_in, ..SmpVoice::default() };
    }

    /// One stereo sample at pitch `freq` (Hz, the note's with everything that bends it) for output rate `sr`.
    #[inline]
    pub fn tick(&mut self, m: &Multi, freq: f32, set: &SmpSet, sr: f32) -> (f32, f32) {
        if !self.on || self.done { return if self.left > 0.0 { self.over_tail((0.0, 0.0), sr) } else { (0.0, 0.0) }; }
        let Some(slot) = m.zones.get(self.zone as usize).and_then(|z| z.layers.get(self.layer as usize)).and_then(|l| l.slots.get(self.slot as usize)) else { return (0.0, 0.0) };
        let z = &m.zones[self.zone as usize];
        let a = &slot.audio;
        // the step: the note's pitch over the zone's recorded one, KEY TRACK off: the key struck instead of the zone's
        let target = if set.track { freq } else { freq * hz(z.center) / hz(self.note as f32) };
        let step = (target / hz(z.center) * 2f32.powf(set.tune / 12.0) * a.rate as f32 / sr) as f64;
        let looping = self.loops && (!self.released || self.keep);
        let (ls, le, xf, ln) = (self.ls, self.le, self.xf, self.le - self.ls);
        let mut out = read(a, self.pos);
        if looping && xf > 0.0 {
            // equal power: the loop's last `xf` frames fade into the frames before its start (reverse: its first into
            // the frames past its end)
            let d = if set.reverse { self.pos - ls } else { le - self.pos };
            if d < xf {
                let g = (d / xf).clamp(0.0, 1.0) as f32 * std::f32::consts::FRAC_PI_2;
                let b = read(a, if set.reverse { self.pos + ln } else { self.pos - ln });
                let (gi, go) = (g.sin(), g.cos());
                out = (out.0 * gi + b.0 * go, out.1 * gi + b.1 * go);
            }
        }
        // the fades: in after a start inside the sound, out before the part's end
        let fr = DECLICK * a.rate as f64;
        let mut g = 1.0;
        if self.fade_in && self.n < fr { g = self.n / fr; }
        let left = if set.reverse { self.pos - self.begin } else { self.stop - self.pos };
        if !looping && left < fr { g *= (left / fr).max(0.0); }
        if g < 1.0 { out = (out.0 * g as f32, out.1 * g as f32); }
        // let go inside the loop's crossfade: its other half goes at once, so what is missing fades out
        if self.looped && !looping && xf > 0.0 { (self.tail, self.left, self.cut_env) = ((self.last.0 - out.0, self.last.1 - out.1), 1.0, 0.0); }
        self.looped = looping;
        out = self.over_tail(out, sr);
        self.n += step;
        if set.reverse {
            self.pos -= step;
            if looping && self.pos < ls { self.pos += ln.max(1.0); }
            if self.pos < self.begin { self.done = true; }
        } else {
            self.pos += step;
            if looping && self.pos >= le { self.pos -= ln.max(1.0); }
            if self.pos >= self.stop { self.done = true; }
        }
        out
    }
}

/// 4-point Hermite between the frames around `pos`.
#[inline]
fn read(a: &super::Audio, pos: f64) -> (f32, f32) {
    let i = pos.floor() as isize;
    let f = (pos - i as f64) as f32;
    let (xm, x0, x1, x2) = (a.at(i - 1), a.at(i), a.at(i + 1), a.at(i + 2));
    let h = |m: f32, a0: f32, b: f32, c: f32| {
        let c1 = 0.5 * (b - m);
        let c2 = m - 2.5 * a0 + 2.0 * b - 0.5 * c;
        let c3 = 0.5 * (c - m) + 1.5 * (a0 - b);
        ((c3 * f + c2) * f + c1) * f + a0
    };
    (h(xm.0, x0.0, x1.0, x2.0), h(xm.1, x0.1, x1.1, x2.1))
}

#[cfg(test)]
mod tests {
    use super::super::*;
    use super::*;
    use std::sync::Arc;

    fn sine_multi(frames: usize, looped: Option<(usize, usize, usize)>) -> Multi {
        // a 440 Hz sine recorded at key 69, 48 kHz
        let data: Vec<f32> = (0..frames).map(|i| (i as f32 * 440.0 / 48000.0 * std::f32::consts::TAU).sin()).collect();
        let audio = Arc::new(Audio::new(data, 1, 48000));
        let (looping, ls, le, xf) = match looped { Some((s, e, x)) => (LoopMode::Forward, s, e, x), None => (LoopMode::Off, 0, frames, 0) };
        let slot = |k: usize| Slot { file: format!("{k}"), audio: audio.clone(), looping, loop_start: ls, loop_end: le, xfade: xf, keep: false };
        Multi { name: "sine".into(), zones: vec![Zone { pitch: 0, center: 69.0, layers: vec![Layer { vel: 1.0, slots: vec![slot(0), slot(1)] }] }], bytes: 0 }
    }
    const ON: SmpSet = SmpSet { on: true, ..NO_SMP };

    /// Zero crossings a second.
    fn pitch_of(m: &Multi, v: &mut SmpVoice, freq: f32, set: &SmpSet) -> f32 {
        let mut last = 0.0;
        let mut n = 0;
        for _ in 0..48000 { let x = v.tick(m, freq, set, 48000.0).0; if last < 0.0 && x >= 0.0 { n += 1; } last = x; }
        n as f32
    }

    #[test]
    fn plays_at_the_note_s_pitch_and_runs_off_the_end() {
        let m = sine_multi(48000 * 3, None);
        let mut v = SmpVoice::default();
        let mut turn = 0;
        v.strike(&m, 81, 1.0, &ON, &mut turn, 0.0);
        let f = pitch_of(&m, &mut v, hz(81.0), &ON);
        assert!((f - 880.0).abs() < 3.0, "an octave up: {f}");
        // the next strike takes the layer's other sample
        v.strike(&m, 69, 1.0, &ON, &mut turn, 0.0);
        assert_eq!(v.slot, 1);
        let mut short = sine_multi(1000, None);
        short.name.clear();
        v.strike(&short, 69, 1.0, &ON, &mut turn, 0.0);
        for _ in 0..1100 { v.tick(&short, hz(69.0), &ON, 48000.0); }
        assert!(v.done);
    }

    #[test]
    fn a_loop_goes_on_while_held_and_ends_when_let_go() {
        let m = sine_multi(4800, Some((1200, 4800, 240)));
        let mut v = SmpVoice::default();
        v.strike(&m, 69, 1.0, &ON, &mut 0, 0.0);
        let f = pitch_of(&m, &mut v, hz(69.0), &ON);
        assert!(!v.done && (f - 440.0).abs() < 4.0, "looping: {f}");
        v.released = true;
        for _ in 0..4800 { v.tick(&m, hz(69.0), &ON, 48000.0); }
        assert!(v.done, "the loop ends once let go");
        // HOLD keeps it going
        let hold = SmpSet { looping: LOOP_HOLD, ..ON };
        v.strike(&m, 69, 1.0, &hold, &mut 0, 0.0);
        v.released = true;
        for _ in 0..48000 { v.tick(&m, hz(69.0), &hold, 48000.0); }
        assert!(!v.done);
    }

    #[test]
    fn key_track_off_plays_every_key_at_its_recorded_pitch() {
        let m = sine_multi(48000 * 2, None);
        let mut v = SmpVoice::default();
        let set = SmpSet { track: false, ..ON };
        v.strike(&m, 50, 1.0, &set, &mut 0, 0.0);
        let f = pitch_of(&m, &mut v, hz(50.0), &set);
        assert!((f - 440.0).abs() < 3.0, "{f}");
    }

    /// The largest jump from one output sample to the next over `n` samples.
    fn worst_jump(m: &Multi, v: &mut SmpVoice, set: &SmpSet, n: usize) -> f32 {
        let mut last = v.tick(m, hz(69.0), set, 48000.0).0;
        let mut worst = 0.0f32;
        for _ in 0..n { let x = v.tick(m, hz(69.0), set, 48000.0).0; worst = worst.max((x - last).abs()); last = x; }
        worst
    }
    /// A 440 Hz sine's own largest step at 48 kHz.
    const SINE_STEP: f32 = 0.058;

    #[test]
    fn end_start_and_reverse_never_click() {
        let m = sine_multi(48000, None);
        let mut v = SmpVoice::default();
        // END in the middle of a wave: it fades out, then stops
        let set = SmpSet { end: 0.5013, ..ON };
        v.strike(&m, 69, 1.0, &set, &mut 0, 0.0);
        let j = worst_jump(&m, &mut v, &set, 30000);
        assert!(v.done && j < SINE_STEP * 1.2, "end: {j}");
        // START inside the sound: it fades in
        let set = SmpSet { start: 0.3017, snap: false, ..ON };
        v.strike(&m, 69, 1.0, &set, &mut 0, 0.0);
        assert!(v.tick(&m, hz(69.0), &set, 48000.0).0.abs() < 1e-3);
        assert!(worst_jump(&m, &mut v, &set, 200) < SINE_STEP * 1.2);
        // reverse: from the end, inside the sound
        let set = SmpSet { reverse: true, ..ON };
        v.strike(&m, 69, 1.0, &set, &mut 0, 0.0);
        assert!(v.tick(&m, hz(69.0), &set, 48000.0).0.abs() < 1e-3);
        assert!(worst_jump(&m, &mut v, &set, 60000) < SINE_STEP * 1.2 && v.done);
    }

    #[test]
    fn a_loop_seam_off_the_wave_is_smoothed_by_xfade_and_snap() {
        // a loop 1000.5 periods... not a whole number of waves: its seam jumps
        let m = sine_multi(48000, Some((4800, 4800 + 26_241, 0)));
        let mut v = SmpVoice::default();
        let raw = SmpSet { xfade: 0.0, snap: false, ..ON };
        v.strike(&m, 69, 1.0, &raw, &mut 0, 0.0);
        let rough = worst_jump(&m, &mut v, &raw, 48000);
        assert!(rough > SINE_STEP * 3.0, "the seam jumps without a crossfade: {rough}");
        // the default XFADE (5 % of a loop the file gives none) smooths it
        v.strike(&m, 69, 1.0, &ON, &mut 0, 0.0);
        let smooth = worst_jump(&m, &mut v, &ON, 48000);
        assert!(smooth < SINE_STEP * 1.3, "{smooth}");
        // a moved loop's points go onto zero crossings: no crossfade needed for a sine
        let moved = SmpSet { mov: 0.1, len: 0.6, xfade: 0.0, ..ON };
        v.strike(&m, 69, 1.0, &moved, &mut 0, 0.0);
        let snapped = worst_jump(&m, &mut v, &moved, 48000);
        assert!(snapped < SINE_STEP * 1.5, "{snapped}");
        assert!(!v.done);
    }

    #[test]
    fn loop_on_loops_a_sample_the_file_doesnt_and_reverse_loops_too() {
        let m = sine_multi(9600, None);
        let mut v = SmpVoice::default();
        let on = SmpSet { looping: LOOP_ON, ..ON };
        v.strike(&m, 69, 1.0, &on, &mut 0, 0.0);
        assert!((v.ls - 4800.0).abs() < 10.0 && v.le > 9500.0);
        for _ in 0..48000 { v.tick(&m, hz(69.0), &on, 48000.0); }
        assert!(!v.done, "loops while held");
        let rev = SmpSet { looping: LOOP_ON, reverse: true, ..ON };
        v.strike(&m, 69, 1.0, &rev, &mut 0, 0.0);
        for _ in 0..48000 { v.tick(&m, hz(69.0), &rev, 48000.0); }
        assert!(!v.done, "loops in reverse");
        v.released = true;
        for _ in 0..20000 { v.tick(&m, hz(69.0), &rev, 48000.0); }
        assert!(v.done, "and ends once let go");
    }

    #[test]
    fn the_five_round_robins() {
        let mut m = sine_multi(100, None);
        let s0 = m.zones[0].layers[0].slots.remove(0);
        let mk = |k: usize| Slot { file: format!("{k}"), audio: s0.audio.clone(), looping: LoopMode::Off, loop_start: 0, loop_end: 100, xfade: 0, keep: false };
        m.zones[0].layers[0].slots = (0..3).map(mk).collect();
        let seq = |robin: u8, rnd: &[f32]| { let mut turn = 0; let mut v = SmpVoice::default(); rnd.iter().map(|&r| { v.strike(&m, 69, 1.0, &SmpSet { robin, ..ON }, &mut turn, r); v.slot }).collect::<Vec<_>>() };
        let z = [0.0; 7];
        assert_eq!(seq(ROBIN_TURN, &z), [0, 1, 2, 0, 1, 2, 0]);
        assert_eq!(seq(ROBIN_REVERSE, &z), [2, 1, 0, 2, 1, 0, 2]);
        assert_eq!(seq(ROBIN_PINGPONG, &z), [0, 1, 2, 1, 0, 1, 2]);
        assert_eq!(seq(ROBIN_RANDOM, &[-1.0, 0.99, 0.0]), [0, 2, 1]);
        // no repeat: never the same twice, whatever the random draws
        let r = seq(ROBIN_NO_REPEAT, &[0.0, 0.0, 0.0, -1.0, -1.0, 0.99, 0.99, 0.3]);
        assert!(r.windows(2).all(|w| w[0] != w[1]), "{r:?}");
    }
}
