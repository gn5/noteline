//! CROSSFADE (2026-12-16): one sound into another, and one chord into the next, instead of a cut. Three things cross, each in a
//! time of its own (the sound's CROSSFADE group):
//!
//! - SOUND: another preset, sample or sound, or a setting that can only jump (a wave, a filter type, a switch, where a sample
//!   starts and loops). The channel as it is, voices, effects and echoes, steps aside into a `Layer` and fades out; a fresh one
//!   takes its place with the notes held, as if they had been held all along, and fades in.
//! - SETTINGS: the settings that are numbers glide from where they were to the new value (a frequency by octaves).
//! - NOTES: notes struck just as others are let go (a chord into the next, HOLD's loop) fade in while those fade out. A note's
//!   own crossfade fx (CC 23, before it) sets the time for it.
//!
//! MODE says when: never, while HOLD is on, or always. All of it on the audio thread: nothing is allocated (the layers are made
//! with the synth), equal power both ways.
use super::*;
use noteline_core::sound::{Fmt, SoundParam};

/// How many sounds can be fading out at once, all channels together.
const LAYERS: usize = 4;
/// Voices kept for the notes fading out under a full chord (a channel strikes `POLY` at most otherwise).
pub(crate) const EXTRA: usize = 8;
/// A note struck this soon after others were let go takes over from them (seconds).
const TOUCH: f32 = 0.03;
/// The quickest crossfade: a sound replaced while it was only fading in itself, or a layer that has to go (seconds).
const QUICK: f32 = 0.03;
/// How long to wait for a multisample to load, the old sound playing on (seconds).
const PATIENCE: f32 = 4.0;
const QUARTER: f32 = std::f32::consts::FRAC_PI_2;
/// The settings' keys all start so: they are the crossfade's own, never a change of the sound.
const PRE: &str = noteline_core::sound::XFADE_KEYS;

/// A channel's CROSSFADE settings, as they count now (seconds; 0: no crossfade).
#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub(crate) struct Fade { pub sound: f32, pub set: f32, pub notes: f32 }
impl Fade {
    fn of(list: &[SoundParam], vals: &[f32; MAX_PARAMS], hold: bool) -> Fade {
        let get = |k: &str| list.iter().position(|p| p.key == k).filter(|i| *i < MAX_PARAMS).map_or(0.0, |i| vals[i]);
        let on = match get("xf_mode") as u8 { 1 => hold, 2 => true, _ => false };
        if on { Fade { sound: get("xf_sound") / 1000.0, set: get("xf_set") / 1000.0, notes: get("xf_notes") / 1000.0 } } else { Fade::default() }
    }
}

/// How far a channel has faded in (1: all there), by how much a sample; `quick`: a sound that took the place of one itself
/// still fading in comes up in `QUICK` to where that one was.
#[derive(Clone, Copy)]
pub(crate) struct In { u: f32, du: f32, q: f32, dq: f32 }
impl Default for In { fn default() -> In { In { u: 1.0, du: 0.0, q: 1.0, dq: 0.0 } } }
impl In {
    #[inline(always)]
    pub fn still(&self) -> bool { self.du == 0.0 && self.dq == 0.0 }
    fn gain(&self) -> f32 { (self.u * QUARTER).sin() * (self.q * QUARTER).sin() }
    /// This sample's gain, then on.
    pub fn tick(&mut self) -> f32 {
        let g = self.gain();
        self.u += self.du; if self.u >= 1.0 { (self.u, self.du) = (1.0, 0.0); }
        self.q += self.dq; if self.q >= 1.0 { (self.q, self.dq) = (1.0, 0.0); }
        g
    }
}

/// A voice's own fade (NOTES): in, or out from where it was.
#[derive(Clone, Copy, Default)]
pub(crate) struct VFade { u: f32, d: f32, from: f32 }
impl VFade {
    pub fn out(&self) -> bool { self.d < 0.0 }
    fn gain(&self) -> f32 { if self.d == 0.0 { 1.0 } else if self.d > 0.0 { (self.u * QUARTER).sin() } else { self.from * (self.u * QUARTER).cos() } }
    fn start_in(secs: f32, sr: f32) -> VFade { VFade { u: 0.0, d: 1.0 / (secs * sr).max(1.0), from: 0.0 } }
    fn start_out(&self, secs: f32, sr: f32) -> VFade { VFade { u: 0.0, d: -1.0 / (secs * sr).max(1.0), from: self.gain() } }
}

impl Voice {
    /// This sample's gain by its own fade (1: none); faded out it is done.
    #[inline(always)]
    pub(crate) fn fade(&mut self) -> f32 { if self.xf.d == 0.0 { 1.0 } else { self.fading() } }
    fn fading(&mut self) -> f32 {
        let g = self.xf.gain();
        self.xf.u += self.xf.d.abs();
        if self.xf.u >= 1.0 { if self.xf.out() { self.env = Adsr::default(); } self.xf = VFade::default(); }
        g
    }
    /// Let go a moment ago, with nothing taking over yet.
    fn just_let_go(&self) -> bool { self.env.active() && !self.held && !self.xf.out() && (0.0..TOUCH).contains(&self.rel_t) }
    /// Fade out in `secs` from here, held as it was meanwhile.
    fn fade_out(&mut self, secs: f32, sr: f32) {
        self.xf = self.xf.start_out(secs, sr);
        self.env.hold();
        for e in &mut self.menv { e.hold(); }
        self.benv.hold();
        self.smp.released = false;
        (self.rel_t, self.rn) = (-1.0, 0);
    }
    /// As if it had been held for long: its envelopes at their sustain, its filter's run down, its sample in its loop. A sound
    /// that dies away (no sustain) starts as struck: there would be nothing left of it.
    fn settle(&mut self, t: &Tone, sr: f32) {
        (self.goff, self.soff) = (0.0, 0.0);
        if t.s * self.art.sustain <= 0.05 { return; }
        self.env.settle((t.s * self.art.sustain).min(1.0));
        for (e, s) in self.menv.iter_mut().zip(&t.menv) { if !s.lp { e.settle(s.s); } }
        self.benv.settle(t.x.breath.sustain);
        self.ftn = ((t.fdel + 8.0 * t.fdecay) * sr) as u64;
        self.ft = self.ftn as f32 / sr;
        if self.smp.on && self.smp.loops && !t.smp.reverse { self.smp.pos = self.smp.ls; self.smp.fade_in = true; }
    }
}

impl Chan {
    /// NOTES: what to do with the notes let go just now as `note` is struck. Returns the time the new one fades in (0: struck as
    /// ever): while others fade out for it, or with an fx of its own.
    pub(crate) fn cross_notes(&mut self, own: Option<f32>, sr: f32) -> f32 {
        let secs = own.unwrap_or(self.fade.notes);
        if secs <= 0.0 { return 0.0; }
        let mut any = own.is_some();
        for v in &mut self.voices {
            if v.just_let_go() { v.fade_out(secs, sr); }
            any |= v.env.active() && v.xf.out();
        }
        if any { secs } else { 0.0 }
    }
    /// The voice a note fading in gets: a free one (the extra ones too), else the one nearest its end, else the oldest.
    pub(crate) fn cross_voice(&self) -> usize {
        self.voices.iter().position(|v| !v.env.active())
            .or_else(|| self.voices.iter().enumerate().filter(|(_, v)| v.xf.out()).max_by(|a, b| a.1.xf.u.total_cmp(&b.1.xf.u)).map(|(i, _)| i))
            .or_else(|| self.voices.iter().enumerate().min_by_key(|(_, v)| v.age).map(|(i, _)| i)).unwrap_or(0)
    }
    pub(crate) fn cross_in(&mut self, i: usize, secs: f32, sr: f32) {
        let s = self.tone.s * self.voices[i].art.sustain;
        let v = &mut self.voices[i];
        v.xf = VFade::start_in(secs, sr);
        // the fade is its attack (a sound that dies away keeps its own, under the fade)
        if s > 0.05 { v.env.settle(s.min(1.0)); }
    }
    /// What of the channel belongs to the player rather than to the sound goes on in `self`, the fresh one, from `o`.
    fn carry(&mut self, o: &Chan) {
        (self.stack, self.stack_vel, self.n_stack, self.sorted) = (o.stack, o.stack_vel, o.n_stack, o.sorted);
        (self.bend, self.bend_s, self.last_note, self.on_at) = (o.bend, o.bend_s, o.last_note, o.on_at);
        (self.at, self.wheel, self.lph, self.lrnd) = (o.at, o.wheel, o.lph, o.lrnd);
        (self.wind, self.wind_s, self.wind_at) = (o.wind, o.wind_s, o.wind_at);
        self.back = o.back;
        (self.art_mute, self.art_dead, self.art_kind, self.xf_next) = (o.art_mute, o.art_dead, o.art_kind, o.xf_next);
        if self.patch == o.patch {
            self.preset = o.preset;
            (self.multi, self.multi_at, self.turn) = (o.multi.clone(), o.multi_at, o.turn);
            for c in &o.cc_over { if self.cc_over.len() < self.cc_over.capacity() { self.cc_over.push(*c); } }
        }
        self.idle = o.idle;
    }
    /// The notes held on `o` are held here too, as long as they were.
    fn take_over(&mut self, o: &Chan, sr: f32, noise: &mut Noise) {
        if [self.patch, o.patch].iter().any(|p| matches!(p, Patch::Off | Patch::Drums)) { return; }
        // in the order they went down, so the newest is the newest here; only that one where the sound has one voice. A key that
        // sounds no more on the old one (it had one voice, or had died away) is struck all the same: it is held.
        let one = self.tone.mono || self.tone.chord != 0;
        let mut age = 0;
        for k in if one { o.n_stack.saturating_sub(1) } else { 0 }..o.n_stack {
            let (note, vel) = (o.stack[k], o.stack_vel[k]);
            let v = o.voices.iter().find(|v| v.held && v.env.active() && v.note == note);
            let art = v.filter(|_| o.patch == self.patch).map_or(PLAIN, |v| Art { legato: false, ..v.art });
            age = v.map_or(age, |v| v.age.max(age));
            let (mute, dead, next) = (self.art_mute, self.art_dead, self.xf_next.take());
            (self.art_mute, self.art_dead) = (v.map_or(0.0, |v| v.mute), false);
            self.note_on(note, v.map_or(vel, |v| v.vel), art, age, sr, noise);
            (self.art_mute, self.art_dead, self.xf_next) = (mute, dead, next);
            let t = self.tone;
            let at = v.map_or(0.0, |v| v.at);
            if let Some(w) = self.voices.iter_mut().find(|w| w.held && w.env.active() && w.note == note) { w.at = at; w.settle(&t, sr); }
        }
        (self.stack, self.stack_vel, self.n_stack, self.sorted, self.last_note) = (o.stack, o.stack_vel, o.n_stack, o.sorted, o.last_note);
    }
}

/// A channel's sound on its way out.
struct Layer { on: bool, ch: usize, c: Chan, from: f32, u: f32, du: f32 }

/// The settings of a channel on their way to the song's.
#[derive(Clone, Copy, Default)]
struct Glide { left: usize }

pub(crate) struct Cross {
    layers: Vec<Layer>,
    /// any layer sounding, any setting gliding (looked at for every sample, every block)
    pub on: bool, pub gliding: bool,
    glide: [Glide; 16],
    /// the settings as the song has them (what `Synth::vals` glides to)
    goal: Box<[[f32; MAX_PARAMS]; 16]>,
    /// samples a channel has waited for its multisample, and which one that was (`path_hash`)
    waited: [(usize, u64); 16],
    /// HOLD is on (`Synth::set_hold`)
    hold: bool,
}
impl Cross {
    pub fn new(sr: f32) -> Cross {
        Cross { layers: (0..LAYERS).map(|_| Layer { on: false, ch: 0, c: Chan::new(sr), from: 0.0, u: 0.0, du: 0.0 }).collect(), on: false, gliding: false,
            glide: Default::default(), goal: Box::new([[0.0; MAX_PARAMS]; 16]), waited: [(0, 0); 16], hold: false }
    }
    /// One sample of every layer, given to `out` (channel, left, right, reverb send).
    #[inline(never)]
    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, noise: &mut Noise, peak: &mut [f32; 17], sr: f32, beat: f32, hold: f32, asleep: usize, out: &mut dyn FnMut(usize, f32, f32, f32)) {
        let mut any = false;
        for l in self.layers.iter_mut().filter(|l| l.on) {
            let g = l.from * (l.u * QUARTER).cos();
            let mut pk = 0.0;
            let s = l.c.tick(noise, &mut pk, sr, beat, hold, asleep);
            l.u += l.du;
            match s {
                Some((x, y, send)) if l.u < 1.0 => { peak[l.ch] = peak[l.ch].max(pk * g); out(l.ch, x * g, y * g, send * g); any = true; }
                _ => { l.on = false; l.c.multi = None; }
            }
        }
        self.on = any;
    }
    /// The channels fading out.
    pub(crate) fn chans(&mut self) -> impl Iterator<Item = &mut Chan> { self.layers.iter_mut().filter(|l| l.on).map(|l| &mut l.c) }
    /// The longest free delay among the layers (`Synth::free_delay`).
    fn free_delay(&self) -> f32 { self.layers.iter().filter(|l| l.on).map(|l| l.c.tone.longest()).fold(0.0, f32::max) }
    /// A message for the sounds on their way out on `ch`: what ends or bends their notes (the new ones aren't theirs).
    pub fn midi(&mut self, ch: usize, msg: [u8; 3], sr: f32) {
        for l in self.layers.iter_mut().filter(|l| l.on && l.ch == ch) {
            match msg[0] & 0xF0 {
                0x80 => l.c.note_off(msg[1], sr),
                0x90 if msg[2] == 0 => l.c.note_off(msg[1], sr),
                0xE0 => l.c.bend = bend_of(msg),
                0xB0 if msg[1] == 2 => l.c.wind[0] = msg[2] as f32 / 127.0,
                0xB0 if msg[1] == 11 => l.c.wind[1] = msg[2] as f32 / 127.0,
                0xB0 if msg[1] == 120 => l.on = false,
                0xB0 if msg[1] == 123 => { for v in &mut l.c.voices { if v.held { v.let_go(); } } l.c.n_stack = 0; }
                _ => {}
            }
        }
    }
}

/// Does this setting only count when a note is struck, or only jump from one thing to another?
fn jumps(p: &SoundParam) -> bool {
    !p.key.starts_with(PRE) && (matches!(p.fmt, Fmt::Pick(_)) || matches!(p.key, "s_start" | "s_end" | "s_move" | "s_len" | "s_xfade"))
}

impl Synth {
    /// HOLD (the player's): while it is on, the sounds whose CROSSFADE MODE is "hold" cross. Call it before `follow`.
    pub fn set_hold(&mut self, on: bool) { if self.cross.hold != on { self.cross.hold = on; self.set_print = None; } }

    /// Channel `ch` steps aside to fade out in `secs`, a fresh one for patch `p` in its place (its settings still to come).
    /// Some(the layer the old one is in); None: no layer free yet, try again at the next block.
    fn step_aside(&mut self, ch: usize, p: Patch, secs: f32) -> Option<usize> {
        let sr = self.sr;
        let Synth { chans, cross, .. } = self;
        let Some(k) = cross.layers.iter().position(|l| !l.on) else {
            // the one nearest its end hurries up
            if let Some(l) = cross.layers.iter_mut().max_by(|a, b| a.u.total_cmp(&b.u)) { l.du = l.du.max((1.0 - l.u) / (QUICK * sr)); }
            return None;
        };
        let (l, c) = (&mut cross.layers[k], &mut chans[ch]);
        // one that was itself less than half in: the new one takes its place quickly and goes on from there, the sound it was
        // fading over still on its way out (else going through a list would leave nothing but beginnings)
        let half = c.fin.du > 0.0 && c.fin.u < 0.5;
        let fin = if half { In { q: 0.0, dq: 1.0 / (QUICK * sr), ..c.fin } } else { In { u: 0.0, du: 1.0 / (secs * sr).max(1.0), q: 1.0, dq: 0.0 } };
        std::mem::swap(&mut l.c, c);
        (l.on, l.ch, l.from, l.u, l.du) = (true, ch, l.c.fin.gain(), 0.0, 1.0 / (if half { QUICK } else { secs } * sr).max(1.0));
        l.c.fin = In::default();
        l.c.watched = false;
        c.reset(sr, p);
        c.carry(&l.c);
        c.fin = fin;
        cross.on = true;
        Some(k)
    }
    /// The notes held on what is now layer `k` go on in channel `ch`'s new sound (its settings in place).
    fn hand_over(&mut self, ch: usize, k: usize) {
        let Synth { chans, cross, noise, sr, .. } = self;
        chans[ch].take_over(&cross.layers[k].c, *sr, noise);
    }

    /// The song's settings (the SOUNDS page) into every channel's sound: crossed, glided, or at once (the filters keep their
    /// state, so turning a setting doesn't click). True: a channel is still waiting (for a layer, for its multisample).
    pub(crate) fn apply_chans(&mut self, song: &noteline_core::model::Song, patches: &[Patch; 16], n: usize) -> bool {
        let asleep = self.sleep_after();
        let mut waits = false;
        for (ch, p) in patches.iter().copied().enumerate() {
            let same = self.chans[ch].patch == p;
            if p == Patch::Off && same { continue; }
            let name = params::patch_name(p);
            let mut vals = [0.0f32; MAX_PARAMS];
            let (mut preset, mut list) = (0, &[][..]);
            if !name.is_empty() {
                preset = song_preset(song, ch as u8, name);
                list = params::params(name, preset);
                song_values(song, ch as u8, name, preset, &mut vals);
            }
            let fade = Fade::of(list, &vals, self.cross.hold);
            let (old, old_preset) = (self.cross.goal[ch], self.chans[ch].preset);
            let awake = self.chans[ch].patch != Patch::Off && self.chans[ch].idle <= asleep;
            // what can't glide: another sound, preset, or choice
            let jump = !same || preset != old_preset || list.iter().take(MAX_PARAMS).zip(&old).zip(&vals).any(|((q, a), b)| a != b && jumps(q));
            // a channel that goes quiet (Off) fades by what it was set to
            let secs = if p == Patch::Off { self.chans[ch].fade.sound } else { fade.sound };
            let mut layer = None;
            if jump && awake && secs > 0.0 {
                // another sound played from a multisample: the old one plays on till it is loaded
                let mut multi = None;
                if p == Patch::Multi && !same {
                    let path = song.multis.get(&(ch as u8)).map_or("", |s| s.as_str());
                    if !path.is_empty() {
                        multi = multi::bank::get(path).map(|m| (m, path_hash(path)));
                        if multi.is_none() && self.patience(ch, path_hash(path), n) { waits = true; continue; }
                    }
                }
                layer = self.step_aside(ch, p, secs);
                if layer.is_none() { waits = true; continue; }
                if let Some((m, h)) = multi { (self.chans[ch].multi, self.chans[ch].multi_at) = (Some(m), h); }
            } else if !same { self.set_patch(ch, p); }
            self.cross.waited[ch].0 = 0;
            if name.is_empty() { continue; }
            let old_preset = if same { old_preset } else { 0 };
            self.chans[ch].preset = preset;
            self.chans[ch].fade = fade;
            self.cross.goal[ch] = vals;
            // a setting a CC drove and the song (the SOUNDS page) has changed since: the song's again
            self.chans[ch].cc_over.retain(|(k, _)| preset == old_preset && list.iter().position(|p| p.key == *k).is_some_and(|i| old[i] == vals[i]));
            // numbers glide there (a glide under way goes on to the new ones)
            if !jump && awake && fade.set > 0.0 && old != vals {
                self.cross.glide[ch].left = ((fade.set * self.sr) as usize).max(1);
                self.cross.gliding = true;
            } else if jump || old != vals || self.cross.glide[ch].left == 0 {
                self.vals[ch] = vals;
                self.cross.glide[ch].left = 0;
            }
            self.apply_ch(ch);
            if let Some(k) = layer { self.hand_over(ch, k); }
        }
        self.longest_delay();
        waits
    }
    /// True while channel `ch` may go on waiting for its multisample `h` (`n` samples more); another one is
    /// waited for afresh.
    fn patience(&mut self, ch: usize, h: u64, n: usize) -> bool {
        let w = &mut self.cross.waited[ch];
        if w.1 != h { *w = (0, h); }
        w.0 += n;
        w.0 < (PATIENCE * self.sr) as usize
    }
    fn longest_delay(&mut self) {
        self.free_delay = self.chans.iter().map(|c| c.tone.longest().max(c.kit.set.delay_free)).fold(self.cross.free_delay(), f32::max);
    }

    /// Another multisample on a channel that plays one: crossed once it is loaded. False: change it as ever (no crossfade, or
    /// it has waited too long).
    pub(crate) fn cross_multi(&mut self, ch: usize, path: &str, h: u64, n: usize) -> bool {
        let (secs, asleep) = (self.chans[ch].fade.sound, self.sleep_after());
        let c = &self.chans[ch];
        if secs <= 0.0 || c.multi.is_none() || h == 0 || c.idle > asleep { return false; }
        let Some(m) = multi::bank::get(path) else { return self.patience(ch, h, n); };
        let Some(k) = self.step_aside(ch, Patch::Multi, secs) else { return true };
        self.cross.waited[ch].0 = 0;
        (self.chans[ch].multi, self.chans[ch].multi_at) = (Some(m), h);
        self.chans[ch].fade = self.cross.layers[k].c.fade;
        self.apply_ch(ch);
        self.hand_over(ch, k);
        true
    }

    /// The gliding settings `m` samples further.
    pub(crate) fn glide_on(&mut self, m: usize) {
        let mut any = false;
        for ch in 0..16 {
            let left = self.cross.glide[ch].left;
            if left == 0 { continue; }
            let list = params::params(params::patch_name(self.chans[ch].patch), self.chans[ch].preset);
            let k = if m >= left { 1.0 } else { m as f32 / left as f32 };
            for ((v, g), p) in self.vals[ch].iter_mut().zip(&self.cross.goal[ch]).zip(list) {
                if v == g { continue; }
                *v = if k >= 1.0 { *g } else if p.log && *v > 0.0 && *g > 0.0 { *v * (*g / *v).powf(k) } else { *v + (*g - *v) * k };
            }
            self.cross.glide[ch].left = left.saturating_sub(m);
            any |= left > m;
            // the level by itself goes there sample by sample (its steps would be heard first)
            let was = self.chans[ch].tone.gain;
            self.apply_ch(ch);
            let c = &mut self.chans[ch];
            c.gain_to = c.tone.gain;
            (c.gain_d, c.tone.gain) = ((c.gain_to - was) / m as f32, was);
        }
        self.cross.gliding = any;
        if !any { self.longest_delay(); }
    }
    /// After those samples: the levels exactly where they were going.
    pub(crate) fn glide_set(&mut self) {
        for c in self.chans.iter_mut().filter(|c| c.gain_d != 0.0) { (c.tone.gain, c.gain_d) = (c.gain_to, 0.0); }
    }
    /// How far channel `ch`'s crossfade has come (0..1: the new sound's, or the newest note's), for the SOUNDS page; None: none.
    pub(crate) fn crossing(&self, ch: usize) -> Option<f32> {
        let c = self.chans.get(ch)?;
        if c.fin.du > 0.0 { return Some(c.fin.u); }
        if let Some(v) = c.voices.iter().filter(|v| v.env.active() && v.xf.d > 0.0).max_by_key(|v| v.age) { return Some(v.xf.u); }
        c.voices.iter().filter(|v| v.env.active() && v.xf.out()).map(|v| v.xf.u).reduce(f32::max)
    }
}

/// A song's multisample path in a number (0: none), to see a change without keeping it.
pub(crate) fn path_hash(path: &str) -> u64 {
    use std::hash::{Hash, Hasher};
    if path.is_empty() { return 0; }
    let mut s = std::collections::hash_map::DefaultHasher::new();
    path.hash(&mut s);
    s.finish() | 1
}
