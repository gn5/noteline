//! Presets and articulations: lead, synth (see `presets/mod.rs`).

use super::{Art, PresetDef, PLAIN};

pub(crate) static LEAD: &[PresetDef] = &[
    // the lead as it was: two detuned saws, a square an octave down, a dotted-8th delay and a big room
    PresetDef { name: "saw lead", set: &[] },
    // seven saws spread wide and detuned, a brighter filter: the big trance / synthmetal lead
    PresetDef { name: "supersaw", set: &[
        ("unison", 7.0), ("detune", 22.0), ("width", 90.0), ("square", 15.0), ("cutoff", 2600.0), ("reso", 10.0), ("env", 3000.0),
        ("vibrato", 15.0), ("ch_mix", 20.0), ("reverb", 35.0), ("volume", 1.5),
    ] },
    // a near-square pulse, hollow and woody, the width wobbling a little with the LFO
    PresetDef { name: "square lead", set: &[
        ("wave", 2.0), ("pw", 42.0), ("pwm", 15.0), ("detune", 5.0), ("width", 30.0), ("square", 0.0), ("cutoff", 2200.0), ("reso", 15.0),
        ("env", 2500.0), ("vibrato", 20.0), ("vib_rate", 5.8), ("volume", -1.0),
    ] },
    // hard-synced saws whose sync sweeps down at each note: the screaming, tearing lead
    PresetDef { name: "sync lead", set: &[
        ("sync", 7.0), ("sync_env", 19.0), ("fdecay", 400.0), ("detune", 6.0), ("cutoff", 2500.0), ("env", 3000.0), ("reso", 20.0),
        ("drive", 6.0), ("vibrato", 20.0), ("volume", -1.5),
    ] },
    // saw and a square in unison gliding from note to note, a deep vibrato: the portamento lead
    PresetDef { name: "glide lead", set: &[
        ("glide", 90.0), ("unison", 3.0), ("detune", 10.0), ("o3_wave", 1.0), ("square", 35.0), ("sq_oct", 0.0), ("cutoff", 1800.0),
        ("vibrato", 30.0), ("vib_rate", 6.0), ("volume", -1.0),
    ] },
    // a saw through a hot amp and a speaker cabinet, compressed, with a guitarist's vibrato: a solo guitar
    PresetDef { name: "solo guitar", set: &[
        ("detune", 8.0), ("square", 20.0), ("cutoff", 2400.0), ("env", 3000.0), ("reso", 15.0), ("sustain", 90.0), ("drive", 30.0),
        ("tight", 200.0), ("mids", 3.0), ("presence", 4.0), ("cabinet", 5000.0), ("vibrato", 28.0), ("vib_rate", 5.5), ("comp", 30.0),
        ("volume", -9.5),
    ] },
    // saws with a strong square an octave below: a fat lead that carries a melody alone
    PresetDef { name: "octave sub", set: &[
        ("square", 60.0), ("sq_oct", -1.0), ("cutoff", 1800.0), ("env", 3500.0), ("reso", 15.0), ("volume", -1.5),
    ] },
    // one thin pulse, a quick filter blip and a short release: it cuts through fast runs without smearing them
    PresetDef { name: "shred pulse", set: &[
        ("wave", 2.0), ("pw", 22.0), ("unison", 1.0), ("square", 0.0), ("cutoff", 3500.0), ("env", 2500.0), ("fdecay", 120.0),
        ("reso", 10.0), ("decay", 200.0), ("sustain", 80.0), ("release", 60.0), ("vibrato", 12.0), ("d_mix", 12.0), ("reverb", 15.0),
        ("volume", 0.5),
    ] },
    // four wide saws, a soft start and a long tail into a long delay and a big room: held melody notes
    PresetDef { name: "soaring delay", set: &[
        ("unison", 4.0), ("detune", 12.0), ("width", 70.0), ("cutoff", 2000.0), ("attack", 20.0), ("release", 700.0), ("vibrato", 25.0),
        ("ch_mix", 25.0), ("d_mix", 45.0), ("d_fb", 55.0), ("reverb", 50.0), ("volume", -1.0),
    ] },
    // --- these use MONO, the tempo-synced LFO, TREMOLO, CRUSH ---
    // one voice: a note played over the last one slides into it, letting go falls back to the key still held (shred runs)
    PresetDef { name: "mono shredder", set: &[
        ("mono_on", 1.0), ("glide", 25.0), ("unison", 3.0), ("detune", 8.0), ("square", 20.0), ("cutoff", 2600.0), ("env", 3000.0),
        ("reso", 15.0), ("drive", 6.0), ("vibrato", 18.0), ("d_mix", 20.0), ("volume", -1.0),
    ] },
    // a wide supersaw chopped in 16ths of the song's tempo: the trance gate
    PresetDef { name: "trance gate", set: &[
        ("unison", 5.0), ("detune", 18.0), ("width", 80.0), ("square", 10.0), ("cutoff", 3000.0), ("env", 2000.0), ("sustain", 100.0),
        ("release", 200.0), ("tremolo", 85.0), ("lfo_sync", 5.0), ("vibrato", 0.0), ("d_mix", 25.0), ("reverb", 30.0), ("volume", 2.5),
    ] },
    // a resonant filter opening and closing in 8ths of the tempo: the wobble
    PresetDef { name: "wobble lead", set: &[
        ("unison", 3.0), ("detune", 10.0), ("cutoff", 900.0), ("reso", 45.0), ("env", 1500.0), ("lfo_sync", 4.0), ("lfo_cut", 60.0),
        ("vibrato", 0.0), ("drive", 8.0), ("volume", -2.3),
    ] },
    // a hard-synced mono lead, crushed to a lo-fi buzz
    PresetDef { name: "lofi sync", set: &[
        ("mono_on", 1.0), ("glide", 15.0), ("sync", 5.0), ("sync_env", 14.0), ("fdecay", 300.0), ("crush", 45.0), ("cabinet", 9000.0),
        ("vibrato", 15.0), ("volume", 0.8),
    ] },
    // --- 2026-11-24 ---
    // a shred lead whose vibrato waits a third of a second (TABLE late vibrato), one voice sliding, delay
    PresetDef { name: "shred vib", set: &[("table", 7.0), ("vibrato", 0.0), ("mono_on", 1.0), ("glide", 30.0), ("d_mix", 30.0), ("volume", 0.0)] },
    // a lead gated tight and doubled: stops dead, wide
    PresetDef { name: "gated double", set: &[("gate", 45.0), ("double", 70.0), ("volume", 1.5)] },
    // --- 2026-11-25: on the Digitakt-style modulation, filters and FX ---
    // a comb filter tuned to each note (from middle C's 262 Hz, KEY 100): the saw rings like a bowed metal string
    PresetDef { name: "comb lead", set: &[("ftype", 8.0), ("cutoff", 262.0), ("key", 100.0), ("reso", 75.0), ("env", 0.0), ("unison", 1.0),
        ("square", 0.0), ("vibrato", 18.0), ("volume", -1.5)] },
    // ENV 1 opens the filter slowly into each note and lets it settle half way: a swell on every long note
    PresetDef { name: "filter swell", set: &[("cutoff", 500.0), ("env", 0.0), ("reso", 30.0), ("e1_dest", 10.0), ("e1_attack", 600.0),
        ("e1_decay", 1500.0), ("e1_sustain", 45.0), ("e1_release", 600.0), ("e1_depth", 55.0), ("volume", 1.2)] },
    // a new cutoff every 16th, held (sample and hold), through a resonant filter: the computer-bleep lead
    PresetDef { name: "s&h lead", set: &[("cutoff", 1100.0), ("reso", 55.0), ("env", 800.0), ("l1_dest", 10.0), ("l1_shape", 6.0),
        ("l1_mode", 0.0), ("l1_speed", 10.0), ("l1_depth", 45.0), ("volume", 0.0)] },
    // three slow free LFOs: the pitch drifting a few cents, the voice wandering across, the copies' detune breathing: an old analog
    PresetDef { name: "drift lead", set: &[("l1_dest", 2.0), ("l1_mode", 0.0), ("l1_speed", 14.0), ("l1_depth", 10.0), ("l2_dest", 15.0),
        ("l2_shape", 1.0), ("l2_mode", 0.0), ("l2_speed", 15.0), ("l2_depth", 35.0), ("l3_dest", 4.0), ("l3_mode", 0.0), ("l3_speed", 13.0),
        ("l3_depth", 60.0), ("volume", 0.9)] },
    // ENV 1 on pitch: each note falls a few semitones onto itself in 60 ms, one voice gliding: a zappy synth lead
    PresetDef { name: "zap lead", set: &[("mono_on", 1.0), ("glide", 25.0), ("e1_dest", 1.0), ("e1_attack", 0.0), ("e1_decay", 60.0),
        ("e1_sustain", 0.0), ("e1_depth", 30.0), ("volume", 0.0)] },
    // the legacy low pass, resonant, overdrive before it and a little bit reduction after: a snarling, gritty lead
    PresetDef { name: "legacy growl", set: &[("ftype", 6.0), ("cutoff", 1300.0), ("reso", 65.0), ("od", 45.0), ("od_pre", 1.0), ("bits", 25.0),
        ("volume", -1.1)] },
    // for a keyboard: harder notes brighter, and pressing down on a held key brings in a vibrato (aftertouch on LFO 1's depth)
    PresetDef { name: "pressure lead", set: &[("cutoff", 700.0), ("env", 2500.0), ("vibrato", 0.0), ("vel_dest", 10.0), ("vel_depth", 40.0),
        ("l1_dest", 2.0), ("l1_speed", 20.0), ("l1_depth", 0.0), ("at_dest", 19.0), ("at_depth", 40.0), ("volume", 0.0)] },
    // the EQ type as a formant: a strong bell swept slowly up and down by LFO 1: a talking, vowel-like lead
    PresetDef { name: "vowel lead", set: &[("ftype", 10.0), ("cutoff", 900.0), ("reso", 90.0), ("env", 0.0), ("l1_dest", 10.0), ("l1_shape", 1.0),
        ("l1_speed", 3.0), ("l1_depth", 30.0), ("volume", -3.0)] },

    // 2026-11-25, the engine's newer settings (DESTS: 1 pitch, 2 fine, 9 fm, 10 cutoff, 19 lfo 1 depth, 26 feedback, 27 fold, 28 pd)
    // a triangle into the folder, ENV 1 folding it harder at the strike: a West-Coast lead that opens without a filter
    PresetDef { name: "fold lead", set: &[("wave", 3.0), ("unison", 1.0), ("cutoff", 8000.0), ("env", 0.0), ("fold", 35.0), ("e1_dest", 27.0),
        ("e1_decay", 450.0), ("e1_sustain", 20.0), ("e1_depth", 55.0), ("d_mix", 18.0), ("volume", -2.8)] },
    // a sine bent by PD, as on Casio's CZ: the bend falls with ENV 1 (a resonant-sounding sweep with no filter at all)
    PresetDef { name: "cz lead", set: &[("wave", 4.0), ("unison", 2.0), ("detune", 5.0), ("cutoff", 9000.0), ("env", 0.0), ("pd", 30.0),
        ("e1_dest", 28.0), ("e1_decay", 350.0), ("e1_sustain", 30.0), ("e1_depth", 60.0), ("ch_mix", 20.0), ("volume", 1.0)] },
    // the saw lead with a square an octave under it: fuller, still one line
    PresetDef { name: "sub lead", set: &[("sub", 55.0), ("volume", -0.9)] },
    // the mod wheel (CC 1, a CC column) brings in a vibrato: LFO 1 on fine pitch, its depth on the wheel
    PresetDef { name: "wheel lead", set: &[("vibrato", 0.0), ("l1_dest", 2.0), ("l1_speed", 20.0), ("l1_depth", 0.0), ("mw_dest", 19.0),
        ("mw_depth", 60.0), ("d_mix", 15.0), ("volume", 0.0)] },
    // a jet flanger, negative feedback, swept slowly
    PresetDef { name: "jet lead", set: &[("unison", 3.0), ("detune", 12.0), ("width", 60.0), ("fl_mix", 70.0), ("fl_rate", 0.15),
        ("fl_depth", 80.0), ("fl_fb", -75.0), ("volume", 2.0)] },

    // 2026-11-25, the fusion set (see guitar: fusion legato): the same smooth, dark legato lead on the lead sound's saws
    PresetDef { name: "fusion legato", set: &[("mono_on", 1.0), ("glide", 25.0), ("unison", 2.0), ("detune", 6.0), ("width", 40.0),
        ("cutoff", 900.0), ("reso", 8.0), ("env", 600.0), ("fdecay", 250.0), ("attack", 18.0), ("decay", 800.0), ("sustain", 85.0),
        ("release", 250.0), ("vibrato", 14.0), ("vib_rate", 4.8), ("drive", 40.0), ("tight", 130.0), ("mids", 4.0), ("presence", -5.0),
        ("cabinet", 3000.0), ("comp", 55.0), ("ch_mix", 18.0), ("d_mix", 20.0), ("d_fb", 40.0), ("d_time", 2.0), ("d_mode", 1.0),
        ("reverb", 35.0), ("volume", -10.5)] },

    // 2026-11-25, more of the fusion palette (the fusion subgroup). DESTS: 2 fine, 10 cutoff, 19 lfo 1 depth, 30 wah, 31 rotary.
    // a monophonic ladder-filter solo: saw and square, glide, the mod wheel brings in the vibrato
    PresetDef { name: "moog solo", set: &[("wave", 0.0), ("unison", 1.0), ("o3_wave", 1.0), ("square", 50.0), ("sq_oct", 0.0), ("ftype", 5.0),
        ("cutoff", 800.0), ("reso", 35.0), ("env", 3000.0), ("fdecay", 450.0), ("attack", 3.0), ("decay", 600.0), ("sustain", 80.0),
        ("release", 150.0), ("mono_on", 1.0), ("glide", 60.0), ("vibrato", 0.0), ("l1_dest", 2.0), ("l1_speed", 20.0), ("l1_depth", 0.0),
        ("mw_dest", 19.0), ("mw_depth", 50.0), ("drive", 4.0), ("d_mix", 18.0), ("d_fb", 35.0), ("reverb", 25.0), ("volume", -2.0)] },
    // a wind controller's lead: soft, breathy, darker the softer it is played; pressing on a held key opens it (aftertouch)
    PresetDef { name: "wind synth", set: &[("wave", 3.0), ("unison", 2.0), ("detune", 4.0), ("o3_wave", 4.0), ("square", 30.0), ("sq_oct", 0.0),
        ("cutoff", 700.0), ("reso", 15.0), ("env", 0.0), ("attack", 40.0), ("sustain", 100.0), ("release", 120.0), ("vel_dest", 10.0),
        ("vel_depth", 40.0), ("at_dest", 10.0), ("at_depth", 50.0), ("mono_on", 1.0), ("glide", 40.0), ("vibrato", 12.0), ("vib_rate", 5.0),
        ("noise", 4.0), ("ch_mix", 15.0), ("d_mix", 12.0), ("reverb", 35.0), ("volume", 0.0)] },
    // every note scoops up into its pitch from a semitone under, as a horn player would: a singing, vocal line
    PresetDef { name: "scoop lead", set: &[("wave", 0.0), ("mono_on", 1.0), ("glide", 30.0), ("p_env", -1.0), ("p_decay", 60.0), ("cutoff", 1100.0),
        ("env", 1500.0), ("fdecay", 300.0), ("reso", 20.0), ("attack", 8.0), ("drive", 8.0), ("presence", -3.0), ("cabinet", 5000.0),
        ("vibrato", 15.0), ("vib_rate", 5.2), ("d_mix", 20.0), ("d_mode", 1.0), ("reverb", 30.0), ("volume", -1.4)] },
    // a guitar synth played like a trumpet: saws with a pulse an octave up, a brassy filter swell, a little scoop
    PresetDef { name: "gtr synth horn", set: &[("wave", 0.0), ("unison", 2.0), ("detune", 8.0), ("width", 50.0), ("o3_wave", 2.0), ("square", 45.0),
        ("sq_oct", 1.0), ("cutoff", 900.0), ("env", 2800.0), ("fdecay", 350.0), ("attack", 25.0), ("sustain", 85.0), ("release", 200.0),
        ("p_env", -0.5), ("p_decay", 50.0), ("ch_mix", 25.0), ("d_mix", 22.0), ("d_mode", 1.0), ("reverb", 40.0), ("volume", -0.6)] },
    // the saw lead through an envelope wah: every note quacks open and closes as it fades
    PresetDef { name: "wah lead", set: &[("wah_mix", 100.0), ("wah_sens", 70.0), ("wah_base", 350.0), ("wah_range", 3.0), ("wah_reso", 60.0),
        ("drive", 10.0), ("d_mix", 15.0), ("volume", -1.0)] },

    // 2026-11-25, the matriarch subgroup (Moog's four-oscillator paraphonic synth): saws stacked in octaves and a fifth (OSC 3,
    // OSC 4) through the 24 dB ladder (low 4), a clean amp, the analog delay's dark, wobbling repeats (BBD)
    PresetDef { name: "four osc lead", set: &[("mono_on", 1.0), ("glide", 60.0), ("detune", 6.0), ("o3_wave", 0.0), ("square", 40.0),
        ("o4_level", 35.0), ("o4_st", 7.0), ("ftype", 5.0), ("cutoff", 900.0), ("reso", 35.0), ("env", 3000.0), ("fdecay", 500.0),
        ("sustain", 80.0), ("vibrato", 12.0), ("drive", 2.0), ("tight", 30.0), ("presence", 0.0), ("cabinet", 12000.0),
        ("d_mix", 25.0), ("d_fb", 40.0), ("bbd_tone", 45.0), ("bbd_wow", 30.0), ("volume", 4.3)] },
    // the ladder near self-oscillation, following the keys: a singing, whistling top
    PresetDef { name: "ladder squeal", set: &[("mono_on", 1.0), ("glide", 30.0), ("unison", 1.0), ("o4_level", 30.0), ("o4_wave", 1.0), ("o4_st", -12.0),
        ("square", 0.0), ("ftype", 5.0), ("cutoff", 700.0), ("reso", 78.0), ("env", 2500.0), ("fdecay", 400.0), ("key", 50.0), ("sustain", 85.0),
        ("vibrato", 10.0), ("drive", 2.0), ("tight", 30.0), ("presence", 0.0), ("cabinet", 12000.0), ("d_mix", 22.0), ("bbd_tone", 50.0),
        ("bbd_wow", 15.0), ("volume", 2.8)] },
    // the two filters spaced (left lower, right higher) and the delay's sides apart: a lead that fills both speakers
    PresetDef { name: "stereo ladder", set: &[("mono_on", 1.0), ("glide", 40.0), ("detune", 8.0), ("width", 60.0), ("o4_level", 25.0), ("o4_st", 12.0),
        ("ftype", 5.0), ("cutoff", 1100.0), ("reso", 40.0), ("env", 2500.0), ("fdecay", 600.0), ("f_space", 1.5), ("sustain", 80.0),
        ("drive", 2.0), ("tight", 30.0), ("presence", 0.0), ("cabinet", 12000.0), ("d_mix", 30.0), ("d_fb", 45.0), ("bbd_tone", 55.0),
        ("bbd_spread", 40.0), ("bbd_wow", 15.0), ("volume", 4.4)] },
    // sync swept by the filter's envelope, an octave of square on top, into the ladder
    PresetDef { name: "ladder sync", set: &[("mono_on", 1.0), ("glide", 25.0), ("unison", 1.0), ("sync", 7.0), ("sync_env", 12.0), ("o4_level", 25.0),
        ("o4_wave", 1.0), ("o4_st", 12.0), ("ftype", 5.0), ("cutoff", 2000.0), ("reso", 25.0), ("env", 3000.0), ("fdecay", 350.0),
        ("drive", 3.0), ("tight", 30.0), ("presence", 0.0), ("cabinet", 12000.0), ("d_mix", 25.0), ("bbd_tone", 50.0), ("bbd_wow", 20.0), ("volume", 2.0)] },

    // 2026-11-25, the voice subgroup: the voice waves (aah, ooh, hum: the glottis through a mouth's formants), choirs of
    // drifting copies with breath, and FORMANT on a saw (a vowel an LFO or the mod wheel moves). The lead's amp colour,
    // square and filter sweep turned off.
    PresetDef { name: "choir aah", set: &[("wave", 18.0), ("square", 0.0), ("drive", 3.0), ("tight", 30.0), ("presence", 0.0), ("cabinet", 16000.0),
        ("reso", 0.0), ("env", 0.0), ("cutoff", 9000.0), ("d_mix", 0.0), ("unison", 5.0), ("detune", 14.0), ("width", 100.0), ("dr_pitch", 60.0),
        ("dr_speed", 25.0), ("dr_phase", 1.0), ("attack", 250.0), ("sustain", 95.0), ("release", 700.0), ("vibrato", 8.0), ("vib_rate", 5.0),
        ("br_level", 10.0), ("br_tone", 5000.0), ("br_focus", 10.0), ("br_key", 0.0), ("br_attack", 150.0), ("ch_mix", 30.0), ("reverb", 55.0),
        ("volume", 7.6)] },
    PresetDef { name: "choir ooh", set: &[("wave", 19.0), ("square", 0.0), ("drive", 3.0), ("tight", 30.0), ("presence", 0.0), ("cabinet", 16000.0),
        ("reso", 0.0), ("env", 0.0), ("cutoff", 9000.0), ("d_mix", 0.0), ("unison", 5.0), ("detune", 14.0), ("width", 100.0), ("dr_pitch", 60.0),
        ("dr_speed", 25.0), ("dr_phase", 1.0), ("attack", 300.0), ("sustain", 95.0), ("release", 800.0), ("vibrato", 8.0), ("vib_rate", 5.0),
        ("br_level", 8.0), ("br_tone", 4000.0), ("br_focus", 10.0), ("br_key", 0.0), ("br_attack", 150.0), ("ch_mix", 30.0), ("reverb", 55.0),
        ("volume", 8.1)] },
    PresetDef { name: "hum choir", set: &[("wave", 20.0), ("square", 0.0), ("drive", 3.0), ("tight", 30.0), ("presence", 0.0), ("cabinet", 16000.0),
        ("reso", 0.0), ("env", 0.0), ("cutoff", 9000.0), ("d_mix", 0.0), ("unison", 4.0), ("detune", 10.0), ("width", 90.0), ("dr_pitch", 50.0),
        ("dr_phase", 1.0), ("attack", 400.0), ("sustain", 95.0), ("release", 900.0), ("vibrato", 6.0), ("vib_rate", 5.0), ("reverb", 50.0),
        ("volume", 6.0)] },
    PresetDef { name: "vocal lead", set: &[("wave", 18.0), ("square", 0.0), ("drive", 3.0), ("tight", 30.0), ("presence", 0.0), ("cabinet", 16000.0),
        ("reso", 0.0), ("env", 0.0), ("cutoff", 9000.0), ("unison", 1.0), ("mono_on", 1.0), ("glide", 70.0), ("dr_pitch", 20.0), ("attack", 40.0),
        ("sustain", 90.0), ("release", 250.0), ("vibrato", 25.0), ("vib_rate", 5.5), ("br_level", 12.0), ("br_tone", 4000.0), ("br_key", 0.0),
        ("d_mix", 20.0), ("bbd_tone", 50.0), ("bbd_wow", 15.0), ("reverb", 35.0), ("volume", 4.2)] },
    // a saw saying "a" then "u" and back (LFO 1 on the vowel, from each note's start)
    PresetDef { name: "talk lead", set: &[("square", 0.0), ("drive", 1.5), ("tight", 30.0), ("presence", 0.0), ("cabinet", 16000.0), ("reso", 0.0),
        ("env", 0.0), ("cutoff", 6000.0), ("mono_on", 1.0), ("glide", 40.0), ("fo_mix", 100.0), ("fo_vowel", 0.0), ("l1_dest", 32.0),
        ("l1_shape", 1.0), ("l1_mode", 1.0), ("l1_speed", 3.0), ("l1_depth", 50.0), ("vibrato", 15.0), ("d_mix", 20.0), ("volume", 6.1)] },
    // the mod wheel (CC 1) walks the vowels a o u e i
    PresetDef { name: "vowel wheel", set: &[("square", 0.0), ("drive", 1.5), ("tight", 30.0), ("presence", 0.0), ("cabinet", 16000.0), ("reso", 0.0),
        ("env", 0.0), ("cutoff", 7000.0), ("unison", 3.0), ("detune", 10.0), ("width", 70.0), ("dr_pitch", 30.0), ("fo_mix", 100.0),
        ("fo_vowel", 0.0), ("mw_dest", 32.0), ("mw_depth", 100.0), ("attack", 30.0), ("sustain", 90.0), ("vibrato", 12.0), ("reverb", 40.0),
        ("volume", 4.7)] },

    // 2026-11-26: the vocal lead with a singer's vibrato (VIBRATO's HUMAN)
    PresetDef { name: "human vocal", set: &[("wave", 18.0), ("square", 0.0), ("drive", 3.0), ("tight", 30.0), ("presence", 0.0), ("cabinet", 16000.0),
        ("reso", 0.0), ("env", 0.0), ("cutoff", 9000.0), ("unison", 1.0), ("mono_on", 1.0), ("glide", 70.0), ("dr_pitch", 20.0), ("attack", 40.0),
        ("sustain", 90.0), ("release", 250.0), ("vibrato", 30.0), ("vib_rate", 5.5), ("vib_human", 80.0), ("br_level", 12.0), ("br_tone", 4000.0),
        ("br_key", 0.0), ("d_mix", 20.0), ("bbd_tone", 50.0), ("bbd_wow", 15.0), ("reverb", 35.0), ("volume", 4.2)] },

    // 2026-12-16, pads to improvise over for a long time (tabs "pad still": nothing moves; "pad slow": one slow breath): soft on top, levelled on a held Dm9 (example pad_check)
    // a dark square with a saw an octave down, spread by the filter: hollow, still
    PresetDef { name: "still square", set: &[("env", 0.0), ("vibrato", 0.0), ("d_mix", 0.0), ("square", 30.0),
        ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("reso", 0.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 1.0), ("o3_wave", 0.0), ("sq_oct", -1.0), ("ftype", 5.0), ("cutoff", 650.0),
        ("key", 50.0), ("f_space", 1.0), ("attack", 600.0), ("sustain", 100.0), ("release", 1500.0), ("reverb", 40.0),
        ("volume", 1.5)] },
    // a closed-mouth hum, nothing else
    PresetDef { name: "still hum", set: &[("env", 0.0), ("vibrato", 0.0), ("d_mix", 0.0), ("square", 45.0), ("unison", 1.0),
        ("detune", 0.0), ("width", 0.0), ("reso", 0.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 20.0), ("o3_wave", 4.0), ("sq_oct", 0.0), ("cutoff", 1500.0), ("f_space", 0.5),
        ("attack", 700.0), ("sustain", 100.0), ("release", 1500.0), ("reverb", 50.0), ("volume", 2.0)] },
    // saws a hair apart under a soft filter that breathes in four bars
    PresetDef { name: "slow analog", set: &[("env", 0.0), ("vibrato", 0.0), ("d_mix", 0.0), ("square", 0.0), ("unison", 2.0),
        ("detune", 3.5), ("width", 100.0), ("reso", 0.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 0.0), ("ftype", 5.0), ("cutoff", 800.0), ("key", 40.0), ("l1_dest", 10.0),
        ("l1_shape", 0.0), ("l1_mode", 0.0), ("l1_speed", 0.0), ("l1_depth", 8.0), ("attack", 800.0), ("sustain", 100.0),
        ("release", 1800.0), ("reverb", 45.0), ("volume", 5.0)] },
    // a far choir of aahs, two singers, one each side, wandering slowly
    PresetDef { name: "slow aah", set: &[("env", 0.0), ("vibrato", 0.0), ("d_mix", 0.0), ("square", 45.0), ("unison", 2.0),
        ("detune", 2.5), ("width", 100.0), ("reso", 0.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 18.0), ("o3_wave", 4.0), ("sq_oct", 0.0), ("dr_pitch", 10.0), ("dr_speed", 0.0),
        ("dr_phase", 1.0), ("ftype", 5.0), ("cutoff", 850.0), ("key", 40.0), ("attack", 900.0), ("sustain", 100.0),
        ("release", 1800.0), ("reverb", 55.0), ("volume", 5.0)] },
];

pub(crate) static LEAD_ARTS: &[Art] = &[
    // slurred: no new attack while a note still sounds, that voice slides over
    Art { name: "legato", legato: true, glide_ms: 60.0, ..PLAIN },
    // starts three semitones under and bends up into the note
    Art { name: "slide in", scoop: -3.0, scoop_ms: 90.0, ..PLAIN },
    // after its release the note falls seven semitones, the release made longer to hear it
    Art { name: "fall", fall: 7.0, release: 2.0, ..PLAIN },
    // a wide vibrato from the very start
    Art { name: "vibrato", vib: 2.0, vib_cents: 20.0, vib_now: true, ..PLAIN },
    // the same wave an octave up as well
    Art { name: "octave", layer: 0.6, layer_st: 12.0, ..PLAIN },
    // the same wave a fifth up as well: a power-chord lead
    Art { name: "fifth", layer: 0.55, layer_st: 7.0, ..PLAIN },
    // a fast trill with the whole tone above
    Art { name: "trill", arp: &[0, 2], arp_ms: 55.0, ..PLAIN },
    // a squeal two octaves up, a brighter filter and more vibrato: a pinch harmonic
    Art { name: "pinch", layer: 0.5, layer_st: 24.0, cutoff: 1.6, fenv: 1.3, vib: 1.5, vib_cents: 15.0, ..PLAIN },
    // a dive bomb: two octaves down over three quarters of a second, held
    Art { name: "dive", dive: 24.0, dive_ms: 750.0, sustain: 1.2, ..PLAIN },
    // a whammy flutter on a held note
    Art { name: "whammy", flutter: 0.6, flutter_hz: 9.0, ..PLAIN },
];

pub(crate) static SYNTH: &[PresetDef] = &[
    // the synth as it was: sines with a modulator an octave up, a little glide, vibrato, delay and room
    PresetDef { name: "fm lead", set: &[] },
    // an inharmonic modulator, no sustain, a long ring: a bell that plays melodies
    PresetDef { name: "fm bell", set: &[
        ("fm", 60.0), ("fm_ratio", 3.5), ("detune", 4.0), ("attack", 0.0), ("decay", 1400.0), ("sustain", 0.0), ("release", 900.0),
        ("cutoff", 2500.0), ("env", 6000.0), ("fdecay", 300.0), ("glide", 0.0), ("vibrato", 0.0), ("reverb", 40.0), ("d_mix", 25.0),
        ("volume", 0.0),
    ] },
    // a modulator at the note's own pitch, a bright start that mellows, chorus: an electric piano
    PresetDef { name: "dx piano", set: &[
        ("fm", 40.0), ("fm_ratio", 1.0), ("attack", 0.0), ("decay", 1800.0), ("sustain", 15.0), ("release", 400.0), ("cutoff", 1800.0),
        ("env", 5000.0), ("fdecay", 250.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 40.0), ("ch_rate", 0.6), ("ch_depth", 50.0),
        ("d_mix", 10.0), ("reverb", 25.0), ("volume", 2.5),
    ] },
    // three sines, heavy FM at 1:1 (saw-like) and a filter that opens late: brass stabs and swells
    PresetDef { name: "fm brass", set: &[
        ("fm", 55.0), ("fm_ratio", 1.0), ("unison", 3.0), ("detune", 8.0), ("width", 60.0), ("attack", 25.0), ("decay", 300.0),
        ("sustain", 75.0), ("release", 150.0), ("cutoff", 900.0), ("env", 3500.0), ("fdecay", 250.0), ("reso", 10.0), ("drive", 3.0),
        ("glide", 0.0), ("vibrato", 12.0), ("volume", 1.0),
    ] },
    // a high inharmonic modulator and a very short note: a metallic, clangy pluck
    PresetDef { name: "metal pluck", set: &[
        ("fm", 75.0), ("fm_ratio", 4.5), ("attack", 0.0), ("decay", 220.0), ("sustain", 0.0), ("release", 120.0), ("cutoff", 1500.0),
        ("env", 7000.0), ("fdecay", 90.0), ("glide", 0.0), ("vibrato", 0.0), ("drive", 4.0), ("d_mix", 20.0), ("d_time", 1.0),
        ("volume", 5.0),
    ] },
    // one sine, hard 1:1 FM, a sine an octave under and some drive: a growling low lead
    PresetDef { name: "fm growl", set: &[
        ("fm", 70.0), ("fm_ratio", 1.0), ("unison", 1.0), ("o3_wave", 4.0), ("square", 50.0), ("sq_oct", -1.0), ("drive", 8.0),
        ("cutoff", 2500.0), ("env", 2000.0), ("fdecay", 200.0), ("glide", 30.0), ("decay", 400.0), ("sustain", 75.0), ("release", 120.0),
        ("vibrato", 10.0), ("d_mix", 10.0), ("reverb", 10.0), ("volume", -5.0),
    ] },
    // four spread sines, light FM a twelfth up, a slow start and a long tail: a glassy pad
    PresetDef { name: "glass pad", set: &[
        ("fm", 25.0), ("fm_ratio", 3.0), ("unison", 4.0), ("detune", 12.0), ("width", 90.0), ("attack", 450.0), ("decay", 1500.0),
        ("sustain", 80.0), ("release", 1500.0), ("cutoff", 5000.0), ("glide", 0.0), ("vibrato", 8.0), ("ch_mix", 40.0), ("d_mix", 30.0),
        ("d_fb", 50.0), ("reverb", 60.0), ("volume", 0.0),
    ] },
    // a square bent by FM at 3:2: a harsh, buzzy digital lead
    PresetDef { name: "digi lead", set: &[
        ("wave", 1.0), ("fm", 40.0), ("fm_ratio", 1.5), ("cutoff", 3500.0), ("env", 2000.0), ("fdecay", 250.0), ("reso", 10.0),
        ("drive", 6.0), ("volume", -5.5),
    ] },
    // --- these use the FM envelope (a bright strike that settles), MONO, TREMOLO ---
    // the DX electric piano: the FM barks at the strike and mellows, a slow tremolo
    PresetDef { name: "dx e piano", set: &[
        ("glide", 0.0), ("fm", 8.0), ("fm_ratio", 1.0), ("fm_env", 55.0), ("fm_decay", 400.0), ("decay", 1800.0), ("sustain", 25.0),
        ("release", 400.0), ("vibrato", 0.0), ("tremolo", 20.0), ("vib_rate", 4.5), ("ch_mix", 35.0), ("d_mix", 10.0), ("volume", 2.6),
    ] },
    // a tubular bell: uneven partials bright at the strike, the hum ringing on
    PresetDef { name: "tubular bell", set: &[
        ("glide", 0.0), ("fm", 12.0), ("fm_ratio", 3.5), ("fm_env", 80.0), ("fm_decay", 900.0), ("attack", 0.0), ("decay", 2500.0),
        ("sustain", 0.0), ("release", 1500.0), ("vibrato", 0.0), ("d_mix", 10.0), ("reverb", 45.0), ("volume", -2.0),
    ] },
    // an FM pluck: all the brightness in the first tenth of a second (arpeggios, chiptune-ish runs)
    PresetDef { name: "fm pluck", set: &[
        ("glide", 0.0), ("fm", 0.0), ("fm_ratio", 2.0), ("fm_env", 90.0), ("fm_decay", 80.0), ("decay", 400.0), ("sustain", 10.0),
        ("release", 120.0), ("vibrato", 0.0), ("d_mix", 25.0), ("volume", 5.8),
    ] },
    // a mono FM lead: legato slides, a growl at each new attack
    PresetDef { name: "mono fm lead", set: &[
        ("mono_on", 1.0), ("glide", 40.0), ("fm", 35.0), ("fm_env", 40.0), ("fm_decay", 150.0), ("vibrato", 25.0), ("volume", -1.0),
    ] },
    // --- 2026-11-25: on the Digitakt-style modulation, filters and FX ---
    // a slow FM pad whose brightness rises with ENV 1 and settles, drifting across the stereo field (LFO 1 on pan)
    PresetDef { name: "fm swell pad", set: &[("glide", 0.0), ("fm", 10.0), ("fm_ratio", 2.0), ("unison", 3.0), ("detune", 10.0), ("width", 80.0),
        ("attack", 700.0), ("decay", 2000.0), ("sustain", 90.0), ("release", 1500.0), ("e1_dest", 9.0), ("e1_attack", 1500.0), ("e1_decay", 2500.0),
        ("e1_sustain", 30.0), ("e1_release", 1500.0), ("e1_depth", 40.0), ("l1_dest", 15.0), ("l1_shape", 1.0), ("l1_mode", 0.0), ("l1_speed", 14.0),
        ("l1_depth", 40.0), ("vibrato", 0.0), ("reverb", 55.0), ("volume", 2.9)] },
    // the FM amount and the cutoff jump to new values every 16th (two random LFOs): a burbling computer
    PresetDef { name: "fm s&h", set: &[("glide", 0.0), ("fm", 20.0), ("fm_ratio", 3.0), ("cutoff", 3000.0), ("reso", 30.0), ("vibrato", 0.0),
        ("l1_dest", 9.0), ("l1_shape", 6.0), ("l1_mode", 0.0), ("l1_speed", 10.0), ("l1_depth", 50.0), ("l2_dest", 10.0), ("l2_shape", 6.0),
        ("l2_mode", 0.0), ("l2_speed", 10.0), ("l2_depth", 30.0), ("volume", 0.7)] },
    // an FM electric piano that barks harder the harder it is played (velocity on the FM amount)
    PresetDef { name: "fm vel keys", set: &[("glide", 0.0), ("fm", 5.0), ("fm_ratio", 1.0), ("fm_env", 20.0), ("fm_decay", 300.0), ("decay", 1800.0),
        ("sustain", 20.0), ("release", 400.0), ("vibrato", 0.0), ("vel_dest", 9.0), ("vel_depth", 60.0), ("ch_mix", 30.0), ("volume", 1.5)] },
    // the minus comb at twice each note (it rings an octave under its cutoff, odd harmonics only): hollow and glassy,
    // struck and fading: a bell
    PresetDef { name: "comb bell", set: &[("glide", 0.0), ("ftype", 9.0), ("cutoff", 524.0), ("key", 100.0), ("reso", 80.0), ("fm", 30.0),
        ("fm_ratio", 3.5), ("attack", 0.0), ("decay", 1200.0), ("sustain", 0.0), ("release", 900.0), ("vibrato", 0.0), ("reverb", 40.0),
        ("volume", 0.0)] },
    // the FM amount swung by LFO 1 in 8ths from each note's start: a wobbling, talking FM bass-lead
    PresetDef { name: "fm wobble", set: &[("glide", 20.0), ("mono_on", 1.0), ("fm", 15.0), ("fm_ratio", 1.0), ("vibrato", 0.0), ("l1_dest", 9.0),
        ("l1_speed", 8.0), ("l1_depth", 55.0), ("d_mix", 15.0), ("volume", 1.5)] },

    // FM's feedback turns its sine saw-like: a brass with a bite that ENV 1 brings in and lets go
    PresetDef { name: "fb brass", set: &[("fm", 30.0), ("fm_ratio", 1.0), ("fm_fb", 35.0), ("attack", 50.0), ("sustain", 85.0), ("e1_dest", 26.0),
        ("e1_attack", 60.0), ("e1_decay", 500.0), ("e1_sustain", 20.0), ("e1_depth", 45.0), ("ch_mix", 15.0), ("reverb", 20.0), ("volume", 2.2)] },
    // three sines in a chain (FM 2 → FM → the note): a bell whose shimmer fades before its ring
    PresetDef { name: "stack bell", set: &[("fm", 30.0), ("fm_ratio", 3.5), ("fm2", 10.0), ("fm2_ratio", 1.5), ("fm2_env", 60.0), ("fm2_decay", 700.0),
        ("attack", 0.0), ("decay", 1800.0), ("sustain", 0.0), ("release", 1200.0), ("d_mix", 15.0), ("reverb", 40.0), ("volume", -1.2)] },
    // FM 2 beside FM, very high and very short: the tine of a Rhodes over a soft e-piano body
    PresetDef { name: "tine piano", set: &[("glide", 0.0), ("fm", 8.0), ("fm_ratio", 1.0), ("fm_env", 30.0), ("fm_decay", 500.0), ("fm2_route", 1.0),
        ("fm2_ratio", 14.0), ("fm2_env", 35.0), ("fm2_decay", 25.0), ("decay", 1800.0), ("sustain", 25.0), ("release", 400.0), ("vibrato", 0.0),
        ("tremolo", 15.0), ("vib_rate", 4.5), ("ch_mix", 30.0), ("volume", 2.2)] },
    // a feedback pad through a slow phaser
    PresetDef { name: "phase pad", set: &[("fm", 18.0), ("fm_ratio", 2.0), ("fm_fb", 25.0), ("unison", 3.0), ("detune", 10.0), ("width", 80.0),
        ("attack", 600.0), ("sustain", 85.0), ("release", 1500.0), ("ph_mix", 70.0), ("ph_rate", 0.15), ("ph_depth", 90.0), ("ph_fb", 50.0),
        ("reverb", 50.0), ("volume", 7.3)] },
    // every note its own FM depth (RND): a line that never strikes twice the same
    PresetDef { name: "fm dice", set: &[("fm", 25.0), ("fm_ratio", 2.0), ("rnd_dest", 9.0), ("rnd_depth", 30.0), ("decay", 400.0), ("sustain", 40.0),
        ("d_mix", 20.0), ("volume", 3.2)] },

    // 2026-11-25, the fusion subgroup: poly brass stabs (detuned saws, the filter swelling open), a string machine (saws in
    // an ensemble chorus, a little phaser), a pulse lead with long portamento and a bite of sync
    PresetDef { name: "ob brass", set: &[("wave", 0.0), ("unison", 3.0), ("detune", 12.0), ("width", 70.0), ("fm", 0.0), ("cutoff", 600.0), ("reso", 15.0),
        ("env", 3200.0), ("fdecay", 500.0), ("attack", 30.0), ("decay", 800.0), ("sustain", 80.0), ("release", 300.0), ("glide", 0.0),
        ("vibrato", 0.0), ("ch_mix", 30.0), ("reverb", 25.0), ("volume", 2.4)] },
    PresetDef { name: "string machine", set: &[("wave", 0.0), ("unison", 5.0), ("detune", 15.0), ("width", 90.0), ("fm", 0.0), ("cutoff", 3500.0),
        ("env", 0.0), ("attack", 220.0), ("sustain", 90.0), ("release", 900.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 80.0),
        ("ch_rate", 3.0), ("ch_depth", 55.0), ("ph_mix", 30.0), ("ph_rate", 0.2), ("reverb", 45.0), ("volume", 3.7)] },
    PresetDef { name: "weather lead", set: &[("wave", 2.0), ("pw", 30.0), ("unison", 1.0), ("fm", 0.0), ("mono_on", 1.0), ("glide", 90.0),
        ("cutoff", 2500.0), ("reso", 20.0), ("env", 1500.0), ("fdecay", 300.0), ("sync", 5.0), ("sync_env", 7.0), ("vibrato", 10.0),
        ("d_mix", 25.0), ("d_fb", 45.0), ("reverb", 30.0), ("volume", -1.8)] },

    // 2026-11-25, the matriarch subgroup: PARA (the voices through one ladder, a new note opening it again for the whole
    // chord), the filters spaced in stereo, the analog delay. The synth sound's FM, glide, vibrato and chorus turned off.
    PresetDef { name: "para pad", set: &[("wave", 0.0), ("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("para", 1.0),
        ("detune", 10.0), ("width", 60.0), ("o4_level", 30.0), ("o4_st", 12.0), ("ftype", 5.0), ("cutoff", 500.0), ("reso", 30.0),
        ("env", 1800.0), ("fdecay", 1500.0), ("f_space", 1.0), ("attack", 400.0), ("sustain", 90.0), ("release", 1500.0),
        ("l1_dest", 10.0), ("l1_shape", 1.0), ("l1_mode", 0.0), ("l1_speed", 14.0), ("l1_depth", 15.0),
        ("d_mix", 30.0), ("d_fb", 45.0), ("bbd_tone", 40.0), ("bbd_spread", 30.0), ("bbd_wow", 25.0), ("reverb", 40.0), ("volume", 3.2)] },
    PresetDef { name: "para brass", set: &[("wave", 0.0), ("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("para", 1.0),
        ("unison", 3.0), ("detune", 10.0), ("width", 50.0), ("ftype", 5.0), ("cutoff", 400.0), ("reso", 15.0), ("env", 3500.0),
        ("fdecay", 600.0), ("attack", 40.0), ("sustain", 85.0), ("release", 300.0), ("d_mix", 15.0), ("bbd_tone", 50.0),
        ("reverb", 25.0), ("volume", 1.2)] },
    PresetDef { name: "para strings", set: &[("wave", 0.0), ("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("para", 1.0), ("unison", 5.0),
        ("detune", 14.0), ("width", 90.0), ("o4_level", 25.0), ("o4_st", 12.0), ("ftype", 5.0), ("cutoff", 2500.0), ("reso", 10.0),
        ("env", 0.0), ("attack", 300.0), ("sustain", 90.0), ("release", 1200.0), ("ch_mix", 60.0), ("ch_rate", 2.5), ("ch_depth", 50.0),
        ("d_mix", 20.0), ("bbd_tone", 45.0), ("bbd_wow", 20.0), ("reverb", 40.0), ("volume", 3.6)] },
    // a square pluck through the one ladder, bouncing left and right in a dark, wide ping-pong
    PresetDef { name: "para pluck", set: &[("wave", 1.0), ("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("para", 1.0),
        ("detune", 5.0), ("ftype", 5.0), ("cutoff", 300.0), ("reso", 40.0), ("env", 4500.0), ("fdecay", 220.0), ("attack", 0.0),
        ("decay", 900.0), ("sustain", 0.0), ("release", 600.0), ("d_mix", 35.0), ("d_fb", 50.0), ("d_mode", 0.0), ("bbd_tone", 50.0),
        ("bbd_spread", 50.0), ("bbd_wow", 10.0), ("reverb", 20.0), ("volume", -1.0)] },
    // a fifth held over a low saw, the filters three octaves apart and slowly breathing, the delay wobbling
    PresetDef { name: "spaced drone", set: &[("wave", 0.0), ("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("o3_wave", 0.0),
        ("square", 40.0), ("sq_oct", -1.0), ("o4_level", 50.0), ("o4_st", 7.0), ("ftype", 5.0), ("cutoff", 600.0), ("reso", 55.0),
        ("env", 0.0), ("f_space", 3.0), ("attack", 800.0), ("sustain", 100.0), ("release", 3000.0),
        ("l1_dest", 10.0), ("l1_shape", 1.0), ("l1_mode", 0.0), ("l1_speed", 13.0), ("l1_depth", 25.0),
        ("d_mix", 35.0), ("d_fb", 60.0), ("bbd_tone", 35.0), ("bbd_wow", 40.0), ("reverb", 50.0), ("volume", 2.9)] },
    // fifths on every key (OSC 4) through one snappy filter: a chord of stabs from single notes
    PresetDef { name: "fifth stab", set: &[("wave", 0.0), ("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("para", 1.0),
        ("o4_level", 60.0), ("o4_st", 7.0), ("ftype", 5.0), ("cutoff", 350.0), ("reso", 30.0), ("env", 5000.0), ("fdecay", 180.0),
        ("attack", 0.0), ("decay", 500.0), ("sustain", 10.0), ("release", 200.0), ("d_mix", 20.0), ("bbd_tone", 50.0), ("volume", 1.8)] },

    // 2026-11-25, the orchestra subgroup: the instrument waves (a source through a body that stays put), sections of copies
    // that DRIFT apart as players do, a vibrato that comes in after the attack, velocity opening the tone, BREATH for the bow's
    // hiss and the flute's air. The synth sound's FM, glide, chorus, delay and amp colour turned off. Best with the master
    // reverb on hall or plate.
    PresetDef { name: "violins", set: &[("wave", 11.0), ("fm", 0.0), ("glide", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 5.0), ("detune", 10.0), ("width", 90.0), ("dr_pitch", 50.0), ("dr_filter", 30.0), ("dr_phase", 1.0),
        ("cutoff", 6000.0), ("attack", 180.0), ("decay", 500.0), ("sustain", 90.0), ("release", 450.0), ("vibrato", 10.0), ("vib_rate", 5.5),
        ("vel_dest", 10.0), ("vel_depth", 25.0), ("br_level", 12.0), ("br_tone", 4000.0), ("br_focus", 10.0), ("br_attack", 60.0),
        ("br_sustain", 40.0), ("reverb", 45.0), ("volume", 5.3)] },
    PresetDef { name: "cellos", set: &[("wave", 12.0), ("fm", 0.0), ("glide", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 4.0), ("detune", 9.0), ("width", 80.0), ("dr_pitch", 45.0), ("dr_filter", 30.0), ("dr_phase", 1.0),
        ("cutoff", 4000.0), ("attack", 200.0), ("decay", 500.0), ("sustain", 90.0), ("release", 500.0), ("vibrato", 10.0), ("vib_rate", 5.0),
        ("vel_dest", 10.0), ("vel_depth", 25.0), ("br_level", 10.0), ("br_tone", 2500.0), ("br_focus", 10.0), ("br_attack", 60.0),
        ("br_sustain", 40.0), ("reverb", 40.0), ("volume", 5.3)] },
    PresetDef { name: "solo violin", set: &[("wave", 11.0), ("fm", 0.0), ("glide", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 1.0), ("dr_pitch", 25.0), ("dr_phase", 1.0), ("cutoff", 7000.0), ("attack", 80.0), ("sustain", 95.0),
        ("release", 300.0), ("vibrato", 22.0), ("vib_rate", 5.8), ("vel_dest", 10.0), ("vel_depth", 30.0), ("br_level", 18.0), ("br_tone", 4500.0),
        ("br_focus", 15.0), ("br_attack", 40.0), ("br_sustain", 45.0), ("reverb", 35.0), ("volume", 2.8)] },
    PresetDef { name: "tremolo strs", set: &[("wave", 11.0), ("fm", 0.0), ("glide", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 5.0), ("detune", 10.0), ("width", 90.0), ("dr_pitch", 50.0), ("dr_phase", 1.0), ("cutoff", 6000.0),
        ("attack", 60.0), ("sustain", 90.0), ("release", 400.0), ("vibrato", 0.0), ("vib_rate", 9.0), ("tremolo", 70.0), ("br_level", 15.0),
        ("br_tone", 4000.0), ("br_focus", 10.0), ("reverb", 45.0), ("volume", 5.7)] },
    PresetDef { name: "pizzicato", set: &[("wave", 11.0), ("fm", 0.0), ("glide", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 3.0), ("detune", 8.0), ("width", 70.0), ("dr_pitch", 30.0), ("dr_phase", 1.0), ("cutoff", 2500.0),
        ("env", 3000.0), ("fdecay", 120.0), ("attack", 0.0), ("decay", 350.0), ("sustain", 0.0), ("release", 250.0), ("vibrato", 0.0),
        ("reverb", 50.0), ("volume", 7.0)] },
    PresetDef { name: "flute", set: &[("wave", 13.0), ("fm", 0.0), ("glide", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 1.0), ("dr_pitch", 15.0), ("cutoff", 8000.0), ("attack", 60.0), ("sustain", 90.0), ("release", 150.0),
        ("vibrato", 15.0), ("vib_rate", 5.0), ("br_level", 35.0), ("br_tone", 2500.0), ("br_focus", 20.0), ("br_key", 100.0), ("br_attack", 30.0),
        ("br_decay", 200.0), ("br_sustain", 35.0), ("vel_dest", 33.0), ("vel_depth", 20.0), ("reverb", 40.0), ("volume", 2.5)] },
    PresetDef { name: "clarinet", set: &[("wave", 14.0), ("fm", 0.0), ("glide", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 1.0), ("dr_pitch", 10.0), ("cutoff", 4000.0), ("attack", 40.0), ("sustain", 95.0), ("release", 120.0),
        ("vibrato", 0.0), ("vel_dest", 10.0), ("vel_depth", 30.0), ("br_level", 10.0), ("br_tone", 2000.0), ("br_focus", 20.0), ("reverb", 35.0),
        ("volume", 3.0)] },
    PresetDef { name: "oboe", set: &[("wave", 15.0), ("fm", 0.0), ("glide", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 1.0), ("dr_pitch", 12.0), ("cutoff", 6000.0), ("attack", 35.0), ("sustain", 95.0), ("release", 120.0),
        ("vibrato", 14.0), ("vib_rate", 5.5), ("vel_dest", 10.0), ("vel_depth", 25.0), ("br_level", 8.0), ("br_tone", 3000.0), ("reverb", 35.0),
        ("volume", 3.8)] },
    PresetDef { name: "french horn", set: &[("wave", 16.0), ("fm", 0.0), ("glide", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 2.0), ("detune", 6.0), ("width", 40.0), ("dr_pitch", 20.0), ("dr_phase", 1.0), ("cutoff", 1800.0),
        ("env", 1500.0), ("fdecay", 400.0), ("attack", 90.0), ("sustain", 90.0), ("release", 250.0), ("vibrato", 6.0), ("vel_dest", 10.0),
        ("vel_depth", 40.0), ("reverb", 45.0), ("volume", 2.4)] },
    PresetDef { name: "trumpet", set: &[("wave", 17.0), ("fm", 0.0), ("glide", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 1.0), ("dr_pitch", 15.0), ("cutoff", 3000.0), ("env", 3000.0), ("fdecay", 250.0), ("attack", 25.0),
        ("sustain", 85.0), ("release", 150.0), ("p_env", -1.0), ("p_decay", 40.0), ("vibrato", 10.0), ("vib_rate", 5.8), ("vel_dest", 10.0),
        ("vel_depth", 45.0), ("br_level", 6.0), ("br_tone", 3000.0), ("reverb", 35.0), ("volume", 3.3)] },
    // trumpets with horns an octave under (OSC 3): a brass section
    PresetDef { name: "brass section", set: &[("wave", 17.0), ("fm", 0.0), ("glide", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 4.0), ("detune", 10.0), ("width", 80.0), ("o3_wave", 16.0), ("square", 40.0), ("sq_oct", -1.0),
        ("dr_pitch", 40.0), ("dr_phase", 1.0), ("cutoff", 2200.0), ("env", 3500.0), ("fdecay", 500.0), ("attack", 50.0), ("sustain", 85.0),
        ("release", 250.0), ("vibrato", 6.0), ("vel_dest", 10.0), ("vel_depth", 40.0), ("reverb", 40.0), ("volume", 1.6)] },
    // the warm subgroup: analog-style pads and brass, every copy and the filter drifting, the BBD's dark wobbling repeats
    PresetDef { name: "warm pad", set: &[("wave", 0.0), ("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 4.0), ("detune", 12.0), ("width", 90.0), ("dr_pitch", 50.0), ("dr_filter", 50.0), ("dr_phase", 1.0),
        ("ftype", 5.0), ("cutoff", 1200.0), ("reso", 10.0), ("env", 600.0), ("fdecay", 1500.0), ("attack", 600.0), ("sustain", 90.0),
        ("release", 2000.0), ("ch_mix", 30.0), ("d_mix", 25.0), ("bbd_tone", 40.0), ("bbd_wow", 30.0), ("reverb", 50.0), ("volume", 5.7)] },
    PresetDef { name: "analog strings", set: &[("wave", 0.0), ("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 5.0), ("detune", 15.0), ("width", 100.0), ("dr_pitch", 40.0), ("dr_phase", 1.0), ("cutoff", 2800.0),
        ("env", 0.0), ("attack", 300.0), ("sustain", 90.0), ("release", 1200.0), ("ch_mix", 70.0), ("ch_rate", 2.5), ("ch_depth", 60.0),
        ("d_mix", 0.0), ("reverb", 45.0), ("volume", 4.1)] },
    PresetDef { name: "dream pad", set: &[("wave", 18.0), ("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 5.0), ("detune", 15.0), ("width", 100.0), ("o4_level", 20.0), ("o4_wave", 4.0), ("o4_st", 12.0),
        ("dr_pitch", 50.0), ("dr_phase", 1.0), ("cutoff", 5000.0), ("attack", 1200.0), ("sustain", 95.0), ("release", 3000.0), ("ch_mix", 0.0),
        ("d_mix", 35.0), ("d_fb", 60.0), ("bbd_tone", 35.0), ("bbd_spread", 40.0), ("bbd_wow", 40.0), ("reverb", 70.0), ("volume", 6.7)] },
    PresetDef { name: "warm brass", set: &[("wave", 0.0), ("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 3.0), ("detune", 8.0), ("width", 60.0), ("dr_pitch", 30.0), ("dr_filter", 40.0), ("dr_phase", 1.0),
        ("ftype", 5.0), ("cutoff", 500.0), ("env", 2500.0), ("fdecay", 600.0), ("attack", 70.0), ("sustain", 85.0), ("release", 300.0),
        ("vel_dest", 10.0), ("vel_depth", 40.0), ("ch_mix", 0.0), ("d_mix", 15.0), ("bbd_tone", 50.0), ("reverb", 35.0), ("volume", 1.4)] },

    // 2026-11-26, VIBRATO's HUMAN: the solo violin, the cellos and the flute with a player's vibrato (each note its own,
    // wandering, swelling in)
    PresetDef { name: "human violin", set: &[("wave", 11.0), ("fm", 0.0), ("glide", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 1.0), ("dr_pitch", 25.0), ("dr_phase", 1.0), ("cutoff", 7000.0), ("attack", 80.0), ("sustain", 95.0),
        ("release", 300.0), ("vibrato", 26.0), ("vib_rate", 5.8), ("vib_human", 70.0), ("vel_dest", 10.0), ("vel_depth", 30.0), ("br_level", 18.0),
        ("br_tone", 4500.0), ("br_focus", 15.0), ("br_attack", 40.0), ("br_sustain", 45.0), ("reverb", 35.0), ("volume", 2.8)] },
    PresetDef { name: "human cellos", set: &[("wave", 12.0), ("fm", 0.0), ("glide", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 4.0), ("detune", 9.0), ("width", 80.0), ("dr_pitch", 45.0), ("dr_filter", 30.0), ("dr_phase", 1.0),
        ("cutoff", 4000.0), ("attack", 200.0), ("decay", 500.0), ("sustain", 90.0), ("release", 500.0), ("vibrato", 14.0), ("vib_rate", 5.0),
        ("vib_human", 60.0), ("vel_dest", 10.0), ("vel_depth", 25.0), ("br_level", 10.0), ("br_tone", 2500.0), ("br_focus", 10.0), ("br_attack", 60.0),
        ("br_sustain", 40.0), ("reverb", 40.0), ("volume", 5.3)] },
    PresetDef { name: "human flute", set: &[("wave", 13.0), ("fm", 0.0), ("glide", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("tight", 30.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("unison", 1.0), ("dr_pitch", 15.0), ("cutoff", 8000.0), ("attack", 60.0), ("sustain", 90.0), ("release", 150.0),
        ("vibrato", 18.0), ("vib_rate", 5.0), ("vib_human", 60.0), ("br_level", 35.0), ("br_tone", 2500.0), ("br_focus", 20.0), ("br_key", 100.0),
        ("br_attack", 30.0), ("br_decay", 200.0), ("br_sustain", 35.0), ("vel_dest", 33.0), ("vel_depth", 20.0), ("reverb", 40.0), ("volume", 2.5)] },

    // 2026-12-16, pads to improvise over for a long time (tabs "pad still": nothing moves; "pad slow": one slow breath): soft on top, levelled on a held Dm9 (example pad_check)
    // one saw and one an octave down behind a four-pole low pass, a little further open on the right: wide, and nothing moves
    PresetDef { name: "still warm", set: &[("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0),
        ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 0.0), ("o3_wave", 0.0), ("square", 40.0), ("sq_oct", -1.0), ("ftype", 5.0),
        ("cutoff", 700.0), ("key", 50.0), ("f_space", 1.0), ("attack", 700.0), ("sustain", 100.0), ("release", 1600.0),
        ("reverb", 40.0), ("volume", 4.5)] },
    // three sines, the note, its octave and the twelfth: clear, no beating
    PresetDef { name: "still glass", set: &[("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0),
        ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 4.0), ("o3_wave", 4.0), ("square", 30.0), ("sq_oct", 1.0), ("o4_level", 15.0),
        ("o4_wave", 4.0), ("o4_st", 19.0), ("attack", 900.0), ("sustain", 100.0), ("release", 2000.0), ("reverb", 55.0),
        ("volume", 1.5)] },
    // a cello's body without a bow's unrest
    PresetDef { name: "still cello", set: &[("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0),
        ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 12.0), ("o3_wave", 4.0), ("square", 30.0), ("sq_oct", -1.0), ("ftype", 5.0),
        ("cutoff", 800.0), ("key", 40.0), ("f_space", 0.5), ("attack", 600.0), ("sustain", 100.0), ("release", 1400.0),
        ("reverb", 45.0), ("volume", 5.5)] },
    // a choir's ooh over a hum an octave down, held dead still
    PresetDef { name: "still ooh", set: &[("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0),
        ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 19.0), ("o3_wave", 4.0), ("square", 60.0), ("sq_oct", 0.0), ("ftype", 5.0),
        ("cutoff", 900.0), ("key", 40.0), ("f_space", 0.5), ("attack", 700.0), ("sustain", 100.0), ("release", 1600.0),
        ("reverb", 50.0), ("volume", 1.5)] },
    // a sine barely bent by FM: an electric piano that never fades
    PresetDef { name: "still tine", set: &[("fm", 8.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0),
        ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 4.0), ("fm_ratio", 1.0), ("o3_wave", 4.0), ("square", 25.0), ("sq_oct", -1.0),
        ("cutoff", 3000.0), ("attack", 400.0), ("sustain", 100.0), ("release", 1500.0), ("reverb", 40.0), ("volume", 2.0)] },
    // two saws a hair apart, one each side, the low pass opening and closing once in four bars
    PresetDef { name: "slow warm", set: &[("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0),
        ("unison", 2.0), ("detune", 3.0), ("width", 100.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 0.0), ("o3_wave", 3.0), ("square", 35.0), ("sq_oct", -1.0), ("ftype", 5.0),
        ("cutoff", 750.0), ("key", 40.0), ("l1_dest", 10.0), ("l1_shape", 0.0), ("l1_mode", 0.0), ("l1_speed", 0.0),
        ("l1_depth", 7.0), ("attack", 800.0), ("sustain", 100.0), ("release", 1800.0), ("reverb", 45.0), ("volume", 3.5)] },
    // triangles with a quiet octave above that comes and goes with the filter, every four bars
    PresetDef { name: "slow tide", set: &[("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0),
        ("unison", 2.0), ("detune", 2.5), ("width", 100.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 3.0), ("o4_level", 30.0), ("o4_wave", 0.0), ("o4_st", 12.0), ("ftype", 5.0),
        ("cutoff", 900.0), ("key", 40.0), ("l1_dest", 10.0), ("l1_shape", 0.0), ("l1_mode", 0.0), ("l1_speed", 0.0),
        ("l1_depth", 12.0), ("attack", 1000.0), ("sustain", 100.0), ("release", 2000.0), ("reverb", 50.0), ("volume", 3.5)] },
    // violins far back: two players, one each side, wandering slowly, the top taken off
    PresetDef { name: "slow ensemble", set: &[("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0),
        ("unison", 2.0), ("detune", 1.5), ("width", 100.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 11.0), ("o3_wave", 3.0), ("square", 30.0), ("sq_oct", 0.0), ("dr_pitch", 10.0),
        ("dr_speed", 0.0), ("dr_phase", 1.0), ("ftype", 5.0), ("cutoff", 800.0), ("key", 30.0), ("attack", 900.0),
        ("sustain", 100.0), ("release", 1600.0), ("reverb", 50.0), ("volume", 6.0)] },
    // a sine whose FM opens and closes over four bars
    PresetDef { name: "slow bloom", set: &[("fm", 9.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0),
        ("unison", 2.0), ("detune", 2.0), ("width", 100.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 4.0), ("fm_ratio", 2.0), ("cutoff", 4000.0), ("l1_dest", 9.0), ("l1_shape", 0.0),
        ("l1_mode", 0.0), ("l1_speed", 0.0), ("l1_depth", 5.0), ("attack", 800.0), ("sustain", 100.0), ("release", 1800.0),
        ("reverb", 50.0), ("volume", 2.0)] },
    // voices going from oh towards ah and back, once in four bars
    PresetDef { name: "slow vowels", set: &[("fm", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0),
        ("unison", 2.0), ("detune", 1.5), ("width", 100.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 19.0), ("o3_wave", 4.0), ("square", 50.0), ("sq_oct", 0.0), ("fo_mix", 25.0),
        ("fo_vowel", 1.0), ("fo_reso", 0.0), ("ftype", 5.0), ("cutoff", 1000.0), ("key", 40.0), ("l1_dest", 32.0),
        ("l1_shape", 0.0), ("l1_mode", 0.0), ("l1_speed", 0.0), ("l1_depth", -18.0), ("attack", 900.0), ("sustain", 100.0),
        ("release", 1800.0), ("reverb", 55.0), ("volume", 4.5)] },
];

pub(crate) static SYNTH_ARTS: &[Art] = &[
    // short: a quick decay to a low level and a short release
    Art { name: "staccato", decay: 0.35, sustain: 0.5, release: 0.25, ..PLAIN },
    // a hard, bright, short hit: more FM and filter envelope, little sustain
    Art { name: "stab", vel: 1.25, attack: 0.2, decay: 0.5, sustain: 0.35, fm: 1.8, fenv: 1.5, ..PLAIN },
    // a slow start that opens from dark to bright
    Art { name: "swell", attack: 40.0, cutoff: 0.4, sweep: 2.0, sweep_ms: 400.0, ..PLAIN },
    // more FM and an opener filter
    Art { name: "bright", fm: 1.6, cutoff: 1.8, fenv: 1.3, ..PLAIN },
    // the same wave an octave up as well
    Art { name: "octave", layer: 0.6, layer_st: 12.0, ..PLAIN },
    // slurred: no new attack while a note still sounds, that voice slides over
    Art { name: "legato", legato: true, glide_ms: 50.0, ..PLAIN },
    // a wide vibrato from the very start
    Art { name: "vibrato", vib: 2.0, vib_cents: 20.0, vib_now: true, ..PLAIN },
];

/// The PRESET list's subgroups (the popup's tabs): each preset in one, the subgroups in the order of their first preset.
pub(crate) static LEAD_GROUPS: super::Groups = &[
    ("classic", &["saw lead", "supersaw", "square lead", "glide lead", "octave sub", "soaring delay", "drift lead", "pressure lead", "sub lead", "wheel lead"]),
    ("sync", &["sync lead", "lofi sync"]),
    ("shred", &["solo guitar", "shred pulse", "mono shredder", "shred vib", "gated double"]),
    ("motion", &["trance gate", "wobble lead", "filter swell", "s&h lead", "zap lead", "vowel lead", "jet lead"]),
    ("texture", &["comb lead", "legacy growl", "fold lead", "cz lead"]),
    ("fusion", &["fusion legato", "moog solo", "wind synth", "scoop lead", "gtr synth horn", "wah lead"]),
    ("matriarch", &["four osc lead", "ladder squeal", "stereo ladder", "ladder sync"]),
    ("voice", &["choir aah", "choir ooh", "hum choir", "vocal lead", "talk lead", "vowel wheel", "human vocal"]),
    ("pad still", &["still square", "still hum"]),
    ("pad slow", &["slow analog", "slow aah"]),
];
pub(crate) static SYNTH_GROUPS: super::Groups = &[
    ("lead", &["fm lead", "fm brass", "fm growl", "digi lead", "mono fm lead", "fb brass"]),
    ("bell", &["fm bell", "tubular bell", "comb bell", "stack bell"]),
    ("keys", &["dx piano", "dx e piano", "fm vel keys", "tine piano"]),
    ("pluck", &["metal pluck", "fm pluck"]),
    ("pad", &["glass pad", "fm swell pad", "phase pad"]),
    ("motion", &["fm s&h", "fm wobble", "fm dice"]),
    ("fusion", &["ob brass", "string machine", "weather lead"]),
    ("matriarch", &["para pad", "para brass", "para strings", "para pluck", "spaced drone", "fifth stab"]),
    ("orchestra", &["violins", "cellos", "solo violin", "tremolo strs", "pizzicato", "flute", "clarinet", "oboe", "french horn", "trumpet", "brass section", "human violin", "human cellos", "human flute"]),
    ("warm", &["warm pad", "analog strings", "dream pad", "warm brass"]),
    ("pad still", &["still warm", "still glass", "still cello", "still ooh", "still tine"]),
    ("pad slow", &["slow warm", "slow tide", "slow ensemble", "slow bloom", "slow vowels"]),
];
