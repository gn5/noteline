//! One voice of a tonal sound, a sample at a time, in the order the channel runs them (2026-11-26: taken out of
//! `Synth::render_from`, whose voice loop had grown to 300 lines): the step table's values, the modulation, the filter and
//! level envelopes, the pitch (glide, bends, vibrato), DRIFT, the oscillators, the cutoff, the level, then after the filter
//! BREATH and the articulation's click. Each step draws its random numbers in the same order as before (renders are bit
//! for bit the same: `tests/compat_dump.rs`).

use super::*;

/// SLUR EDGE at 100 %: how far the filter opens as a slurred note begins (octaves), and how much louder it is.
const EDGE_OCT: f32 = 1.2;
const EDGE_AMP: f32 = 0.6;
/// How long what follows the note (the filter by KEY, the level, the waves' tone) takes to get to a new one while the voice sounds (s).
const SETTLE: f32 = 0.003;

/// What a voice's sample needs from its channel and the block, read only.
pub(crate) struct Frame<'a> {
    pub t: &'a Tone,
    pub sr: f32,
    /// a beat (s); STEPS' rate (steps a second); the LFOs' phase steps a sample
    pub beat: f32, pub srate: f32, pub linc: [f32; 3],
    /// any modulation set (else the voice's `Mods` stay 0)
    pub modding: bool,
    /// the channel's smoothed bend (semitones), its aftertouch, the mod wheel, a wind controller's breath and plate, its free-running LFOs' phases and random values
    pub bend: f32, pub at: f32, pub wheel: f32, pub wind: [f32; 2], /** SLUR EDGE now */ pub edge: f32, pub lph: [f64; 3], pub lrnd: [f32; 3],
    /// the multi sound's multisample (None: still loading, or none picked)
    pub multi: Option<&'a multi::Multi>,
}

/// What the newest voice of a channel the SOUNDS page watches did at its block's samples (`Voice::watch`), for the page's
/// drawings: the filter's cutoff (Hz), resonance and envelope, FILTER 2's BASE and WIDTH, the FM amounts, the sync
/// (semitones), the pulse width and the wave. Written only while watched (else nothing is stored).
#[derive(Clone, Copy, Default)]
pub(crate) struct Seen { pub fc: f32, pub res: f32, pub fe: f32, pub bhz: f32, pub bwid: f32, pub fa: f32, pub f2a: f32, pub sync: f32, pub pw: f32, pub wave: f32,
    pub fold: f32, pub pd: f32, pub sub: f32 }

/// The step table's values at a step (table off: level 1, nothing else).
pub(crate) struct StepVals { pub vol: f32, pub note: f32, pub cut: f32, pub duty: Option<f32>, pub wave: Option<u8> }
impl StepVals {
    pub fn of(t: &Tone, step: usize) -> StepVals {
        if t.table == 0 { return StepVals { vol: 1.0, note: 0.0, cut: 0.0, duty: None, wave: None }; }
        let tb = &steps::STEPS[(t.table as usize).min(steps::STEPS.len() - 1)];
        StepVals {
            vol: tb.vol.at(step).map_or(1.0, |x| x as f32 / 15.0),
            note: tb.note.at(step).unwrap_or(0) as f32 + tb.cents.at(step).unwrap_or(0) as f32 / 100.0,
            cut: tb.cut.at(step).unwrap_or(0) as f32,
            duty: tb.duty.at(step).map(|d| d as f32 / 100.0),
            wave: tb.wave.at(step).filter(|w| *w >= 0).map(|w| w as u8),
        }
    }
}

/// The voice's pitch this sample: the note (Hz, before vibrato), the vibrato as a ratio, and the sound's own LFO (its
/// value, phase and rate: PWM, the filter's wobble and TREMOLO ride it too).
pub(crate) struct Pitch { pub base: f32, pub vm: f32, pub lfo: f32, pub lph: f32, pub lhz: f32 }

impl Voice {
    /// The modulation (`modlfo`): velocity, aftertouch, MOD 2 and the envelopes first (they may move an LFO's depth), then
    /// the LFOs from the third (an LFO may move the depth of one numbered below it).
    pub(crate) fn modulation(&mut self, f: &Frame, noise: &mut Noise) -> modlfo::Mods {
        let (t, sr) = (f.t, f.sr);
        let mut md: modlfo::Mods = [0.0; modlfo::N_DEST];
        if !f.modding { return md; }
        let at = |d: u8| (d as usize).min(modlfo::N_DEST - 1);
        if t.vel_mod.dest != 0 { md[at(t.vel_mod.dest)] += t.vel_mod.depth * self.vel.min(1.0); }
        if t.at_mod.dest != 0 { md[at(t.at_mod.dest)] += t.at_mod.depth * f.at.max(self.at); }
        // MOD 2: the note (middle C 0, four octaves away ±1), the note's random value, the mod wheel
        if t.x.key_mod.dest != 0 { md[at(t.x.key_mod.dest)] += t.x.key_mod.depth * ((self.kn - 60.0) / 48.0).clamp(-1.0, 1.0); }
        if t.x.rnd_mod.dest != 0 { md[at(t.x.rnd_mod.dest)] += t.x.rnd_mod.depth * self.nrnd; }
        if t.x.mw_mod.dest != 0 { md[at(t.x.mw_mod.dest)] += t.x.mw_mod.depth * f.wheel; }
        if t.x.wind.to.dest != 0 { md[at(t.x.wind.to.dest)] += t.x.wind.to.depth * f.wind[0]; }
        for (k, me) in t.menv.iter().enumerate() {
            if me.dest == 0 { continue; }
            let lv = self.menv[k].tick(me.a, me.d, me.s, me.r, sr);
            // LOOP: held and at its sustain, it starts over
            if me.lp && self.held && self.menv[k].settled(me.s) { self.menv[k].trigger(); }
            md[at(me.dest)] += lv * me.depth;
        }
        for k in (0..3).rev() {
            let l = t.lfo[k];
            if l.dest == 0 { continue; }
            let val = match l.mode {
                modlfo::FREE => modlfo::shape(l.shape, f.lph[k] as f32, f.lrnd[k]),
                modlfo::HOLD => self.lhold[k],
                m => {
                    let x = modlfo::shape(l.shape, self.lph[k] as f32, self.lrnd[k]);
                    if modlfo::advance(&mut self.lph[k], f.linc[k], m) { self.lrnd[k] = noise.next(); }
                    x
                }
            };
            let d = at(l.dest);
            if !modlfo::lfo_may(k, d) { continue; }   // its own depth or a later LFO's: not this way round
            let depth = (l.depth + md[modlfo::LFO_DEPTH + k]).clamp(-1.0, 1.0);
            md[d] += val * depth * l.fade_gain(self.t);
        }
        md
    }

    /// The filter envelope: falls from the strike in ENV DECAY; ENV DELAY holds it shut that long first (then a 2 ms rise,
    /// no click).
    pub(crate) fn filter_env(&self, t: &Tone) -> f32 {
        if t.fdel > 0.0 {
            let u = self.ft - t.fdel;
            if u < 0.0 { 0.0 } else { (u / 0.002).min(1.0) * (-u / t.fdecay).exp() }
        } else { (-self.ft / t.fdecay).exp() }
    }

    /// The level envelope's sample and the release time: palm mute chokes the note (shorter, lower sustain), a dead note is
    /// gone in ~25 ms; ATTACK, DECAY, RELEASE moved by the modulation (× 16 or ÷ 16 at full depth).
    pub(crate) fn level(&mut self, t: &Tone, md: &modlfo::Mods, sr: f32) -> (f32, f32) {
        let (a, m) = (&self.art, self.mute);
        let (d, s) = if self.dead { (0.025, 0.0) } else { (t.d * a.decay * (1.0 - 0.85 * m), (t.s * a.sustain).min(1.0) * (1.0 - 0.9 * m)) };
        let rel = t.r * a.release * (1.0 - 0.7 * m);
        let tm = |m: f32| if m != 0.0 { 2f32.powf(4.0 * m) } else { 1.0 };
        let e = self.env.tick(t.a * a.attack * tm(md[modlfo::ATTACK]), d * tm(md[modlfo::DECAY]), s, rel * tm(md[modlfo::RELEASE]), sr);
        if !self.held { self.rn += 1; self.rel_t = self.rn as f32 / sr; }
        (e, rel)
    }

    /// The pitch: the note, its glide and slide in, the bend, the step table, the modulation, the pitch envelope and the
    /// articulation's moves (fall, dive, flutter, arpeggio), then the vibrato.
    pub(crate) fn pitch(&mut self, f: &Frame, md: &modlfo::Mods, s_note: f32, rel: f32, noise: &mut Noise) -> Pitch {
        let t = f.t;
        let a = &self.art;
        // the sound's LFO: free at RATE, or a note value of the tempo, from the note's start
        let lhz = if t.lfo_beats > 0.0 { 1.0 / (f.beat * t.lfo_beats) } else { t.vib_hz };
        let vd = t.vib_cents * a.vib + a.vib_cents;
        let (lph, lfo, vib) = if t.vib_human > 0.0 { self.vib.tick(t.vib_human, lhz, vd, a.vib_now, t.lfo_beats > 0.0, self.t, f.sr, noise) } else {
            let lph = if self.late[0] != 0.0 { (self.t * lhz + self.late[0]) * TAU } else { self.t * lhz * TAU };
            let lfo = if lhz > 0.0 { lph.sin() } else { 0.0 };
            // vibrato after a quarter second (from the start with some articulations)
            let vib = if vd <= 0.0 { 0.0 } else if a.vib_now { lfo * vd } else if self.t > 0.25 { lfo * vd * ((self.t - 0.25) * 2.0).min(1.0) } else { 0.0 };
            (lph, lfo, vib)
        };
        self.goff *= self.gk;
        self.soff *= self.sk;
        let a = &self.art;
        let mut semis = self.note as f32 + a.pitch + self.goff + self.soff + f.bend + s_note + 12.0 * md[modlfo::PITCH] + md[modlfo::FINE];
        if t.x.wind.vib > 0.0 { semis += t.x.wind.vib * f.wind[1]; }   // WIND's VIBRATO: the plate only pushes up
        if t.p_env != 0.0 { semis += t.p_env * (-self.t / t.p_decay.max(0.001)).exp(); }
        if a.fall > 0.0 && self.rel_t >= 0.0 { semis -= a.fall * (self.rel_t / rel.max(0.05)).min(1.0); }
        // a dive bomb: the whammy bar pushed down while the note is held; a whammy flutter
        if a.dive != 0.0 { semis -= a.dive * (self.t * 1000.0 / a.dive_ms.max(1.0)).min(1.0); }
        if a.flutter > 0.0 { semis += a.flutter * (self.t * a.flutter_hz * TAU).sin(); }
        // an articulation's arpeggio, on the step clock (`arp_ms` in 60 Hz frames' worth: at SPEED 60 Hz as written)
        if !a.arp.is_empty() && a.arp_ms > 0.0 { semis += a.arp[((self.t * f.srate + self.late[1]) * (1000.0 / 60.0) / a.arp_ms) as usize % a.arp.len()] as f32; }
        let base = if t.nes { nes_hz(midi_hz(semis)) } else { midi_hz(semis) };
        let vm = if vib != 0.0 { 2f32.powf(vib / 1200.0) } else { 1.0 };
        Pitch { base, vm, lfo, lph, lhz }
    }

    /// DRIFT: every copy and the filter wander on their own, gliding to a new aim every so often (at SPEED 0 about every
    /// 3 s, at 100 % about 6 times a second), as analog oscillators and players in a section do.
    pub(crate) fn drift(&mut self, t: &Tone, sr: f32, noise: &mut Noise) {
        let Drift { pitch, filter, speed, .. } = t.x.drift;
        if pitch <= 0.0 && filter <= 0.0 { return; }
        let hz = 0.3 * 20f32.powf(speed);
        self.till -= 1.0 / sr;
        if self.till <= 0.0 { for a in &mut self.aim { *a = noise.next(); } self.till = (0.6 + 0.4 * noise.next().abs()) / hz; }
        let g = 1.0 - (-TAU * hz * 0.5 / sr).exp();
        for k in 0..8 { self.drift[k] += g * (self.aim[k] - self.drift[k]); }
    }

    /// The oscillators' stereo sample: the wave sound's, the macro sound's, or the tonal ones (FM and FM 2, OSC 3 and RING,
    /// the main copies with sync, PD and DRIFT, the string, FOLD, SUB, the articulation's layer, OSC 4, noise).
    pub(crate) fn oscillators(&mut self, f: &Frame, md: &modlfo::Mods, p: &Pitch, fe: f32, sv: &StepVals, noise: &mut Noise) -> (f32, f32) {
        let (t, sr) = (f.t, f.sr);
        let (base, vm, lfo) = (p.base, p.vm, p.lfo);
        // (the instruments' tone by the note: the note as it settles)
        let tsr = if self.kn == self.note as f32 { sr } else { sr * 2f32.powf((self.kn - self.note as f32) / 12.0) };
        if t.smp.on {
            // the multi sound: its sample in place of the oscillators, at the note's pitch; VEL LEVEL: how much the velocity
            // changes the level (`amp` multiplies by it; the layers already make a soft note softer)
            let Some(m) = f.multi else { return (0.0, 0.0) };
            self.smp.env = self.env.level;
            let (l, r) = self.smp.tick(m, base * vm, &t.smp, sr);
            let g = (1.0 - t.smp.vel_level * (1.0 - self.vel.min(1.0))) / self.vel.max(0.02);
            return (l * g, r * g);
        }
        let (mut ol, mut or) = (0.0f32, 0.0f32);
        if t.wave != params::NO_WAVE {
            return self.wt.tick(t.wave as usize, &t.wctl, base * vm, sr, self.t, noise.next());
        }
        if t.model != params::NO_MODEL {
            // the macro sound: its envelope (and the velocity) push TIMBRE, fading over the decay
            let em = (-self.t / (t.d.max(0.02) * 0.7)).exp();
            let tm = (t.timbre + t.mov * em + 0.2 * (self.vel - 0.7)).clamp(0.0, 1.0);
            return self.mac.tick(t.model, base * vm, sr, tm, t.color);
        }
        let a = &self.art;
        // FM: a sine at the ratio bends every oscillator's phase (its envelope: more at the strike, a bell's or an
        // e-piano's bright start)
        let fa = (t.fm + md[modlfo::FM] + if t.fm_env > 0.0 { t.fm_env * (-self.t / t.fm_decay.max(0.001)).exp() } else { 0.0 }).max(0.0);
        // FM 2: a second sine, stacked on FM's (it bends FM's phase) or beside it
        let xt = &t.x;
        let f2a = (xt.fm2 + md[modlfo::FM2] + if xt.fm2_env > 0.0 { xt.fm2_env * (-self.t / xt.fm2_decay.max(0.001)).exp() } else { 0.0 }).max(0.0);
        let m2 = if f2a > 0.0 && a.fm > 0.0 {
            self.fm2_ph = (self.fm2_ph + (base * xt.fm2_ratio / sr).min(0.45)).fract();
            (self.fm2_ph * TAU).sin() * f2a * a.fm * 0.8 * (0.4 + 0.6 * self.vel)
        } else { 0.0 };
        // FEEDBACK: FM's sine bends its own phase by what it just put out (smoothed, as on the DX7, so it doesn't chatter):
        // sine → saw-like → noise
        let fbk = (xt.fm_fb + md[modlfo::FEEDBACK]).clamp(0.0, 1.0);
        let fm = if fa > 0.0 && a.fm > 0.0 {
            self.fm_ph = (self.fm_ph + (base * t.fm_ratio / sr).min(0.45)).fract();
            let y = ((self.fm_ph + if xt.fm2_stack { m2 } else { 0.0 }) * TAU + fbk * std::f32::consts::PI * self.fm_y).sin();
            self.fm_y = 0.5 * (y + self.fm_y);
            y * fa * a.fm * 0.8 * (0.4 + 0.6 * self.vel)
        } else { 0.0 } + if xt.fm2_stack { 0.0 } else { m2 };
        let pdv = (xt.pd + md[modlfo::PD]).clamp(0.0, 1.0);
        let pw0 = sv.duty.unwrap_or(t.pw);
        let pw = if t.pwm > 0.0 || md[modlfo::PW] != 0.0 { (pw0 + 0.45 * t.pwm * lfo + 0.45 * md[modlfo::PW]).clamp(0.05, 0.95) } else { pw0 };
        let w1 = sv.wave.unwrap_or(t.w1);
        // OSC 3 first: RING multiplies the main wave by it
        let Osc3 { oct, level: lvl, wave: w3 } = t.o3;
        let lvl = (lvl + md[modlfo::OSC3]).clamp(0.0, 1.0);
        let ring = (t.ring + md[modlfo::RING]).clamp(0.0, 1.0);
        let o3x = if lvl > 0.0 || ring > 0.0 {
            let f3 = base * 2f32.powf(oct) * vm;
            if is_noise(w3) {
                let adv = self.ph3 + f3 * noise_clocks(w3) / sr;
                self.ph3 = adv.fract();
                lfsr_step(&mut self.lfsr3, (adv as u32).min(64), w3 == 7)
            } else {
                let dt = (f3 / sr).min(0.45);
                let x = osc(w3, (self.ph3 + fm).rem_euclid(1.0), dt, pw, tsr);
                self.ph3 = (self.ph3 + dt).fract();
                x
            }
        } else { 0.0 };
        // hard sync: each copy's wave restarts with its master (the copy's own pitch)
        let sync = (t.sync + a.sync + 36.0 * md[modlfo::SYNC] + if t.sync_env > 0.0 { t.sync_env * fe } else { 0.0 }).max(0.0);
        let ratio = if sync > 0.0 { 2f32.powf(sync / 12.0) } else { 1.0 };
        if self.watch { self.seen = Seen { fa, f2a, sync, pw, wave: w1 as f32, ..self.seen }; }
        let played = w1 == params::STRING || w1 >= params::PHYS0;
        let copies = if played { 0 } else { t.uni as usize };
        if w1 == params::STRING {
            let bright = (0.3 + 0.65 * self.vel.min(1.0)) * (1.0 - 0.6 * self.mute);
            let (x, _) = self.mac.tick(macro_osc::PLUCK, base * vm, sr, bright, t.pw);
            ol += x * STRING_LVL; or += x * STRING_LVL;
        } else if played {
            // the bowed strings and the reeds: the harder, the more weight on the bow (the breath, where there is one)
            let press = f.wind[0] * (0.35 + 0.65 * self.vel.min(1.0));
            let x = self.phys.tick((w1 - params::PHYS0) as usize, base * vm, sr, press, noise.next());
            ol += x; or += x;
        }
        let dp = xt.drift.pitch;
        for k in 0..copies {
            let Spread { ratio: r, l: gl, r: gr } = t.spread[k];
            // DETUNE moved: each copy by its place in the spread, ±50 cents at the edges
            let dm = if md[modlfo::DETUNE] != 0.0 && t.uni > 1 { 2f32.powf((2.0 * k as f32 / (t.uni - 1) as f32 - 1.0) * 50.0 * md[modlfo::DETUNE] / 1200.0) } else { 1.0 };
            // DRIFT: up to ±15 cents a copy (linear is close enough so near 1)
            let dm = if dp > 0.0 { dm * (1.0 + 0.008_67 * dp * self.drift[k]) } else { dm };
            let fq = base * r * vm * dm;
            let x = if is_noise(w1) {
                // the NES noise: its register clocked by the phase, the note setting the clock
                let adv = self.ph[k] + fq * noise_clocks(w1) / sr;
                self.ph[k] = adv.fract();
                lfsr_step(&mut self.lfsr[k], (adv as u32).min(64), w1 == 7)
            } else {
                let dt = (fq * ratio / sr).min(0.45);
                let p = self.ph[k];
                let q = (p + fm).rem_euclid(1.0);
                // PD: the phase bent (its anti-aliasing told how much faster it runs)
                let x = if pdv > 0.0 { let (q, s) = pd(q, pdv); osc(w1, q, (dt * s).min(0.45), pw, tsr) } else { osc(w1, q, dt, pw, tsr) };
                if sync > 0.0 {
                    let dm = (fq / sr).min(0.45);
                    let mp = self.mph[k] + dm;
                    if mp >= 1.0 { self.mph[k] = mp - 1.0; self.ph[k] = (self.mph[k] / dm * dt).fract(); } else { self.mph[k] = mp; self.ph[k] = (p + dt).fract(); }
                } else { self.ph[k] = (p + dt).fract(); }
                x
            };
            ol += x * gl; or += x * gr;
        }
        if ring > 0.0 { let m = 1.0 - ring + ring * o3x; ol *= m; or *= m; }
        // FOLD: the main wave into the folder; then the sub oscillator, clean under it
        let fo = (xt.fold + md[modlfo::FOLD]).clamp(0.0, 1.0);
        if fo > 0.0 { (ol, or) = (fold(ol, fo), fold(or, fo)); }
        let sl = (xt.sub + md[modlfo::SUB]).clamp(0.0, 1.0);
        if self.watch { self.seen = Seen { fold: fo, pd: pdv, sub: sl, ..self.seen }; }
        if sl > 0.0 {
            let dt = (base * 2f32.powf(xt.sub_oct) * vm / sr).min(0.45);
            let x = wave(xt.sub_wave, self.sph, dt, 0.5) * sl * 0.6;
            self.sph = (self.sph + dt).fract();
            ol += x; or += x;
        }
        // an articulation's layer: the main wave again, some semitones away
        if a.layer > 0.0 {
            let dt = (base * 2f32.powf(a.layer_st / 12.0) * vm / sr).min(0.45);
            let x = osc(w1, (self.ph[7] + fm).rem_euclid(1.0), dt, pw, tsr) * a.layer * 0.5;
            self.ph[7] = (self.ph[7] + dt).fract();
            ol += x; or += x;
        }
        if lvl > 0.0 { let x = o3x * lvl * std::f32::consts::FRAC_1_SQRT_2; ol += x; or += x; }
        // OSC 4: one more oscillator, an interval from the note (the Matriarch's fourth: fifths, octaves)
        let Osc4 { level: l4, wave: w4, interval: st4 } = xt.osc4;
        if l4 > 0.0 {
            let dt = (base * 2f32.powf(st4 / 12.0) * vm / sr).min(0.45);
            let x = wave(w4, (self.ph4 + fm).rem_euclid(1.0), dt, pw) * l4 * std::f32::consts::FRAC_1_SQRT_2;
            self.ph4 = (self.ph4 + dt).fract();
            ol += x; or += x;
        }
        let nl = (t.noise + a.noise + md[modlfo::NOISE]).max(0.0);
        if nl > 0.0 { let x = noise.next() * nl * 0.5; ol += x; or += x; }
        (ol, or)
    }

    /// The filter's cutoff (Hz): CUTOFF and its envelope (by the velocity), darker muted, KEY tracking from middle C, DRIFT,
    /// the step table, the LFO, an articulation's sweep, the modulation.
    pub(crate) fn cutoff(&self, f: &Frame, md: &modlfo::Mods, fe: f32, lfo: f32, s_cut: f32) -> f32 {
        let (t, a, m) = (f.t, &self.art, self.mute);
        let (cut, fenv) = if self.dead { (t.cutoff * 0.5, t.fenv * 0.25) } else { (t.cutoff * a.cutoff * (1.0 - 0.6 * m), t.fenv * a.fenv * (1.0 - 0.7 * m)) };
        let mut fc = cut + fenv * self.vel.min(1.0) * fe;
        // KEY: the filter follows the note (from middle C; FILTER 2 doesn't, as on the Digitakt)
        let kt = if t.key > 0.0 { 2f32.powf((self.kn - 60.0) / 12.0 * t.key) } else { 1.0 };
        fc *= kt;
        let dfl = t.x.drift.filter;
        if dfl > 0.0 { fc *= (0.35 * dfl * self.drift[7]).exp(); }   // DRIFT: up to half an octave
        if s_cut != 0.0 { fc *= 2f32.powf(s_cut / 12.0); }
        if t.lfo_cut > 0.0 { fc *= 2f32.powf(2.0 * t.lfo_cut * lfo); }
        if a.sweep != 0.0 { fc *= 2f32.powf(a.sweep * (1.0 - (-self.t / (a.sweep_ms / 1000.0).max(0.001)).exp())); }
        if t.x.wind.cut > 0.0 { fc *= 2f32.powf(t.x.wind.cut * WindSet::open(f.wind[0])); }   // WIND: the breath opens it
        if f.edge > 0.0 { fc *= 2f32.powf(EDGE_OCT * f.edge); }
        if md[modlfo::CUTOFF] != 0.0 { fc *= 2f32.powf(4.0 * md[modlfo::CUTOFF]); }
        fc.clamp(20.0, f.sr * 0.45)
    }

    /// The level: the envelope by the velocity and the step table, an articulation's tremolo, TREMOLO, the modulation.
    pub(crate) fn amp(&self, t: &Tone, md: &modlfo::Mods, e: f32, s_vol: f32, p: &Pitch, edge: f32) -> f32 {
        let a = &self.art;
        let mut amp = e * self.vel * s_vol;
        if a.trem > 0.0 { amp *= 1.0 - a.trem * (self.t * a.trem_hz).fract(); }   // each dip ends in a fresh pick
        if edge > 0.0 { amp *= 1.0 + EDGE_AMP * edge; }
        if t.trem > 0.0 && p.lhz > 0.0 { amp *= 1.0 - t.trem * (0.5 - 0.5 * p.lph.cos()); }   // full at the strike, then pulsing
        if md[modlfo::LEVEL] != 0.0 { amp *= (1.0 + md[modlfo::LEVEL]).max(0.0); }
        amp
    }

    /// BREATH: noise through a band-pass (TONE, following the note by KEY), on its own envelope, after the filter: a
    /// flute's air, a bow's hiss, a singer's breath (None: off).
    pub(crate) fn breath(&mut self, t: &Tone, md: &modlfo::Mods, rel: f32, sr: f32, noise: &mut Noise) -> Option<f32> {
        let b = t.x.breath;
        let bl = (b.level + md[modlfo::BREATH]).clamp(0.0, 1.0);
        if bl <= 0.0 { return None; }
        let be = self.benv.tick(b.attack, b.decay, b.sustain, rel, sr);
        let bhz = (b.tone * 2f32.powf((self.kn - 60.0) / 12.0 * b.key)).clamp(40.0, sr * 0.45);
        if self.bfg.0 != bhz { self.bfg = (bhz, (std::f32::consts::PI * bhz / sr).tan()); }   // the same while the note plays
        let n = self.bf.run(noise.next(), self.bfg.1, 2.0 - 1.9 * b.focus, 1);
        Some(n * bl * be * self.vel.min(1.0) * (0.6 + 1.4 * b.focus))
    }

    /// The articulation's transient, after the filter (bright): pick, slap, key click (None: none now).
    pub(crate) fn click(&self, noise: &mut Noise) -> Option<f32> {
        let a = &self.art;
        if a.click <= 0.0 || self.t >= a.click_ms * 0.008 { return None; }
        Some(a.click * self.vel.min(1.0) * (-self.t / (a.click_ms / 1000.0).max(0.0002)).exp()
            * (0.5 * noise.next() + 0.5 * (self.t * a.click_hz * TAU).sin()))
    }

    /// What follows the note and the velocity, a sample nearer to them (there already: nothing).
    pub(crate) fn settle_note(&mut self, sr: f32) {
        let (n, k) = (self.note as f32, 1.0 / (SETTLE * sr));
        if self.kn != n { self.kn += (n - self.kn) * k; if (n - self.kn).abs() < 0.01 { self.kn = n; } }
        if self.vel != self.vel_to { self.vel += (self.vel_to - self.vel) * k; if (self.vel - self.vel_to).abs() < 1e-3 { self.vel = self.vel_to; } }
    }

    /// A sample on: its clocks (counted in samples, so they never drift).
    pub(crate) fn tick_time(&mut self, sr: f32) {
        (self.tn, self.ftn) = (self.tn + 1, self.ftn + 1);
        (self.t, self.ft) = (self.tn as f32 / sr, self.ftn as f32 / sr);
    }
}

/// HUMAN (2026-11-26): a player's vibrato rather than an LFO's. Each note gets its own rate (±7 %), depth (±20 %), onset
/// (the quarter second ±50 %) and starting phase; while it holds, rate (±6 %) and depth (±25 %) wander, gliding to new aims
/// a few times a second; it starts up to 15 % slow and swells in smoothly (smoothstep, not a line). All by HUMAN's amount;
/// the sound's LFO (PWM, FILTER, TREMOLO) rides the same phase. At 0 the vibrato is the plain one, as before.
#[derive(Clone, Copy, Default)]
pub(crate) struct Vib {
    /// phase (0..1); seconds since its onset clock started; this note's rate and depth (× the setting; 0: not set up yet)
    /// and its onset delay (s); the wander (rate, depth: -1..1), where it heads, seconds till a new aim
    ph: f32, t: f32, rate: f32, depth: f32, delay: f32, w: [f32; 2], aim: [f32; 2], till: f32,
}

impl Vib {
    /// A note struck: its own vibrato from four random values (-1..1). (A legato or mono note slides on the same voice and
    /// keeps the one it has.)
    pub fn strike(&mut self, human: f32, r: [f32; 4]) {
        *self = if human <= 0.0 { Vib::default() } else {
            Vib { ph: human * (0.5 + 0.5 * r[0]), t: 0.0, rate: 1.0 + 0.07 * human * r[1], depth: 1.0 + 0.2 * human * r[2],
                delay: 0.25 * (1.0 + 0.5 * human * r[3]), w: [0.0; 2], aim: [0.0; 2], till: 0.0 }
        };
    }

    /// Where it is, for the SOUNDS page: its phase (0..1) and how far its swell has come (0..1); None before its first sample.
    pub fn now(&self, vib_now: bool) -> Option<(f32, f32)> {
        if self.rate == 0.0 { return None; }
        let s = if vib_now { 1.0 } else { ((self.t - self.delay) * 2.0).clamp(0.0, 1.0) };
        Some((self.ph, s * s * (3.0 - 2.0 * s)))
    }

    /// A sample: the LFO's phase (radians) and value, and the vibrato (cents). `hz` the LFO's rate, `cents` the depth,
    /// `now` from the strike (an articulation's), `synced` the rate a note value of the tempo (kept: only the depth
    /// wanders), `voice_t` the note's age (HUMAN turned up while it plays: it starts from where the plain one is).
    #[allow(clippy::too_many_arguments)]
    pub fn tick(&mut self, human: f32, hz: f32, cents: f32, now: bool, synced: bool, voice_t: f32, sr: f32, noise: &mut Noise) -> (f32, f32, f32) {
        if self.rate == 0.0 { *self = Vib { ph: (voice_t * hz).fract(), t: voice_t, rate: 1.0, depth: 1.0, delay: 0.25, ..Vib::default() }; }
        self.till -= 1.0 / sr;
        if self.till <= 0.0 { self.aim = [noise.next(), noise.next()]; self.till = 0.25 + 0.25 * noise.next().abs(); }
        let g = 12.6 / sr;   // the wander glides at about 2 Hz
        for k in 0..2 { self.w[k] += g * (self.aim[k] - self.w[k]); }
        let swell = if now { 1.0 } else { let s = ((self.t - self.delay) * 2.0).clamp(0.0, 1.0); s * s * (3.0 - 2.0 * s) };
        let rate = if synced { hz } else { hz * self.rate * (1.0 + 0.06 * human * self.w[0]) * (1.0 - 0.15 * human * (1.0 - swell)) };
        let lph = self.ph * TAU;
        self.ph = (self.ph + rate / sr).fract();
        if self.t < 10.0 { self.t += 1.0 / sr; }   // only the swell reads it
        let lfo = if hz > 0.0 { lph.sin() } else { 0.0 };
        let vib = if cents <= 0.0 { 0.0 } else { lfo * cents * swell * self.depth * (1.0 + 0.25 * human * self.w[1]) };
        (lph, lfo, vib)
    }
}

/// What a voice's filters are set to this sample (PARA: the newest voice's, for the channel's one filter): `g` = tan(π fc / sr)
/// left and right (SPACING: apart), `k` = 2 - 2 res, and FILTER 2's BASE (Hz), WIDTH (octaves) and whether it does anything.
#[derive(Clone, Copy)]
pub(crate) struct FiltSet { pub g: (f32, f32), pub k: f32, pub fc: f32, pub res: f32, pub bhz: f32, pub bwid: f32, pub bw_on: bool }

impl FiltSet {
    pub fn of(t: &Tone, md: &modlfo::Mods, fc: f32, sr: f32) -> FiltSet {
        // SPACING: the left filter lower, the right higher (the Matriarch's stereo filters)
        let sp = t.x.space;
        let g = if sp != 0.0 {
            let side = |o: f32| (std::f32::consts::PI * (fc * 2f32.powf(o)).clamp(20.0, sr * 0.45) / sr).tan();
            (side(-0.5 * sp), side(0.5 * sp))
        } else { let g = (std::f32::consts::PI * fc / sr).tan(); (g, g) };
        let res = (t.res + 0.95 * md[modlfo::RESO]).clamp(0.0, 0.95);
        // FILTER 2: BASE and WIDTH moved by the modulation
        let bhz = if md[modlfo::BASE] != 0.0 { t.bw.base * 2f32.powf(4.0 * md[modlfo::BASE]) } else { t.bw.base };
        let bwid = (t.bw.width + 5.0 * md[modlfo::WIDTH]).clamp(0.0, 10.0);
        FiltSet { g, k: 2.0 - 2.0 * res, fc, res, bhz, bwid, bw_on: bhz > 20.5 || bwid < 9.9 }
    }
}

/// A voice's filters, and PARA's one on the channel: the filter by TYPE (two state-variable filters a side, the comb) and
/// FILTER 2 (a high pass at BASE and a low pass WIDTH octaves above), after the filter (ROUTE post: what is left of the sound
/// bounded) or before it (pre, the Digitakt's place: what goes into the filter, so its resonance still rings).
#[derive(Clone, Default)]
pub(crate) struct Filters { f: [Svf; 2], f2: [Svf; 2], comb: Comb, bw: BaseWidth }

impl Filters {
    /// With the comb's buffer (a period of 20 Hz), made now: nothing is allocated while playing.
    pub fn new(sr: f32) -> Filters { Filters { comb: Comb::new(sr), ..Filters::default() } }
    /// Silent (the comb too, when `comb`), its buffer kept.
    pub fn clear(&mut self, comb: bool) {
        (self.f, self.f2, self.bw) = ([Svf::default(); 2], [Svf::default(); 2], BaseWidth::default());
        if comb { self.comb.clear(); }
    }
    /// FILTER 2 when its ROUTE is pre (else the sound as it is).
    pub fn pre(&mut self, x: (f32, f32), t: &Tone, s: &FiltSet, sr: f32) -> (f32, f32) {
        if s.bw_on && t.bw_pre { self.bw.run(x, s.bhz, s.bwid, sr) } else { x }
    }
    /// The filter, then FILTER 2 when its ROUTE is post.
    pub fn run(&mut self, x: (f32, f32), t: &Tone, s: &FiltSet, sr: f32) -> (f32, f32) {
        let y = self.main(x, t.ftype, s, sr);
        if s.bw_on && !t.bw_pre { self.bw.run(y, s.bhz, s.bwid, sr) } else { y }
    }
    /// The filter by TYPE (`params::FILTERS`): the state-variable filter's low, band, high, notch and peak; LOW 4 two low passes
    /// in a row (24 dB an octave, the resonance on the first); LEGACY LP / HP driven into the filter and out of it, rougher and
    /// ringing more; COMB + / − (`Comb`) at the cutoff; EQ a bell at the cutoff, RESONANCE its gain (50 %: none, below cuts,
    /// above boosts, ±18 dB); LADDER Moog's four poles (`ladder`). The combs take `fc` (SPACING doesn't move them).
    fn main(&mut self, (l, r): (f32, f32), ty: u8, s: &FiltSet, sr: f32) -> (f32, f32) {
        let ((g, gr), k, res) = (s.g, s.k, s.res);
        let (f, f2) = (&mut self.f, &mut self.f2);
        match ty {
            5 => (f2[0].run(f[0].run(l, g, k, 0), g, 1.2, 0), f2[1].run(f[1].run(r, gr, k, 0), gr, 1.2, 0)),
            6 | 7 => {
                let kk = 2.0 - 2.0 * (res * 1.04).min(0.985);
                let mode = if ty == 6 { 0 } else { 2 };
                (sat(f[0].run(sat(l * 1.5) / 1.5, g, kk, mode) * 1.2) / 1.2, sat(f[1].run(sat(r * 1.5) / 1.5, gr, kk, mode) * 1.2) / 1.2)
            }
            8 | 9 => self.comb.tick(l, r, s.fc, res, if ty == 8 { 1.0 } else { -1.0 }, sr),
            10 => {
                // RESONANCE as the bell's gain: 0 cuts 18 dB, 50 % flat, its top (0.95 once clamped) boosts 18 dB
                let db = if res <= 0.5 { -18.0 + 36.0 * res } else { 18.0 * (res - 0.5) / 0.45 };
                (f[0].bell(l, g, db), f[1].bell(r, gr, db)) }
            11 => {
                let ([fl, fr], [fl2, fr2]) = (f, f2);
                (ladder(fl, fl2, l, g, res), ladder(fr, fr2, r, gr, res))
            }
            _ => (f[0].run(l, g, k, ty), f[1].run(r, gr, k, ty)),
        }
    }
}

/// What a new note brings to the voice that plays it (`Chan::note_on` draws its random values, in their old order).
pub(crate) struct Strike {
    pub note: u8, pub vel: f32, pub art: Art,
    /// where a glide starts (semitones from the note), the channel's palm mute and dead note
    pub goff: f32, pub mute: f32, pub dead: bool,
    /// the LFOs' held values (MODE hold) and random values, the note's random value, DRIFT / PHASE's, HUMAN's
    pub lhold: [f32; 3], pub lrnd: [f32; 3], pub nrnd: f32, pub seeds: [f32; 16], pub vib: [f32; 4],
    /// the filter envelope's clock (ENV RESET off: the newest note's), the synth's note count
    pub ft0: (f32, u64), pub clock: u64,
}

impl Voice {
    /// Strike a note: a voice that was silent starts clean (phases, filters, FX), one still sounding keeps them; the envelopes
    /// start again; the wave, string and macro sounds are struck too.
    pub(crate) fn strike(&mut self, s: Strike, t: &Tone, sr: f32) {
        let v = self;
        v.goff = s.goff;
        v.gk = fall_coef(t.glide, sr);
        (v.soff, v.sk) = (s.art.scoop, fall_coef(s.art.scoop_ms / 1000.0 / 3.0, sr));
        (v.mute, v.dead, v.art, v.rel_t) = (s.mute, s.dead, s.art, -1.0);
        v.xf = Default::default();
        let fresh = !v.env.active();
        v.vib.strike(t.vib_human, s.vib);
        v.note = s.note; v.held = true; v.vel_to = s.vel; v.age = s.clock; (v.t, v.tn) = (0.0, 0);
        v.late = [0.0; 2];
        (v.lph, v.lrnd, v.lhold, v.at, v.nrnd) = ([0.0; 3], s.lrnd, s.lhold, 0.0, s.nrnd);
        let seeds = s.seeds;
        if fresh {
            (v.kn, v.vel) = (s.note as f32, s.vel);
            v.ph = PH0; v.ph3 = 0.66; v.mph = [0.0; 7]; v.fl.clear(t.ftype >= 8);
            (v.fx_n, v.fx_v) = (0.0, (0.0, 0.0));
            (v.fm_y, v.fm2_ph, v.sph, v.ph4) = (0.0, 0.0, 0.0, 0.4);
            v.bf = Svf::default();
            if t.x.drift.random_phase { for k in 0..8 { v.ph[k] = 0.5 + 0.5 * seeds[k]; } v.ph3 = 0.5 + 0.5 * seeds[8]; v.ph4 = 0.5 + 0.5 * seeds[9]; }
        }
        v.env.trigger();
        for e in &mut v.menv { e.trigger(); }
        v.benv.trigger();
        if fresh && (t.x.drift.pitch > 0.0 || t.x.drift.filter > 0.0) {
            for k in 0..8 { (v.drift[k], v.aim[k]) = (seeds[k], seeds[k + 8]); }
            v.till = 0.3;
        }
        (v.ft, v.ftn) = s.ft0;
        let seed = (s.clock as u32).wrapping_mul(7919);
        if t.wave != params::NO_WAVE { v.wt.strike(fresh, seed); }
        // the plucked string: picked where PULSE WIDTH says, brighter the harder (a palm-muted one duller)
        if t.w1 == params::STRING && t.model == params::NO_MODEL {
            let bright = (0.3 + 0.65 * s.vel.min(1.0)) * (1.0 - 0.6 * v.mute);
            v.mac.strike(macro_osc::PLUCK, fresh, midi_hz(s.note as f32), sr, bright, t.pw, seed);
        }
        if t.w1 >= params::PHYS0 && t.model == params::NO_MODEL { v.phys.strike(fresh); }
        if t.model != params::NO_MODEL {
            let tm = (t.timbre + t.mov + 0.2 * (s.vel - 0.7)).clamp(0.0, 1.0);
            v.mac.strike(t.model, fresh, midi_hz(s.note as f32), sr, tm, t.color, seed);
        }
    }
}
