//! The built-in sounds, an optional add-on: it listens to MIDI (the same messages a MIDI synth would
//! get) and renders stereo audio. Synthesis only, no samples. Each of the 16 MIDI channels can play one
//! patch: lead, guitar, bass or drums. Per channel: amp-style distortion, cabinet / tone filters and a
//! tempo-synced delay; one reverb for all. No dependencies.
//!
//! The building blocks are textbook ones: band-limited (polyBLEP) saw and square oscillators, Cytomic's
//! trapezoidal state-variable filter, RBJ biquads, a soft clipper run at twice the sample rate, Freeverb
//! (Jezar's public-domain design) and 808-style drums (pitch-swept sine kick, tone + noise snare,
//! six detuned square waves for the metal of hats and cymbals).

mod dsp;
mod drums;
mod reverb;
mod params;
mod macro_osc;
mod beside;
pub use beside::Beside;
mod blown;
pub use blown::Blown;
mod wavetable;
mod presets;
mod steps;
mod modlfo;
mod inst;
mod voice;
mod xfade;
pub mod multi;
mod phys;
mod capture;
pub use capture::{capture_render, capture_song};

pub use params::params;
pub use presets::articulations;
use presets::{Art, PLAIN};

use dsp::*;
use drums::Kit;
use noteline_core::delays;
use reverb::Reverb;

/// What a channel plays.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Patch { Off, Lead, Guitar, Bass, Drums, Clean, Fretless, Synth, Macro, Wave, Chip, Keys, Multi, Wind }

impl Patch {
    /// By the name the song uses (`SOUNDS` in noteline-core): "lead", "guitar", "bass", "drums".
    pub fn from_name(s: &str) -> Patch {
        match s {
            "lead" => Patch::Lead, "guitar" => Patch::Guitar, "bass" => Patch::Bass, "drums" => Patch::Drums,
            "clean" => Patch::Clean, "fretless" => Patch::Fretless, "synth" => Patch::Synth, "macro" => Patch::Macro, "wave" => Patch::Wave,
            "chip" => Patch::Chip, "keys" => Patch::Keys, "multi" => Patch::Multi, "wind" => Patch::Wind, _ => Patch::Off,
        }
    }
}

const POLY: usize = 8;

/// The sound of a tonal patch: oscillators, filter, envelope, then the channel's amp and effects.
#[derive(Clone, Copy)]
pub(crate) struct Tone {
    /// the main wave (`params::WAVES`) in `uni` copies (0: none, the macro / wave / drum sounds); `spread`: each
    /// copy's frequency ratio (its detune) and left / right gains (its place in the width, with its level)
    w1: u8, uni: u8, spread: [Spread; 7],
    /// OSC 3; white noise level (0..1)
    o3: Osc3, noise: f32,
    /// hard sync of the main copies (semitones, and more at the start falling with the filter envelope); a pitch
    /// envelope (semitones, falling in `p_decay` s); the LFO (at `vib_hz`) on the pulse width and the cutoff (0..1)
    sync: f32, sync_env: f32, p_env: f32, p_decay: f32, pwm: f32, lfo_cut: f32,
    /// MONO: one voice, a note played while another is held slides over (in `glide`), letting go goes back to the
    /// newest still held; the LFO's cycle in beats (0: free, at `vib_hz`); TREMOLO: the LFO dips the level by this
    /// (0..1); FM's envelope: this much more amount at the strike, gone in `fm_decay` s
    mono: bool, lfo_beats: f32, trem: f32, fm_env: f32, fm_decay: f32,
    /// the pulse wave's width (0..1); the filter type (low, band, high); FM: a sine at `fm_ratio` × the
    /// note bends every oscillator's phase by up to `fm` (0..1)
    pw: f32, ftype: u8, fm: f32, fm_ratio: f32,
    /// chorus; compression 0..1 (after the amp)
    chorus: ChorusSet, comp: f32,
    /// glide (portamento) between legato notes, seconds (0: none)
    glide: f32,
    cutoff: f32, fenv: f32, fdecay: f32, res: f32,
    a: f32, d: f32, s: f32, r: f32,
    vib_hz: f32, vib_cents: f32,
    /// VIBRATO's HUMAN (0..1): each note's vibrato its own and wandering, as a player's (`voice::Vib`)
    vib_human: f32,
    /// the channel's amp: high-pass before, drive, mid scoop (dB at Hz), presence (dB at Hz), low-pass after (cabinet)
    pre_hp: f32, drive: f32, scoop: Bell, presence: Bell, cab_lp: f32,
    /// level after the amp, and the channel's place left (-1) to right (1)
    gain: f32, pan: f32,
    /// delay: mix, feedback, time in beats; reverb send
    delay: DelaySet, delay2: SecondDelay, delay_beats: f32, delay_free: f32, send: f32,
    /// the macro sound (`macro_osc`): its model (`params::NO_MODEL` for the other sounds), TIMBRE and
    /// COLOR (0..1), how far the envelope moves TIMBRE (-1..1), crush (0..1)
    model: u8, timbre: f32, color: f32, mov: f32, crush: f32,
    /// the wave sound (`wavetable`): its preset (`params::NO_WAVE` for the other sounds) and what the page sets on it
    wave: u8, wctl: wavetable::WaveCtl,
    /// RING: the main wave times OSC 3's (0..1); FILTER 2, each voice's second filter: a high pass at `bw.0` Hz and a
    /// low pass `bw.1` octaves above it, after the filter (`bw_pre`: before it); KEY: the filter follows the note (0..1: an
    /// octave an octave)
    ring: f32, bw: Band, bw_pre: bool, key: f32,
    /// STEPS: the table (`steps::STEPS`), its SPEED, CHORD (0 off, else how held notes take turns), NES (its pitches
    /// and its mix); the delay's MODE (`params::DELAY_MODES`)
    table: u8, speed: u8, chord: u8, nes: bool, d_mode: u8,
    /// DOUBLE: a second take on the right (0..1); GATE: the noise gate's threshold (0 off .. 1)
    double: f32, gate: f32,
    /// the three LFOs (`modlfo`); the velocity and the aftertouch sent to a setting (destination, depth -1..1)
    lfo: [modlfo::Lfo; 3], vel_mod: Route, at_mod: Route,
    /// the three modulation envelopes; the filter envelope's DELAY (s) and RESET
    menv: [modlfo::Env; 3], fdel: f32, freset: bool,
    /// FX: bit reduction, sample-rate reduction, overdrive (0..1), and which of them go before the filter, on each voice
    /// (bits 1, 2, 4; else after it, on the channel)
    bits: f32, srr: f32, od: f32, pre: u8,
    /// 2026-11-25: FM feedback, FM 2, TIMBRE, the other modulation sources, the phaser and the flanger (`Extra`)
    x: Extra,
    /// 2026-11-28: the multi sound's SAMPLE / PLAY settings (`on`: a multisample plays in place of the oscillators)
    smp: multi::play::SmpSet,
}

/// The tonal sounds' newer settings (none on the macro, wave and drum sounds: `NO_EXTRA`).
#[derive(Clone, Copy)]
pub(crate) struct Extra {
    /// FM's sine fed back into its own phase (0..1: sine → saw-like → noisy)
    fm_fb: f32,
    /// FM 2: a second sine at `fm2_ratio` × the note, `fm2` deep (plus `fm2_env` at the strike, gone in `fm2_decay` s);
    /// stacked on FM's sine (a chain: it bends FM's phase) or beside it (both bend the oscillators)
    fm2: f32, fm2_ratio: f32, fm2_stack: bool, fm2_env: f32, fm2_decay: f32,
    /// TIMBRE: the main wave into a folder, its phase bent (PD), a sub oscillator (level, octaves down, `dsp::wave`)
    fold: f32, pd: f32, sub: f32, sub_oct: f32, sub_wave: u8,
    /// MOD 2: the note, a random value per note, CC 1
    key_mod: Route, rnd_mod: Route, mw_mod: Route,
    /// the phaser and the flanger, after the amp; WAH before the amp; ROTARY after the chorus
    phaser: PhaserSet, flanger: FlangerSet, wah: WahSet, rotary: RotarySet,
    /// 2026-11-25, the Matriarch's: OSC 4; PARA: the voices through the channel's one filter, the newest note's cutoff and
    /// envelope driving it; SPACING: the left filter half this many octaves down, the right half up; the delay as a BBD
    osc4: Osc4, para: bool, space: f32, bbd: Bbd,
    /// then: FORMANT on the channel, DRIFT and BREATH on each voice
    formant: FormantSet, drift: Drift, breath: Breath,
    /// 2026-12-23: what a wind controller's breath and thumb plate do
    wind: WindSet,
    /// BODY, in the amp: a guitar's and its speaker's, the same whatever note is played: full up to `hz`, `db` less from there on
    body: Bell,
}
pub(crate) const NO_EXTRA: Extra = Extra {
    fm_fb: 0.0, fm2: 0.0, fm2_ratio: 1.0, fm2_stack: true, fm2_env: 0.0, fm2_decay: 0.3,
    fold: 0.0, pd: 0.0, sub: 0.0, sub_oct: -1.0, sub_wave: 1,
    key_mod: Route::OFF, rnd_mod: Route::OFF, mw_mod: Route::OFF,
    phaser: PhaserSet { mix: 0.0, rate: 0.5, depth: 0.7, fb: 0.4 }, flanger: FlangerSet { mix: 0.0, rate: 0.25, depth: 0.6, fb: 0.5, time: 0.002 },
    wah: WahSet { mix: 0.0, sens: 0.6, base: 300.0, range: 3.0, reso: 0.65, mode: 0 }, rotary: RotarySet { mix: 0.0, speed: 0.0, depth: 0.7, width: 0.8 },
    osc4: Osc4 { level: 0.0, wave: 0, interval: 7.0 }, para: false, space: 0.0, bbd: Bbd { tone: 1.0, spread: 0.0, wow: 0.0, drive: 0.0 },
    formant: FormantSet { mix: 0.0, vowel: 0.0, shift: 0.0, reso: 0.5 }, drift: Drift { pitch: 0.0, filter: 0.0, speed: 0.3, random_phase: false },
    breath: Breath { level: 0.0, tone: 2500.0, focus: 0.3, key: 0.5, attack: 0.02, decay: 0.3, sustain: 0.3 },
    wind: WindSet { level: 0.0, drive: 0.0, cut: 0.0, vib: 0.0, edge: 0.0, to: Route::OFF }, body: Bell { db: 0.0, hz: 1180.0 },
};

/// A bell in the amp's EQ: its gain (dB) at a frequency (Hz).
#[derive(Clone, Copy)]
pub(crate) struct Bell { pub db: f32, pub hz: f32 }
/// The channel's delay: how much of it is heard (0..1, ON included) and its feedback (0..1).
#[derive(Clone, Copy)]
pub(crate) struct DelaySet { pub mix: f32, pub fb: f32, /** STEP BACK: how much softer the echoes are while notes follow each other (0..1) */ pub duck: f32 }
/// FILTER 2's settings: the high pass at BASE (Hz), the low pass WIDTH octaves above it.
#[derive(Clone, Copy)]
pub(crate) struct Band { pub base: f32, pub width: f32 }

/// A modulation source sent to a setting: where (`modlfo::DESTS`, 0: nowhere) and how far (-1..1).
#[derive(Clone, Copy)]
pub(crate) struct Route { pub dest: u8, pub depth: f32 }
impl Route { pub const OFF: Route = Route { dest: 0, depth: 0.0 }; }
/// One copy of the main wave (UNISON): its frequency ratio (the detune) and its left / right gains (its place and level).
#[derive(Clone, Copy)]
pub(crate) struct Spread { pub ratio: f32, pub l: f32, pub r: f32 }
impl Spread { pub const NONE: Spread = Spread { ratio: 1.0, l: 0.0, r: 0.0 }; }
/// OSC 3: octaves from the note, level (0..1), wave (`dsp::wave`).
#[derive(Clone, Copy)]
pub(crate) struct Osc3 { pub oct: f32, pub level: f32, pub wave: u8 }
/// OSC 4: level (0..1), wave (`dsp::wave`), semitones from the note (FINE as a fraction).
#[derive(Clone, Copy)]
pub(crate) struct Osc4 { pub level: f32, pub wave: u8, pub interval: f32 }
/// CHORUS: mix (0..1), rate (Hz), depth (0..1).
#[derive(Clone, Copy)]
pub(crate) struct ChorusSet { pub mix: f32, pub rate: f32, pub depth: f32 }
/// The second delay patch: which (0 none, then `delays::PATCHES`), how much of it (0..1), beside the first or after it.
#[derive(Clone, Copy)]
pub(crate) struct SecondDelay { pub patch: u8, pub mix: f32, pub beside: bool }
/// PHASER: mix, rate (Hz), depth, feedback (0..1).
#[derive(Clone, Copy)]
pub(crate) struct PhaserSet { pub mix: f32, pub rate: f32, pub depth: f32, pub fb: f32 }
/// FLANGER: mix, rate (Hz), depth, feedback (-1..1), the shortest delay (s).
#[derive(Clone, Copy)]
pub(crate) struct FlangerSet { pub mix: f32, pub rate: f32, pub depth: f32, pub fb: f32, pub time: f32 }
/// WAH: mix, sensitivity (0..1), base (Hz), range (octaves), resonance (0..1), MODE (`params::WAH_MODES`).
#[derive(Clone, Copy)]
pub(crate) struct WahSet { pub mix: f32, pub sens: f32, pub base: f32, pub range: f32, pub reso: f32, pub mode: u8 }
/// ROTARY: mix, speed (0 slow .. 1 fast), depth, the mics' width (0..1).
#[derive(Clone, Copy)]
pub(crate) struct RotarySet { pub mix: f32, pub speed: f32, pub depth: f32, pub width: f32 }
/// BBD: the repeats' tone (1 clear .. 0 dark), the right side's spread, wow, drive (0..1).
#[derive(Clone, Copy)]
pub(crate) struct Bbd { pub tone: f32, pub spread: f32, pub wow: f32, pub drive: f32 }
impl Bbd { /// All at their defaults: the plain delay.
    pub fn plain(&self) -> bool { self.tone >= 1.0 && self.spread <= 0.0 && self.wow <= 0.0 && self.drive <= 0.0 } }
/// FORMANT: mix (0..1), vowel (0..4, `params::VOWEL_NAMES`), shift (semitones), resonance (0..1).
#[derive(Clone, Copy)]
pub(crate) struct FormantSet { pub mix: f32, pub vowel: f32, pub shift: f32, pub reso: f32 }
/// DRIFT: how far the pitch and the filter wander, how fast (0..1), and PHASE random.
#[derive(Clone, Copy)]
pub(crate) struct Drift { pub pitch: f32, pub filter: f32, pub speed: f32, pub random_phase: bool }
/// BREATH: level, tone (Hz), focus, key tracking (0..1); its envelope (attack s, decay s, sustain 0..1).
#[derive(Clone, Copy)]
pub(crate) struct Breath { pub level: f32, pub tone: f32, pub focus: f32, pub key: f32, pub attack: f32, pub decay: f32, pub sustain: f32 }

/// WIND: what the breath (CC 2, 0..1; full until the first one comes, so a sound without a wind controller is as designed)
/// does to the level after the amp and into it (`floor`s), the filter (octaves above CUTOFF) and one more setting; `vib`: the
/// plate (CC 11), semitones up.
#[derive(Clone, Copy)]
pub(crate) struct WindSet { pub level: f32, pub drive: f32, pub cut: f32, pub vib: f32, /** SLUR EDGE: how much a slurred note is marked (0..1) */ pub edge: f32, pub to: Route }
impl WindSet {
    /// SLUR EDGE as a slur comes, `since` seconds after the note before it: all of it, lighter in a quick run and hardly any after
    /// a fingering half way (the EWI sends each one). What an earlier slur left goes on (it began again from nothing: a click).
    pub fn mark(m: &mut [f32; 2], since: f32) { m[0] = m[0].max((since / 0.12).min(1.0)); }
    /// A sample of it: `m[1]` is up in about 6 ms, gone in about 100.
    pub fn edge(m: &mut [f32; 2], sr: f32) {
        m[1] += (m[0] - m[1]) / (0.004 * sr);
        m[0] -= m[0] / (0.035 * sr);
        if m[0] < 1e-4 && m[1] < 1e-4 { *m = [0.0; 2]; }
    }
    /// What `gain` adds to the breath, for no breath to be `db` under all of it (0: the breath does nothing).
    pub fn floor(db: f32) -> f32 { if db <= 0.0 { return 0.0; } let q = 10f32.powf(-db / 60.0); q / (1.0 - q) }
    /// The level at breath `b`: a cube, as loudness goes, so a crescendo sounds even.
    pub fn gain(floor: f32, b: f32) -> f32 { if floor <= 0.0 { return 1.0; } let x = (floor + b) / (floor + 1.0); x * x * x }
    /// LEVEL's own: the same, and gone in the last tenth of the breath, so a soft note comes from nothing and goes back to it
    /// (it began and ended with a step, 28 dB down: heard as a click on every quiet note).
    pub fn level_at(floor: f32, b: f32) -> f32 { let x = (b * 10.0).min(1.0); Self::gain(floor, b) * x * (2.0 - x) }
    /// How far the breath has opened the filter (0..1 of FILTER's octaves): slower while it is soft, where each step is heard most.
    pub fn open(b: f32) -> f32 { b * (0.65 + 0.35 * b) }
    /// How long the breath takes to get to a value `d` away (seconds): 4 ms for a real move, up to 36 for the one or two steps a
    /// quiet breath trembles by, which would flutter in the tone.
    pub fn lag(d: f32) -> f32 { let s = d * (127.0 / 2.5); 0.004 + 0.032 / (1.0 + s * s) }
    pub fn on(&self) -> bool { self.level > 0.0 || self.drive > 0.0 || self.cut > 0.0 || self.vib > 0.0 || (self.to.dest != 0 && self.to.depth != 0.0) }
}

impl Tone {
    /// The longest its echoes may keep silent (s) but for the tempo's: a free time, or two patches in a row (half a second each at most).
    fn longest(&self) -> f32 { if self.delay2.patch > 0 { self.delay_free.max(1.0) } else { self.delay_free } }
}
fn tone(p: Patch) -> Tone {
    let defaults = |_: &noteline_core::sound::SoundParam| None;
    match p {
        Patch::Drums | Patch::Off => params::drum_tone(&params::values("drums", 0, &defaults)),
        _ => params::tone_from(p, &params::values(params::patch_name(p), 0, &defaults)),
    }
}

/// Breath and plate before any came: all the breath, the plate at rest.
const NO_WIND: [f32; 2] = [1.0, 0.0];
/// The plucked string's level against the other waves.
const STRING_LVL: f32 = 0.35;
/// Where a fresh voice's oscillators start (the unison copies spread, so they don't start as one).
const PH0: [f32; 8] = [0.0, 0.33, 0.15, 0.5, 0.82, 0.27, 0.6, 0.0];
/// The per-sample factor that leaves e^-1 of something after `tau` seconds (0: at once).
fn fall_coef(tau: f32, sr: f32) -> f32 { if tau > 0.0 { (-1.0 / (tau * sr)).exp() } else { 0.0 } }

#[derive(Clone)]
struct Voice {
    note: u8, held: bool, vel: f32, age: u64, t: f32,
    /// the note as everything but the pitch follows it (KEY, the waves' tone, the level by the note) and the velocity it is on its
    /// way to: a note changed while the voice sounds moves them within `voice::SETTLE`, in one sample it was a click
    kn: f32, vel_to: f32,
    /// phases: the main wave's copies (the last: an articulation's layer), OSC 3, FM; the sync masters
    ph: [f32; 8], ph3: f32, fm_ph: f32, mph: [f32; 7],
    env: Adsr,
    /// its filter and FILTER 2
    fl: voice::Filters,
    /// semitones the glide still has to go (falls to 0 by `gk` a sample), likewise a slide in (`soff`, `sk`)
    goff: f32, gk: f32, soff: f32, sk: f32,
    /// seconds since it was let go (negative while held)
    rel_t: f32,
    /// the articulation it was struck with: palm mute 0..1, dead note, and the instrument's own (`presets::Art`)
    mute: f32, dead: bool, art: Art,
    /// the macro sound's oscillator
    mac: macro_osc::MacroState,
    /// the bowed string or the reed's pipe (`phys`)
    phys: phys::Phys,
    /// the wave sound's oscillators and formants
    wt: wavetable::WaveState,
    /// the noise waves' shift registers: the main wave's copies, OSC 3's
    lfsr: [u16; 8], lfsr3: u16,
    /// the second filter (FILTER 2): high pass and low pass, left and right
    /// the LFOs' phases (0..1) and random values, the value each had when the note started (MODE hold); the aftertouch
    /// on its key (poly pressure, 0..1)
    /** what the tempo's changes since the strike owe the synced LFO (turns) and the steps */ late: [f32; 2],
    lph: [f64; 3], lrnd: [f32; 3], lhold: [f32; 3], at: f32,
    /// FX before the filter: the sample-rate reduction's count and held sample; the second stage of LOW 4, the combs
    fx_n: f32, fx_v: (f32, f32),
    /// the modulation envelopes (ENV 1-3); the filter envelope's time (seconds since it started: with ENV RESET off a
    /// note played over a sounding one carries on its time)
    menv: [Adsr; 3], ft: f32,
    /// samples since it was struck, since its filter envelope started and since it was let go: `t`, `ft` and `rel_t` are
    /// these over the rate (an f32 summed a sample at a time drifts on a long note: past 32 s its steps round off)
    tn: u64, ftn: u64, rn: u64,
    /// FM's last output (its feedback), FM 2's phase, the sub oscillator's phase, the random value it was struck with (-1..1)
    fm_y: f32, fm2_ph: f32, sph: f32, nrnd: f32,
    /// OSC 4's phase
    ph4: f32,
    /// DRIFT: where each copy's pitch (0-6) and the filter (7) have wandered to (-1..1), where they are heading, seconds till
    /// new aims; BREATH: its band-pass and its envelope
    drift: [f32; 8], aim: [f32; 8], till: f32, bf: Svf, bfg: (f32, f32), benv: Adsr,
    /// the vibrato a player gives this note (HUMAN)
    vib: voice::Vib,
    /// the multi sound: the sample it plays and where
    smp: multi::play::SmpVoice,
    /// the newest voice of the channel the SOUNDS page watches: what it did at its last sample (`Seen`, for the drawings)
    watch: bool, seen: voice::Seen,
    /// its own fade, in or out (CROSSFADE's NOTES)
    xf: xfade::VFade,
}

impl Voice {
    /// With the macro sound's string ready (made once, so a channel can take any sound while playing).
    fn new(sr: f32) -> Voice { Voice { mac: macro_osc::MacroState::new(sr), phys: phys::Phys::new(sr), fl: voice::Filters::new(sr), ..Voice::blank() } }
    fn blank() -> Voice {
        Voice { note: 0, held: false, vel: 0.0, kn: 0.0, vel_to: 0.0, age: 0, t: 0.0, ph: PH0, ph3: 0.66, fm_ph: 0.0, mph: [0.0; 7], goff: 0.0, gk: 0.0, soff: 0.0, sk: 0.0,
            rel_t: -1.0, mute: 0.0, dead: false, art: PLAIN, env: Adsr::default(), fl: voice::Filters::default(), mac: Default::default(), phys: Default::default(), wt: Default::default(),
            lfsr: [1; 8], lfsr3: 1,
            late: [0.0; 2], lph: [0.0; 3], lrnd: [0.0; 3], lhold: [0.0; 3], at: 0.0, fx_n: 0.0, fx_v: (0.0, 0.0), menv: [Adsr::default(); 3], ft: 0.0, fm_y: 0.0, fm2_ph: 0.0, sph: 0.0, nrnd: 0.0, ph4: 0.4, drift: [0.0; 8], aim: [0.0; 8], till: 0.0, bf: Svf::default(), bfg: (f32::NAN, 0.0), benv: Adsr::default(), vib: voice::Vib::default(), smp: Default::default(), tn: 0, ftn: 0, rn: 0, watch: false, seen: voice::Seen::default(), xf: Default::default() }
    }
    /// Let go: its envelopes (the level's and ENV 1-3) go into their release.
    fn let_go(&mut self) {
        self.held = false;
        self.env.release();
        for e in &mut self.menv { e.release(); }
        self.benv.release();
        self.smp.released = true;
        (self.rel_t, self.rn) = (0.0, 0);
    }
    /// Silent and from the top, its buffers kept (nothing allocated: this runs on the audio thread).
    fn reset(&mut self) {
        let (mut mac, mut fl, mut phys) = (std::mem::take(&mut self.mac), std::mem::take(&mut self.fl), std::mem::take(&mut self.phys));
        mac.reset();
        phys.reset();
        fl.clear(true);
        *self = Voice { mac, fl, phys, ..Voice::blank() };
    }
}

/// One MIDI channel: its patch, its voices (or drum kit) and its effects.
struct Chan {
    patch: Patch,
    tone: Tone,
    voices: Vec<Voice>,
    kit: Kit,
    amp: Amp,
    comp: Comp,
    chorus: Chorus,
    delay: Delay, delay2: Delay,
    gate: Gate,
    double: Double,
    phaser: Phaser,
    flanger: Flanger,
    wah: Wah,
    rotary: Rotary,
    /// PARA: the channel's one filter (as a voice's)
    para: voice::Filters,
    /// FORMANT: four band-passes a side
    form: Formant,
    /// pitch bend in semitones (as sent, and smoothed), the last note struck, samples since a note-off
    bend: f32, bend_s: f32, last_note: f32, since_off: usize,
    /// the next notes' articulation (CC 20 palm mute, CC 21 dead note, CC 22 the instrument's own: its place in
    /// `noteline_core::sound::ARTS` + 1, 0 none; from the player)
    art_mute: f32, art_dead: bool, art_kind: u8,
    /// the preset the song has the channel's sound on (its settings' list: `params::params`)
    preset: usize,
    /// settings a CC drives (`noteline_core::sound::CC_KEYS`): (key, value), over the song's
    cc_over: Vec<(&'static str, f32)>,
    /// crush: samples into the held one, and the held sample
    crush_n: f32, crush_v: (f32, f32),
    /// the keys held, oldest first (MONO goes back to the newest still held when one is let go), and the same low to high
    /// (CHORD's up and down)
    stack: [u8; 8], n_stack: usize, sorted: [u8; 8],
    /// how hard each of `stack` was struck
    stack_vel: [f32; 8],
    /// VOLUME on its way (a setting gliding): how much a sample, and where to
    gain_d: f32, gain_to: f32,
    /// the free LFOs' phases and random values (MODE free and hold: the channel's, shared by its notes); the channel's
    /// aftertouch (0..1); the newest voice's modulation of the FX after the filter (bits, rate, overdrive) and the
    /// sample-rate reduction's count and held sample there
    lph: [f64; 3], lrnd: [f32; 3], at: f32, post: [f32; 6], fx_n: f32, fx_v: (f32, f32),
    /// the SOUNDS page watches this channel: its newest voice keeps what it did (`Voice::seen`)
    watched: bool,
    /// when its last note started (`Synth::samples`)
    on_at: u64,
    /// samples since the note last changed (struck or slid to); SLUR EDGE: what a slur gave it, and how much is heard of it now; how
    /// far the echoes have stepped back (0..1)
    changed: usize, mark: [f32; 2], back: f32,
    /// CC 1, the mod wheel (0..1): MOD 2's WHEEL
    wheel: f32,
    /// WIND: the breath (CC 2) and the plate (CC 11), 0..1, as sent and smoothed; when the breath last came (`Synth::samples`)
    wind: [f32; 2], wind_s: [f32; 2], wind_at: u64,
    /// the multi sound: the multisample it plays (borrowed from `multi::bank`, which stays its owner), a hash of the
    /// song's path for it (0: none yet), and the round-robin count
    multi: Option<std::sync::Arc<multi::Multi>>, multi_at: u64, turn: u32,
    /// CROSSFADE (`xfade`): its settings as they count now, how far this sound has faded in, the next note's own time (its fx)
    fade: xfade::Fade, fin: xfade::In, xf_next: Option<f32>,
    /// samples since anything sounded (so a silent channel costs nothing once its tails are gone)
    idle: usize,
}

impl Chan {
    fn new(sr: f32) -> Chan {
        let t = tone(Patch::Off);
        Chan { patch: Patch::Off, tone: t, voices: (0..POLY + xfade::EXTRA).map(|_| Voice::new(sr)).collect(), kit: Kit::new(sr), amp: Amp::new(sr, &t), comp: Comp::default(), chorus: Chorus::new(sr), delay: Delay::new(sr), delay2: Delay::new(sr), gate: Gate::default(), double: Double::new(sr), phaser: Phaser::default(), flanger: Flanger::new(sr), wah: Wah::default(), rotary: Rotary::new(sr), para: voice::Filters::new(sr), form: Formant::default(), wheel: 0.0, wind: NO_WIND, wind_s: NO_WIND, wind_at: 0, idle: usize::MAX / 2, bend: 0.0, bend_s: 0.0, last_note: 0.0, since_off: usize::MAX / 2, art_mute: 0.0, art_dead: false, art_kind: 0, preset: 0, cc_over: Vec::with_capacity(32), crush_n: 0.0, crush_v: (0.0, 0.0), stack: [0; 8], stack_vel: [0.0; 8], gain_d: 0.0, gain_to: 0.0, n_stack: 0, sorted: [0; 8], lph: [0.0; 3], lrnd: [0.0; 3], at: 0.0, post: [0.0; 6], fx_n: 0.0, fx_v: (0.0, 0.0), watched: false, on_at: 0, changed: usize::MAX, mark: [0.0; 2], back: 0.0, multi: None, multi_at: 0, turn: 0, fade: Default::default(), fin: Default::default(), xf_next: None }
    }
    /// A key goes down: on top of those held (once; the oldest goes when eight are down).
    fn press(&mut self, n: u8, vel: f32) {
        self.lift(n);
        if self.n_stack == self.stack.len() { self.stack.copy_within(1.., 0); self.stack_vel.copy_within(1.., 0); self.n_stack -= 1; }
        (self.stack[self.n_stack], self.stack_vel[self.n_stack]) = (n, vel);
        self.n_stack += 1;
        self.resort();
    }
    /// A key comes up: out of those held.
    fn lift(&mut self, n: u8) {
        if let Some(k) = self.stack[..self.n_stack].iter().position(|x| *x == n) {
            self.stack.copy_within(k + 1..self.n_stack, k);
            self.stack_vel.copy_within(k + 1..self.n_stack, k);
            self.n_stack -= 1;
        }
        self.resort();
    }
    fn resort(&mut self) {
        let n = self.n_stack;
        self.sorted[..n].copy_from_slice(&self.stack[..n]);
        self.sorted[..n].sort_unstable();
    }
    /// CHORD: the held key whose turn step `i` is (none held: None).
    fn chord_note(&self, mode: u8, i: usize) -> Option<u8> {
        let n = self.n_stack;
        if n == 0 { return None; }
        Some(match mode {
            2 => self.sorted[n - 1 - i % n],
            3 if n > 1 => { let per = 2 * n - 2; let j = i % per; self.sorted[if j < n { j } else { per - j }] }
            4 => self.stack[i % n],
            _ => self.sorted[i % n],
        })
    }
    /// Gone quiet (its voices done, nothing above `QUIET` out of it for `sleep_after`): its effects emptied, so what is left in
    /// them (under -100 dB) never comes back when it plays again.
    fn sleep(&mut self) {
        self.kit.echo_clear();
        self.chorus.clear();
        self.delay.clear();
        self.delay2.clear();
        self.double.clear();
        self.phaser.clear();
        self.flanger.clear();
        self.wah.clear();
        self.rotary.clear();
        self.para.clear(true);
        self.form = Formant::default();
    }
    /// Start afresh with another sound: silent, its effects empty, the buffers kept (no allocation).
    fn reset(&mut self, sr: f32, p: Patch) {
        self.patch = p;
        self.tone = tone(p);
        self.amp = Amp::new(sr, &self.tone);
        for v in &mut self.voices { v.reset(); }
        self.kit.reset();
        self.comp = Comp::default();
        self.chorus.clear();
        self.delay.clear();
        self.delay2.clear();
        self.gate = Gate::default();
        self.double.clear();
        self.phaser.clear();
        self.flanger.clear();
        self.wah.clear();
        self.rotary.clear();
        self.para.clear(true);
        self.form = Formant::default();
        self.wheel = 0.0;
        (self.wind, self.wind_s, self.wind_at) = (NO_WIND, NO_WIND, 0);
        (self.multi, self.multi_at, self.turn) = (None, 0, 0);
        (self.fade, self.fin, self.xf_next) = (Default::default(), Default::default(), None);
        (self.idle, self.since_off) = (usize::MAX / 2, usize::MAX / 2);
        (self.bend, self.bend_s, self.last_note, self.art_mute, self.art_dead, self.art_kind, self.preset) = (0.0, 0.0, 0.0, 0.0, false, 0, 0);
        self.cc_over.clear();
        (self.crush_n, self.crush_v) = (0.0, (0.0, 0.0));
        (self.n_stack, self.gain_d) = (0, 0.0);
        (self.lph, self.lrnd, self.at, self.post, self.fx_n, self.fx_v) = ([0.0; 3], [0.0; 3], 0.0, [0.0; 6], 0.0, (0.0, 0.0));
    }

    /// A tonal channel's sample: its voices, each through its own filter (PARA: all through the channel's one), and
    /// whether any is sounding.
    /// One sample of the channel: its free LFOs, its notes (or the kit), its effects, PAN; then whether it falls asleep.
    /// None when it is off or asleep, else (left, right, what it sends to the reverb); `peak` its meter's.
    #[inline(always)]
    fn tick(&mut self, noise: &mut Noise, peak: &mut f32, sr: f32, beat: f32, hold: f32, asleep: usize) -> Option<(f32, f32, f32)> {
        let c = self;
        if c.patch == Patch::Off { return None; }
        // the LFOs: the free ones run on the channel (MODE free and hold), whatever plays, asleep too
        let linc = [0, 1, 2].map(|k| c.tone.lfo[k].hz(beat) / sr);
        if c.patch != Patch::Drums {
            for k in 0..3 {
                if c.tone.lfo[k].dest != 0 && modlfo::advance(&mut c.lph[k], linc[k], modlfo::FREE) { c.lrnd[k] = noise.next(); }
            }
        }
        if c.idle > asleep { return None; }
        let (x, y, send, any) = if c.patch == Patch::Drums {
            let (a, b, s) = c.kit.tick(noise, beat);
            (0.0 + a, 0.0 + b, s, c.kit.active())   // (0 + : a -0 is 0, as it always was)
        } else {
            let (x, y, any) = c.tonal(linc, sr, beat, hold, noise);
            (x, y, 0.0, any)
        };
        let (mut ex, mut ey) = c.effects((x, y), sr, beat, hold);
        // asleep once its voices are done and nothing has come out of it (its delay, its effects) for a while
        if any || ex.abs() > QUIET || ey.abs() > QUIET { c.idle = 0; } else { c.idle += 1; if c.idle > asleep { c.sleep(); } }
        if !c.fin.still() { let g = c.fin.tick(); ex *= g; ey *= g; }   // this sound fading in over the one before
        *peak = peak.max(ex.abs()).max(ey.abs());
        let snd = if c.patch == Patch::Drums { send * c.tone.send } else { c.tone.send * (ex + ey) * 0.5 };
        Some((ex, ey, snd))
    }

    fn tonal(&mut self, linc: [f32; 3], sr: f32, beat: f32, hold: f32, noise: &mut Noise) -> (f32, f32, bool) {
        let c = self;
        let (mut x, mut y, mut any) = (0.0f32, 0.0f32, false);
        let t = &c.tone;
        c.bend_s += (c.bend - c.bend_s) * (1.0 - (-1.0 / (0.004 * sr)).exp());   // no zipper between bend steps
        // (the breath and the plate too: 7 bits over 4 octaves of cutoff would be heard stepping)
        if c.wind_s != c.wind { for i in 0..2 { let d = c.wind[i] - c.wind_s[i]; let k = 1.0 / (if i == 0 { WindSet::lag(d) } else { 0.004 } * sr); c.wind_s[i] = if d.abs() < 1e-5 { c.wind[i] } else { c.wind_s[i] + d * k }; } }
        let into = WindSet::gain(t.x.wind.drive, c.wind_s[0]);
        c.since_off = c.since_off.saturating_add(1);
        c.changed = c.changed.saturating_add(1);
        // STEP BACK: at once as the note changes, back again when it has been held for a while, sooner when it is over
        if t.delay.duck > 0.0 || c.back > 0.0 {
            let playing = c.voices.iter().any(|v| v.held) && (t.x.wind.level <= 0.0 || c.wind_s[0] > 0.04);
            c.back = noteline_core::sound::step_back(c.back, t.delay.duck, playing, c.changed, sr);
        }
        let edge = if c.mark != [0.0; 2] { WindSet::edge(&mut c.mark, sr); t.x.wind.edge * c.mark[1] } else { 0.0 };
        let srate = steps::rate(t.speed, beat);
        let modding = t.menv.iter().any(|e| e.dest != 0) || t.lfo.iter().any(|l| l.dest != 0) || (t.vel_mod.dest != 0 && t.vel_mod.depth != 0.0) || (t.at_mod.dest != 0 && t.at_mod.depth != 0.0)
            || t.x.key_mod.dest != 0 || t.x.rnd_mod.dest != 0 || t.x.mw_mod.dest != 0 || (t.x.wind.to.dest != 0 && t.x.wind.to.depth != 0.0);
        if !modding { c.post = [0.0; 6]; }
        // the newest voice drives the FX after the filter (they are the channel's)
        let newest = c.voices.iter().enumerate().filter(|(_, v)| v.env.active()).max_by_key(|(_, v)| v.age).map_or(usize::MAX, |(i, _)| i);
        let (mut px, mut py, mut pf) = (0.0f32, 0.0f32, None);
        let held = c.multi.take();
        let f = voice::Frame { t, sr, beat, srate, linc, modding, bend: c.bend_s, at: c.at, wheel: c.wheel, wind: c.wind_s, edge, lph: c.lph, lrnd: c.lrnd, multi: held.as_deref() };
        for vi in 0..c.voices.len() {
            if !c.voices[vi].env.active() { continue; }
            any = true;
            let step = (c.voices[vi].t * srate + c.voices[vi].late[1]) as usize;
            // CHORD: the held key whose turn it is (none held: the last one, ringing out)
            if t.chord != 0 { if let Some(n) = c.chord_note(t.chord, step) { c.voices[vi].note = n; c.voices[vi].kn = n as f32; } }
            let v = &mut c.voices[vi];
            v.settle_note(sr);
            v.watch = c.watched && vi == newest;
            let sv = voice::StepVals::of(t, step);
            let md = v.modulation(&f, noise);
            if modding && vi == newest { c.post = [md[modlfo::BITS], md[modlfo::RATE], md[modlfo::DRIVE], md[modlfo::WAH], md[modlfo::ROTARY], md[modlfo::VOWEL]]; }
            let fe = v.filter_env(t);
            let (e, rel) = v.level(t, &md, sr);
            let p = v.pitch(&f, &md, sv.note, rel, noise);
            v.drift(t, sr, noise);
            let (mut ol, mut or) = v.oscillators(&f, &md, &p, fe, &sv, noise);
            let fc = v.cutoff(&f, &md, fe, p.lfo, sv.cut);
            let fs = voice::FiltSet::of(t, &md, fc, sr);
            if v.watch { v.seen = voice::Seen { fc, res: fs.res, fe, bhz: fs.bhz, bwid: fs.bwid, ..v.seen }; }
            let xg = v.fade();
            let amp = v.amp(t, &md, e, sv.vol, &p, edge) * xg * into;
            if v.dead { let n = noise.next() * 0.6 * (-v.t / 0.006).exp(); ol += n; or += n; }   // the pick's chk
            // FX before the filter, on this voice (FX ROUTE pre)
            if t.pre != 0 {
                if t.pre & 1 != 0 { let b = (t.bits + md[modlfo::BITS]).clamp(0.0, 1.0); (ol, or) = (bits(ol, b), bits(or, b)); }
                if t.pre & 2 != 0 { (ol, or) = hold_rate(&mut v.fx_n, &mut v.fx_v, ol, or, (t.srr + md[modlfo::RATE]).clamp(0.0, 1.0), hold); }
                if t.pre & 4 != 0 { let o = (t.od + md[modlfo::DRIVE]).clamp(0.0, 1.0); (ol, or) = (overdrive(ol, o), overdrive(or, o)); }
            }
            (ol, or) = v.fl.pre((ol, or), t, &fs, sr);
            // PAN moved: this voice to one side
            let (pl, pr) = if md[modlfo::PAN] != 0.0 { let p = md[modlfo::PAN].clamp(-1.0, 1.0); ((1.0 - p).min(1.0), (1.0 + p).min(1.0)) } else { (1.0, 1.0) };
            if t.x.para {
                // PARA: into the channel's one filter, which the newest note drives (after the voices)
                px += ol * amp * pl;
                py += or * amp * pr;
                if vi == newest { pf = Some(fs); }
            } else {
                let (fl, fr) = v.fl.run((ol, or), t, &fs, sr);
                x += fl * amp * pl;
                y += fr * amp * pr;
            }
            if let Some(b) = v.breath(t, &md, rel, sr, noise) { let b = b * into; x += b * xg * pl; y += b * xg * pr; }
            if let Some(ck) = v.click(noise) { x += ck * xg; y += ck * xg; }
            v.tick_time(sr);
        }
        // PARA: the voices' sum through the one filter, set by the newest note (its cutoff, its envelope: a new
        // note opens it again for the whole chord)
        if let Some(fs) = pf {
            let (fl, fr) = c.para.run((px, py), t, &fs, sr);
            x += fl;
            y += fr;
        }
        c.multi = held;
        (x, y, any)
    }

    /// The channel's sound after its voices (or the kit): NES's mix, FORMANT, CRUSH, the FX after the filter, WAH, the amp, the
    /// compressor, GATE, DOUBLE, PHASER, FLANGER, CHORUS, ROTARY, the delay (or the BBD), the balance.
    fn effects(&mut self, (mut x, mut y): (f32, f32), sr: f32, beat: f32, hold: f32) -> (f32, f32) {
        let c = self;
        // NES: the console's mix, where loud voices squash each other a little (its DAC isn't linear)
        if c.tone.nes { (x, y) = (x / (1.0 + 0.8 * x.abs()), y / (1.0 + 0.8 * y.abs())); }
        // FORMANT: the vowel's four resonances on the channel (they stay put whatever note is played: a voice's mouth)
        let FormantSet { mix: fm_, vowel: fv, shift: fsh, reso: fq } = c.tone.x.formant;
        if fm_ > 0.0 { (x, y) = c.form.tick(x, y, fm_, fv + 2.0 * c.post[5], fsh, fq, sr); }
        // crush: hold each sample longer (down to about 1.8 kHz) and round it coarser (down to 3 bits); counted in
        // 48 kHz samples, the fraction kept, so it sounds the same at any sample rate (as it did at 48 kHz)
        let cr = c.tone.crush;
        if cr > 0.0 {
            c.crush_n += hold;
            let h = (1.0 + cr * cr * 25.0).ceil();
            if c.crush_n >= h {
                c.crush_n -= h;
                let q = 2f32.powf(12.0 - 9.0 * cr);
                c.crush_v = ((x * q).round() / q, (y * q).round() / q);
            }
            (x, y) = c.crush_v;
        }
        // FX after the filter, on the channel (FX ROUTE post; the newest voice's modulation moves them)
        let t = &c.tone;
        if t.bits > 0.0 || t.srr > 0.0 || t.od > 0.0 || c.post[..3] != [0.0; 3] {
            if t.pre & 1 == 0 { let b = (t.bits + c.post[0]).clamp(0.0, 1.0); (x, y) = (bits(x, b), bits(y, b)); }
            if t.pre & 2 == 0 { (x, y) = hold_rate(&mut c.fx_n, &mut c.fx_v, x, y, (t.srr + c.post[1]).clamp(0.0, 1.0), hold); }
            if t.pre & 4 == 0 { let o = (t.od + c.post[2]).clamp(0.0, 1.0); (x, y) = (overdrive(x, o), overdrive(y, o)); }
        }
        // WAH, as a pedal before the amp: the channel's loudness and / or the pedal (the newest note's modulation)
        let WahSet { mix: wm, sens: ws, base: wb, range: wr, reso: wq, mode: wmode } = c.tone.x.wah;
        if wm > 0.0 { (x, y) = c.wah.tick(x, y, wm, ws, wb, wr, wq, (wmode & 1 == 0) as u8, wmode >= 2, c.post[3], sr); }
        // the channel's amp, compressor, chorus, then its delay
        if c.amp.body_set.db > 0.0 { c.amp.body_for(440.0 * 2f32.powf((c.last_note + c.bend_s - 69.0) / 12.0), sr); }
        let (ax, ay) = c.amp.tick(x, y);
        c.tone.gain += c.gain_d;
        let (ax, ay) = c.comp.tick(ax * c.tone.gain, ay * c.tone.gain, c.tone.comp, sr);
        let (ax, ay) = c.gate.tick(ax, ay, c.tone.gate, sr);
        // WIND's LEVEL: after the amp and the compressor (they don't even it out), before the delay (what was played rings on)
        let (ax, ay) = if c.tone.x.wind.level > 0.0 { let g = WindSet::level_at(c.tone.x.wind.level, c.wind_s[0]); (ax * g, ay * g) } else { (ax, ay) };
        let (ax, ay) = c.double.tick(ax, ay, c.tone.double, sr);
        // the phaser, then the flanger (as pedals before the chorus)
        let PhaserSet { mix: pm, rate: pr, depth: pd_, fb: pf } = c.tone.x.phaser;
        let (ax, ay) = if pm > 0.0 { c.phaser.tick(ax, ay, pm, pr, pd_, pf, sr) } else { (ax, ay) };
        let FlangerSet { mix: fmx, rate: fr, depth: fd, fb: ff, time: ftm } = c.tone.x.flanger;
        let (ax, ay) = if fmx > 0.0 { c.flanger.tick(ax, ay, fmx, fr, fd, ff, ftm, sr) } else { (ax, ay) };
        let ChorusSet { mix: cm, rate: cr, depth: cd } = c.tone.chorus;
        let (ax, ay) = if cm > 0.0 { c.chorus.tick(ax, ay, cm, cr, cd, sr) } else { (ax, ay) };
        // ROTARY: the speaker that spins, after the chorus (its speed: SPEED plus the modulation, the mod wheel's say)
        let RotarySet { mix: rm, speed: rs, depth: rd, width: rw } = c.tone.x.rotary;
        let (ax, ay) = if rm > 0.0 { c.rotary.tick(ax, ay, rm, rs + c.post[4], rd, rw, sr) } else { (ax, ay) };
        let DelaySet { mix, fb, .. } = c.tone.delay;
        let far = 1.0 - c.back;
        let (ex, ey) = if mix > 0.0 && c.patch != Patch::Drums {
            // BBD: darker repeats, a wider right side, a wobbling time (else the clean delay, as before)
            let bbd = c.tone.x.bbd;
            let secs = params::delay_secs(c.tone.delay_beats, c.tone.delay_free, beat);
            if let Some(p) = delays::patch(c.tone.d_mode as usize) {
                // (one that is mostly its delays is the sound itself: they step back only as far as the note is there too)
                let far = 1.0 - c.back * (p.direct / p.effect.max(p.direct).max(0.1));
                c.delay.tick_bands(ax, ay, c.tone.d_mode, p, mix, sr, bbd.tone, bbd.wow, far, false)
            } else {
            let (a, b) = if c.tone.d_mode >= 3 { c.delay.tick_eight(ax, ay, secs, fb, sr, c.tone.d_mode == 4, bbd.tone, bbd.wow, far) } else {
                let (a, b) = if !bbd.plain() { c.delay.tick_bbd(ax, ay, secs, fb, sr, c.tone.d_mode, bbd) } else { c.delay.tick(ax, ay, secs, fb, sr, c.tone.d_mode) };
                (a * far, b * far)
            };
            (ax + a * mix, ay + b * mix) }
        } else { c.delay.empty(); (ax, ay) };
        // a second patch: what came out of the first through it too, or the note, both side by side
        let two = c.tone.delay2;
        let (ex, ey) = if let Some(p) = delays::of(delays::SECOND, two.patch as usize) {
            let bbd = c.tone.x.bbd;
            let far = 1.0 - c.back * (p.direct / p.effect.max(p.direct).max(0.1));
            let (ix, iy) = if two.beside { (ax, ay) } else { (ex, ey) };
            let (sx, sy) = c.delay2.tick_bands(ix, iy, delays::PLAIN as u8 + two.patch - 1, p, two.mix, sr, bbd.tone, bbd.wow, far, !two.beside);
            if two.beside {
                let one = delays::patch(c.tone.d_mode as usize).map_or(1.0, |_| if mix > 0.0 { c.delay.note() } else { 1.0 });
                let (a, b, note) = delays::beside(one, mix, c.delay2.note(), two.mix);
                (a * ex + b * sx - note * ax, a * ey + b * sy - note * ay)
            } else { (sx, sy) }
        } else { c.delay2.empty(); (ex, ey) };
        let p = c.tone.pan;
        let (ex, ey) = if p == 0.0 { (ex, ey) } else { (ex * (1.0 - p).min(1.0), ey * (1.0 + p).min(1.0)) };   // balance
        (ex, ey)
    }

    /// A key down on a tonal channel: CHORD adds it to the turns; legato and MONO slide the sounding voice onto it;
    /// else a voice is struck (the same key's again, else a free one, else the oldest; MONO: the one voice).
    fn note_on(&mut self, note: u8, vel: f32, art: Art, clock: u64, sr: f32, noise: &mut Noise) {
        let c = self;
        c.press(note, vel);
        let since = std::mem::take(&mut c.changed);
        let own = c.xf_next.take();                              // this note's own crossfade fx, whatever becomes of it: never the next one's
        // CHORD: one voice plays the held keys in turn; a key going down while it plays joins the turns
        if c.tone.chord != 0 && c.voices.iter().any(|v| v.env.active() && v.held) { return; }
        // legato: a voice still sounding (held, or let go a moment ago: the old note's off comes first) slides
        // onto the new note without a new attack; MONO: always, from a voice still held, in GLIDE
        let mono = c.tone.mono || c.tone.chord != 0;
        // NOTES: those let go this moment fade out under it, and it fades in (its time; 0: struck as ever)
        let cross = if art.legato { 0.0 } else { c.cross_notes(own, sr) };
        // (a wind controller may send the old note's off just before the new one's on: with the breath going on, that is a slur too)
        let wind = mono && c.tone.x.wind.on();
        if art.legato || mono {
            let live = c.voices.iter().enumerate().filter(|(_, v)| v.env.active() && (v.held || ((art.legato && v.rel_t < 0.03 || wind && v.rel_t < 0.012) && !v.xf.out()))).max_by_key(|(_, v)| v.age).map(|(i, _)| i);
            if let Some(i) = live {
                let v = &mut c.voices[i];
                v.goff += v.note as f32 - note as f32;
                v.gk = fall_coef(if art.legato { art.glide_ms / 1000.0 / 3.0 } else { c.tone.glide }, sr);
                v.note = note; v.held = true; v.age = clock; v.rel_t = -1.0;
                v.env.hold();
                for e in &mut v.menv { e.hold(); }
                v.benv.hold();
                c.last_note = note as f32;
                WindSet::mark(&mut c.mark, since as f32 / sr);
                return;
            }
        }
        c.mark[0] = 0.0;      // struck: what is left of a slur's edge goes
        // the same key again: that voice starts over; else a free one, else the oldest (MONO: the one voice, the
        // newest still sounding)
        let i = if cross > 0.0 { c.cross_voice() } else if mono { c.voices.iter().enumerate().filter(|(_, v)| v.env.active()).max_by_key(|(_, v)| v.age).map_or(0, |(i, _)| i) } else {
            c.voices.iter().position(|v| v.env.active() && v.note == note && !v.xf.out())
                .or_else(|| c.voices[..POLY].iter().position(|v| !v.env.active()))
                .unwrap_or_else(|| c.voices.iter().enumerate().min_by_key(|(_, v)| v.age).map(|(i, _)| i).unwrap_or(0))
        };
        // glide: legato (a key still held, or one let go a moment ago) starts at the last note
        let legato = c.voices.iter().any(|v| v.held) || c.since_off < (sr * 0.03) as usize;
        let from = c.last_note;
        c.last_note = note as f32;
        let glide = c.tone.glide > 0.0 && legato;
        // the LFOs start with the note (MODE hold: each keeps what the free one is at now)
        let lhold = [0, 1, 2].map(|k| modlfo::shape(c.tone.lfo[k].shape, c.lph[k] as f32, c.lrnd[k]));
        let lrnd = [noise.next(), noise.next(), noise.next()];
        let nrnd = noise.next();
        // DRIFT: where each copy and the filter start (and head first); PHASE random: where the oscillators start
        let seeds: [f32; 16] = std::array::from_fn(|_| noise.next());
        // HUMAN: the note's own vibrato (drawn only when it is on, so other sounds play as before)
        let vib: [f32; 4] = if c.tone.vib_human > 0.0 { std::array::from_fn(|_| noise.next()) } else { [0.0; 4] };
        // ENV RESET off: the filter envelope carries on from the newest note still sounding
        let ft0 = if c.tone.freset { (0.0, 0) } else { c.voices.iter().filter(|v| v.env.active()).max_by_key(|v| v.age).map_or((0.0, 0), |v| (v.ft, v.ftn)) };
        let s = voice::Strike { note, vel, art, goff: if glide { from - note as f32 } else { 0.0 }, mute: c.art_mute, dead: c.art_dead,
            lhold, lrnd, nrnd, seeds, vib, ft0, clock };
        let t = &c.tone;
        // (VEL LEVEL as `oscillators` has it: how loud the sample of a note at that velocity comes out)
        let level = |v: f32| 1.0 - t.smp.vel_level * (1.0 - v.min(1.0));
        let was = c.voices[i].env.active().then(|| (c.voices[i].smp, level(c.voices[i].vel) / level(vel).max(0.05)));
        c.voices[i].strike(s, t, sr);
        if t.smp.on {
            match c.multi.as_deref() {
                Some(m) => {
                    let r = noise.next();
                    c.voices[i].smp.strike(m, note, vel, &t.smp, &mut c.turn, r);
                    if let Some((old, g)) = was { c.voices[i].smp.cut_from(&old, g); }
                }
                None => c.voices[i].smp = Default::default(),
            }
        }
        if cross > 0.0 { c.cross_in(i, cross, sr); }
    }

    /// A key up: CHORD's voice goes on while any key is held; MONO goes back to the newest key still down; else its voice
    /// lets go.
    fn note_off(&mut self, note: u8, sr: f32) {
        let c = self;
        c.since_off = 0;
        c.lift(note);
        if c.tone.chord != 0 {
            if c.n_stack == 0 { for v in &mut c.voices { if v.held { v.let_go(); } } }
            return;
        }
        // MONO: the note let go was the one sounding and another key is still down: back to the newest of those
        let back = if c.tone.mono && c.n_stack > 0 { Some(c.stack[c.n_stack - 1]) } else { None };
        let gk = fall_coef(c.tone.glide, sr);
        for v in &mut c.voices {
            if !(v.held && v.note == note) { continue; }
            match back {
                Some(b) => { v.goff += v.note as f32 - b as f32; v.gk = gk; v.note = b; }
                None => { v.let_go(); }
            }
        }
        if let Some(b) = back { c.last_note = b as f32; WindSet::mark(&mut c.mark, std::mem::take(&mut c.changed) as f32 / sr); }
    }
}

/// Room for the most settings a sound has (a tonal sound's `TONAL_N`, with a margin): a setting past it would be
/// silently left at its default, so `every_sound_s_settings_fit_and_the_lists_agree` checks every list fits.
const MAX_PARAMS: usize = params::TONAL_N + 16;
/// Where the master's settings are kept, after the 16 channels'.
const MASTER_SLOT: usize = 16;

pub struct Synth {
    sr: f32,
    chans: Vec<Chan>,
    reverb: Reverb,
    bpm: f32,
    /// the longest free delay time of any channel, seconds (0: none): how long a channel stays awake past its last sound
    free_delay: f32,
    clock: u64,
    /// samples rendered so far (the SOUNDS page's delay drawing times its echoes from a channel's last note: `Chan::on_at`)
    samples: u64,
    /// the same when the song was last followed
    followed: u64,
    /// the channels a CC 2 column of the song blows (bits)
    breath_cols: u16,
    noise: Noise,
    /// the master's reverb level and overall level (gains), the rest of its settings, its EQ (low and high shelves, left
    /// and right), whether the EQ does anything, the glue's follower coefficients and slope
    wet: f32, master: f32, mset: params::MasterSet, glue_comp: Comp, meq: [Biquad; 4], eq_on: bool, glue_k: (f32, f32, f32),
    /// the SOUNDS page's master drawings: the sample the reverb's send last rose (its tail's start), and the peak going
    /// into the ceiling this block
    rev_at: u64, pre_peak: f32,
    /// The song's settings as last applied, by channel (16: the master) and by the sound's list (`params::params`),
    /// and a fingerprint of the song's settings then, so `follow` applies only on a change, allocating nothing.
    vals: Box<[[f32; MAX_PARAMS]; 17]>,
    set_print: Option<u64>,
    /// the MIXER page's meters (shared with the app: `share_meters`) and the peaks held in them
    meters: noteline_core::sound::Meters, held: [f32; 17],
    /// the SOUNDS page's values as last stored (a drawing moves while its values change)
    live_last: [f32; noteline_core::sound::LIVE_VALS],
    /// the peaks of sound from outside (Audio Units) by channel, for the meters of the next render
    ext_peak: [f32; 16],
    /// Audio Unit effects (`Inserts`): each channel's sound, the dry mix and the sends, a piece (`PIECE`) at a time
    ins: Box<InsBufs>,
    /// samples since the master last made a sound (`busy`)
    quiet: usize,
    /// the sounds on their way out, the settings on their way (CROSSFADE)
    cross: xfade::Cross,
    /// played by a wind controller alone (`Rig`): no breath is no breath, not a pattern's note after someone stopped blowing
    pub(crate) blown: bool,
}

impl Synth {
    /// Everything made here, before playing (the wave sound's tables too): the audio thread allocates nothing later.
    pub fn new(sample_rate: f32) -> Synth {
        wavetable::prepare();
        inst::prepare();
        params::prepare();
        multi::bank::start();
        let sr = sample_rate.max(8000.0);
        Synth { sr, chans: (0..16).map(|_| Chan::new(sr)).collect(), reverb: Reverb::new(sr), bpm: 120.0, free_delay: 0.0, clock: 0, samples: 0, followed: 0, breath_cols: 0, noise: Noise(0x1234_5678), wet: 1.0, master: 1.0, mset: params::MasterSet::default(), glue_comp: Comp::default(), meq: [Biquad::default(); 4], eq_on: false, glue_k: (0.0, 0.0, 0.75), rev_at: 0, pre_peak: 0.0, vals: Box::new([[0.0; MAX_PARAMS]; 17]), set_print: None, meters: noteline_core::sound::new_meters(), held: [0.0; 17], live_last: [0.0; noteline_core::sound::LIVE_VALS], ext_peak: [0.0; 16], ins: Box::new(InsBufs::new()), quiet: usize::MAX / 2, cross: xfade::Cross::new(sr), blown: false }
    }
    pub fn sample_rate(&self) -> f32 { self.sr }
    /// Write the levels into the app's meters (`App::meters`); call it with them before rendering.
    pub fn share_meters(&mut self, m: &noteline_core::sound::Meters) { if !std::sync::Arc::ptr_eq(&self.meters, m) { self.meters = m.clone(); } }
    /// The tempo, for the delays (a dotted 8th).
    pub fn set_bpm(&mut self, bpm: f32) {
        let (was, now) = (60.0 / self.bpm, 60.0 / bpm.clamp(20.0, 999.0));
        self.bpm = bpm.clamp(20.0, 999.0);
        if was == now { return; }
        // the notes sounding go on from where they are: their synced LFO and steps don't jump
        for c in self.chans.iter_mut().chain(self.cross.chans()) {
            let (b, sp) = (c.tone.lfo_beats, c.tone.speed);
            for v in c.voices.iter_mut().filter(|v| v.env.active()) {
                if b > 0.0 { v.late[0] += v.t / b * (1.0 / was - 1.0 / now); }
                v.late[1] += v.t * (steps::rate(sp, was) - steps::rate(sp, now));
            }
        }
    }
    pub fn patch(&self, ch: usize) -> Patch { self.chans.get(ch).map_or(Patch::Off, |c| c.patch) }
    /// What channel `ch` (0..16) plays. A change starts the channel afresh (nothing allocated: it may come while playing).
    pub fn set_patch(&mut self, ch: usize, p: Patch) {
        let sr = self.sr;
        let Some(c) = self.chans.get_mut(ch) else { return };
        if c.patch == p { return; }
        c.reset(sr, p);
    }

    /// A MIDI message: note on / off, all notes off (CC 120 / 123).
    pub fn midi(&mut self, msg: [u8; 3]) {
        let (st, ch) = (msg[0] & 0xF0, (msg[0] & 15) as usize);
        if self.cross.on { self.cross.midi(ch, msg, self.sr); }
        let c = &mut self.chans[ch];
        if c.patch == Patch::Off { return; }
        match st {
            0x90 if msg[2] > 0 => {
                // the instrument's articulation for this note (none of that name: plain)
                let art = if c.art_kind > 0 { presets::art_for(params::patch_name(c.patch), c.art_kind as usize - 1).copied().unwrap_or(PLAIN) } else { PLAIN };
                let vel = ((msg[2] as f32 / 127.0).powf(1.3) * art.vel).min(1.25);
                c.idle = 0;
                c.on_at = self.samples;
                if c.patch == Patch::Drums { c.xf_next = None; c.kit.hit(msg[1], vel, &mut self.noise, &art); return; }
                // the breath left at nothing by a wind controller that was played here a while ago: this note is somebody else's
                // (but a CC 2 column of the song rests at nothing where it says so: the player sends its changes only)
                if c.wind[0] == 0.0 && !self.blown && self.breath_cols & (1 << ch) == 0 && self.samples - c.wind_at > (self.sr * 0.25) as u64 { c.wind[0] = 1.0; }
                self.clock += 1;
                c.note_on(msg[1], vel, art, self.clock, self.sr, &mut self.noise);
            }
            0x80 | 0x90 => c.note_off(msg[1], self.sr),
            // aftertouch: the channel's (pressure), or a held key's own (poly)
            0xD0 => c.at = msg[1] as f32 / 127.0,
            0xA0 => { for v in c.voices.iter_mut().filter(|v| v.held && v.note == msg[1]) { v.at = msg[2] as f32 / 127.0; } }
            0xE0 => c.bend = bend_of(msg),
            0xB0 if msg[1] == 20 => c.art_mute = msg[2] as f32 / 127.0,
            0xB0 if msg[1] == 21 => c.art_dead = msg[2] >= 64,
            0xB0 if msg[1] == 22 => c.art_kind = msg[2],
            // the next note's own crossfade (its fx), in tenths of a second
            0xB0 if msg[1] == noteline_core::player::ART_XFADE => c.xf_next = Some(msg[2] as f32 / 10.0),
            // CC 1 drives MOD 2's WHEEL when it goes somewhere (else VIBRATO, as before)
            0xB0 if msg[1] == 1 && c.tone.x.mw_mod.dest != 0 => c.wheel = msg[2] as f32 / 127.0,
            // a wind controller's breath and its plate (WIND); neither drives anything else
            0xB0 if msg[1] == 2 => {
                c.wind[0] = msg[2] as f32 / 127.0; c.wind_at = self.samples;
                // (nothing sounds to smooth it for, and an idle channel doesn't: the next note began on the way down from full)
                if msg[2] == 0 && !c.voices.iter().any(|v| v.env.active()) { c.wind_s[0] = 0.0; }
            }
            0xB0 if msg[1] == 11 => c.wind[1] = msg[2] as f32 / 127.0,
            // reset all controllers (sent when a song is loaded): what CCs drove goes back to the song's settings
            0xB0 if msg[1] == 121 => { c.art_mute = 0.0; c.art_dead = false; c.art_kind = 0; c.bend = 0.0; c.at = 0.0; c.wheel = 0.0; c.wind = NO_WIND; c.xf_next = None; if !c.cc_over.is_empty() { c.cc_over.clear(); self.apply_ch(ch); } }
            // all notes off (123): let go, the releases ring; all sound off (120): silent now
            0xB0 if msg[1] == 120 || msg[1] == 123 => {
                if msg[1] == 120 { for v in &mut c.voices { v.reset(); } c.kit.silence(); } else { for v in &mut c.voices { if v.held { v.let_go(); } } }
                c.n_stack = 0;
            }
            0xB0 => {
                if msg[1] == 1 { c.wheel = msg[2] as f32 / 127.0; }
                // a CC that drives one of the sound's settings
                let ps = params::params(params::patch_name(c.patch), c.preset);
                if let Some(i) = noteline_core::sound::cc_param(ps, msg[1]) {
                    let v = ps[i].at(msg[2] as f32 / 127.0);
                    match c.cc_over.iter_mut().find(|(k, _)| *k == ps[i].key) { Some(o) => { if o.1 == v { return; } o.1 = v; } None => c.cc_over.push((ps[i].key, v)) }
                    self.apply_ch(ch);
                }
            }
            _ => {}
        }
    }

    /// Render `l.len()` samples, writing (not adding) both channels.
    pub fn render(&mut self, l: &mut [f32], r: &mut [f32]) { self.render_from(l, r, None, None, None) }

    /// As `render`, with sound from outside (Audio Units) added to the mix before the master (its level, glue and
    /// ceiling), as a channel of its own would be.
    fn render_from(&mut self, l: &mut [f32], r: &mut [f32], ext: Option<(&[f32], &[f32])>, mut ins: Option<&mut (dyn Inserts + 'static)>, rigs: Option<Rigs>) {
        let n = l.len().min(r.len());
        let mut at = 0;
        // settings gliding (CROSSFADE): in short steps, so no step is heard
        while self.cross.gliding && at < n {
            let e = (at + 32).min(n);
            self.glide_on(e - at);
            let bus = rigs.map(|g| Rigs { send: g.send.map(|s| &s[at..e]), past: g.past.map(|s| &s[at..e]) });
            self.render_piece(&mut l[at..e], &mut r[at..e], ext.map(|(a, b)| (&a[at..e], &b[at..e])), ins.as_deref_mut(), bus);
            self.glide_set();
            at = e;
        }
        if at == 0 { self.render_piece(l, r, ext, ins, rigs); } else if at < n {
            let bus = rigs.map(|g| Rigs { send: g.send.map(|s| &s[at..n]), past: g.past.map(|s| &s[at..n]) });
            self.render_piece(&mut l[at..n], &mut r[at..n], ext.map(|(a, b)| (&a[at..n], &b[at..n])), ins, bus);
        }
    }
    fn render_piece(&mut self, l: &mut [f32], r: &mut [f32], ext: Option<(&[f32], &[f32])>, ins: Option<&mut (dyn Inserts + 'static)>, rigs: Option<Rigs>) {
        let n = l.len().min(r.len());
        let sr = self.sr;
        let beat = 60.0 / self.bpm;
        let mut peak = [0.0f32; 17];
        let asleep = self.sleep_after();
        let hold = hold_step(sr);
        // the channel the SOUNDS page watches keeps what its newest voice does (for the drawings)
        let wch = self.meters.live.watched().map(|w| w.0);
        let wm = wch == Some(noteline_core::model::MASTER_CH as usize);
        self.pre_peak = 0.0;
        for (ci, c) in self.chans.iter_mut().enumerate() { c.watched = wch == Some(ci); }
        let mask = ins.as_ref().map_or(0, |i| i.mask()) & 0x1_ffff;
        if let (Some(ins), true) = (ins, mask != 0) {
            // with Audio Unit effects: a piece at a time, each stage over the piece (a channel's sound, its effects,
            // the reverb, the master's effects, the master)
            let mut at = 0;
            while at < n {
                let m = (n - at).min(PIECE);
                let b = &mut *self.ins;
                // a channel asleep (or falling asleep in the piece) gives silence: its effects (a reverb's tail) still play
                for ci in (0..16).filter(|ci| mask & 1 << ci != 0) { b.ch_l[ci][..m].fill(0.0); b.ch_r[ci][..m].fill(0.0); }
                for i in 0..m {
                    let (mut dl, mut dr, mut sl, mut sr_) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                    for (ci, c) in self.chans.iter_mut().enumerate() {
                        let Some((ex, ey, snd)) = c.tick(&mut self.noise, &mut peak[ci], sr, beat, hold, asleep) else { continue };
                        if mask & 1 << ci != 0 { b.ch_l[ci][i] = ex; b.ch_r[ci][i] = ey; } else { dl += ex; dr += ey; }
                        sl += snd; sr_ += snd;
                    }
                    if self.cross.on {
                        self.cross.tick(&mut self.noise, &mut peak, sr, beat, hold, asleep, &mut |ci, x, y, snd| {
                            if mask & 1 << ci != 0 { b.ch_l[ci][i] += x; b.ch_r[ci][i] += y; } else { dl += x; dr += y; }
                            sl += snd; sr_ += snd;
                        });
                    }
                    if let Some((el, er)) = ext { dl += el[at + i]; dr += er[at + i]; }
                    if let Some(g) = rigs { sl += g.send[0][at + i]; sr_ += g.send[1][at + i]; }
                    (b.dry_l[i], b.dry_r[i], b.send_l[i], b.send_r[i]) = (dl, dr, sl, sr_);
                }
                for ci in (0..16).filter(|ci| mask & 1 << ci != 0) {
                    let (cl, cr) = (&mut b.ch_l[ci][..m], &mut b.ch_r[ci][..m]);
                    ins.run(ci, cl, cr);
                    let mut p = 0.0f32;
                    for i in 0..m { b.dry_l[i] += cl[i]; b.dry_r[i] += cr[i]; p = p.max(cl[i].abs()).max(cr[i].abs()); }
                    peak[ci] = peak[ci].max(p);
                }
                for i in 0..m {
                    let (wl, wr) = self.reverb.tick(b.send_l[i], b.send_r[i], sr);
                    if wm && b.send_l[i].abs() > 0.02 { self.rev_at = self.samples + (at + i) as u64; }
                    b.dry_l[i] += wl * self.wet; b.dry_r[i] += wr * self.wet;
                }
                if mask & 1 << 16 != 0 { ins.run(16, &mut b.dry_l[..m], &mut b.dry_r[..m]); }
                for i in 0..m {
                    let (mut x, mut y) = (b.dry_l[i], b.dry_r[i]);
                    if let Some(g) = rigs { x += g.past[0][at + i]; y += g.past[1][at + i]; }
                    (l[at + i], r[at + i]) = Self::master_tick(&mut self.meq, &mut self.glue_comp, &self.mset, self.eq_on, self.master, self.glue_k, wm, &mut self.pre_peak, &mut self.quiet, x, y);
                }
                at += m;
            }
        } else {
            for i in 0..n {
                let (mut dl, mut dr, mut sl, mut sr_) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
                for (ci, c) in self.chans.iter_mut().enumerate() {
                    let Some((ex, ey, snd)) = c.tick(&mut self.noise, &mut peak[ci], sr, beat, hold, asleep) else { continue };
                    dl += ex; dr += ey;
                    sl += snd; sr_ += snd;
                }
                if self.cross.on {
                    self.cross.tick(&mut self.noise, &mut peak, sr, beat, hold, asleep, &mut |_, x, y, snd| { dl += x; dr += y; sl += snd; sr_ += snd; });
                }
                if let Some((el, er)) = ext { dl += el[i]; dr += er[i]; }
                if let Some(g) = rigs { sl += g.send[0][i]; sr_ += g.send[1][i]; dl += g.past[0][i]; dr += g.past[1][i]; }
                let (wl, wr) = self.reverb.tick(sl, sr_, sr);
                if wm && sl.abs() > 0.02 { self.rev_at = self.samples + i as u64; }
                (l[i], r[i]) = Self::master_tick(&mut self.meq, &mut self.glue_comp, &self.mset, self.eq_on, self.master, self.glue_k, wm, &mut self.pre_peak, &mut self.quiet, dl + wl * self.wet, dr + wr * self.wet);
            }
        }
        // the meters: the block's peak, or the last one falling at about 20 dB a second
        for (p, e) in peak.iter_mut().zip(self.ext_peak.iter_mut()) { *p = p.max(*e); *e = 0.0; }
        peak[16] = l[..n].iter().chain(&r[..n]).fold(0.0f32, |a, x| a.max(x.abs()));
        let fall = 10f32.powf(-(n as f32 / sr) * 20.0 / 20.0);
        for (k, p) in peak.iter().enumerate() {
            self.held[k] = p.max(self.held[k] * fall);
            self.meters.peaks[k].store(self.held[k].to_bits(), std::sync::atomic::Ordering::Relaxed);
        }
        self.samples += n as u64;
        self.publish_live(asleep, beat);
        self.publish_smp();
    }

    /// The multi sound's voices for the screen (`noteline_core::sound::SmpLive`): the watched channel's sampler voices
    /// still sounding (oldest first), where each is in its sample. Relaxed stores into a fixed array, nothing allocated.
    fn publish_smp(&self) {
        let Some(ch) = self.meters.smp.watched() else { return };
        let mut out = [(0u64, noteline_core::sound::SmpNow::default()); noteline_core::sound::SMP_VOICES];
        let mut n = 0;
        if let Some(c) = self.chans.get(ch) {
            if let Some(m) = c.multi.as_deref() {
                for v in c.voices.iter().filter(|v| v.env.active() && v.smp.on && !v.smp.done) {
                    if n >= out.len() { break; }
                    let s = &v.smp;
                    let frames = m.zones.get(s.zone as usize).and_then(|z| z.layers.get(s.layer as usize)).and_then(|l| l.slots.get(s.slot as usize)).map_or(1, |x| x.audio.frames().max(1));
                    out[n] = (v.age, noteline_core::sound::SmpNow { zone: s.zone as usize, layer: s.layer as usize, slot: s.slot as usize, at: (s.pos / frames as f64) as f32,
                        vel: v.vel.min(1.0), level: v.env.now().0, note: s.note, released: !v.held });
                    n += 1;
                }
            }
        }
        // oldest first: the screen follows the newest
        out[..n].sort_unstable_by_key(|x| x.0);
        let mut vs = [noteline_core::sound::SmpNow::default(); noteline_core::sound::SMP_VOICES];
        for (d, s) in vs.iter_mut().zip(&out[..n]) { *d = s.1; }
        self.meters.smp.store(&vs[..n]);
    }

    /// The SOUNDS page's live drawings (`noteline_core::sound::Live`, 2026-11-26): where the LFOs, envelopes, vibrato,
    /// phaser, flanger and rotary of the channel the page watches are now, as a few relaxed stores after a block (none
    /// when it watches nothing). The LFOs that run free are shown while the channel is awake; a note's own (trig, one,
    /// half), its envelopes and vibrato while it sounds (the newest note's); the effects while the channel is awake.
    fn publish_live(&mut self, asleep: usize, beat: f32) {
        use noteline_core::sound as snd;
        let Some((ch, mask)) = self.meters.live.watched() else { return };
        let mut vals = [0.0f32; snd::LIVE_VALS];
        let (mut on, mut moving) = (0u64, 0u64);
        let last = &self.live_last;
        // shown (with these values), moving: said so, or (`None`) while the values change from block to block
        let mut put = |k: usize, v: [f32; 3], mv: Option<bool>| {
            if mask & 1 << k == 0 { return; }
            vals[snd::LIVE_PER * k..snd::LIVE_PER * k + 3].copy_from_slice(&v);
            let changed = (0..3).any(|j| (v[j] - last[snd::LIVE_PER * k + j]).abs() > 1e-4 * v[j].abs().max(1e-3));
            on |= 1 << k;
            if mv.unwrap_or(changed) { moving |= 1 << k; }
        };
        let sr = self.sr;
        // seconds since the channel's last note, the delay's time now (s): the echoes' ball
        let age = |c: &Chan| (self.samples.saturating_sub(c.on_at)) as f32 / sr;
        // the master: how long since its reverb was last fed (the tail's dot), what its glue follows, the peaks at the ceiling
        if ch == noteline_core::model::MASTER_CH as usize {
            let rs = self.reverb.settings();
            if self.wet > 0.0 && self.rev_at > 0 {
                let since = self.samples.saturating_sub(self.rev_at) as f32 / sr;
                put(snd::LIVE_REVERB, [since, 0.0, 0.0], Some(since < reverb::rt60(rs.kind, rs.size) + 0.3));
            }
            if self.mset.glue > 0.0 { put(snd::LIVE_GLUE, [self.glue_comp.level(), 0.0, 0.0], None); }
            put(snd::LIVE_MASTER, [self.pre_peak, self.held[16], 0.0], None);
            self.meters.live.store(ch, on, moving, &vals, mask);
            self.live_last = vals;
            return;
        }
        if let Some(c) = self.chans.get(ch).filter(|c| c.patch == Patch::Drums) {
            let ks = &c.kit.set;
            let awake = c.idle <= asleep;
            if awake && ks.delay.iter().any(|d| *d > 0.0) {
                let secs = params::delay_secs(ks.delay_beats, ks.delay_free, beat);
                put(snd::LIVE_KIT, [age(c), secs, 0.0], Some(age(c) < 12.0 * secs + 0.5));
            }
            for k in 0..12 {
                if let Some((t, vel)) = c.kit.newest(k) { put(snd::LIVE_DRUM + k, [t, vel, 0.0], Some(true)); }
            }
            let (lv, gr) = (c.comp.level(), c.comp.gain_db(c.tone.comp));
            if awake && c.tone.comp > 0.0 { put(snd::LIVE_MIX, [lv, gr, 1.0], None); }
        }
        if let Some(c) = self.chans.get(ch).filter(|c| !matches!(c.patch, Patch::Off | Patch::Drums)) {
            let t = &c.tone;
            let awake = c.idle <= asleep;
            let tonal = t.wave == params::NO_WAVE && t.model == params::NO_MODEL;
            let newest = c.voices.iter().filter(|v| v.env.active()).max_by_key(|v| v.age);
            for (k, l) in t.lfo.iter().enumerate() {
                if l.dest == 0 { continue; }
                // how much of it the newest note lets through (FADE)
                let fade = newest.map_or(1.0, |v| l.fade_gain(v.t));
                if matches!(l.mode, modlfo::FREE | modlfo::HOLD) {
                    if awake { put(snd::LIVE_LFO + k, [c.lph[k] as f32, modlfo::shape(l.shape, c.lph[k] as f32, c.lrnd[k]), fade], Some(true)); }
                } else if let Some(v) = newest {
                    // one / half stop at the end of their cycle / half
                    let end = match l.mode { modlfo::ONE => 1.0, modlfo::HALF => 0.5, _ => f32::MAX };
                    put(snd::LIVE_LFO + k, [v.lph[k] as f32, modlfo::shape(l.shape, v.lph[k] as f32, v.lrnd[k]), fade], Some((v.lph[k] as f32) < end));
                }
            }
            if let Some(v) = newest {
                for (k, e) in t.menv.iter().enumerate() {
                    let (level, stage) = v.menv[k].now();
                    if e.dest == 0 || stage == 0 { continue; }
                    // still at its sustain (and not looping): shown, not moving
                    let moves = !v.menv[k].settled(e.s) || (e.lp && v.held);
                    put(snd::LIVE_ENV + k, [level, stage as f32, v.menv[k].released_from()], Some(moves));
                }
                // the vibrato's LFO, when something uses it (the pitch, PWM, FILTER, TREMOLO)
                let vd = t.vib_cents * v.art.vib + v.art.vib_cents;
                if vd > 0.0 || t.pwm > 0.0 || t.lfo_cut > 0.0 || t.trem > 0.0 {
                    let hz = if t.lfo_beats > 0.0 { 1.0 / (beat * t.lfo_beats) } else { t.vib_hz };
                    let plain = ((v.t * hz).fract(), if v.art.vib_now { 1.0 } else { ((v.t - 0.25) * 2.0).clamp(0.0, 1.0) });
                    let (ph, swell) = if t.vib_human > 0.0 { v.vib.now(v.art.vib_now).unwrap_or(plain) } else { plain };
                    if hz > 0.0 { put(snd::LIVE_VIB, [ph, if vd > 0.0 { swell } else { 1.0 }, 0.0], Some(true)); }
                }
                // the level envelope (the tonal path: the wave and macro sounds have it too)
                let (level, stage) = v.env.now();
                put(snd::LIVE_AMP_ENV, [level, stage as f32, v.env.released_from()], Some(!v.env.settled(t.s)));
                // what the newest note did at the block's last sample (`Seen`): the filters, FM, the sync, the pulse width
                let sn = v.seen;
                if t.wave == params::NO_WAVE && t.model == params::NO_MODEL {
                    put(snd::LIVE_FILTER, [sn.fc, sn.res, sn.fe], None);
                    if sn.bhz > 20.5 || sn.bwid < 9.9 { put(snd::LIVE_FILTER2, [sn.bhz, sn.bwid, 0.0], None); }
                    let penv = if t.p_env != 0.0 { t.p_env * (-v.t / t.p_decay.max(0.001)).exp() } else { 0.0 };
                    put(snd::LIVE_PITCH, [if t.p_env != 0.0 { v.t } else { 0.0 }, sn.sync, penv], None);
                    put(snd::LIVE_FM, [sn.fa, if t.fm_env > 0.0 { v.t } else { 0.0 }, 0.0], None);
                    put(snd::LIVE_FM2, [sn.f2a, if t.x.fm2_env > 0.0 { v.t } else { 0.0 }, 0.0], None);
                    put(snd::LIVE_OSC, [sn.pw, sn.wave, 0.0], None);
                }
                if t.x.breath.level > 0.0 { let (l, st) = v.benv.now(); if st != 0 { put(snd::LIVE_BREATH, [l, st as f32, 0.0], None); } }
                if tonal {
                    put(snd::LIVE_TIMBRE, [sn.fold, sn.pd, sn.sub], None);
                    let d = t.x.drift;
                    if d.pitch > 0.0 || d.filter > 0.0 { put(snd::LIVE_DRIFT, [v.drift[0], v.drift[7], 0.0], Some(true)); }
                    // STEPS: the step it is on (the same clock as `tonal`'s)
                    if t.table != 0 || t.chord != 0 { put(snd::LIVE_STEPS, [v.t * steps::rate(t.speed, beat), 0.0, 0.0], Some(true)); }
                }
                // MOD: the newest note's velocity, its aftertouch (the key's, else the channel's), the breath; MOD 2: its key, its
                // random value, the wheel
                put(snd::LIVE_MOD, [v.vel.min(1.0), v.at.max(c.at), c.wind_s[0]], None);
                put(snd::LIVE_MOD2, [(v.note as f32 - 60.0) / 48.0, v.nrnd, c.wheel], None);
            }
            if t.x.wind.on() && (newest.is_some() || awake) { put(snd::LIVE_WIND, [c.wind_s[0], c.wind_s[1], 0.0], None); }
            if let Some(u) = self.crossing(ch) { put(snd::LIVE_CROSS, [u, 0.0, 0.0], Some(true)); }
            // VOICE: how many sound, how many are held, the newest's level
            let (n, held) = c.voices.iter().filter(|v| v.env.active()).fold((0, 0), |(n, h), v| (n + 1, h + v.held as u8));
            if n > 0 || awake { put(snd::LIVE_VOICE, [n as f32, held as f32, newest.map_or(0.0, |v| v.env.now().0)], None); }
            if awake {
                if t.x.phaser.mix > 0.0 { put(snd::LIVE_PHASER, [c.phaser.phase(), 0.0, 0.0], Some(true)); }
                if t.x.flanger.mix > 0.0 { put(snd::LIVE_FLANGER, [c.flanger.phase(), 0.0, 0.0], Some(true)); }
                if t.x.rotary.mix > 0.0 { let (h, d) = c.rotary.phases(); put(snd::LIVE_ROTARY, [h, d, 0.0], Some(true)); }
                // WAH: its cutoff now, as `Wah::tick` works it out (the follower, the pedal)
                let w = t.x.wah;
                if w.mix > 0.0 {
                    let amt = ((c.wah.level() * 6.0 * w.sens).min(1.0) + c.post[3]).clamp(0.0, 1.0);
                    let fc = (w.base * 2f32.powf(w.range * if w.mode >= 2 { 1.0 - amt } else { amt })).clamp(30.0, self.sr * 0.45);
                    put(snd::LIVE_WAH, [fc, 0.0, 0.0], None);
                }
                if t.chorus.mix > 0.0 { put(snd::LIVE_CHORUS, [c.chorus.phase(), 0.0, 0.0], Some(true)); }
                if t.delay.mix > 0.0 {
                    let secs = params::delay_secs(t.delay_beats, t.delay_free, beat);
                    let d = [age(c), secs, 0.0];
                    let mv = Some(age(c) < 12.0 * secs + 0.5);
                    put(snd::LIVE_DELAY, d, mv);
                    put(snd::LIVE_BBD, d, mv);
                }
                if t.comp > 0.0 || t.gate > 0.0 { put(snd::LIVE_MIX, [c.comp.level(), c.comp.gain_db(t.comp), c.gate.gain()], None); }
                if t.x.formant.mix > 0.0 { if let Some((vw, sh, rs)) = c.form.at { put(snd::LIVE_FORMANT, [vw, sh, rs], None); } }
            }
        }
        self.meters.live.store(ch, on, moving, &vals, mask);
        self.live_last = vals;
    }

    /// Render a block with MIDI messages at sample offsets inside it (in order).
    pub fn render_events(&mut self, l: &mut [f32], r: &mut [f32], events: &[(usize, [u8; 3])]) { self.render_events_with(l, r, events, None) }

    /// As `render_events`, with sound from outside (Audio Units: ext_l, ext_r, at least the block long, and each
    /// channel's peak for the MIXER meters) mixed in before the master, so the master's level and glue act on it too.
    pub fn render_events_with(&mut self, l: &mut [f32], r: &mut [f32], events: &[(usize, [u8; 3])], ext: Option<(&[f32], &[f32], [f32; 16])>) {
        self.render_events_ins(l, r, events, ext, None)
    }

    /// As `render_events_with`, with Audio Unit effects (`Inserts`, the standalone's rack) on the channels and the
    /// master that have them.
    pub fn render_events_ins(&mut self, l: &mut [f32], r: &mut [f32], events: &[(usize, [u8; 3])], ext: Option<(&[f32], &[f32], [f32; 16])>,
                             ins: Option<&mut (dyn Inserts + 'static)>) {
        self.render_events_rigs(l, r, events, ext, ins, None)
    }

    /// As `render_events_ins`, with what the rigs (the EWI's and the SL88's, 2026-12-15) put into the reverb, and what of
    /// them goes past it and the master's effects (the rest of them is in `ext`).
    pub fn render_events_rigs(&mut self, l: &mut [f32], r: &mut [f32], events: &[(usize, [u8; 3])], ext: Option<(&[f32], &[f32], [f32; 16])>,
                              mut ins: Option<&mut (dyn Inserts + 'static)>, rigs: Option<Rigs>) {
        if let Some((_, _, p)) = ext { for (a, b) in self.ext_peak.iter_mut().zip(p) { *a = a.max(b); } }
        let part = |a: usize, b: usize| ext.map(|(el, er, _)| (&el[a..b], &er[a..b]));
        let bus = |a: usize, b: usize| rigs.map(|g| Rigs { send: g.send.map(|s| &s[a..b]), past: g.past.map(|s| &s[a..b]) });
        let n = l.len().min(r.len());
        let mut at = 0;
        for (off, msg) in events {
            let off = (*off).min(n);
            if off > at { self.render_from(&mut l[at..off], &mut r[at..off], part(at, off), ins.as_deref_mut(), bus(at, off)); at = off; }
            self.midi(*msg);
        }
        if at < n { self.render_from(&mut l[at..n], &mut r[at..n], part(at, n), ins, bus(at, n)); }
    }

    /// Silent now, and nothing left of it: every effect and the reverb empty (what they held would come out when it is played again).
    pub(crate) fn silence(&mut self) {
        for c in 0..16 { self.midi([0xB0 | c, 120, 0]); }
        for c in &mut self.chans { if c.patch != Patch::Off { c.sleep(); for v in &mut c.voices { v.smp = Default::default(); } } c.idle = usize::MAX / 2; }
        self.reverb.clear();
        self.quiet = usize::MAX / 2;
    }
    /// Anything still sounding (voices, drums, delay / reverb tails)?
    pub fn busy(&self) -> bool { let a = self.sleep_after(); self.cross.on || self.chans.iter().any(|c| c.patch != Patch::Off && c.idle <= a) || self.quiet <= (self.sr * 0.5) as usize }
    /// How long a channel stays awake after it last made a sound: longer than its delay's longest time (2 beats, or a
    /// free time's seconds: `free_delay`), so a repeat still on its way keeps it awake.
    fn sleep_after(&self) -> usize { ((0.5 + 1.5 * (2.0 * 60.0 / self.bpm).max(self.free_delay)) * self.sr) as usize }
}

impl Synth {
    /// The master on one sample of the mix (the dry sound and the reverb): EQ, VOLUME, GLUE, WIDTH, the ceiling; and
    /// how long it has been quiet (`busy`).
    #[allow(clippy::too_many_arguments)]
    #[inline(always)]
    fn master_tick(meq: &mut [Biquad; 4], glue: &mut Comp, ms: &params::MasterSet, eq_on: bool, master: f32, glue_k: (f32, f32, f32), wm: bool,
                   pre_peak: &mut f32, quiet: &mut usize, xl: f32, xr: f32) -> (f32, f32) {
        let (mut xl, mut xr) = (xl, xr);
        if eq_on { let a = meq[0].run(xl); xl = meq[1].run(a); let b = meq[2].run(xr); xr = meq[3].run(b); }
        let m = MASTER * master;
        let (ga, gr, gs) = glue_k;
        let (ml, mr) = glue.tick_with(xl * m, xr * m, ms.glue, ga, gr, gs);
        let (ml, mr) = if ms.width == 1.0 { (ml, mr) } else { let (mid, side) = ((ml + mr) * 0.5, (ml - mr) * 0.5 * ms.width); (mid + side, mid - side) };
        let ce = ms.ceiling;
        if wm { *pre_peak = pre_peak.max(ml.abs()).max(mr.abs()); }
        // the master (the reverb's tail too): how long it has been quiet, for `busy`
        if ml.abs() > QUIET || mr.abs() > QUIET { *quiet = 0; } else { *quiet = quiet.saturating_add(1); }
        if ce == 1.0 { (limit(ml), limit(mr)) } else { (limit(ml / ce) * ce, limit(mr / ce) * ce) }
    }
}

/// What the rigs send (left, right, as long as the block): into the master's reverb, and past it (`render_events_rigs`).
#[derive(Clone, Copy)]
pub struct Rigs<'a> { pub send: [&'a [f32]; 2], pub past: [&'a [f32]; 2] }

/// Audio Unit effects (2026-11-27, the standalone's rack): a channel's sound after its own effects and PAN (its reverb
/// send taken before them), and the master's mix after the reverb comes back, before EQ, played through them in place.
/// Called on the audio thread, a piece (`PIECE` samples at most) at a time.
pub trait Inserts {
    /// A bit per channel (0–15) that has effects, bit 16 the master.
    fn mask(&self) -> u32;
    /// Play `l` / `r` through channel `ch`'s effects (16: the master's), in place.
    fn run(&mut self, ch: usize, l: &mut [f32], r: &mut [f32]);
}

/// How many samples the stages take at a time when there are Audio Unit effects.
pub const PIECE: usize = 256;

/// The buffers those stages work in (made once with the synth: the audio thread allocates nothing).
struct InsBufs { ch_l: Vec<[f32; PIECE]>, ch_r: Vec<[f32; PIECE]>, dry_l: [f32; PIECE], dry_r: [f32; PIECE], send_l: [f32; PIECE], send_r: [f32; PIECE] }
impl InsBufs {
    fn new() -> InsBufs { InsBufs { ch_l: vec![[0.0; PIECE]; 16], ch_r: vec![[0.0; PIECE]; 16], dry_l: [0.0; PIECE], dry_r: [0.0; PIECE], send_l: [0.0; PIECE], send_r: [0.0; PIECE] } }
}

/// The master level, before the ceiling: leaves the mix some headroom.
const MASTER: f32 = 0.7;
/// Under this (-100 dB) a channel or the master counts as quiet.
const QUIET: f32 = 1e-5;

/// A pitch bend message in semitones (noteline_core BEND_RANGE).
fn bend_of(msg: [u8; 3]) -> f32 { ((msg[1] as u16 | (msg[2] as u16) << 7) as f32 - 8192.0) / 8191.0 * 12.0 }

/// A soft ceiling on the master: transparent below about -6 dB, never past ±1.
fn limit(x: f32) -> f32 { if x.abs() < 0.5 { x } else { x.signum() * (0.5 + 0.5 * sat((x.abs() - 0.5) * 2.0)) } }

// ----- the song -----

/// The patch each MIDI channel plays in this song: a channel plays a built-in sound when one of its
/// note columns has one (the first such column decides); otherwise Off (its notes go out as MIDI).
pub fn patches(song: &noteline_core::model::Song) -> [Patch; 16] {
    let mut out = [Patch::Off; 16];
    for t in song.tracks.iter().rev() {
        if t.points() || t.sound == 0 { continue; }
        let name = noteline_core::model::SOUNDS.get(t.sound as usize).copied().unwrap_or("");
        out[(t.ch & 15) as usize] = Patch::from_name(name);
    }
    out
}

impl Synth {
    /// Follow the song: each channel's patch and the tempo. Cheap, and allocates nothing: call it before every block.
    pub fn follow(&mut self, song: &noteline_core::model::Song) { self.follow_at(song, song.bpm) }
    /// The same at the tempo heard now (`Player::bpm_at`: a tempo column's).
    pub fn follow_at(&mut self, song: &noteline_core::model::Song, bpm: f64) {
        self.set_bpm(bpm as f32);
        self.breath_cols = song.tracks.iter().enumerate().filter(|(i, t)| t.cc() == Some(2) && song.audible(*i)).fold(0, |m, (_, t)| m | 1 << (t.ch & 15));
        let ps = patches(song);
        let print = fingerprint(&song.sound_set);
        let n = (self.samples - self.followed) as usize;
        self.followed = self.samples;
        if self.set_print != Some(print) || ps.iter().zip(&self.chans).any(|(p, c)| c.patch != *p) {
            // (a channel waiting to cross: again at the next block)
            self.set_print = if self.apply(song, &ps, n) { None } else { Some(print) };
        }
        self.follow_multis(song, n);
    }
    /// The multi channels' multisamples: the song's path for each, borrowed from the bank once loaded (asked for till
    /// then: silent meanwhile). A change silences the channel's sample voices (their places were in the old one), or crosses
    /// (CROSSFADE: the old one plays till the new one is loaded).
    fn follow_multis(&mut self, song: &noteline_core::model::Song, n: usize) {
        for ch in 0..self.chans.len() {
            let path = if self.chans[ch].patch == Patch::Multi { song.multis.get(&(ch as u8)).map_or("", |s| s.as_str()) } else { "" };
            let h = xfade::path_hash(path);
            if h == self.chans[ch].multi_at && (self.chans[ch].multi.is_some() || h == 0) { continue; }
            if h != self.chans[ch].multi_at && self.cross_multi(ch, path, h, n) { continue; }
            let got = if h == 0 { None } else { multi::bank::get(path) };
            let c = &mut self.chans[ch];
            if got.is_some() || c.multi_at != h {
                for v in &mut c.voices { v.smp.on = false; }
                c.multi = got;
                c.multi_at = h;
            }
        }
    }
    /// The song's settings (the SOUNDS page) into every channel's sound (`apply_chans`) and the master. True: some channel is
    /// still waiting to cross.
    fn apply(&mut self, song: &noteline_core::model::Song, ps: &[Patch; 16], n: usize) -> bool {
        let waits = self.apply_chans(song, ps, n);
        song_values(song, noteline_core::model::MASTER_CH, "master", 0, &mut self.vals[MASTER_SLOT]);
        let (list, vals) = (params::params("master", 0), &self.vals[MASTER_SLOT]);
        let get = |p: &noteline_core::sound::SoundParam| index_in(list, p).map(|i| vals[i]);
        let (rev, wet, master, ms) = params::master_from(&params::values("master", 0, &get));
        self.reverb.set(rev, self.sr);
        (self.wet, self.master) = (wet, master);
        let sr = self.sr;
        if ms != self.mset || self.glue_k.0 == 0.0 {
            let (lo, hi) = (Biquad::low_shelf(ms.low_f, ms.low, sr), Biquad::high_shelf(ms.high_f, ms.high, sr));
            for (i, q) in self.meq.iter_mut().enumerate() { q.take(if i % 2 == 0 { &lo } else { &hi }); }
            let on = ms.low != 0.0 || ms.high != 0.0;
            if on && !self.eq_on { self.meq = self.meq.map(|q| { let mut f = Biquad::default(); f.take(&q); f }); }   // from silence, not an old state
            self.eq_on = on;
            self.glue_k = (Comp::coef(ms.attack, sr), Comp::coef(ms.release, sr), 1.0 - 1.0 / ms.ratio.max(1.0));
            self.mset = ms;
        }
        waits
    }
    /// One channel's settings (the song's as last applied, then what CCs drive) into its sound. Allocates nothing:
    /// a CC driving a setting comes here on the audio thread.
    fn apply_ch(&mut self, ch: usize) {
        let Synth { chans, vals, sr, .. } = self;
        let c = &mut chans[ch];
        if c.patch == Patch::Off { return; }
        let name = params::patch_name(c.patch);
        let list = params::params(name, c.preset);
        let (tone, kit) = {
            let (over, vals) = (&c.cc_over, &vals[ch]);
            let get = |p: &noteline_core::sound::SoundParam| over.iter().find(|(k, _)| *k == p.key).map(|o| o.1).or_else(|| index_in(list, p).map(|i| vals[i]));
            let v = params::values(name, c.preset, &get);
            if c.patch == Patch::Drums { (params::drum_tone(&v), Some(params::kit_from(&v))) } else { (params::tone_from(c.patch, &v), None) }
        };
        c.tone = tone;
        if let Some(k) = kit { c.kit.set = k; }
        c.amp.retune(*sr, &c.tone);
    }
    /// Does this message belong to a channel the synth plays (so it shouldn't also go out as MIDI)?
    pub fn takes(&self, msg: &[u8; 3]) -> bool { self.patch((msg[0] & 15) as usize) != Patch::Off }
}

/// Where `p` is in `list` (one of `params::params`' lists): by its place when it is one of them, else by its key.
fn index_in(list: &[noteline_core::sound::SoundParam], p: &noteline_core::sound::SoundParam) -> Option<usize> {
    let size = std::mem::size_of::<noteline_core::sound::SoundParam>();
    let (base, at) = (list.as_ptr() as usize, p as *const _ as usize);
    if at >= base && at < base + std::mem::size_of_val(list) && (at - base) % size == 0 { return Some((at - base) / size).filter(|i| *i < MAX_PARAMS); }
    list.iter().position(|q| q.key == p.key).filter(|i| *i < MAX_PARAMS)
}

/// The preset the song has a channel's sound on (allocates nothing).
fn song_preset(song: &noteline_core::model::Song, ch: u8, sound: &str) -> usize {
    song.sound_set.range((ch, String::new())..(ch.saturating_add(1), String::new()))
        .find(|((_, k), _)| k.strip_prefix(sound).and_then(|r| r.strip_prefix('.')) == Some(noteline_core::sound::PRESET_KEY))
        .map_or(0, |(_, v)| v.round().max(0.0) as usize)
}

/// A sound's settings on a channel as the song has them (the preset's defaults where it doesn't), by the sound's list.
fn song_values(song: &noteline_core::model::Song, ch: u8, sound: &str, preset: usize, out: &mut [f32; MAX_PARAMS]) {
    let list = params::params(sound, preset);
    for (o, p) in out.iter_mut().zip(list) { *o = p.default; }
    // the song keys them "sound.setting" (an empty String allocates nothing: the bounds are free)
    for ((_, k), v) in song.sound_set.range((ch, String::new())..(ch.saturating_add(1), String::new())) {
        let Some(key) = k.strip_prefix(sound).and_then(|r| r.strip_prefix('.')) else { continue };
        if let Some(i) = list.iter().position(|p| p.key == key).filter(|i| *i < MAX_PARAMS) { out[i] = *v; }
    }
}

/// The song's settings in a number, to see a change without keeping a copy (`follow`, every block).
fn fingerprint(set: &std::collections::BTreeMap<(u8, String), f32>) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    for ((c, k), v) in set { c.hash(&mut h); k.hash(&mut h); v.to_bits().hash(&mut h); }
    set.len().hash(&mut h);
    h.finish()
}

/// A 16-bit stereo WAV file of `l` / `r`.
pub fn wav(l: &[f32], r: &[f32], sr: u32) -> Vec<u8> {
    let n = l.len().min(r.len());
    let data = (n * 4) as u32;
    let mut out = Vec::with_capacity(44 + n * 4);
    out.extend(b"RIFF"); out.extend((36 + data).to_le_bytes()); out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes()); out.extend(1u16.to_le_bytes()); out.extend(2u16.to_le_bytes());
    out.extend(sr.to_le_bytes()); out.extend((sr * 4).to_le_bytes()); out.extend(4u16.to_le_bytes()); out.extend(16u16.to_le_bytes());
    out.extend(b"data"); out.extend(data.to_le_bytes());
    for i in 0..n { for s in [l[i], r[i]] { out.extend(((s.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes()); } }
    out
}

/// What the SOUNDS page's drawings read from the engine (`Shell.shapes`): its waves (the instrument waves included, read
/// slowly: their full harmonics), its step tables, FORMANT's bands, the delay's times and each drum's body.
pub const SHAPES: noteline_core::sound::Shapes = noteline_core::sound::Shapes {
    wave: |w, p, pw| osc(w.min(params::WAVES.len() as u8 - 1), p, 1e-4, pw, 48000.0),
    step: steps::step_at,
    formant: |v, shift, reso| Formant::bands(v, shift, reso, 48000.0).map(|(g, hz, k)| (hz, g, k)),
    delay_beats: |i| params::DELAY_TIMES.get(i).copied().unwrap_or(0.5),
    drum: drums::body,
    reverb: reverb::rt60,
    multi: multi::bank::state,
    multi_peaks: multi::bank::peaks,
};

/// One sample of wave `w` (`params::WAVES`): the instruments from their tables (`inst`), the rest as `dsp::wave`.
fn osc(w: u8, p: f32, dt: f32, pw: f32, sr: f32) -> f32 {
    // (a bowed string or a reed where only a still wave will do: the one nearest it)
    let w = if w >= params::PHYS0 { params::INST0 + phys::STILL[((w - params::PHYS0) as usize).min(phys::STILL.len() - 1)] } else { w };
    if w >= params::INST0 { inst::read((w - params::INST0) as usize, p, dt * sr) } else { wave(w, p, dt, pw) }
}

/// FORMANT on a stereo pair: four band-passes at the vowel's resonances (`wavetable::VOWELS`, an alto's; `vowel` 0..4 a o u e i, between
/// them in between), SHIFT semitones up or down (a smaller or a bigger mouth), RESONANCE narrower (1) or wider (0); `mix` of it.
#[allow(clippy::too_many_arguments)]
/// FORMANT on a channel: four band-passes a side, and their coefficients (gain, g, k) as last worked out for (vowel,
/// shift, resonance): made again only when one of those moves (an LFO on DEST vowel), not every sample.
#[derive(Clone, Copy, Default)]
struct Formant { f: [[Svf; 4]; 2], at: Option<(f32, f32, f32)>, co: [(f32, f32, f32); 4] }
impl Formant {
    /// The four bands at `vowel` (0..4), `shift` semitones, `reso` (0..1): (gain, Hz, bandwidth / Hz).
    fn bands(vowel: f32, shift: f32, reso: f32, sr: f32) -> [(f32, f32, f32); 4] {
        let v = vowel.clamp(0.0, 4.0);
        let i = (v as usize).min(3);
        let w = v - i as f32;
        let sh = 2f32.powf(shift / 12.0);
        std::array::from_fn(|j| {
            let (a, b) = (wavetable::VOWELS[i][j], wavetable::VOWELS[i + 1][j]);
            let hz = ((a.0 + (b.0 - a.0) * w) * sh).clamp(40.0, sr * 0.45);
            let bw = wavetable::BANDWIDTH[j] * (2.0 - 1.5 * reso) * sh;
            (a.1 + (b.1 - a.1) * w, hz, (bw / hz).clamp(0.02, 1.4))
        })
    }
    #[allow(clippy::too_many_arguments)]
    fn tick(&mut self, x: f32, y: f32, mix: f32, vowel: f32, shift: f32, reso: f32, sr: f32) -> (f32, f32) {
        if self.at != Some((vowel, shift, reso)) {
            self.at = Some((vowel, shift, reso));
            for (co, (g, hz, k)) in self.co.iter_mut().zip(Formant::bands(vowel, shift, reso, sr)) {
                *co = (g, (std::f32::consts::PI * hz / sr).tan(), k);
            }
        }
        let (mut wl, mut wr) = (0.0, 0.0);
        for (j, (g, gg, k)) in self.co.iter().enumerate() {
            wl += g * self.f[0][j].run(x, *gg, *k, 1);
            wr += g * self.f[1][j].run(y, *gg, *k, 1);
        }
        (x * (1.0 - mix) + 1.5 * wl * mix, y * (1.0 - mix) + 1.5 * wr * mix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms(x: &[f32]) -> f32 { (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt() }

    #[test]
    fn every_sound_s_settings_fit_and_the_lists_agree() {
        // every sound's list (each preset's too) within MAX_PARAMS
        for sound in noteline_core::model::SOUNDS.iter().filter(|s| **s != "midi").chain(&["master"]) {
            let n = params::params(sound, 0).first().map_or(1, |p| if *sound == "master" { 1 } else { p.max as usize + 1 });
            for k in 0..n { assert!(params::params(sound, k).len() <= MAX_PARAMS, "{sound} #{k}: {} settings", params::params(sound, k).len()); }
        }
        // the DEST numbers the engine reads by name
        use modlfo::*;
        for (i, name) in [(PITCH, "pitch"), (FINE, "fine pitch"), (PW, "pulse width"), (DETUNE, "detune"), (OSC3, "osc 3"), (NOISE, "noise"), (RING, "ring"),
            (SYNC, "sync"), (FM, "fm"), (CUTOFF, "cutoff"), (RESO, "resonance"), (BASE, "base"), (WIDTH, "width"), (LEVEL, "level"), (PAN, "pan"),
            (BITS, "bits"), (RATE, "rate"), (DRIVE, "overdrive"), (LFO_DEPTH, "lfo 1 depth"), (ATTACK, "attack"), (DECAY, "decay"), (RELEASE, "release"),
            (FM2, "fm 2"), (FEEDBACK, "feedback"), (FOLD, "fold"), (PD, "pd"), (SUB, "sub"), (WAH, "wah"), (ROTARY, "rotary"), (VOWEL, "vowel"), (BREATH, "breath")] {
            assert_eq!(DESTS[i], name, "DEST {i}");
        }
        // the wave lists: the instruments after INST0, OSC 4's and SUB's choices by their dsp::wave numbers
        assert_eq!(&params::WAVES[params::INST0 as usize..params::PHYS0 as usize], &inst::NAMES[..]);
        assert_eq!(&params::WAVES[params::PHYS0 as usize..], &phys::NAMES[..]);
        assert_eq!(&params::WAVES[..params::OSC4_WAVES.len()], &params::OSC4_WAVES[..]);
        for (i, w) in params::SUB_WAVES.iter().enumerate() { assert_eq!(params::WAVES[params::SUB_INDEX[i] as usize], *w); }
    }

    #[test]
    fn each_patch_sounds_and_stays_in_range() {
        for (p, note) in [(Patch::Lead, 76u8), (Patch::Guitar, 40), (Patch::Bass, 28), (Patch::Clean, 52), (Patch::Fretless, 33), (Patch::Synth, 76), (Patch::Macro, 60), (Patch::Wave, 60), (Patch::Chip, 72), (Patch::Keys, 60), (Patch::Drums, 36), (Patch::Drums, 38), (Patch::Drums, 42), (Patch::Drums, 47)] {
            let mut s = Synth::new(48000.0);
            s.set_patch(0, p);
            let (mut l, mut r) = (vec![0.0; 24000], vec![0.0; 24000]);
            s.render_events(&mut l, &mut r, &[(100, [0x90, note, 110]), (12000, [0x80, note, 0])]);
            assert!(l.iter().chain(&r).all(|v| v.is_finite() && v.abs() <= 1.0), "{p:?}");
            let level = rms(&l[100..12000]).max(rms(&r[100..12000]));
            assert!(level > 0.01, "{p:?} {note}: rms {level}");
        }
    }

    #[test]
    fn note_off_lets_it_fade_and_silence_costs_nothing() {
        let mut s = Synth::new(48000.0);
        s.set_patch(1, Patch::Lead);
        let (mut l, mut r) = (vec![0.0; 48000 * 8], vec![0.0; 48000 * 8]);
        s.render_events(&mut l, &mut r, &[(0, [0x91, 69, 100]), (4800, [0x81, 69, 0])]);
        assert!(rms(&l[48000 * 7..]) < 1e-4, "tails gone after 7 s");
        assert!(!s.busy());
    }

    #[test]
    fn outside_sound_goes_through_the_master_and_shows_on_its_meter() {
        let peak = |s: &mut Synth, ext: f32| {
            let (mut l, mut r) = (vec![0.0; 512], vec![0.0; 512]);
            let e = vec![ext; 512];
            let mut p = [0.0f32; 16];
            p[3] = ext;
            s.render_events_with(&mut l, &mut r, &[], Some((&e, &e, p)));
            l.iter().fold(0.0f32, |a, x| a.max(x.abs()))
        };
        let mut s = Synth::new(48000.0);
        let m = noteline_core::sound::new_meters();
        s.share_meters(&m);
        let full = peak(&mut s, 0.4);
        assert!((full - 0.4 * MASTER).abs() < 1e-3, "through the master level: {full}");
        let meter = |k: usize| f32::from_bits(m.peaks[k].load(std::sync::atomic::Ordering::Relaxed));
        assert!((meter(3) - 0.4).abs() < 1e-3, "channel 4's meter: {}", meter(3));
        assert!(meter(16) > 0.2 && meter(0) == 0.0);
        s.master = 0.5;                                        // the MIXER's master volume
        let half = peak(&mut s, 0.4);
        assert!((half - full * 0.5).abs() < 1e-3, "{half} vs {full}");
    }

    #[test]
    fn other_channels_and_off_patches_stay_silent() {
        let mut s = Synth::new(44100.0);
        s.set_patch(3, Patch::Guitar);
        let (mut l, mut r) = (vec![0.0; 4410], vec![0.0; 4410]);
        s.render_events(&mut l, &mut r, &[(0, [0x90, 40, 100])]);          // channel 1: no patch
        assert!(l.iter().chain(&r).all(|v| *v == 0.0));
    }
}
