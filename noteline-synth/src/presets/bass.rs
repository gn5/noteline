//! Presets and articulations: bass, fretless (see `presets/mod.rs`).

use super::{Art, PresetDef, PLAIN};

pub(crate) static BASS: &[PresetDef] = &[
    // the bass as it was: two saws and a square an octave down, a short filter pluck, a little grit
    PresetDef { name: "grit saw", set: &[] },
    // a picked bass: a bright, quick filter snap on every note, compressed even, more top for the attack
    PresetDef { name: "pick bass", set: &[
        ("square", 30.0), ("cutoff", 650.0), ("reso", 15.0), ("env", 4500.0), ("fdecay", 60.0),
        ("decay", 250.0), ("sustain", 60.0), ("release", 40.0), ("drive", 4.0), ("tight", 40.0),
        ("presence", 6.0), ("cabinet", 5500.0), ("comp", 45.0), ("volume", -1.0),
    ] },
    // a finger bass: round and soft, a sine under the saw, little filter movement, dark cabinet
    PresetDef { name: "finger bass", set: &[
        ("o3_wave", 4.0), ("square", 60.0), ("sq_oct", 0.0), ("cutoff", 320.0), ("reso", 8.0), ("env", 900.0), ("fdecay", 180.0),
        ("attack", 5.0), ("decay", 500.0), ("sustain", 60.0), ("release", 80.0), ("drive", 2.0), ("presence", 0.0),
        ("cabinet", 2500.0), ("comp", 30.0), ("volume", 0.0),
    ] },
    // a distorted metal bass: driven hard into the amp with the low end kept tight and the mids up, so it growls
    // through the guitars instead of hiding under them
    PresetDef { name: "metal growl", set: &[
        ("unison", 3.0), ("detune", 6.0), ("square", 40.0), ("sq_oct", 0.0), ("cutoff", 900.0), ("reso", 18.0), ("env", 2500.0), ("fdecay", 150.0),
        ("decay", 400.0), ("sustain", 80.0), ("release", 50.0), ("drive", 30.0), ("tight", 60.0), ("mids", 5.0),
        ("presence", 5.0), ("cabinet", 4200.0), ("comp", 40.0), ("volume", -9.5),
    ] },
    // a reese: three saws detuned wide so they beat slowly, a sine in the middle to keep the root, the filter breathing
    PresetDef { name: "reese", set: &[
        ("unison", 3.0), ("detune", 20.0), ("width", 35.0), ("o3_wave", 4.0), ("square", 45.0), ("sq_oct", 0.0),
        ("cutoff", 700.0), ("reso", 15.0), ("env", 700.0), ("fdecay", 300.0), ("vib_rate", 0.5), ("lfo_cut", 12.0),
        ("decay", 600.0), ("sustain", 90.0), ("release", 120.0), ("drive", 6.0), ("comp", 30.0), ("volume", -5.5),
    ] },
    // an FM growl: a sine bending the saws' phase, a resonant filter envelope on top: a snarling, vocal bite
    PresetDef { name: "fm growl", set: &[
        ("fm", 45.0), ("fm_ratio", 1.0), ("square", 35.0), ("cutoff", 450.0), ("reso", 35.0), ("env", 3500.0), ("fdecay", 180.0),
        ("decay", 350.0), ("sustain", 75.0), ("release", 60.0), ("drive", 10.0), ("tight", 45.0), ("mids", 3.0),
        ("comp", 35.0), ("volume", -7.0),
    ] },
    // a sub bass: one sine for the weight and a quiet triangle an octave up so it still reads on small speakers
    PresetDef { name: "sub", set: &[
        ("wave", 4.0), ("unison", 1.0), ("detune", 0.0), ("o3_wave", 3.0), ("square", 25.0), ("sq_oct", 1.0),
        ("cutoff", 3000.0), ("reso", 0.0), ("env", 0.0), ("attack", 3.0), ("decay", 400.0), ("sustain", 90.0), ("release", 60.0),
        ("drive", 2.0), ("tight", 25.0), ("mids", 0.0), ("presence", 0.0), ("cabinet", 3000.0), ("volume", 3.0),
    ] },
    // an NES triangle bass: one bare triangle, no filter, no amp colour, on and off like a sound chip
    PresetDef { name: "nes triangle", set: &[
        ("wave", 3.0), ("unison", 1.0), ("detune", 0.0), ("square", 0.0), ("cutoff", 12000.0), ("reso", 0.0), ("env", 0.0),
        ("attack", 0.0), ("decay", 200.0), ("sustain", 100.0), ("release", 15.0), ("drive", 1.0), ("tight", 20.0),
        ("mids", 0.0), ("presence", 0.0), ("cabinet", 16000.0), ("volume", 10.0),
    ] },
    // a square punch: two squares with a quick pitch blip and a short filter snap: a hard, boxy hit for 16th riffs
    PresetDef { name: "square punch", set: &[
        ("wave", 1.0), ("detune", 4.0), ("square", 40.0), ("p_env", 5.0), ("p_decay", 12.0),
        ("cutoff", 550.0), ("reso", 12.0), ("env", 3000.0), ("fdecay", 60.0), ("decay", 220.0), ("sustain", 65.0), ("release", 40.0),
        ("drive", 6.0), ("tight", 40.0), ("comp", 35.0), ("volume", -5.0),
    ] },
    // an acid bass: one saw through a very resonant filter with a strong envelope, notes that touch glide
    PresetDef { name: "acid", set: &[
        ("unison", 1.0), ("detune", 0.0), ("square", 0.0), ("glide", 45.0), ("cutoff", 250.0), ("reso", 80.0), ("env", 3500.0),
        ("fdecay", 200.0), ("decay", 400.0), ("sustain", 80.0), ("release", 50.0), ("drive", 6.0), ("tight", 30.0),
        ("mids", 0.0), ("cabinet", 5000.0), ("volume", 0.0),
    ] },
    // --- these use the tempo-synced LFO, MONO, the FM envelope, CRUSH ---
    // the filter opening and closing in 8ths of the tempo, one voice: the wobble bass
    PresetDef { name: "wobble bass", set: &[
        ("mono_on", 1.0), ("unison", 2.0), ("detune", 6.0), ("cutoff", 300.0), ("reso", 50.0), ("env", 600.0), ("lfo_sync", 4.0),
        ("lfo_cut", 70.0), ("drive", 10.0), ("volume", -2.7),
    ] },
    // a DX slap: a sine whose FM snaps at the strike, then round
    PresetDef { name: "fm slap", set: &[
        ("wave", 4.0), ("unison", 1.0), ("detune", 0.0), ("square", 0.0), ("fm", 12.0), ("fm_ratio", 1.0), ("fm_env", 80.0),
        ("fm_decay", 90.0), ("cutoff", 3000.0), ("env", 2000.0), ("decay", 350.0), ("sustain", 40.0), ("drive", 3.0), ("volume", 2.0),
    ] },
    // one saw sliding from note to note under a resonant filter (overlap two notes: it slides)
    PresetDef { name: "mono slide", set: &[
        ("mono_on", 1.0), ("glide", 70.0), ("unison", 1.0), ("detune", 0.0), ("square", 30.0), ("cutoff", 350.0), ("reso", 60.0),
        ("env", 3000.0), ("fdecay", 180.0), ("drive", 6.0), ("volume", 0.0),
    ] },
    // grit saw, crushed: a bass from an old console
    PresetDef { name: "crushed bass", set: &[
        ("crush", 50.0), ("square", 40.0), ("cabinet", 8000.0), ("volume", 0.0),
    ] },
    // --- 2026-11-24: GATE, the plucked string wave ---
    // doom: a fuzzed bass, dark cabinet, a sub square, gated so the silences are silent
    PresetDef { name: "doom fuzz", set: &[("drive", 40.0), ("cabinet", 2500.0), ("mids", 4.0), ("square", 60.0), ("gate", 20.0), ("cutoff", 600.0), ("volume", -4.4)] },
    // a plucked string bass: a round pick attack, clean
    PresetDef { name: "string bass", set: &[("wave", 10.0), ("pw", 25.0), ("drive", 3.0), ("cutoff", 1500.0), ("square", 0.0), ("volume", 5.7)] },
    // --- 2026-11-25: on the Digitakt-style modulation, filters and FX ---
    // the acid line: one voice, a squelching legacy low pass, slides; ENV RESET off so a slid note doesn't snap the filter open again
    PresetDef { name: "acid 303", set: &[("unison", 1.0), ("square", 0.0), ("ftype", 6.0), ("cutoff", 300.0), ("reso", 85.0), ("env", 2500.0),
        ("fdecay", 180.0), ("mono_on", 1.0), ("glide", 60.0), ("f_reset", 0.0), ("od", 30.0), ("od_pre", 1.0), ("volume", 0.0)] },
    // the cutoff jumps to a new value every 16th (sample and hold): a busy, bubbling synth bass
    PresetDef { name: "s&h bass", set: &[("cutoff", 500.0), ("reso", 50.0), ("l1_dest", 10.0), ("l1_shape", 6.0), ("l1_mode", 0.0),
        ("l1_speed", 10.0), ("l1_depth", 40.0), ("volume", 0.0)] },
    // the reese: two saws whose detune swells and shrinks slowly (a free LFO), the phasing never the same twice
    PresetDef { name: "reese drift", set: &[("detune", 12.0), ("square", 20.0), ("cutoff", 600.0), ("env", 600.0), ("l1_dest", 4.0), ("l1_mode", 0.0),
        ("l1_speed", 14.0), ("l1_depth", 60.0), ("volume", 0.0)] },
    // the harder it is hit, the more it growls: velocity on the legacy filter's cutoff, overdrive before it
    PresetDef { name: "vel growl", set: &[("ftype", 6.0), ("cutoff", 250.0), ("reso", 45.0), ("vel_dest", 10.0), ("vel_depth", 45.0), ("od", 40.0),
        ("od_pre", 1.0), ("volume", 1.3)] },
    // a comb filter tuned to each note on a short pluck: a round, woody, almost acoustic bass
    PresetDef { name: "comb pluck", set: &[("ftype", 8.0), ("cutoff", 262.0), ("key", 100.0), ("reso", 80.0), ("env", 0.0), ("square", 30.0),
        ("decay", 500.0), ("sustain", 0.0), ("release", 150.0), ("volume", 1.1)] },

    // 2026-11-25: a sub oscillator, the folder, FM feedback, the phaser
    PresetDef { name: "sub reese", set: &[
        ("unison", 3.0), ("detune", 20.0), ("width", 35.0), ("o3_wave", 4.0), ("square", 20.0), ("sq_oct", 0.0),
        ("cutoff", 700.0), ("reso", 15.0), ("env", 700.0), ("fdecay", 300.0), ("vib_rate", 0.5), ("lfo_cut", 12.0),
        ("decay", 600.0), ("sustain", 90.0), ("release", 120.0), ("drive", 6.0), ("comp", 30.0), ("sub", 60.0), ("sub_wave", 1.0), ("volume", -5.2)] },
    PresetDef { name: "west bass", set: &[("wave", 3.0), ("unison", 1.0), ("square", 0.0), ("cutoff", 4000.0), ("env", 0.0), ("fold", 20.0),
        ("e1_dest", 27.0), ("e1_decay", 200.0), ("e1_sustain", 10.0), ("e1_depth", 60.0), ("sustain", 80.0), ("volume", -3.3)] },
    // a sine with FM feeding back on itself, the feedback falling with ENV 1: a DX bass's bark
    PresetDef { name: "dx bass", set: &[("wave", 4.0), ("unison", 1.0), ("square", 0.0), ("cutoff", 5000.0), ("env", 0.0), ("fm", 35.0),
        ("fm_ratio", 1.0), ("fm_fb", 20.0), ("e1_dest", 26.0), ("e1_decay", 160.0), ("e1_depth", 60.0), ("decay", 500.0), ("sustain", 60.0),
        ("release", 60.0), ("volume", 1.5)] },
    PresetDef { name: "phase bass", set: &[("ph_mix", 70.0), ("ph_rate", 0.3), ("ph_depth", 70.0), ("ph_fb", 40.0), ("volume", 1.9)] },

    // 2026-11-25, the fusion set's bass (with fusion legato on guitar and lead): a round fingered tone, sine body under it, the
    // top rolled off so it never fights the lead's mids, compressed even, a little room
    PresetDef { name: "fusion bass", set: &[("o3_wave", 4.0), ("square", 60.0), ("sq_oct", 0.0), ("cutoff", 420.0), ("reso", 5.0),
        ("env", 500.0), ("fdecay", 220.0), ("attack", 8.0), ("decay", 900.0), ("sustain", 75.0), ("release", 150.0), ("drive", 1.5),
        ("mids", 2.0), ("presence", -3.0), ("cabinet", 2200.0), ("comp", 50.0), ("ch_mix", 10.0), ("reverb", 8.0), ("volume", 0.0)] },

    // 2026-11-25, the fusion subgroup: a bright, compressed solo bass with chorus; a scooped slap tone (with the slap and pop
    // articulations); finger bass through an envelope filter (low pass opening as it plays); a synth bass with a resonant
    // ladder filter and a short glide
    PresetDef { name: "solo bass", set: &[("o3_wave", 4.0), ("square", 50.0), ("sq_oct", 0.0), ("cutoff", 1100.0), ("reso", 10.0), ("env", 1500.0),
        ("fdecay", 250.0), ("attack", 4.0), ("decay", 1000.0), ("sustain", 75.0), ("release", 120.0), ("mids", 4.0), ("presence", 2.0),
        ("cabinet", 4000.0), ("comp", 60.0), ("ch_mix", 22.0), ("d_mix", 12.0), ("reverb", 15.0), ("volume", 0.0)] },
    PresetDef { name: "slap fusion", set: &[("cutoff", 1600.0), ("env", 3500.0), ("fdecay", 70.0), ("attack", 1.0), ("decay", 400.0), ("sustain", 55.0),
        ("mids", -4.0), ("presence", 5.0), ("cabinet", 6000.0), ("comp", 65.0), ("drive", 2.0), ("volume", 4.0)] },
    PresetDef { name: "mutron bass", set: &[("o3_wave", 4.0), ("square", 60.0), ("sq_oct", 0.0), ("cutoff", 900.0), ("env", 0.0), ("attack", 5.0),
        ("decay", 500.0), ("sustain", 60.0), ("wah_mix", 100.0), ("wah_sens", 80.0), ("wah_base", 180.0), ("wah_range", 3.0), ("wah_reso", 70.0),
        ("wah_mode", 1.0), ("comp", 40.0), ("volume", -6.6)] },
    PresetDef { name: "odyssey bass", set: &[("wave", 0.0), ("unison", 1.0), ("square", 0.0), ("ftype", 5.0), ("cutoff", 250.0), ("reso", 60.0),
        ("env", 2200.0), ("fdecay", 180.0), ("attack", 1.0), ("decay", 250.0), ("sustain", 50.0), ("release", 60.0), ("mono_on", 1.0),
        ("glide", 20.0), ("drive", 4.0), ("volume", 2.9)] },

    // 2026-11-25, the matriarch subgroup: the oscillators stacked in octaves through the 24 dB ladder, a clean amp
    PresetDef { name: "ladder bass", set: &[("detune", 4.0), ("o3_wave", 0.0), ("square", 45.0), ("o4_level", 35.0), ("o4_wave", 1.0), ("o4_st", -12.0),
        ("ftype", 5.0), ("cutoff", 220.0), ("reso", 35.0), ("env", 2000.0), ("fdecay", 250.0), ("decay", 500.0), ("sustain", 60.0),
        ("release", 80.0), ("drive", 2.0), ("tight", 25.0), ("mids", 0.0), ("presence", 0.0), ("cabinet", 8000.0), ("volume", 4.2)] },
    PresetDef { name: "deep ladder", set: &[("unison", 1.0), ("o3_wave", 3.0), ("square", 40.0), ("o4_level", 50.0), ("o4_wave", 4.0), ("o4_st", -12.0),
        ("ftype", 5.0), ("cutoff", 160.0), ("reso", 20.0), ("env", 800.0), ("fdecay", 300.0), ("decay", 800.0), ("sustain", 80.0),
        ("release", 100.0), ("drive", 1.5), ("tight", 20.0), ("mids", 0.0), ("presence", 0.0), ("cabinet", 8000.0), ("volume", 6.6)] },
    PresetDef { name: "ladder pluck", set: &[("detune", 3.0), ("o3_wave", 0.0), ("square", 40.0), ("ftype", 5.0), ("cutoff", 180.0), ("reso", 50.0),
        ("env", 3500.0), ("fdecay", 90.0), ("decay", 250.0), ("sustain", 20.0), ("release", 60.0), ("drive", 2.0), ("tight", 25.0),
        ("mids", 0.0), ("presence", 0.0), ("cabinet", 9000.0), ("volume", 7.7)] },
    // a dub bass: the filters spaced and the analog delay's dark repeats under it
    PresetDef { name: "bbd dub bass", set: &[("unison", 1.0), ("o3_wave", 4.0), ("square", 50.0), ("ftype", 5.0), ("cutoff", 300.0), ("reso", 30.0),
        ("env", 1200.0), ("fdecay", 300.0), ("f_space", 1.0), ("decay", 600.0), ("sustain", 60.0), ("release", 120.0), ("drive", 1.5),
        ("tight", 25.0), ("mids", 0.0), ("presence", 0.0), ("cabinet", 7000.0), ("d_mix", 25.0), ("d_fb", 50.0), ("d_time", 2.0),
        ("bbd_tone", 35.0), ("bbd_wow", 20.0), ("volume", 6.8)] },
    // the ladder driven (legacy lp) and a touch of sync: a growling mono bass
    PresetDef { name: "growl ladder", set: &[("mono_on", 1.0), ("glide", 25.0), ("detune", 5.0), ("sync", 5.0), ("ftype", 6.0), ("cutoff", 250.0),
        ("reso", 60.0), ("env", 2500.0), ("fdecay", 200.0), ("decay", 400.0), ("sustain", 55.0), ("release", 70.0), ("drive", 3.0),
        ("tight", 30.0), ("mids", 0.0), ("presence", 1.0), ("cabinet", 7000.0), ("volume", 4.2)] },

    // 2026-12-16, pads to improvise over for a long time (tabs "pad still": nothing moves; "pad slow": one slow breath): soft on top, levelled on a held Dm9 (example pad_check)
    // a bass's saw held as a pad, its octave above for the chord to read
    PresetDef { name: "still low", set: &[("env", 0.0), ("mids", 0.0), ("square", 0.0), ("unison", 1.0), ("detune", 0.0),
        ("reso", 0.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0), ("cabinet", 16000.0), ("wave", 0.0),
        ("o4_level", 40.0), ("o4_wave", 3.0), ("o4_st", 12.0), ("ftype", 5.0), ("cutoff", 450.0), ("key", 70.0),
        ("attack", 500.0), ("sustain", 100.0), ("release", 1200.0), ("reverb", 30.0), ("volume", 6.0)] },
    // two of them, one each side, breathing in four bars
    PresetDef { name: "slow low", set: &[("env", 0.0), ("mids", 0.0), ("square", 0.0), ("unison", 2.0), ("detune", 2.5),
        ("reso", 0.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0), ("cabinet", 16000.0), ("wave", 0.0),
        ("width", 100.0), ("ftype", 5.0), ("cutoff", 480.0), ("key", 70.0), ("l1_dest", 10.0), ("l1_shape", 0.0),
        ("l1_mode", 0.0), ("l1_speed", 0.0), ("l1_depth", 8.0), ("attack", 700.0), ("sustain", 100.0), ("release", 1500.0),
        ("reverb", 35.0), ("volume", 6.5)] },
];

pub(crate) static BASS_ARTS: &[Art] = &[
    // a ghost note: soft, short and dull, felt more than heard
    Art { name: "ghost", vel: 0.35, decay: 0.35, sustain: 0.3, release: 0.5, cutoff: 0.45, fenv: 0.35, ..PLAIN },
    // an accent: harder, the filter opening further, a little pick on it
    Art { name: "accent", vel: 1.2, cutoff: 1.2, fenv: 1.4, click: 0.12, click_ms: 3.0, click_hz: 1500.0, ..PLAIN },
    // a thumb slap: a thud of a click, bright, short
    Art { name: "slap", vel: 1.25, cutoff: 2.0, fenv: 2.0, decay: 0.5, sustain: 0.45, click: 0.45, click_ms: 4.0, click_hz: 900.0, ..PLAIN },
    // a popped string: a higher, sharper click and an even brighter snap
    Art { name: "pop", vel: 1.25, cutoff: 2.6, fenv: 2.4, decay: 0.6, sustain: 0.5, click: 0.4, click_ms: 2.5, click_hz: 3200.0, ..PLAIN },
    // a slide in: starts four semitones below and slides up to the note
    Art { name: "slide in", scoop: -4.0, scoop_ms: 90.0, ..PLAIN },
    // a harmonic: an octave up, dark and round, ringing on long
    Art { name: "harmonic", vel: 0.75, pitch: 12.0, cutoff: 0.45, fenv: 0.3, decay: 3.0, sustain: 1.3, release: 4.0, ..PLAIN },
    // an octave: the same wave an octave up on top (a doubled riff)
    Art { name: "octave", layer: 0.7, layer_st: 12.0, ..PLAIN },
    // a fall: after the note is let go it drops an octave as it dies away
    Art { name: "fall", fall: 12.0, release: 4.0, ..PLAIN },
];

pub(crate) static FRETLESS: &[PresetDef] = &[
    // the fretless as it was: a resonant filter that "mwahs", a sine an octave down, a slow vibrato
    PresetDef { name: "fretless", set: &[] },
    // a Jaco mwah: more resonance, a slower filter envelope, nasal mids from the bridge pickup, compressed
    PresetDef { name: "jaco mwah", set: &[
        ("cutoff", 350.0), ("reso", 58.0), ("env", 1900.0), ("fdecay", 480.0), ("mids", 6.0), ("presence", 2.0),
        ("vibrato", 14.0), ("comp", 55.0), ("ch_mix", 0.0), ("volume", -2.5),
    ] },
    // an upright-ish bass: a triangle and a sine, a woody pluck that dies away, a little room
    PresetDef { name: "warm upright", set: &[
        ("wave", 3.0), ("o3_wave", 4.0), ("square", 40.0), ("sq_oct", 0.0), ("cutoff", 450.0), ("reso", 15.0), ("env", 900.0), ("fdecay", 120.0),
        ("attack", 4.0), ("decay", 700.0), ("sustain", 25.0), ("release", 200.0), ("vibrato", 6.0), ("mids", 2.0),
        ("cabinet", 2200.0), ("ch_mix", 0.0), ("reverb", 15.0), ("volume", 1.0),
    ] },
    // a chorused fretless: deep, slow chorus and a touch of room, the 80s ballad bass
    PresetDef { name: "chorus fret", set: &[
        ("cutoff", 600.0), ("reso", 40.0), ("ch_mix", 55.0), ("ch_rate", 0.7), ("ch_depth", 55.0), ("vibrato", 12.0),
        ("reverb", 15.0), ("volume", 0.0),
    ] },
    // a fusion lead bass: a pulse up front, driven a little, long glide and a singing vibrato, a dotted-8th echo
    PresetDef { name: "fusion lead", set: &[
        ("wave", 2.0), ("pw", 35.0), ("square", 30.0), ("glide", 90.0), ("cutoff", 900.0), ("reso", 30.0), ("env", 2500.0), ("fdecay", 400.0),
        ("sustain", 80.0), ("vibrato", 22.0), ("vib_rate", 5.5), ("drive", 8.0), ("presence", 4.0), ("cabinet", 4500.0),
        ("ch_mix", 0.0), ("d_mix", 20.0), ("d_time", 2.0), ("reverb", 18.0), ("volume", -7.5),
    ] },
    // an FM fretless: sines with a modulator an octave up, a smooth synth fretless with a soft growl in its attack
    PresetDef { name: "fm fretless", set: &[
        ("wave", 4.0), ("fm", 30.0), ("fm_ratio", 2.0), ("square", 35.0), ("cutoff", 1200.0), ("reso", 20.0),
        ("env", 1500.0), ("fdecay", 250.0), ("glide", 120.0), ("vibrato", 12.0), ("volume", -0.5),
    ] },
    // a metal fretless: the mwah driven into the amp, tight lows and forward mids, for fast lines under guitars
    PresetDef { name: "metal fretless", set: &[
        ("cutoff", 600.0), ("reso", 45.0), ("env", 2000.0), ("fdecay", 250.0), ("drive", 18.0), ("tight", 55.0), ("mids", 5.0),
        ("presence", 3.0), ("cabinet", 3800.0), ("ch_mix", 0.0), ("volume", -8.5),
    ] },
    // --- these use MONO ---
    // one voice that slides between overlapping notes, slowly: a fretless played legato
    PresetDef { name: "mono fretless", set: &[("mono_on", 1.0), ("glide", 140.0), ("vibrato", 15.0)] },
    // --- 2026-11-25: on the Digitakt-style modulation, filters and FX ---
    // a comb filter tuned to each note, a soft attack, no sustain: an upright bass in a small room
    PresetDef { name: "upright comb", set: &[("ftype", 8.0), ("cutoff", 262.0), ("key", 100.0), ("reso", 75.0), ("env", 0.0), ("decay", 700.0),
        ("sustain", 0.0), ("release", 200.0), ("glide", 0.0), ("vibrato", 0.0), ("reverb", 15.0), ("volume", 0.0)] },
    // a fretless solo for a keyboard: brighter played harder, a vibrato when a held key is pressed down
    PresetDef { name: "pressure solo", set: &[("sustain", 80.0), ("vibrato", 0.0), ("vel_dest", 10.0), ("vel_depth", 35.0), ("l1_dest", 2.0),
        ("l1_speed", 19.0), ("l1_depth", 0.0), ("at_dest", 19.0), ("at_depth", 50.0), ("volume", 0.0)] },
    // the "mwah" spelled out: ENV 1 opens the filter a little after each note starts and closes it slowly
    PresetDef { name: "mwah sweep", set: &[("env", 0.0), ("e1_dest", 10.0), ("e1_attack", 120.0), ("e1_decay", 500.0), ("e1_sustain", 30.0),
        ("e1_depth", 35.0), ("volume", 0.0)] },
    // a dub sub: a sine an octave down carrying it, each note falling a semitone onto itself (a soft thump)
    PresetDef { name: "dub sub", set: &[("wave", 4.0), ("o3_wave", 4.0), ("square", 70.0), ("cutoff", 400.0), ("env", 0.0), ("reso", 0.0),
        ("e1_dest", 1.0), ("e1_attack", 0.0), ("e1_decay", 40.0), ("e1_sustain", 0.0), ("e1_depth", 8.0), ("vibrato", 0.0), ("volume", 1.8)] },

    // 2026-11-25: a sine an octave under the fretless; the fretless through a slow phaser
    PresetDef { name: "sub fretless", set: &[("sub", 40.0), ("sub_wave", 1.0), ("volume", 0.0)] },
    PresetDef { name: "phased fret", set: &[("ph_mix", 60.0), ("ph_rate", 0.25), ("ph_depth", 70.0), ("ph_fb", 30.0), ("volume", 1.6)] },

    // 2026-11-25, the fusion subgroup: a dark singing fretless for ballads, in a stereo delay and a room
    PresetDef { name: "dark fretless", set: &[("cutoff", 330.0), ("reso", 50.0), ("env", 1500.0), ("fdecay", 500.0), ("mids", 4.0), ("presence", -2.0),
        ("vibrato", 10.0), ("ch_mix", 30.0), ("d_mix", 18.0), ("d_mode", 1.0), ("reverb", 35.0), ("volume", -0.5)] },

    // 2026-12-16, pads to improvise over for a long time (tabs "pad still": nothing moves; "pad slow": one slow breath): soft on top, levelled on a held Dm9 (example pad_check)
    // a round bowed tone, a sine under a triangle
    PresetDef { name: "still round", set: &[("env", 0.0), ("mids", 0.0), ("square", 35.0), ("unison", 1.0), ("detune", 0.0),
        ("reso", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("comp", 0.0), ("drive", 1.0), ("tight", 25.0),
        ("presence", 0.0), ("cabinet", 16000.0), ("wave", 3.0), ("o3_wave", 4.0), ("sq_oct", -1.0), ("cutoff", 1300.0),
        ("attack", 500.0), ("sustain", 100.0), ("release", 1300.0), ("reverb", 35.0), ("volume", 1.5)] },
    // two round tones, one each side, the filter turning over four bars
    PresetDef { name: "slow round", set: &[("env", 0.0), ("mids", 0.0), ("square", 15.0), ("unison", 2.0), ("detune", 2.5),
        ("reso", 0.0), ("glide", 0.0), ("vibrato", 0.0), ("ch_mix", 0.0), ("comp", 0.0), ("drive", 1.0), ("tight", 25.0),
        ("presence", 0.0), ("cabinet", 16000.0), ("wave", 3.0), ("o3_wave", 0.0), ("sq_oct", 0.0), ("width", 100.0),
        ("cutoff", 900.0), ("key", 40.0), ("l1_dest", 10.0), ("l1_shape", 0.0), ("l1_mode", 0.0), ("l1_speed", 0.0),
        ("l1_depth", 10.0), ("attack", 700.0), ("sustain", 100.0), ("release", 1600.0), ("reverb", 40.0), ("volume", 2.5)] },
];

pub(crate) static FRETLESS_ARTS: &[Art] = &[
    // a slide in: from three semitones below, slowly, the fretless's signature
    Art { name: "slide in", scoop: -3.0, scoop_ms: 160.0, ..PLAIN },
    // a wide vibrato from the very start
    Art { name: "vibrato", vib: 2.5, vib_cents: 15.0, vib_now: true, ..PLAIN },
    // a harmonic: an octave up, softer filter, ringing on
    Art { name: "harmonic", vel: 0.75, pitch: 12.0, cutoff: 0.5, fenv: 0.3, decay: 3.0, sustain: 1.3, release: 4.0, ..PLAIN },
    // legato: no new attack, the sounding note slides over to this one
    Art { name: "legato", legato: true, glide_ms: 90.0, ..PLAIN },
    // a ghost note: soft, short and dull
    Art { name: "ghost", vel: 0.35, decay: 0.35, sustain: 0.3, release: 0.5, cutoff: 0.45, fenv: 0.35, ..PLAIN },
    // a swell: fades in as the filter opens (a volume-pedal note)
    Art { name: "swell", attack: 40.0, sweep: 1.0, sweep_ms: 300.0, ..PLAIN },
    // a fall: after the note is let go it slides down a fifth as it dies away
    Art { name: "fall", fall: 7.0, release: 4.0, ..PLAIN },
];

/// The PRESET list's subgroups (the popup's tabs): each preset in one, the subgroups in the order of their first preset.
pub(crate) static BASS_GROUPS: super::Groups = &[
    ("heavy", &["grit saw", "metal growl", "crushed bass", "doom fuzz", "vel growl"]),
    ("electric", &["pick bass", "finger bass", "string bass", "comb pluck"]),
    ("synth", &["reese", "fm growl", "sub", "nes triangle", "square punch", "fm slap", "mono slide", "reese drift", "sub reese", "west bass", "dx bass"]),
    ("moving", &["acid", "wobble bass", "acid 303", "s&h bass", "phase bass"]),
    ("fusion", &["fusion bass", "solo bass", "slap fusion", "mutron bass", "odyssey bass"]),
    ("matriarch", &["ladder bass", "deep ladder", "ladder pluck", "bbd dub bass", "growl ladder"]),
    ("pad still", &["still low"]),
    ("pad slow", &["slow low"]),
];
pub(crate) static FRETLESS_GROUPS: super::Groups = &[
    ("electric", &["fretless", "jaco mwah", "chorus fret", "metal fretless", "mono fretless", "mwah sweep", "dub sub", "sub fretless", "phased fret"]),
    ("upright", &["warm upright", "upright comb"]),
    ("solo", &["fusion lead", "fm fretless", "pressure solo"]),
    ("fusion", &["dark fretless"]),
    ("pad still", &["still round"]),
    ("pad slow", &["slow round"]),
];
