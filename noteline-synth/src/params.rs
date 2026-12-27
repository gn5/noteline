//! The settings the SOUNDS page shows for each sound, with their ranges and defaults (the defaults
//! are the sounds as designed), and how a set of values becomes a `Tone`, a drum kit's `KitSet` or
//! the master's settings. The core only sees the lists (`params`); values live in the song.

use crate::{Band, Bbd, Bell, DelaySet, SecondDelay, Breath, ChorusSet, Drift, FlangerSet, FormantSet, Osc3, Osc4, Patch, PhaserSet, RotarySet, Route, Spread, Tone, WahSet, WindSet};
use crate::wavetable::{WaveCtl, NAMES as WAVE_PRESETS, PRESETS};
use noteline_core::delays;
use noteline_core::sound::{Fmt, SoundParam};
use crate::steps::{CHORD_NAMES, NAMES as STEP_NAMES, SPEED_NAMES};
use crate::modlfo::{DESTS, MODES, ROUTES, SHAPES, SPEEDS};

const HZ: Fmt = Fmt::Num(0, "Hz");
const MS: Fmt = Fmt::Num(0, "ms");
const PCT: Fmt = Fmt::Num(0, "%");
const DB: Fmt = Fmt::Num(1, "dB");
const ST: Fmt = Fmt::Num(0, "st");
const CENTS: Fmt = Fmt::Num(1, "ct");
/// The delay's time, in beats: `DELAY_TIMES[i]` for `DELAY_NAMES[i]` (append only: songs keep the place). 2026-11-27: the
/// faster ones (1/64 … dot 1/16, 1/32 t, 1/16 t), 1/2 t, and "free" (`FREE_TIME`: FREE's milliseconds, out of time);
/// shown in the order of `DELAY_ORDER`, in the subgroups of `DELAY_SUBS` (the popup's tabs).
pub const DELAY_NAMES: [&str; 16] = ["1/16", "1/8", "dot 1/8", "1/4", "dot 1/4", "1/2", "1/8 t", "1/4 t",
    "1/64", "1/32", "dot 1/32", "dot 1/16", "1/32 t", "1/16 t", "1/2 t", "free"];
pub const DELAY_TIMES: [f32; 16] = [0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 1.0 / 3.0, 2.0 / 3.0,
    0.0625, 0.125, 0.1875, 0.375, 1.0 / 12.0, 1.0 / 6.0, 4.0 / 3.0, 0.0];
pub const DELAY_SUBS: [&str; 16] = ["straight", "straight", "dotted", "straight", "dotted", "straight", "triplet", "triplet",
    "straight", "straight", "dotted", "dotted", "triplet", "triplet", "triplet", "free"];
pub const DELAY_ORDER: [u8; 16] = [8, 9, 0, 1, 3, 5, 10, 11, 2, 4, 12, 13, 6, 7, 14, 15];
/// The "free" time: FREE (`d_ms`) instead of a note value.
pub const FREE_TIME: usize = 15;
/// TIME as shown: in subgroups, shortest first.
const fn delay_pick(x: SoundParam) -> SoundParam { SoundParam { sub: &DELAY_SUBS, order: &DELAY_ORDER, ..x } }
/// The delay's time from TIME and FREE: (beats, seconds; seconds > 0 when free, out of time).
pub(crate) fn delay_time(v: &Values) -> (f32, f32) {
    let i = (v.get("d_time") as usize).min(DELAY_TIMES.len() - 1);
    if i == FREE_TIME { (0.5, v.get("d_ms") / 1000.0) } else { (DELAY_TIMES[i], 0.0) }
}
/// The echo's time in seconds: free, else that many beats of `beat` seconds.
pub(crate) fn delay_secs(beats: f32, free: f32, beat: f32) -> f32 { if free > 0.0 { free } else { beat * beats } }
/// The LFO's TEMPO: free (its RATE in Hz) or a note value, `LFO_BEATS[i]` beats a cycle.
pub const LFO_NAMES: [&str; 10] = ["free", "1/1", "1/2", "1/4", "1/8", "1/16", "1/4 t", "1/8 t", "1/16 t", "dot 1/8"];
pub const LFO_BEATS: [f32; 10] = [0.0, 4.0, 2.0, 1.0, 0.5, 0.25, 2.0 / 3.0, 1.0 / 3.0, 1.0 / 6.0, 0.75];

#[allow(clippy::too_many_arguments)]
const fn p(key: &'static str, label: &'static str, group: &'static str, min: f32, max: f32, step: f32, default: f32, fmt: Fmt, note: u8) -> SoundParam {
    SoundParam { key, label, group, min, max, step, default, fmt, note, log: false, sub: &[], order: &[], about: &[] }
}
/// The same on a log scale (frequencies, times).
const fn lg(x: SoundParam) -> SoundParam { SoundParam { log: true, ..x } }

/// The oscillators' waves (OSC and OSC 3): `Tone` stores the index (`dsp::wave`). After the first five (2026-11-24):
/// the NES triangle (32 raw steps), the NES noise (long: a hiss; metal: its short loop, a pitched buzz; the note
/// sets the colour) and the C64's combined waves (saw and triangle, pulse and triangle ANDed: thin, gritty).
/// Then (same day) "string": a plucked string (Karplus–Strong, the macro sound's), PULSE WIDTH where it is picked
/// (low: near the bridge, bright and thin; 50 %: the middle, hollow), the velocity how hard.
/// Then (2026-11-25) the instruments (`inst.rs`): violin … hum, a source through a body whose resonances stay put whatever the note.
pub const WAVES: [&str; 27] = ["saw", "square", "pulse", "triangle", "sine", "nes tri", "noise", "metal", "saw+tri", "pulse+tri", "string",
    "violin", "cello", "flute", "clarinet", "oboe", "horn", "trumpet", "aah", "ooh", "hum",
    "bowed violin", "bowed viola", "bowed cello", "bowed bass", "reed cone", "reed pipe"];
/// `WAVES` in kinds, for the wind sound's lists (its popup's tabs): any of them can be blown.
pub const WAVE_SUBS: [&str; 27] = {
    let mut s = ["simple"; 27];
    (s[6], s[7], s[10]) = ("noise", "noise", "noise");               // (the plucked string there too: it dies away under a breath)
    let mut i = INST0 as usize;
    while i < 27 { s[i] = if i < PHYS0 as usize { "instrument" } else { "bow reed" }; i += 1; }
    s
};
/// The kinds in this order: simple instrument, bow reed, noise.
const WAVE_ORDER: [u8; 27] = [0, 1, 2, 3, 4, 5, 8, 9, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23, 24, 25, 26, 6, 7, 10];
/// The first instrument wave (`WAVES`, `inst::NAMES`).
pub(crate) const INST0: u8 = 11;
/// The first bowed string or reed (`WAVES`, `phys::NAMES`).
pub(crate) const PHYS0: u8 = 21;
/// FORMANT's VOWEL (`wavetable::VOWELS`' order).
pub const VOWEL_NAMES: [&str; 5] = ["a", "o", "u", "e", "i"];
/// DRIFT's PHASE: each note's oscillators start where the last left them (fixed) or anywhere (random).
pub const PHASES: [&str; 2] = ["fixed", "random"];
/// The master reverb's TYPE: room (Freeverb, as before), plate (Dattorro's), hall, chamber, cathedral (a feedback delay network).
pub const REVERB_TYPES: [&str; 5] = ["room", "plate", "hall", "chamber", "cathedral"];
/// The wave that is a plucked string (`WAVES`).
pub(crate) const STRING: u8 = 10;
/// The kit's CHOKE: off, or the cymbals (ride, china, crash) cut each other short.
pub const CHOKES: [&str; 2] = ["off", "cymbals"];
/// The delay's MODE: ping-pong (the repeats bounce left and right), stereo (each side repeats on its own side),
/// mono (the repeats in the middle).
pub const DELAY_MODES: [&str; MODES_N] = mode_names(false);
/// Their tabs.
pub const MODE_SUBS: [&str; MODES_N] = mode_names(true);
const MODES_N: usize = delays::PLAIN + 27;
/// The second patch's (`delays::SECOND`): none, or a published one; their tabs.
const SECOND_NAMES: [&str; 28] = second_names(false);
const SECOND_SUBS: [&str; 28] = second_names(true);
const fn second_names(subs: bool) -> [&'static str; 28] {
    let mut out = ["off"; 28];
    let mut i = 0;
    while i < 27 { out[1 + i] = if subs { delays::PATCHES[i].sub } else { delays::PATCHES[i].name }; i += 1; }
    out
}
/// The wind sound's own at the end of its list: a second delay patch, after the first or beside it (2026-12-23). The other sounds'
/// pages are full.
static SECOND: [SoundParam; 3] = [
    SoundParam { sub: &SECOND_SUBS, ..p(delays::SECOND, "PATCH", "DELAY 2", 0.0, 27.0, 1.0, 0.0, Fmt::Pick(&SECOND_NAMES), 72) },
    p("d2_mix", "MIX", "DELAY 2", 0.0, 100.0, 1.0, 100.0, PCT, 72),
    p("d2_way", "GOES", "DELAY 2", 0.0, 1.0, 1.0, 0.0, Fmt::Pick(&delays::SECOND_WAYS), 72),
];
const fn mode_names(subs: bool) -> [&'static str; MODES_N] {
    let mut out = if subs { ["plain"; MODES_N] } else { ["ping-pong"; MODES_N] };
    if subs { out[3] = "eight"; out[4] = "eight"; } else { out[1] = "stereo"; out[2] = "mono"; out[3] = "eight lines"; out[4] = "eight chorus"; }
    let mut i = 0;
    while i < 27 { out[delays::PLAIN + i] = if subs { delays::PATCHES[i].sub } else { delays::PATCHES[i].name }; i += 1; }
    out
}
/// The kit's: the plain ones.
pub const KIT_DELAY_MODES: [&str; 3] = ["ping-pong", "stereo", "mono"];
/// An effect's ON (its first setting; D tapped on it flips it): off bypasses the effect, its settings kept.
pub const ON_OFF: [&str; 2] = ["off", "on"];
/// The filter's types.
pub const FILTERS: [&str; 12] = ["low", "band", "high", "notch", "peak", "low 4", "legacy lp", "legacy hp", "comb +", "comb -", "eq", "ladder"];

/// How many settings a tonal sound has.
/// The amp's BODY shapes, in `noteline_core::sound::BODIES`' order.
pub(crate) const BODY_NAMES: [&str; noteline_core::sound::BODIES.len()] = ["off", "dark", "round", "guitar", "light", "open"];
/// DEST "level": the wind sound's low notes a little louder and its high ones softer (as they are heard, 9 dB lay between).
const LEVEL_DEST: f32 = crate::modlfo::LEVEL as f32;
pub(crate) const TONAL_N: usize = 191;
/// WAH's MODE: band or low pass, opening as the channel plays louder (up) or closing (down).
pub const WAH_MODES: [&str; 4] = ["band up", "low up", "band down", "low down"];
/// FM 2's ROUTE: stack (it bends FM's sine: a chain of three, DX-like) or parallel (it bends the oscillators beside FM).
pub const FM2_ROUTES: [&str; 2] = ["stack", "parallel"];
/// The sub oscillator's wave (`dsp::wave` 1, 4, 3, 0).
pub const SUB_WAVES: [&str; 4] = ["square", "sine", "triangle", "saw"];
/// OSC 4's wave (`dsp::wave` 0..4).
pub const OSC4_WAVES: [&str; 5] = ["saw", "square", "pulse", "triangle", "sine"];
/// SUB WAVE's choices as `dsp::wave` numbers (their places in `WAVES`).
pub(crate) const SUB_INDEX: [u8; 4] = [1, 4, 3, 0];

/// CROSSFADE's MODE: never, while HOLD is on, always.
pub const XF_MODES: [&str; 3] = ["off", "hold", "always"];
/// How a sound gives way to the next (2026-12-16, `xfade.rs`): MODE when, SOUND the time another preset, sample, sound or choice
/// takes to come in over the old one, SETTINGS a number turned takes to get there, NOTES a chord struck as another is let go.
macro_rules! cross {
    ($g:literal, $mode:literal, $sound:literal, $set:literal, $n:expr) => {
        [p("xf_mode", $mode, $g, 0.0, 2.0, 1.0, 1.0, Fmt::Pick(&XF_MODES), $n),
         p("xf_sound", $sound, $g, 0.0, 10000.0, 50.0, 1500.0, MS, $n),
         p("xf_set", $set, $g, 0.0, 5000.0, 50.0, 200.0, MS, $n),
         p("xf_notes", "NOTES", $g, 0.0, 10000.0, 50.0, 0.0, MS, $n)]
    };
}
/// NOTES in the presets made to hold chords (subgroups "pad …").
const PAD_NOTES: f32 = 800.0;

/// One LFO's six settings (`modlfo`), keys "l1_dest" … and its group.
macro_rules! lfo {
    ($k:literal, $g:literal, $n:expr) => {
        [p(concat!("l", $k, "_dest"), "DEST", $g, 0.0, (DESTS.len() - 1) as f32, 1.0, 0.0, Fmt::Pick(&DESTS), $n),
         p(concat!("l", $k, "_shape"), "SHAPE", $g, 0.0, (SHAPES.len() - 1) as f32, 1.0, 0.0, Fmt::Pick(&SHAPES), $n),
         p(concat!("l", $k, "_mode"), "MODE", $g, 0.0, (MODES.len() - 1) as f32, 1.0, 1.0, Fmt::Pick(&MODES), $n),
         p(concat!("l", $k, "_speed"), "SPEED", $g, 0.0, (SPEEDS.len() - 1) as f32, 1.0, 8.0, Fmt::Pick(&SPEEDS), $n),
         p(concat!("l", $k, "_depth"), "DEPTH", $g, -100.0, 100.0, 1.0, 0.0, PCT, $n),
         p(concat!("l", $k, "_fade"), "FADE", $g, -100.0, 100.0, 1.0, 0.0, Fmt::Sides("in", "out"), $n)]
    };
}

/// One modulation envelope's six settings (`modlfo::Env`), keys "e1_dest" … and its group.
macro_rules! env {
    ($k:literal, $g:literal, $n:expr) => {
        [p(concat!("e", $k, "_dest"), "DEST", $g, 0.0, (DESTS.len() - 1) as f32, 1.0, 0.0, Fmt::Pick(&DESTS), $n),
         p(concat!("e", $k, "_attack"), "ATTACK", $g, 0.0, 4000.0, 1.0, 2.0, MS, $n),
         lg(p(concat!("e", $k, "_decay"), "DECAY", $g, 5.0, 4000.0, 5.0, 300.0, MS, $n)),
         p(concat!("e", $k, "_sustain"), "SUSTAIN", $g, 0.0, 100.0, 1.0, 0.0, PCT, $n),
         lg(p(concat!("e", $k, "_release"), "RELEASE", $g, 5.0, 4000.0, 5.0, 200.0, MS, $n)),
         p(concat!("e", $k, "_depth"), "DEPTH", $g, -100.0, 100.0, 1.0, 0.0, PCT, $n),
         p(concat!("e", $k, "_loop"), "LOOP", $g, 0.0, 1.0, 1.0, 0.0, Fmt::Pick(&ON_OFF), $n)]
    };
}

/// A tonal sound's defaults (lead, guitar, bass, clean, fretless, synth, chip, keys all have the same settings).
#[derive(Clone, Copy)]
struct T {
    wave: f32, pw: f32, detune: f32, width: f32, unison: f32,
    o3_wave: f32, o3_level: f32, o3_oct: f32, noise: f32,
    sync: f32, sync_env: f32, p_env: f32, p_decay: f32, pwm: f32, lfo_cut: f32,
    ftype: f32, cutoff: f32, reso: f32, env: f32, fdecay: f32,
    attack: f32, decay: f32, sustain: f32, release: f32, vibrato: f32, vib_rate: f32,
    fm: f32, fm_ratio: f32, fm_env: f32, fm_decay: f32,
    mono: f32, crush: f32, lfo_sync: f32, trem: f32,
    ring: f32, base: f32, bw: f32, key: f32, table: f32, speed: f32, chord: f32, nes: f32, d_mode: f32, double: f32, gate: f32,
    drive: f32, tight: f32, mids: f32, presence: f32, cabinet: f32,
    ch_mix: f32, ch_rate: f32, ch_depth: f32,
    d_mix: f32, d_fb: f32, d_time: f32,
    reverb: f32, comp: f32, glide: f32,
    /// WIND: breath on the level and into the amp (dB), on the filter (octaves); the plate's vibrato (cents)
    wi_level: f32, wi_drive: f32, wi_cut: f32, wi_vib: f32,
    /// how much a slurred note is marked (%); how far the echoes step back while notes follow each other (%)
    wi_edge: f32, d_duck: f32,
    /// MOD 2's KEY
    key_dest: f32, key_depth: f32,
}

/// The defaults every sound starts from; each sound changes what it needs.
const BASE: T = T {
    wave: 0.0, pw: 50.0, detune: 0.0, width: 0.0, unison: 2.0, o3_wave: 1.0, o3_level: 0.0, o3_oct: 0.0, noise: 0.0,
    sync: 0.0, sync_env: 0.0, p_env: 0.0, p_decay: 50.0, pwm: 0.0, lfo_cut: 0.0,
    ftype: 0.0, cutoff: 2000.0, reso: 10.0, env: 2000.0, fdecay: 200.0,
    attack: 2.0, decay: 300.0, sustain: 70.0, release: 100.0, vibrato: 0.0, vib_rate: 5.5,
    fm: 0.0, fm_ratio: 2.0, fm_env: 0.0, fm_decay: 300.0, mono: 0.0, crush: 0.0, lfo_sync: 0.0, trem: 0.0,
    ring: 0.0, base: 20.0, bw: 10.0, key: 0.0, table: 0.0, speed: 0.0, chord: 0.0, nes: 0.0, d_mode: 0.0, double: 0.0, gate: 0.0, drive: 2.0, tight: 80.0, mids: 0.0, presence: 0.0, cabinet: 8000.0,
    ch_mix: 0.0, ch_rate: 0.8, ch_depth: 40.0, d_mix: 0.0, d_fb: 30.0, d_time: 2.0, reverb: 0.0, comp: 0.0, glide: 0.0,
    wi_level: 0.0, wi_drive: 0.0, wi_cut: 0.0, wi_vib: 0.0, wi_edge: 0.0, d_duck: 0.0, key_dest: 0.0, key_depth: 0.0,
};

/// Every tonal sound's settings, `n` the note ENTER plays, in twelve groups of at most five (the SOUNDS page has room
/// for three lines of four). VOICE (after PRESET): MONO (one voice: a note played while another is held slides over
/// in GLIDE, letting go goes back to the one still held), GLIDE, UNISON (the main wave's copies, spread over DETUNE and
/// WIDTH; 2: the old pair), CRUSH (rate and bits, on the channel); OSC 3 a third and white noise; PITCH: hard sync of
/// the main copies (SYNC semitones, plus SYNC ENV falling with the filter's envelope) and a pitch envelope;
/// ENVELOPE: + TREMOLO (the LFO on the level); LFO: TEMPO (free: RATE in Hz; else a note value of the song's tempo)
/// drives the (delayed) vibrato, pulse-width and filter wobble; FM: + an envelope on its amount (ENV, gone in ENV TIME).
/// 2026-11-24, fourteen groups, five to a line: OSC 3's RING (the main wave times OSC 3's: bells, C64 ring mod);
/// FILTER 2 (once BASE WIDTH), a second filter on each voice as on Elektron's synths (a high pass at BASE, a low pass WIDTH
/// octaves above it, after the filter or, ROUTE pre, before it), KEY (the filter follows the note), and the filter
/// envelope's DELAY and RESET (off: a note played while another sounds carries on its envelope); STEPS (`steps.rs`: a TABLE of chip-driver steps at SPEED, CHORD
/// as an arpeggio on one voice, NES pitch and mix); DELAY's MODE.
const fn tonal(d: T, n: u8) -> [SoundParam; TONAL_N] {
    let head = [
        p("mono_on", "MONO", "VOICE", 0.0, 1.0, 1.0, d.mono, Fmt::Pick(&ON_OFF), n),
        p("glide", "GLIDE", "VOICE", 0.0, 1000.0, 5.0, d.glide, MS, n),
        p("unison", "UNISON", "VOICE", 1.0, 7.0, 1.0, d.unison, Fmt::Num(0, "×"), n),
        p("crush", "CRUSH", "VOICE", 0.0, 100.0, 1.0, d.crush, PCT, n),
        p("wave", "WAVE", "OSC", 0.0, 26.0, 1.0, d.wave, Fmt::Pick(&WAVES), n),
        p("pw", "PULSE WIDTH", "OSC", 5.0, 95.0, 1.0, d.pw, PCT, n),
        p("detune", "DETUNE", "OSC", 0.0, 50.0, 0.5, d.detune, CENTS, n),
        p("width", "WIDTH", "OSC", 0.0, 100.0, 5.0, d.width, PCT, n),
        p("double", "DOUBLE", "OSC", 0.0, 100.0, 5.0, d.double, PCT, n),
        p("o3_wave", "WAVE", "OSC 3", 0.0, 26.0, 1.0, d.o3_wave, Fmt::Pick(&WAVES), n),
        p("square", "LEVEL", "OSC 3", 0.0, 100.0, 5.0, d.o3_level, PCT, n),
        p("sq_oct", "OCTAVE", "OSC 3", -2.0, 1.0, 1.0, d.o3_oct, Fmt::Num(0, ""), n),
        p("noise", "NOISE", "OSC 3", 0.0, 100.0, 1.0, d.noise, PCT, n),
        p("ring", "RING", "OSC 3", 0.0, 100.0, 1.0, d.ring, PCT, n),
        p("sync", "SYNC", "PITCH", 0.0, 36.0, 0.5, d.sync, ST, n),
        p("sync_env", "SYNC ENV", "PITCH", 0.0, 36.0, 0.5, d.sync_env, ST, n),
        p("p_env", "ENV", "PITCH", -24.0, 24.0, 0.5, d.p_env, ST, n),
        lg(p("p_decay", "ENV TIME", "PITCH", 2.0, 1000.0, 1.0, d.p_decay, MS, n)),
        p("ftype", "TYPE", "FILTER", 0.0, 11.0, 1.0, d.ftype, Fmt::Pick(&FILTERS), n),
        lg(p("cutoff", "CUTOFF", "FILTER", 40.0, 12000.0, 10.0, d.cutoff, HZ, n)),
        p("reso", "RESONANCE", "FILTER", 0.0, 95.0, 1.0, d.reso, PCT, n),
        p("env", "ENV AMOUNT", "FILTER", 0.0, 10000.0, 50.0, d.env, HZ, n),
        lg(p("fdecay", "ENV DECAY", "FILTER", 5.0, 2000.0, 5.0, d.fdecay, MS, n)),
        lg(p("base", "BASE", "FILTER 2", 20.0, 8000.0, 5.0, d.base, HZ, n)),
        p("bw", "WIDTH", "FILTER 2", 0.0, 10.0, 0.25, d.bw, Fmt::Num(2, "oct"), n),
        p("bw_pre", "ROUTE", "FILTER 2", 0.0, 1.0, 1.0, 0.0, Fmt::Pick(&ROUTES), n),
        p("key", "KEY", "FILTER 2", 0.0, 100.0, 5.0, d.key, PCT, n),
        p("f_delay", "ENV DELAY", "FILTER 2", 0.0, 2000.0, 5.0, 0.0, MS, n),
        p("f_reset", "ENV RESET", "FILTER 2", 0.0, 1.0, 1.0, 1.0, Fmt::Pick(&ON_OFF), n),
        p("attack", "ATTACK", "ENVELOPE", 0.0, 2000.0, 1.0, d.attack, MS, n),
        lg(p("decay", "DECAY", "ENVELOPE", 5.0, 3000.0, 5.0, d.decay, MS, n)),
        p("sustain", "SUSTAIN", "ENVELOPE", 0.0, 100.0, 1.0, d.sustain, PCT, n),
        lg(p("release", "RELEASE", "ENVELOPE", 5.0, 4000.0, 5.0, d.release, MS, n)),
        p("tremolo", "TREMOLO", "ENVELOPE", 0.0, 100.0, 1.0, d.trem, PCT, n),
        // a note slid to (legato, MONO) starts a little brighter and louder, as a finger or a tongue would mark it (2026-12-23)
        p("wi_edge", "SLUR EDGE", "ENVELOPE", 0.0, 100.0, 5.0, d.wi_edge, PCT, n),
        p("lfo_sync", "TEMPO", "VIBRATO", 0.0, 9.0, 1.0, d.lfo_sync, Fmt::Pick(&LFO_NAMES), n),
        p("vib_rate", "RATE", "VIBRATO", 0.5, 10.0, 0.1, d.vib_rate, Fmt::Num(1, "Hz"), n),
        p("vibrato", "DEPTH", "VIBRATO", 0.0, 100.0, 1.0, d.vibrato, CENTS, n),
        p("vib_human", "HUMAN", "VIBRATO", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("pwm", "PWM", "VIBRATO", 0.0, 100.0, 1.0, d.pwm, PCT, n),
        p("lfo_cut", "FILTER", "VIBRATO", 0.0, 100.0, 1.0, d.lfo_cut, PCT, n),
        p("fm", "AMOUNT", "FM", 0.0, 100.0, 1.0, d.fm, PCT, n),
        p("fm_ratio", "RATIO", "FM", 0.5, 8.0, 0.5, d.fm_ratio, Fmt::Num(1, "×"), n),
        p("fm_env", "ENV", "FM", 0.0, 100.0, 1.0, d.fm_env, PCT, n),
        lg(p("fm_decay", "ENV TIME", "FM", 5.0, 3000.0, 5.0, d.fm_decay, MS, n)),
        p("fm_fb", "FEEDBACK", "FM", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("table", "TABLE", "STEPS", 0.0, (STEP_NAMES.len() - 1) as f32, 1.0, d.table, Fmt::Pick(&STEP_NAMES), n),
        p("speed", "SPEED", "STEPS", 0.0, (SPEED_NAMES.len() - 1) as f32, 1.0, d.speed, Fmt::Pick(&SPEED_NAMES), n),
        p("chord", "CHORD", "STEPS", 0.0, (CHORD_NAMES.len() - 1) as f32, 1.0, d.chord, Fmt::Pick(&CHORD_NAMES), n),
        p("nes", "NES", "STEPS", 0.0, 1.0, 1.0, d.nes, Fmt::Pick(&ON_OFF), n),
        // PARA beside CHORD and SPACING (the filter's left and right halves apart) in MIX since 2026-12-23: WIND took their group's place
        p("para", "PARA", "STEPS", 0.0, 1.0, 1.0, 0.0, Fmt::Pick(&ON_OFF), n),
        p("drive", "DRIVE", "AMP", 1.0, 80.0, 0.5, d.drive, Fmt::Num(1, ""), n),
        lg(p("tight", "TIGHT", "AMP", 20.0, 600.0, 5.0, d.tight, HZ, n)),
        p("mids", "MIDS", "AMP", -12.0, 12.0, 0.5, d.mids, DB, n),
        p("presence", "PRESENCE", "AMP", -12.0, 12.0, 0.5, d.presence, DB, n),
        lg(p("cabinet", "CABINET", "AMP", 1000.0, 16000.0, 100.0, d.cabinet, HZ, n)),
        // after the drive: a guitar's body and its speaker's, the same whatever note is played (`sound::BODIES`)
        p("body", "BODY", "AMP", 0.0, (BODY_NAMES.len() - 1) as f32, 1.0, 0.0, Fmt::Pick(&BODY_NAMES), n),
        p("ch_on", "ON", "CHORUS", 0.0, 1.0, 1.0, 1.0, Fmt::Pick(&ON_OFF), n),
        p("ch_mix", "MIX", "CHORUS", 0.0, 100.0, 1.0, d.ch_mix, PCT, n),
        p("ch_rate", "RATE", "CHORUS", 0.1, 5.0, 0.1, d.ch_rate, Fmt::Num(1, "Hz"), n),
        p("ch_depth", "DEPTH", "CHORUS", 0.0, 100.0, 1.0, d.ch_depth, PCT, n),
        p("d_on", "ON", "DELAY", 0.0, 1.0, 1.0, 1.0, Fmt::Pick(&ON_OFF), n),
        p("d_mix", "MIX", "DELAY", 0.0, 100.0, 1.0, d.d_mix, PCT, n),
        p("d_fb", "FEEDBACK", "DELAY", 0.0, 105.0, 1.0, d.d_fb, PCT, n),
        delay_pick(p("d_time", "TIME", "DELAY", 0.0, 15.0, 1.0, d.d_time, Fmt::Pick(&DELAY_NAMES), n)),
        lg(p("d_ms", "FREE", "DELAY", 1.0, 2000.0, 1.0, 250.0, MS, n)),
        SoundParam { sub: &MODE_SUBS, ..p("d_mode", "MODE", "DELAY", 0.0, (MODES_N - 1) as f32, 1.0, d.d_mode, Fmt::Pick(&DELAY_MODES), n) },
        // the BBD (2026-11-25, the Matriarch's delay as a bucket-brigade chip) beside the delay it colours (2026-11-27)
        p("bbd_tone", "TONE", "BBD", 0.0, 100.0, 1.0, 100.0, PCT, n),
        p("bbd_spread", "SPREAD", "BBD", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("bbd_wow", "WOW", "BBD", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("bbd_drive", "DRIVE", "BBD", 0.0, 100.0, 1.0, 0.0, PCT, n),
        // the echoes softer while notes follow each other, back on a held one and after the last (2026-12-23)
        p("d_duck", "STEP BACK", "BBD", 0.0, 100.0, 5.0, d.d_duck, PCT, n),

        p("volume", "VOLUME", "MIX", -30.0, 12.0, 0.5, 0.0, DB, n),
        p("pan", "PAN", "MIX", -100.0, 100.0, 5.0, 0.0, Fmt::Pan, n),
        p("f_space", "F SPACING", "MIX", -4.0, 4.0, 0.25, 0.0, Fmt::Num(2, "oct"), n),
        p("reverb", "REVERB", "MIX", 0.0, 100.0, 1.0, d.reverb, PCT, n),
        p("comp", "COMPRESS", "MIX", 0.0, 100.0, 1.0, d.comp, PCT, n),
        p("gate", "GATE", "MIX", 0.0, 100.0, 1.0, d.gate, PCT, n),
    ];
    // 2026-11-25: TIMBRE (FOLD, PD, the sub oscillator), a second FM operator, a phaser and a flanger (after the amp)
    let more = [
        p("fold", "FOLD", "TIMBRE", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("pd", "PD", "TIMBRE", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("sub", "SUB", "TIMBRE", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("sub_oct", "SUB OCT", "TIMBRE", -2.0, -1.0, 1.0, -1.0, Fmt::Num(0, ""), n),
        p("sub_wave", "SUB WAVE", "TIMBRE", 0.0, 3.0, 1.0, 0.0, Fmt::Pick(&SUB_WAVES), n),
        p("fm2", "AMOUNT", "FM 2", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("fm2_ratio", "RATIO", "FM 2", 0.25, 16.0, 0.25, 1.0, Fmt::Num(2, "×"), n),
        p("fm2_route", "ROUTE", "FM 2", 0.0, 1.0, 1.0, 0.0, Fmt::Pick(&FM2_ROUTES), n),
        p("fm2_env", "ENV", "FM 2", 0.0, 100.0, 1.0, 0.0, PCT, n),
        lg(p("fm2_decay", "ENV TIME", "FM 2", 5.0, 3000.0, 5.0, 300.0, MS, n)),
        p("ph_mix", "MIX", "PHASER", 0.0, 100.0, 1.0, 0.0, PCT, n),
        lg(p("ph_rate", "RATE", "PHASER", 0.05, 8.0, 0.05, 0.5, Fmt::Num(2, "Hz"), n)),
        p("ph_depth", "DEPTH", "PHASER", 0.0, 100.0, 1.0, 70.0, PCT, n),
        p("ph_fb", "FEEDBACK", "PHASER", -95.0, 95.0, 1.0, 40.0, PCT, n),
        p("fl_mix", "MIX", "FLANGER", 0.0, 100.0, 1.0, 0.0, PCT, n),
        lg(p("fl_rate", "RATE", "FLANGER", 0.05, 5.0, 0.05, 0.25, Fmt::Num(2, "Hz"), n)),
        p("fl_depth", "DEPTH", "FLANGER", 0.0, 100.0, 1.0, 60.0, PCT, n),
        p("fl_fb", "FEEDBACK", "FLANGER", -95.0, 95.0, 1.0, 50.0, PCT, n),
        p("fl_time", "TIME", "FLANGER", 0.5, 10.0, 0.1, 2.0, Fmt::Num(1, "ms"), n),
        p("wah_mix", "MIX", "WAH", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("wah_sens", "SENS", "WAH", 0.0, 100.0, 1.0, 60.0, PCT, n),
        lg(p("wah_base", "BASE", "WAH", 80.0, 2000.0, 5.0, 300.0, HZ, n)),
        p("wah_range", "RANGE", "WAH", 0.0, 5.0, 0.25, 3.0, Fmt::Num(2, "oct"), n),
        p("wah_reso", "RESONANCE", "WAH", 0.0, 95.0, 1.0, 65.0, PCT, n),
        p("wah_mode", "MODE", "WAH", 0.0, 3.0, 1.0, 0.0, Fmt::Pick(&WAH_MODES), n),
        p("rot_mix", "MIX", "ROTARY", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("rot_speed", "SPEED", "ROTARY", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("rot_depth", "DEPTH", "ROTARY", 0.0, 100.0, 1.0, 70.0, PCT, n),
        p("rot_width", "WIDTH", "ROTARY", 0.0, 100.0, 1.0, 80.0, PCT, n),
        // 2026-11-25, the Matriarch's: a fourth oscillator an interval away, the voices through one filter (PARA), the filter
        // spaced left / right (SPACING), the delay as a bucket-brigade chip (BBD)
        p("o4_level", "LEVEL", "OSC 4", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("o4_wave", "WAVE", "OSC 4", 0.0, 4.0, 1.0, 0.0, Fmt::Pick(&OSC4_WAVES), n),
        p("o4_st", "INTERVAL", "OSC 4", -24.0, 24.0, 1.0, 7.0, ST, n),
        p("o4_fine", "FINE", "OSC 4", -50.0, 50.0, 0.5, 0.0, CENTS, n),
        // 2026-12-23, a wind controller's: how its breath (CC 2) opens the sound: LEVEL after the amp, DRIVE into it (dB from no
        // breath to all of it), FILTER (octaves up from CUTOFF); any other setting in MOD, beside the velocity's; VIBRATO: the plate under the thumb (CC 11)
        // pushes the pitch up, never down
        p("wi_level", "LEVEL", "WIND", 0.0, 48.0, 1.0, d.wi_level, Fmt::Num(0, "dB"), n),
        p("wi_drive", "DRIVE", "WIND", 0.0, 48.0, 1.0, d.wi_drive, Fmt::Num(0, "dB"), n),
        p("wi_cut", "FILTER", "WIND", 0.0, 6.0, 0.1, d.wi_cut, Fmt::Num(1, "oct"), n),
        p("wi_vib", "VIBRATO", "WIND", 0.0, 100.0, 1.0, d.wi_vib, Fmt::Num(0, "ct"), n),
        // then (same day) warm, vocal and orchestral: the BBD's DRIVE (its repeats saturating, so FEEDBACK past 100 % sings
        // rather than runs away), FORMANT (a vowel's resonances on the channel), DRIFT (each voice and copy wandering a little, as
        // analog and as players do) and BREATH (filtered noise on its own envelope: a flute's air, a bow, a singer's breath)
        p("fo_mix", "MIX", "FORMANT", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("fo_vowel", "VOWEL", "FORMANT", 0.0, 4.0, 1.0, 0.0, Fmt::Pick(&VOWEL_NAMES), n),
        p("fo_shift", "SHIFT", "FORMANT", -12.0, 12.0, 0.5, 0.0, ST, n),
        p("fo_reso", "RESONANCE", "FORMANT", 0.0, 100.0, 1.0, 50.0, PCT, n),
        p("dr_pitch", "PITCH", "DRIFT", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("dr_filter", "FILTER", "DRIFT", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("dr_speed", "SPEED", "DRIFT", 0.0, 100.0, 1.0, 30.0, PCT, n),
        p("dr_phase", "PHASE", "DRIFT", 0.0, 1.0, 1.0, 0.0, Fmt::Pick(&PHASES), n),
        p("br_level", "LEVEL", "BREATH", 0.0, 100.0, 1.0, 0.0, PCT, n),
        lg(p("br_tone", "TONE", "BREATH", 200.0, 12000.0, 10.0, 2500.0, HZ, n)),
        p("br_focus", "FOCUS", "BREATH", 0.0, 100.0, 1.0, 30.0, PCT, n),
        p("br_key", "KEY", "BREATH", 0.0, 100.0, 5.0, 50.0, PCT, n),
        p("br_attack", "ATTACK", "BREATH", 0.0, 2000.0, 1.0, 20.0, MS, n),
        lg(p("br_decay", "DECAY", "BREATH", 5.0, 4000.0, 5.0, 300.0, MS, n)),
        p("br_sustain", "SUSTAIN", "BREATH", 0.0, 100.0, 1.0, 30.0, PCT, n),
        // FX (2026-11-25, BITS / RATE / OVERDRIVE) after BREATH since 2026-11-27, when BBD went up beside DELAY: the pages
        // keep their shape (VOICE … MIX, TIMBRE … BREATH, the LFOs, the envelopes)
        p("bits", "BITS", "FX", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("bits_pre", "BITS ROUTE", "FX", 0.0, 1.0, 1.0, 0.0, Fmt::Pick(&ROUTES), n),
        p("srr", "RATE", "FX", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("srr_pre", "RATE ROUTE", "FX", 0.0, 1.0, 1.0, 0.0, Fmt::Pick(&ROUTES), n),
        p("od", "OVERDRIVE", "FX", 0.0, 100.0, 1.0, 0.0, PCT, n),
        p("od_pre", "OD ROUTE", "FX", 0.0, 1.0, 1.0, 0.0, Fmt::Pick(&ROUTES), n),
    ];
    let modv = [
        p("vel_dest", "VEL DEST", "MOD", 0.0, (DESTS.len() - 1) as f32, 1.0, 0.0, Fmt::Pick(&DESTS), n),
        p("vel_depth", "VEL DEPTH", "MOD", -100.0, 100.0, 1.0, 0.0, PCT, n),
        p("at_dest", "AT DEST", "MOD", 0.0, (DESTS.len() - 1) as f32, 1.0, 0.0, Fmt::Pick(&DESTS), n),
        p("at_depth", "AT DEPTH", "MOD", -100.0, 100.0, 1.0, 0.0, PCT, n),
        p("wi_dest", "BREATH DEST", "MOD", 0.0, (DESTS.len() - 1) as f32, 1.0, 0.0, Fmt::Pick(&DESTS), n),
        p("wi_depth", "BREATH DEPTH", "MOD", -100.0, 100.0, 1.0, 0.0, PCT, n),
    ];
    // the note (KEY: middle C 0, four octaves up or down the whole way), a new random value at each note (RND), CC 1 (WHEEL)
    let mod2 = [
        p("key_dest", "KEY DEST", "MOD 2", 0.0, (DESTS.len() - 1) as f32, 1.0, d.key_dest, Fmt::Pick(&DESTS), n),
        p("key_depth", "KEY DEPTH", "MOD 2", -100.0, 100.0, 1.0, d.key_depth, PCT, n),
        p("rnd_dest", "RND DEST", "MOD 2", 0.0, (DESTS.len() - 1) as f32, 1.0, 0.0, Fmt::Pick(&DESTS), n),
        p("rnd_depth", "RND DEPTH", "MOD 2", -100.0, 100.0, 1.0, 0.0, PCT, n),
        p("mw_dest", "WHEEL DEST", "MOD 2", 0.0, (DESTS.len() - 1) as f32, 1.0, 0.0, Fmt::Pick(&DESTS), n),
        p("mw_depth", "WHEEL DEPTH", "MOD 2", -100.0, 100.0, 1.0, 0.0, PCT, n),
    ];
    let parts: [&[SoundParam]; 11] = [&head, &more, &cross!("CROSSFADE", "MODE", "SOUND", "SETTINGS", n), &lfo!("1", "LFO 1", n), &lfo!("2", "LFO 2", n), &lfo!("3", "LFO 3", n), &modv, &mod2,
        &env!("1", "ENV 1", n), &env!("2", "ENV 2", n), &env!("3", "ENV 3", n)];
    let mut out = [head[0]; TONAL_N];
    let (mut i, mut k) = (0, 0);
    while k < parts.len() {
        let mut j = 0;
        while j < parts[k].len() { out[i] = parts[k][j]; i += 1; j += 1; }
        k += 1;
    }
    assert!(i == TONAL_N);
    out
}

// a wide detuned saw lead, a little crunch, a dotted-8th delay and a big room
static LEAD: [SoundParam; TONAL_N] = tonal(T { detune: 9.0, width: 35.0, o3_level: 25.0, o3_oct: -1.0, cutoff: 1400.0, reso: 25.0, env: 4200.0, fdecay: 350.0,
    attack: 4.0, decay: 400.0, sustain: 75.0, release: 300.0, vibrato: 18.0, drive: 4.0, tight: 120.0, presence: 2.0, cabinet: 7500.0,
    d_mix: 28.0, d_fb: 38.0, reverb: 30.0, ..BASE }, 76);
// double-tracked rhythm guitar: two detuned saws hard left / right and a square, high gain, a tight low end,
// scooped mids and a speaker-cabinet roll-off; the short filter envelope makes the chug
static GUITAR: [SoundParam; TONAL_N] = tonal(T { detune: 12.0, width: 100.0, o3_level: 30.0, cutoff: 700.0, reso: 12.0, env: 3200.0, fdecay: 90.0,
    decay: 250.0, sustain: 65.0, release: 50.0, drive: 45.0, tight: 160.0, mids: -6.0, presence: 4.0, cabinet: 4800.0, reverb: 6.0, ..BASE }, 40);
// a tight, gritty bass: two saws + a square an octave below, a little drive
static BASS: [SoundParam; TONAL_N] = tonal(T { detune: 2.5, o3_level: 50.0, o3_oct: -1.0, cutoff: 450.0, reso: 20.0, env: 1800.0, fdecay: 120.0,
    decay: 300.0, release: 60.0, drive: 5.0, tight: 35.0, mids: 2.0, presence: 3.0, cabinet: 3800.0, ..BASE }, 28);
// a clean, chorused fusion guitar for extended chords: pulses, a soft pluck, a little delay
static CLEAN: [SoundParam; TONAL_N] = tonal(T { wave: 2.0, pw: 30.0, detune: 6.0, width: 60.0, o3_wave: 3.0, o3_level: 30.0, cutoff: 1800.0, env: 2500.0, fdecay: 150.0,
    attack: 1.0, decay: 900.0, sustain: 20.0, release: 350.0, drive: 1.5, tight: 90.0, presence: 2.0, cabinet: 6500.0,
    ch_mix: 45.0, ch_depth: 50.0, d_mix: 18.0, reverb: 25.0, comp: 30.0, ..BASE }, 52);
// a fretless bass: a resonant filter that "mwahs", a sine an octave down, a slow vibrato
static FRETLESS: [SoundParam; TONAL_N] = tonal(T { glide: 60.0, o3_wave: 4.0, o3_level: 60.0, o3_oct: -1.0, cutoff: 500.0, reso: 35.0, env: 1200.0, fdecay: 300.0,
    attack: 8.0, decay: 600.0, release: 120.0, vibrato: 10.0, vib_rate: 4.5, tight: 30.0, mids: 3.0, cabinet: 3000.0,
    ch_mix: 20.0, ch_rate: 0.5, ch_depth: 30.0, reverb: 8.0, comp: 40.0, ..BASE }, 33);
// an FM synth lead: sines with a modulator an octave up, vibrato, delay and room
static SYNTH: [SoundParam; TONAL_N] = tonal(T { glide: 40.0, wave: 4.0, detune: 7.0, width: 50.0, o3_wave: 4.0, cutoff: 6000.0, reso: 0.0, env: 0.0,
    attack: 3.0, decay: 500.0, sustain: 80.0, release: 250.0, vibrato: 20.0, fm: 45.0, tight: 100.0, presence: 3.0, cabinet: 9000.0,
    ch_mix: 25.0, d_mix: 30.0, d_fb: 40.0, reverb: 30.0, ..BASE }, 76);

// a chiptune voice: a bare pulse, no filter sweep, no amp colour; vibrato and PWM where a C64 / NES part would have them
static CHIP: [SoundParam; TONAL_N] = tonal(T { wave: 2.0, pw: 25.0, unison: 1.0, o3_level: 0.0, cutoff: 12000.0, reso: 0.0, env: 0.0, fdecay: 100.0,
    attack: 0.0, decay: 200.0, sustain: 85.0, release: 40.0, vibrato: 0.0, drive: 1.0, tight: 40.0, cabinet: 16000.0,
    d_mix: 15.0, d_fb: 30.0, d_time: 1.0, reverb: 10.0, ..BASE }, 72);
// keys: a harpsichord-like pluck (a bright pulse, quick filter fall, no sustain), clean amp, a little room
static KEYS: [SoundParam; TONAL_N] = tonal(T { wave: 2.0, pw: 18.0, detune: 3.0, width: 40.0, o3_wave: 0.0, o3_level: 35.0, o3_oct: 1.0, cutoff: 1500.0, reso: 5.0, env: 7000.0, fdecay: 260.0,
    attack: 0.0, decay: 1400.0, sustain: 0.0, release: 260.0, drive: 1.0, tight: 60.0, cabinet: 14000.0, reverb: 22.0, ..BASE }, 60);

// a wind controller's (2026-12-23): one saw into a Moog-like ladder that the breath opens from dull to bright, a soft amp, then the
// breath's level; one voice, the plate's vibrato upward. The first preset, so all its values are here
static WIND: [SoundParam; TONAL_N] = tonal(T { unison: 1.0, mono: 1.0, ftype: 11.0, cutoff: 630.0, reso: 0.0, env: 0.0, attack: 4.0, sustain: 100.0, release: 30.0,
    drive: 3.0, tight: 20.0, presence: 1.5, cabinet: 16000.0, key: 40.0, wi_level: 23.0, wi_cut: 4.4, wi_vib: 15.0, wi_edge: 35.0, d_duck: 70.0, key_dest: LEVEL_DEST, key_depth: -35.0, ..BASE }, 72);

// the multi sound (2026-11-28): a multisample (Elektron's Tonverk format, `multi`) in place of the oscillators, then the
// tonal sounds' filters, envelopes, modulation and effects; clean and open by default (no amp colour, the filter open)
static MULTI_TONAL: [SoundParam; TONAL_N] = tonal(T { cutoff: 12000.0, reso: 0.0, env: 0.0, attack: 0.0, decay: 300.0, sustain: 100.0, release: 300.0,
    drive: 1.0, tight: 20.0, cabinet: 16000.0, unison: 1.0, ..BASE }, 60);
/// LOOP: as the sample's file says, never, as the file says and on past the release, or always (a sample the file
/// doesn't loop loops its second half). Append only.
pub const SMP_LOOPS: [&str; 4] = ["file", "off", "hold", "on"];
pub const SMP_DIRS: [&str; 2] = ["forward", "reverse"];
/// ROBIN: which of a layer's samples plays, as on the Tonverk. Append only.
pub const SMP_ROBINS: [&str; 5] = ["in turn", "random", "ping-pong", "reverse", "no repeat"];
/// The multi sound's own groups, before the tonal ones: SAMPLE (MULTI picks the instrument: the song keeps its path,
/// `Song.multis`; the value here is nothing; START / END the part of each sample that plays), LOOP (the file's loop
/// moved, resized, crossfaded, or one of its own) and PLAY. Each acts on every sample of the instrument alike, from
/// the points the pack gives it.
static SAMPLE: [SoundParam; 14] = [
    p(noteline_core::sound::MULTI_KEY, "MULTI", "SAMPLE", 0.0, 0.0, 1.0, 0.0, Fmt::Pick(&[]), 60),
    p("s_tune", "TUNE", "SAMPLE", -24.0, 24.0, 1.0, 0.0, ST, 60),
    p("s_fine", "FINE", "SAMPLE", -50.0, 50.0, 1.0, 0.0, CENTS, 60),
    p("s_start", "START", "SAMPLE", 0.0, 95.0, 1.0, 0.0, PCT, 60),
    p("s_end", "END", "SAMPLE", 5.0, 100.0, 1.0, 100.0, PCT, 60),
    p("s_loop", "LOOP", "LOOP", 0.0, 3.0, 1.0, 0.0, Fmt::Pick(&SMP_LOOPS), 60),
    p("s_move", "MOVE", "LOOP", -50.0, 50.0, 1.0, 0.0, PCT, 60),
    p("s_len", "LENGTH", "LOOP", 5.0, 200.0, 1.0, 100.0, PCT, 60),
    p("s_xfade", "XFADE", "LOOP", 0.0, 1000.0, 5.0, 100.0, PCT, 60),
    p("s_snap", "SNAP", "LOOP", 0.0, 1.0, 1.0, 1.0, Fmt::Pick(&ON_OFF), 60),
    p("s_dir", "DIRECTION", "PLAY", 0.0, 1.0, 1.0, 0.0, Fmt::Pick(&SMP_DIRS), 60),
    p("s_robin", "ROBIN", "PLAY", 0.0, 4.0, 1.0, 0.0, Fmt::Pick(&SMP_ROBINS), 60),
    p("s_track", "KEY TRACK", "PLAY", 0.0, 1.0, 1.0, 1.0, Fmt::Pick(&ON_OFF), 60),
    p("s_vel", "VEL LEVEL", "PLAY", 0.0, 100.0, 1.0, 40.0, PCT, 60),
];
/// The tonal groups the multi sound leaves out: the oscillators' (a sample takes their place).
const MULTI_DROPS: [&str; 7] = ["OSC", "OSC 3", "OSC 4", "FM", "FM 2", "TIMBRE", "STEPS"];
/// SAMPLE, PLAY, then the tonal settings but the oscillators' (made once).
fn multi_list() -> &'static [SoundParam] {
    static L: std::sync::OnceLock<&'static [SoundParam]> = std::sync::OnceLock::new();
    L.get_or_init(|| {
        // (CROSSFADE up with the sample's own groups)
        let xf = |q: &SoundParam| q.group == "CROSSFADE";
        let para = |q: &SoundParam| q.key == "para";                 // (in STEPS, which has nothing else for a sample: into VOICE)
        let mut v: Vec<SoundParam> = SAMPLE.iter().chain(MULTI_TONAL.iter().filter(|q| xf(q)))
            .chain(MULTI_TONAL.iter().filter(|q| !xf(q) && !MULTI_DROPS.contains(&q.group))).copied().collect();
        let at = v.iter().rposition(|q| q.group == "VOICE").map_or(v.len(), |i| i + 1);
        v.splice(at..at, MULTI_TONAL.iter().filter(|q| para(q)).map(|q| SoundParam { group: "VOICE", ..*q }));
        Box::leak(v.into_boxed_slice())
    })
}
/// The multi sound's SAMPLE / PLAY settings.
pub(crate) fn smp_from(v: &Values) -> crate::multi::play::SmpSet {
    crate::multi::play::SmpSet { on: true, tune: v.get("s_tune") + v.get("s_fine") / 100.0, start: v.get("s_start") / 100.0, end: v.get("s_end") / 100.0, looping: v.get("s_loop") as u8,
        mov: v.get("s_move") / 100.0, len: v.get("s_len") / 100.0, xfade: v.get("s_xfade") / 100.0, snap: v.get("s_snap") >= 0.5,
        reverse: v.get("s_dir") >= 0.5, robin: v.get("s_robin") as u8, track: v.get("s_track") >= 0.5, vel_level: v.get("s_vel") / 100.0 }
}

/// The macro sound's models (MODEL): `Tone.model` stores the index; what TIMBRE and COLOR do in each is
/// in `macro_osc` (lib.rs).
pub const MODELS: [&str; 6] = ["fold", "phase", "fm", "pluck", "sync", "swarm"];

// the macro sound: a model, two macros that change a lot, one envelope that also moves TIMBRE (MOVE), crush
// the wave sound: a preset (fixed: `wavetable::PRESETS`) and what moves it
const WAVE_OWN: [SoundParam; 18] = [
    p("table", "TABLE", "SOUND", 0.0, 11.0, 1.0, 0.0, Fmt::Pick(&WAVE_PRESETS), 60),
    p("morph", "MORPH", "SOUND", -100.0, 100.0, 1.0, 0.0, PCT, 60),
    p("bright", "BRIGHT", "SOUND", -100.0, 100.0, 1.0, 0.0, PCT, 60),
    p("vowel", "VOWEL", "SOUND", -100.0, 100.0, 1.0, 0.0, PCT, 60),
    p("ensemble", "ENSEMBLE", "SOUND", 0.0, 200.0, 5.0, 100.0, PCT, 60),
    lg(p("attack", "ATTACK", "PLAY", 10.0, 400.0, 5.0, 100.0, PCT, 60)),
    lg(p("release", "RELEASE", "PLAY", 10.0, 400.0, 5.0, 100.0, PCT, 60)),
    p("vibrato", "VIBRATO", "PLAY", 0.0, 300.0, 5.0, 100.0, PCT, 60),
    p("vib_human", "HUMAN", "PLAY", 0.0, 100.0, 1.0, 0.0, PCT, 60),
    p("glide", "GLIDE", "PLAY", 0.0, 1000.0, 5.0, 0.0, MS, 60),
    p("drive", "DRIVE", "DIRT", 0.0, 100.0, 1.0, 0.0, PCT, 60),
    p("crush", "CRUSH", "DIRT", 0.0, 100.0, 1.0, 0.0, PCT, 60),
    p("volume", "VOLUME", "MIX", -30.0, 12.0, 0.5, 0.0, DB, 60),
    p("pan", "PAN", "MIX", -100.0, 100.0, 5.0, 0.0, Fmt::Pan, 60),
    p("d_mix", "DELAY", "MIX", 0.0, 100.0, 1.0, 0.0, PCT, 60),
    p("reverb", "REVERB", "MIX", 0.0, 100.0, 1.0, 35.0, PCT, 60),
    p("comp", "COMPRESS", "MIX", 0.0, 100.0, 1.0, 0.0, PCT, 60),
    p("ch_mix", "CHORUS", "MIX", 0.0, 100.0, 1.0, 0.0, PCT, 60),
];

const MACRO_OWN: [SoundParam; 15] = [
    p("model", "MODEL", "MACRO", 0.0, 5.0, 1.0, 0.0, Fmt::Pick(&MODELS), 60),
    p("timbre", "TIMBRE", "MACRO", 0.0, 100.0, 1.0, 40.0, PCT, 60),
    p("color", "COLOR", "MACRO", 0.0, 100.0, 1.0, 50.0, PCT, 60),
    p("crush", "CRUSH", "MACRO", 0.0, 100.0, 1.0, 0.0, PCT, 60),
    p("attack", "ATTACK", "ENVELOPE", 0.0, 2000.0, 1.0, 2.0, MS, 60),
    lg(p("decay", "DECAY", "ENVELOPE", 5.0, 3000.0, 5.0, 400.0, MS, 60)),
    p("sustain", "SUSTAIN", "ENVELOPE", 0.0, 100.0, 1.0, 60.0, PCT, 60),
    lg(p("release", "RELEASE", "ENVELOPE", 5.0, 4000.0, 5.0, 200.0, MS, 60)),
    p("move", "MOVE", "ENVELOPE", -100.0, 100.0, 1.0, 30.0, PCT, 60),
    p("glide", "GLIDE", "ENVELOPE", 0.0, 1000.0, 5.0, 0.0, MS, 60),
    p("volume", "VOLUME", "MIX", -30.0, 12.0, 0.5, 0.0, DB, 60),
    p("pan", "PAN", "MIX", -100.0, 100.0, 5.0, 0.0, Fmt::Pan, 60),
    p("d_mix", "DELAY", "MIX", 0.0, 100.0, 1.0, 20.0, PCT, 60),
    p("reverb", "REVERB", "MIX", 0.0, 100.0, 1.0, 25.0, PCT, 60),
    p("comp", "COMPRESS", "MIX", 0.0, 100.0, 1.0, 0.0, PCT, 60),
];

// the kit: one group for each of its twelve kinds (each names the note that plays it: `drums::KINDS`; its
// octaves are the kind's variations), each with its own drive and delay send; then the kit's amp, the delay's
// time and feedback, and its mix
const DRUMS_OWN: [SoundParam; 75] = [
    p("kick_level", "LEVEL", "KICK", -30.0, 12.0, 0.5, 0.0, DB, 36),
    p("kick_tune", "TUNE", "KICK", -12.0, 12.0, 1.0, 0.0, ST, 36),
    lg(p("kick_decay", "DECAY", "KICK", 25.0, 400.0, 5.0, 100.0, PCT, 36)),
    p("kick_punch", "PUNCH", "KICK", 0.0, 200.0, 5.0, 100.0, PCT, 36),
    p("kick_click", "CLICK", "KICK", 0.0, 100.0, 5.0, 0.0, PCT, 36),
    p("kick_drive", "DRIVE", "KICK", 0.0, 100.0, 1.0, 0.0, PCT, 36),
    p("kick_delay", "DELAY", "KICK", 0.0, 100.0, 1.0, 0.0, PCT, 36),
    p("stick_level", "LEVEL", "STICK", -30.0, 12.0, 0.5, 0.0, DB, 37),
    p("stick_tune", "TUNE", "STICK", -12.0, 12.0, 1.0, 0.0, ST, 37),
    lg(p("stick_decay", "DECAY", "STICK", 25.0, 400.0, 5.0, 100.0, PCT, 37)),
    p("stick_drive", "DRIVE", "STICK", 0.0, 100.0, 1.0, 0.0, PCT, 37),
    p("stick_delay", "DELAY", "STICK", 0.0, 100.0, 1.0, 0.0, PCT, 37),
    p("snare_level", "LEVEL", "SNARE", -30.0, 12.0, 0.5, 0.0, DB, 38),
    p("snare_tune", "TUNE", "SNARE", -12.0, 12.0, 1.0, 0.0, ST, 38),
    lg(p("snare_decay", "DECAY", "SNARE", 25.0, 400.0, 5.0, 100.0, PCT, 38)),
    p("snare_snap", "SNAP", "SNARE", 0.0, 200.0, 5.0, 100.0, PCT, 38),
    p("snare_drive", "DRIVE", "SNARE", 0.0, 100.0, 1.0, 0.0, PCT, 38),
    p("snare_delay", "DELAY", "SNARE", 0.0, 100.0, 1.0, 0.0, PCT, 38),
    p("clap_level", "LEVEL", "CLAP", -30.0, 12.0, 0.5, 0.0, DB, 39),
    p("clap_tune", "TUNE", "CLAP", -12.0, 12.0, 1.0, 0.0, ST, 39),
    lg(p("clap_decay", "DECAY", "CLAP", 25.0, 400.0, 5.0, 100.0, PCT, 39)),
    p("clap_drive", "DRIVE", "CLAP", 0.0, 100.0, 1.0, 0.0, PCT, 39),
    p("clap_delay", "DELAY", "CLAP", 0.0, 100.0, 1.0, 0.0, PCT, 39),
    p("tom_level", "LEVEL", "TOM", -30.0, 12.0, 0.5, 0.0, DB, 40),
    p("tom_tune", "TUNE", "TOM", -12.0, 12.0, 1.0, 0.0, ST, 40),
    lg(p("tom_decay", "DECAY", "TOM", 25.0, 400.0, 5.0, 100.0, PCT, 40)),
    p("tom_drive", "DRIVE", "TOM", 0.0, 100.0, 1.0, 0.0, PCT, 40),
    p("tom_delay", "DELAY", "TOM", 0.0, 100.0, 1.0, 0.0, PCT, 40),
    p("conga_level", "LEVEL", "CONGA", -30.0, 12.0, 0.5, 0.0, DB, 41),
    p("conga_tune", "TUNE", "CONGA", -12.0, 12.0, 1.0, 0.0, ST, 41),
    lg(p("conga_decay", "DECAY", "CONGA", 25.0, 400.0, 5.0, 100.0, PCT, 41)),
    p("conga_drive", "DRIVE", "CONGA", 0.0, 100.0, 1.0, 0.0, PCT, 41),
    p("conga_delay", "DELAY", "CONGA", 0.0, 100.0, 1.0, 0.0, PCT, 41),
    p("ride_level", "LEVEL", "RIDE", -30.0, 12.0, 0.5, 0.0, DB, 42),
    p("ride_tune", "TUNE", "RIDE", -12.0, 12.0, 1.0, 0.0, ST, 42),
    lg(p("ride_decay", "DECAY", "RIDE", 25.0, 400.0, 5.0, 100.0, PCT, 42)),
    p("ride_drive", "DRIVE", "RIDE", 0.0, 100.0, 1.0, 0.0, PCT, 42),
    p("ride_delay", "DELAY", "RIDE", 0.0, 100.0, 1.0, 0.0, PCT, 42),
    p("hat_level", "LEVEL", "HAT", -30.0, 12.0, 0.5, 0.0, DB, 43),
    p("hat_tune", "TUNE", "HAT", -12.0, 12.0, 1.0, 0.0, ST, 43),
    lg(p("hat_decay", "DECAY", "HAT", 25.0, 400.0, 5.0, 100.0, PCT, 43)),
    p("hat_drive", "DRIVE", "HAT", 0.0, 100.0, 1.0, 0.0, PCT, 43),
    p("hat_delay", "DELAY", "HAT", 0.0, 100.0, 1.0, 0.0, PCT, 43),
    p("shaker_level", "LEVEL", "SHAKER", -30.0, 12.0, 0.5, 0.0, DB, 44),
    p("shaker_tune", "TUNE", "SHAKER", -12.0, 12.0, 1.0, 0.0, ST, 44),
    lg(p("shaker_decay", "DECAY", "SHAKER", 25.0, 400.0, 5.0, 100.0, PCT, 44)),
    p("shaker_drive", "DRIVE", "SHAKER", 0.0, 100.0, 1.0, 0.0, PCT, 44),
    p("shaker_delay", "DELAY", "SHAKER", 0.0, 100.0, 1.0, 0.0, PCT, 44),
    p("china_level", "LEVEL", "CHINA", -30.0, 12.0, 0.5, 0.0, DB, 45),
    p("china_tune", "TUNE", "CHINA", -12.0, 12.0, 1.0, 0.0, ST, 45),
    lg(p("china_decay", "DECAY", "CHINA", 25.0, 400.0, 5.0, 100.0, PCT, 45)),
    p("china_drive", "DRIVE", "CHINA", 0.0, 100.0, 1.0, 0.0, PCT, 45),
    p("china_delay", "DELAY", "CHINA", 0.0, 100.0, 1.0, 0.0, PCT, 45),
    p("bell_level", "LEVEL", "BELL", -30.0, 12.0, 0.5, 0.0, DB, 46),
    p("bell_tune", "TUNE", "BELL", -12.0, 12.0, 1.0, 0.0, ST, 46),
    lg(p("bell_decay", "DECAY", "BELL", 25.0, 400.0, 5.0, 100.0, PCT, 46)),
    p("bell_drive", "DRIVE", "BELL", 0.0, 100.0, 1.0, 0.0, PCT, 46),
    p("bell_delay", "DELAY", "BELL", 0.0, 100.0, 1.0, 0.0, PCT, 46),
    p("crash_level", "LEVEL", "CRASH", -30.0, 12.0, 0.5, 0.0, DB, 47),
    p("crash_tune", "TUNE", "CRASH", -12.0, 12.0, 1.0, 0.0, ST, 47),
    lg(p("crash_decay", "DECAY", "CRASH", 25.0, 400.0, 5.0, 100.0, PCT, 47)),
    p("crash_drive", "DRIVE", "CRASH", 0.0, 100.0, 1.0, 0.0, PCT, 47),
    p("crash_delay", "DELAY", "CRASH", 0.0, 100.0, 1.0, 0.0, PCT, 47),
    p("drive", "DRIVE", "KIT", 1.0, 20.0, 0.1, 1.4, Fmt::Num(1, ""), 36),
    lg(p("tone", "TONE", "KIT", 2000.0, 16000.0, 100.0, 16000.0, HZ, 36)),
    delay_pick(p("d_time", "D TIME", "KIT", 0.0, 15.0, 1.0, 2.0, Fmt::Pick(&DELAY_NAMES), 36)),
    lg(p("d_ms", "D FREE", "KIT", 1.0, 2000.0, 1.0, 250.0, MS, 36)),
    p("d_fb", "D FDBK", "KIT", 0.0, 90.0, 1.0, 35.0, PCT, 36),
    p("d_mode", "D MODE", "KIT", 0.0, 2.0, 1.0, 0.0, Fmt::Pick(&KIT_DELAY_MODES), 36),
    p("crush", "CRUSH", "KIT", 0.0, 100.0, 1.0, 0.0, PCT, 36),
    p("choke", "CHOKE", "KIT", 0.0, 1.0, 1.0, 0.0, Fmt::Pick(&CHOKES), 36),
    p("volume", "VOLUME", "MIX", -30.0, 12.0, 0.5, 0.0, DB, 38),
    p("pan", "PAN", "MIX", -100.0, 100.0, 5.0, 0.0, Fmt::Pan, 38),
    p("reverb", "REVERB", "MIX", 0.0, 200.0, 5.0, 100.0, PCT, 38),
    p("comp", "COMPRESS", "MIX", 0.0, 100.0, 1.0, 0.0, PCT, 38),
];

/// `own`, then `more`.
const fn join<const A: usize, const B: usize, const N: usize>(own: &[SoundParam; A], more: &[SoundParam; B]) -> [SoundParam; N] {
    assert!(A + B == N);
    let mut out = [own[0]; N];
    let mut i = 0;
    while i < N { out[i] = if i < A { own[i] } else { more[i - A] }; i += 1; }
    out
}
static WAVE: [SoundParam; 22] = join(&WAVE_OWN, &cross!("CROSSFADE", "MODE", "SOUND", "SETTINGS", 60));
static MACRO: [SoundParam; 19] = join(&MACRO_OWN, &cross!("CROSSFADE", "MODE", "SOUND", "SETTINGS", 60));
// (the kit's crossfade is one kit's or setting's into the next; its hits are hits: no NOTES)
static DRUMS: [SoundParam; 78] = { let [a, b, c, _] = cross!("MIX", "XFADE", "XF KIT", "XF SET", 38); join(&DRUMS_OWN, &[a, b, c]) };

static MASTER: [SoundParam; 20] = [
    p("rev_on", "ON", "REVERB", 0.0, 1.0, 1.0, 1.0, Fmt::Pick(&ON_OFF), 0),
    p("rev_type", "TYPE", "REVERB", 0.0, 4.0, 1.0, 0.0, Fmt::Pick(&REVERB_TYPES), 0),
    p("room", "SIZE", "REVERB", 0.0, 100.0, 1.0, 82.0, PCT, 0),
    p("damp", "DAMPING", "REVERB", 0.0, 100.0, 1.0, 25.0, PCT, 0),
    p("predelay", "PREDELAY", "REVERB", 0.0, 200.0, 1.0, 0.0, MS, 0),
    p("rev_mod", "MOVEMENT", "REVERB", 0.0, 100.0, 1.0, 30.0, PCT, 0),
    p("rev_width", "WIDTH", "REVERB", 0.0, 100.0, 1.0, 100.0, PCT, 0),
    lg(p("rev_low", "LOW CUT", "REVERB", 20.0, 1000.0, 5.0, 180.0, HZ, 0)),
    p("wet", "LEVEL", "REVERB", -30.0, 12.0, 0.5, 0.0, DB, 0),
    // 2026-11-27: the master's EQ (two shelves on the whole mix), the glue's times and ratio, its width and ceiling
    p("eq_low", "LOW", "EQ", -12.0, 12.0, 0.5, 0.0, DB, 0),
    lg(p("eq_low_f", "LOW FREQ", "EQ", 40.0, 500.0, 5.0, 120.0, HZ, 0)),
    p("eq_high", "HIGH", "EQ", -12.0, 12.0, 0.5, 0.0, DB, 0),
    lg(p("eq_high_f", "HIGH FREQ", "EQ", 1000.0, 16000.0, 100.0, 6000.0, HZ, 0)),
    p("comp", "AMOUNT", "GLUE", 0.0, 100.0, 1.0, 0.0, PCT, 0),
    lg(p("g_attack", "ATTACK", "GLUE", 0.1, 100.0, 0.1, 3.0, Fmt::Num(1, "ms"), 0)),
    lg(p("g_release", "RELEASE", "GLUE", 20.0, 1000.0, 5.0, 150.0, MS, 0)),
    p("g_ratio", "RATIO", "GLUE", 1.5, 10.0, 0.5, 4.0, Fmt::Num(1, ":1"), 0),
    p("volume", "VOLUME", "MASTER", -30.0, 6.0, 0.5, 0.0, DB, 0),
    p("m_width", "WIDTH", "MASTER", 0.0, 200.0, 5.0, 100.0, PCT, 0),
    p("ceiling", "CEILING", "MASTER", -12.0, 0.0, 0.5, 0.0, DB, 0),
];

/// Every sound's own settings by its name, before its presets (no PRESET; the defaults are the sound as designed).
fn base(sound: &str) -> &'static [SoundParam] {
    match sound {
        "lead" => &LEAD, "guitar" => &GUITAR, "bass" => &BASS, "clean" => &CLEAN, "fretless" => &FRETLESS, "synth" => &SYNTH, "macro" => &MACRO, "wave" => &WAVE,
        "chip" => &CHIP, "keys" => &KEYS, "wind" => &WIND, "drums" => &DRUMS, "master" => &MASTER, "multi" => multi_list(), _ => &[],
    }
}

/// The sounds that have presets, in the song's order.
pub(crate) const SOUND_NAMES: [&str; 13] = ["lead", "guitar", "bass", "drums", "clean", "fretless", "synth", "macro", "wave", "chip", "keys", "multi", "wind"];

/// A sound's name and its lists, one per preset.
type Lists = (&'static str, Vec<&'static [SoundParam]>);

/// Each sound's lists, one per preset: PRESET first, then the sound's own settings with that preset's values as their
/// defaults. Made once (`prepare`, before any audio), then only read: nothing allocates later.
fn lists() -> &'static [Lists] {
    static LISTS: std::sync::OnceLock<Vec<Lists>> = std::sync::OnceLock::new();
    LISTS.get_or_init(|| SOUND_NAMES.iter().map(|&s| {
        let own = base(s);
        let defs = crate::presets::presets(s);
        let names: &'static [&'static str] = Box::leak(defs.iter().map(|d| d.name).collect::<Vec<_>>().into_boxed_slice());
        // the drums' preset goes in their KIT group (fourteen groups already) and plays no note of its own; the tonal
        // sounds' heads their VOICE group (twelve groups fill the page)
        let note = own.first().map_or(60, |p| p.note);
        let (group, note) = if s == "drums" { ("KIT", 0) } else if own.iter().any(|p| p.group == "VOICE") { ("VOICE", note) } else { ("PRESET", note) };
        // its subgroups (the popup's tabs), each preset's by its place
        let sub: &'static [&'static str] = if crate::presets::groups(s).is_empty() { &[] } else {
            Box::leak(defs.iter().map(|d| crate::presets::sub_of(s, d.name)).collect::<Vec<_>>().into_boxed_slice())
        };
        let about: &'static [&'static str] = if s == "wind" { crate::presets::wind::WIND_ABOUT } else { &[] };
        let pick = SoundParam { sub, about, ..p(noteline_core::sound::PRESET_KEY, "PRESET", group, 0.0, (names.len().max(1) - 1) as f32, 1.0, 0.0, Fmt::Pick(names), note) };
        let per: Vec<&'static [SoundParam]> = defs.iter().map(|d| {
            let mut v = vec![pick];
            v.extend(own.iter().chain(if s == "wind" { &SECOND[..] } else { &[] }).map(|q| {
                let mut q = *q;
                if s == "wind" && matches!(q.key, "wave" | "o3_wave") { (q.sub, q.order) = (&WAVE_SUBS, &WAVE_ORDER); }
                if q.key == "xf_notes" && crate::presets::sub_of(s, d.name).starts_with("pad") { q.default = PAD_NOTES; }
                if let Some((_, x)) = d.set.iter().find(|(k, _)| *k == q.key) { q.default = x.clamp(q.min, q.max); }
                q
            }));
            &*Box::leak(v.into_boxed_slice())
        }).collect();
        (s, per)
    }).collect())
}

/// Make every list (call before playing: the audio thread then only reads them).
pub(crate) fn prepare() { let _ = lists(); }

/// Every sound's settings by its name (the song's: "lead", "guitar", "bass", "drums"…; and "master") under one of its
/// presets (`preset` past the last: the last). Hand it to the app: `app.shell.sound_params = noteline_synth::params`.
pub fn params(sound: &str, preset: usize) -> &'static [SoundParam] {
    match lists().iter().find(|(s, _)| *s == sound) {
        Some((_, per)) => per[preset.min(per.len() - 1)],
        None => base(sound),
    }
}

pub(crate) fn patch_name(p: Patch) -> &'static str {
    match p {
        Patch::Lead => "lead", Patch::Guitar => "guitar", Patch::Bass => "bass", Patch::Clean => "clean", Patch::Fretless => "fretless",
        Patch::Synth => "synth", Patch::Macro => "macro", Patch::Wave => "wave", Patch::Chip => "chip", Patch::Keys => "keys", Patch::Multi => "multi", Patch::Wind => "wind",
        Patch::Drums => "drums", Patch::Off => "",
    }
}

/// Values by key: what the song sets, else the default.
pub(crate) struct Values<'a> { list: &'static [SoundParam], set: &'a dyn Fn(&SoundParam) -> Option<f32> }
impl Values<'_> {
    pub fn get(&self, key: &str) -> f32 { self.find(|k| k == key) }
    /// The setting "<a>_<b>" (a drum's: "kick_level"), without making its name.
    pub fn get_parts(&self, a: &str, b: &str) -> f32 {
        self.find(|k| k.len() == a.len() + 1 + b.len() && k.starts_with(a) && k.as_bytes()[a.len()] == b'_' && k.ends_with(b))
    }
    fn find(&self, is: impl Fn(&str) -> bool) -> f32 {
        self.list.iter().find(|p| is(p.key)).map_or(0.0, |p| (self.set)(p).unwrap_or(p.default).clamp(p.min, p.max))
    }
}
pub(crate) fn values<'a>(sound: &str, preset: usize, set: &'a dyn Fn(&SoundParam) -> Option<f32>) -> Values<'a> { Values { list: params(sound, preset), set } }

fn db(x: f32) -> f32 { 10f32.powf(x / 20.0) }

const NO_SECOND: SecondDelay = SecondDelay { patch: 0, mix: 0.0, beside: false };
fn second_delay(v: &Values) -> SecondDelay {
    let mix = v.get("d_on") * v.get("d2_mix") / 100.0;
    if mix <= 0.0 { return NO_SECOND; }
    SecondDelay { patch: v.get(delays::SECOND) as u8, mix, beside: v.get("d2_way") >= 0.5 }
}

/// A modulation route's two settings (`<k>_dest`, `<k>_depth` in %).
fn route(v: &Values, dest: &str, depth: &str) -> Route { Route { dest: v.get(dest) as u8, depth: v.get(depth) / 100.0 } }

/// A tonal patch's sound from its settings. The mid and presence frequencies stay the patch's own.
pub(crate) fn tone_from(patch: Patch, v: &Values) -> Tone {
    if patch == Patch::Macro { return macro_tone(v); }
    if patch == Patch::Wave { return wave_tone(v); }
    let (gain, scoop_hz, pres_hz) = match patch {
        Patch::Lead => (0.28, 800.0, 3000.0), Patch::Guitar => (0.22, 550.0, 2600.0), Patch::Clean => (0.3, 700.0, 3000.0),
        Patch::Fretless => (0.34, 800.0, 1500.0), Patch::Synth => (0.3, 900.0, 3000.0), Patch::Chip => (0.24, 900.0, 3000.0),
        Patch::Keys => (0.3, 900.0, 3000.0), Patch::Wind => (0.3, 800.0, 2500.0), _ => (0.3, 900.0, 1800.0),
    };
    let wave = |k: &str| v.get(k) as u8;
    // the main wave's copies: evenly over -detune..detune and left..right by WIDTH, the level shared out (two: ±detune at
    // half level each, as before unison)
    let (uni, det, width) = (v.get("unison").round().clamp(1.0, 7.0) as u8, v.get("detune"), v.get("width") / 100.0);
    let mut spread = [Spread::NONE; 7];
    let lvl = std::f32::consts::FRAC_1_SQRT_2 / (uni as f32).sqrt();
    for (k, s) in spread.iter_mut().enumerate().take(uni as usize) {
        let x = if uni == 1 { 0.0 } else { 2.0 * k as f32 / (uni - 1) as f32 - 1.0 };
        let (l, r) = crate::dsp::pan_gains(x * width);
        *s = Spread { ratio: 2f32.powf(x * det / 1200.0), l: l * lvl, r: r * lvl };
    }
    Tone {
        w1: wave("wave"), uni, spread,
        o3: Osc3 { oct: v.get("sq_oct"), level: v.get("square") / 100.0, wave: wave("o3_wave") }, noise: v.get("noise") / 100.0,
        sync: v.get("sync"), sync_env: v.get("sync_env"), p_env: v.get("p_env"), p_decay: v.get("p_decay") / 1000.0,
        pwm: v.get("pwm") / 100.0, lfo_cut: v.get("lfo_cut") / 100.0,
        mono: v.get("mono_on") >= 0.5, lfo_beats: LFO_BEATS[(v.get("lfo_sync") as usize).min(LFO_BEATS.len() - 1)], trem: v.get("tremolo") / 100.0,
        fm_env: v.get("fm_env") / 100.0, fm_decay: v.get("fm_decay") / 1000.0,
        pw: v.get("pw") / 100.0, ftype: wave("ftype"), fm: v.get("fm") / 100.0, fm_ratio: v.get("fm_ratio"),
        chorus: ChorusSet { mix: v.get("ch_on") * v.get("ch_mix") / 100.0, rate: v.get("ch_rate"), depth: v.get("ch_depth") / 100.0 }, comp: v.get("comp") / 100.0,
        glide: v.get("glide") / 1000.0 / 3.0,   // the time to get most of the way: three time constants
        cutoff: v.get("cutoff"), fenv: v.get("env"), fdecay: v.get("fdecay") / 1000.0, res: v.get("reso") / 100.0,
        a: v.get("attack") / 1000.0, d: v.get("decay") / 1000.0, s: v.get("sustain") / 100.0, r: v.get("release") / 1000.0,
        vib_hz: v.get("vib_rate"), vib_cents: v.get("vibrato"), vib_human: v.get("vib_human") / 100.0,
        pre_hp: v.get("tight"), drive: v.get("drive"), scoop: Bell { db: v.get("mids"), hz: scoop_hz }, presence: Bell { db: v.get("presence"), hz: pres_hz }, cab_lp: v.get("cabinet"),
        gain: gain * db(v.get("volume")), pan: v.get("pan") / 100.0,
        delay: DelaySet { mix: v.get("d_on") * v.get("d_mix") / 100.0, fb: v.get("d_fb") / 100.0, duck: v.get("d_duck") / 100.0 }, delay2: second_delay(v), delay_beats: delay_time(v).0, delay_free: delay_time(v).1,
        send: v.get("reverb") / 100.0,
        model: NO_MODEL, timbre: 0.0, color: 0.0, mov: 0.0, crush: v.get("crush") / 100.0,
        wave: NO_WAVE, wctl: WaveCtl { morph: 0.0, vowel: 0.0, ens: 1.0 },
        ring: v.get("ring") / 100.0, bw: Band { base: v.get("base"), width: v.get("bw") }, key: v.get("key") / 100.0,
        table: v.get("table") as u8, speed: v.get("speed") as u8, chord: v.get("chord") as u8, nes: v.get("nes") >= 0.5, d_mode: v.get("d_mode") as u8,
        double: v.get("double") / 100.0, gate: v.get("gate") / 100.0,
        lfo: ["l1", "l2", "l3"].map(|k| lfo_of(v, k)),
        menv: ["e1", "e2", "e3"].map(|k| env_of(v, k)), fdel: v.get("f_delay") / 1000.0, freset: v.get("f_reset") >= 0.5, bw_pre: v.get("bw_pre") >= 0.5,
        vel_mod: route(v, "vel_dest", "vel_depth"), at_mod: route(v, "at_dest", "at_depth"),
        bits: v.get("bits") / 100.0, srr: v.get("srr") / 100.0, od: v.get("od") / 100.0,
        smp: if patch == Patch::Multi { smp_from(v) } else { crate::multi::play::NO_SMP },
        pre: (v.get("bits_pre") >= 0.5) as u8 | ((v.get("srr_pre") >= 0.5) as u8) << 1 | ((v.get("od_pre") >= 0.5) as u8) << 2,
        x: crate::Extra {
            fm_fb: v.get("fm_fb") / 100.0, fm2: v.get("fm2") / 100.0, fm2_ratio: v.get("fm2_ratio"), fm2_stack: v.get("fm2_route") < 0.5,
            fm2_env: v.get("fm2_env") / 100.0, fm2_decay: v.get("fm2_decay") / 1000.0,
            fold: v.get("fold") / 100.0, pd: v.get("pd") / 100.0, sub: v.get("sub") / 100.0, sub_oct: v.get("sub_oct"),
            sub_wave: SUB_INDEX[(v.get("sub_wave") as usize).min(SUB_INDEX.len() - 1)],
            key_mod: route(v, "key_dest", "key_depth"), rnd_mod: route(v, "rnd_dest", "rnd_depth"),
            mw_mod: route(v, "mw_dest", "mw_depth"),
            phaser: PhaserSet { mix: v.get("ph_mix") / 100.0, rate: v.get("ph_rate"), depth: v.get("ph_depth") / 100.0, fb: v.get("ph_fb") / 100.0 },
            flanger: FlangerSet { mix: v.get("fl_mix") / 100.0, rate: v.get("fl_rate"), depth: v.get("fl_depth") / 100.0, fb: v.get("fl_fb") / 100.0, time: v.get("fl_time") / 1000.0 },
            wah: WahSet { mix: v.get("wah_mix") / 100.0, sens: v.get("wah_sens") / 100.0, base: v.get("wah_base"), range: v.get("wah_range"), reso: v.get("wah_reso") / 100.0, mode: v.get("wah_mode") as u8 },
            rotary: RotarySet { mix: v.get("rot_mix") / 100.0, speed: v.get("rot_speed") / 100.0, depth: v.get("rot_depth") / 100.0, width: v.get("rot_width") / 100.0 },
            osc4: Osc4 { level: v.get("o4_level") / 100.0, wave: v.get("o4_wave") as u8, interval: v.get("o4_st") + v.get("o4_fine") / 100.0 },
            para: v.get("para") >= 0.5, space: v.get("f_space"),
            bbd: Bbd { tone: v.get("bbd_tone") / 100.0, spread: v.get("bbd_spread") / 100.0, wow: v.get("bbd_wow") / 100.0, drive: v.get("bbd_drive") / 100.0 },
            formant: FormantSet { mix: v.get("fo_mix") / 100.0, vowel: v.get("fo_vowel"), shift: v.get("fo_shift"), reso: v.get("fo_reso") / 100.0 },
            drift: Drift { pitch: v.get("dr_pitch") / 100.0, filter: v.get("dr_filter") / 100.0, speed: v.get("dr_speed") / 100.0, random_phase: v.get("dr_phase") >= 0.5 },
            breath: Breath { level: v.get("br_level") / 100.0, tone: v.get("br_tone"), focus: v.get("br_focus") / 100.0, key: v.get("br_key") / 100.0,
                attack: v.get("br_attack") / 1000.0, decay: v.get("br_decay") / 1000.0, sustain: v.get("br_sustain") / 100.0 },
            body: { let (db, hz) = noteline_core::sound::BODIES[(v.get("body") as usize).min(BODY_NAMES.len() - 1)]; Bell { db, hz } },
            wind: WindSet { level: WindSet::floor(v.get("wi_level")), drive: WindSet::floor(v.get("wi_drive")), cut: v.get("wi_cut"), vib: v.get("wi_vib") / 100.0, edge: v.get("wi_edge") / 100.0,
                to: route(v, "wi_dest", "wi_depth") },
        },
    }
}

/// LFO `k`'s settings ("l1": "l1_dest" …).
fn lfo_of(v: &Values, k: &str) -> crate::modlfo::Lfo {
    let g = |w: &str| v.get_parts(k, w);
    crate::modlfo::Lfo { dest: g("dest") as u8, shape: g("shape") as u8, mode: g("mode") as u8, speed: g("speed") as u8, depth: g("depth") / 100.0, fade: crate::modlfo::fade_secs(g("fade")) }
}

/// Envelope `k`'s settings ("e1": "e1_dest" …).
fn env_of(v: &Values, k: &str) -> crate::modlfo::Env {
    let g = |w: &str| v.get_parts(k, w);
    crate::modlfo::Env { dest: g("dest") as u8, a: g("attack") / 1000.0, d: g("decay") / 1000.0, s: g("sustain") / 100.0, r: g("release") / 1000.0, depth: g("depth") / 100.0, lp: g("loop") >= 0.5 }
}

/// The sounds without them: no ring, the second filter open, no key tracking, no steps, the delay ping-pong. Only
/// the struct update's base: the fields set before it win.
const PLAIN_EXTRAS: Tone = Tone {
    w1: 0, uni: 0, spread: [Spread::NONE; 7], o3: Osc3 { oct: 0.0, level: 0.0, wave: 0 }, noise: 0.0,
    sync: 0.0, sync_env: 0.0, p_env: 0.0, p_decay: 1.0, pwm: 0.0, lfo_cut: 0.0,
    mono: false, lfo_beats: 0.0, trem: 0.0, fm_env: 0.0, fm_decay: 1.0,
    pw: 0.5, ftype: 0, fm: 0.0, fm_ratio: 1.0, chorus: ChorusSet { mix: 0.0, rate: 1.0, depth: 0.0 }, comp: 0.0, glide: 0.0,
    cutoff: 15000.0, fenv: 0.0, fdecay: 1.0, res: 0.0, a: 0.0, d: 0.0, s: 0.0, r: 0.0, vib_hz: 0.0, vib_cents: 0.0, vib_human: 0.0,
    pre_hp: 25.0, drive: 1.0, scoop: Bell { db: 0.0, hz: 800.0 }, presence: Bell { db: 0.0, hz: 3000.0 }, cab_lp: 16000.0, gain: 1.0, pan: 0.0,
    delay: DelaySet { mix: 0.0, fb: 0.0, duck: 0.0 }, delay2: NO_SECOND, delay_beats: 0.75, delay_free: 0.0, send: 0.0, model: NO_MODEL, timbre: 0.0, color: 0.0, mov: 0.0, crush: 0.0,
    wave: NO_WAVE, wctl: WaveCtl { morph: 0.0, vowel: 0.0, ens: 1.0 },
    ring: 0.0, bw: Band { base: 20.0, width: 10.0 }, key: 0.0, table: 0, speed: 0, chord: 0, nes: false, d_mode: 0, double: 0.0, gate: 0.0,
    lfo: [crate::modlfo::LFO_OFF; 3], vel_mod: Route::OFF, at_mod: Route::OFF, bits: 0.0, srr: 0.0, od: 0.0, pre: 0,
    menv: [crate::modlfo::ENV_OFF; 3], fdel: 0.0, freset: true, bw_pre: false,
    x: crate::NO_EXTRA, smp: crate::multi::play::NO_SMP,
};

/// Not the macro sound.
pub(crate) const NO_MODEL: u8 = u8::MAX;
/// Not the wave sound.
pub(crate) const NO_WAVE: u8 = u8::MAX;

/// The wave sound: its preset's envelope, vibrato, filter and ensemble, shifted by the settings; a clean amp
/// unless DRIVE (the voices go in at `WAVE_IN`, well under where the amp's clipper bends, and the level is made
/// up after it, so chords stay clean), then CRUSH; a dotted-8th delay.
const WAVE_IN: f32 = 0.1;
fn wave_tone(v: &Values) -> Tone {
    let idx = (v.get("table") as usize).min(PRESETS.len() - 1);
    let pr = &PRESETS[idx];
    let bright = 2f32.powf(v.get("bright") / 100.0 * 3.0);
    let (atk, rel) = (v.get("attack") / 100.0, v.get("release") / 100.0);
    let drive = v.get("drive") / 100.0;
    Tone {
        chorus: ChorusSet { mix: (pr.chorus + v.get("ch_mix") / 100.0).min(1.0), rate: 0.6, depth: 0.5 }, comp: v.get("comp") / 100.0,
        glide: v.get("glide") / 1000.0 / 3.0,
        cutoff: (pr.cutoff * bright).min(18000.0), fenv: pr.fenv * bright, fdecay: pr.fdecay, res: 0.1,
        a: pr.a * atk, d: pr.d, s: pr.s, r: pr.r * rel, vib_hz: pr.vib_hz, vib_cents: pr.vib * v.get("vibrato") / 100.0, vib_human: v.get("vib_human") / 100.0,
        drive: WAVE_IN * (1.0 + 150.0 * drive * drive),
        gain: pr.gain * db(v.get("volume")) / WAVE_IN / (1.0 + 20.0 * drive), pan: v.get("pan") / 100.0,
        delay: DelaySet { mix: v.get("d_mix") / 100.0, fb: 0.35, duck: 0.0 }, send: v.get("reverb") / 100.0, crush: v.get("crush") / 100.0,
        wave: idx as u8, wctl: WaveCtl { morph: v.get("morph") / 100.0 * 0.6, vowel: v.get("vowel") / 100.0, ens: v.get("ensemble") / 100.0 },
        ..PLAIN_EXTRAS
    }
}

/// The macro sound: its model makes the sound, the filter stays open (it only takes the top off aliasing),
/// a clean amp, a dotted-8th delay.
fn macro_tone(v: &Values) -> Tone {
    let d = v.get("decay") / 1000.0;
    Tone {
        comp: v.get("comp") / 100.0,
        glide: v.get("glide") / 1000.0 / 3.0,
        a: v.get("attack") / 1000.0, d, s: v.get("sustain") / 100.0, r: v.get("release") / 1000.0,
        gain: 0.45 * db(v.get("volume")), pan: v.get("pan") / 100.0,
        delay: DelaySet { mix: v.get("d_mix") / 100.0, fb: 0.35, duck: 0.0 }, send: v.get("reverb") / 100.0,
        model: v.get("model") as u8, timbre: v.get("timbre") / 100.0, color: v.get("color") / 100.0, mov: v.get("move") / 100.0, crush: v.get("crush") / 100.0,
        ..PLAIN_EXTRAS
    }
}

/// The kit's amp and mix (the drums' tone: no oscillators).
pub(crate) fn drum_tone(v: &Values) -> Tone {
    Tone {
        comp: v.get("comp") / 100.0, cutoff: 0.0,
        drive: v.get("drive"), scoop: Bell { db: 0.0, hz: 500.0 }, presence: Bell { db: 1.5, hz: 5000.0 }, cab_lp: v.get("tone"),
        gain: 0.9 * db(v.get("volume")), pan: v.get("pan") / 100.0, send: v.get("reverb") / 100.0, crush: v.get("crush") / 100.0,
        ..PLAIN_EXTRAS
    }
}

/// What the drums' settings do to each drum.
#[derive(Clone, Copy, Debug)]
pub(crate) struct KitSet {
    /// by kind (pitch class, `drums::KINDS`): level (gain), tune (ratio), decay (×), drive (0..1), delay send (0..1)
    pub level: [f32; 12], pub tune: [f32; 12], pub decay: [f32; 12], pub drive: [f32; 12], pub delay: [f32; 12],
    pub kick_punch: f32, pub snare_snap: f32,
    /// the kick's beater click (0..1); CHOKE: the cymbals cut each other short
    pub kick_click: f32, pub choke: bool,
    /// the delay: its time in beats, its feedback
    pub delay_beats: f32, pub delay_free: f32, pub delay_fb: f32, pub delay_mode: u8,
}

const KINDS: [&str; 12] = ["kick", "stick", "snare", "clap", "tom", "conga", "ride", "hat", "shaker", "china", "bell", "crash"];

pub(crate) fn kit_from(v: &Values) -> KitSet {
    let each = |what: &str, f: &dyn Fn(f32) -> f32| KINDS.map(|k| f(v.get_parts(k, what)));
    KitSet {
        level: each("level", &db), tune: each("tune", &|x| 2f32.powf(x / 12.0)), decay: each("decay", &|x| x / 100.0),
        drive: each("drive", &|x| x / 100.0), delay: each("delay", &|x| x / 100.0),
        kick_punch: v.get("kick_punch") / 100.0, snare_snap: v.get("snare_snap") / 100.0,
        kick_click: v.get("kick_click") / 100.0, choke: v.get("choke") >= 0.5,
        delay_beats: delay_time(v).0, delay_free: delay_time(v).1, delay_fb: v.get("d_fb") / 100.0, delay_mode: v.get("d_mode") as u8,
    }
}

/// The master after the reverb (2026-11-27): its EQ's shelves (dB, Hz), the glue (amount 0..1, attack and release in
/// seconds, ratio), the width (1: as it is, 0 mono, 2 twice as wide) and the ceiling (a gain, 1 = 0 dB).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct MasterSet { pub low: f32, pub low_f: f32, pub high: f32, pub high_f: f32, pub glue: f32, pub attack: f32, pub release: f32, pub ratio: f32, pub width: f32, pub ceiling: f32 }
impl Default for MasterSet {
    fn default() -> Self { MasterSet { low: 0.0, low_f: 120.0, high: 0.0, high_f: 6000.0, glue: 0.0, attack: 0.003, release: 0.15, ratio: 4.0, width: 1.0, ceiling: 1.0 } }
}

/// The master: the reverb's settings, its level and the master level (gains), and the rest (`MasterSet`).
pub(crate) fn master_from(v: &Values) -> (crate::reverb::RevSet, f32, f32, MasterSet) {
    let rev = crate::reverb::RevSet { kind: v.get("rev_type") as u8, size: v.get("room") / 100.0, damp: v.get("damp") / 100.0, pre: v.get("predelay") / 1000.0,
        movement: v.get("rev_mod") / 100.0, width: v.get("rev_width") / 100.0, low: v.get("rev_low") };
    let m = MasterSet { low: v.get("eq_low"), low_f: v.get("eq_low_f"), high: v.get("eq_high"), high_f: v.get("eq_high_f"), glue: v.get("comp") / 100.0,
        attack: v.get("g_attack") / 1000.0, release: v.get("g_release") / 1000.0, ratio: v.get("g_ratio"), width: v.get("m_width") / 100.0, ceiling: db(v.get("ceiling")) };
    (rev, v.get("rev_on") * db(v.get("wet")), db(v.get("volume")), m)
}
