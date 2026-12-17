//! Presets and articulations: guitar, clean (see `presets/mod.rs`).
//!
//! guitar = the distorted synth rhythm guitar of synthmetal (detuned saws / squares into high gain, chugs and power
//! chords); clean = a clean, chorused synth guitar for arpeggios and baroque lines.

use super::{Art, PresetDef, PLAIN};

pub(crate) static GUITAR: &[PresetDef] = &[
    // the sound as it was: two detuned saws hard left / right and a square, high gain, scooped
    PresetDef { name: "dual saw", set: &[] },
    // a djent-tight chug: more low end cut before the gain, a very short filter snap, a quick gate-like release
    PresetDef { name: "tight chug", set: &[
        ("detune", 8.0), ("cutoff", 520.0), ("env", 4600.0), ("fdecay", 45.0), ("decay", 160.0), ("sustain", 55.0), ("release", 30.0),
        ("drive", 55.0), ("tight", 260.0), ("mids", -3.0), ("presence", 6.0), ("cabinet", 5400.0), ("volume", 0.0),
    ] },
    // a quad-tracked wall: four saws spread wide and detuned further, a touch more room
    PresetDef { name: "quad wall", set: &[
        ("unison", 4.0), ("detune", 18.0), ("square", 20.0), ("cutoff", 800.0), ("drive", 50.0), ("tight", 170.0),
        ("mids", -5.0), ("reverb", 10.0), ("volume", 0.0),
    ] },
    // square-wave crunch: squares with a sub square under them, less gain, more 8-bit than amp
    PresetDef { name: "square crunch", set: &[
        ("wave", 1.0), ("detune", 6.0), ("o3_wave", 1.0), ("square", 25.0), ("sq_oct", -1.0), ("cutoff", 1200.0), ("env", 2500.0),
        ("fdecay", 110.0), ("drive", 28.0), ("tight", 140.0), ("mids", 0.0), ("presence", 3.0), ("cabinet", 4200.0), ("volume", -1.5),
    ] },
    // a supersaw rhythm buzz (Massive style): five saws, brighter and less amp, synth more than guitar
    PresetDef { name: "supersaw buzz", set: &[
        ("unison", 5.0), ("detune", 22.0), ("width", 90.0), ("square", 0.0), ("cutoff", 1400.0), ("env", 3500.0), ("fdecay", 120.0),
        ("sustain", 75.0), ("drive", 28.0), ("tight", 150.0), ("mids", -4.0), ("presence", 2.0), ("cabinet", 6500.0), ("volume", 0.0),
    ] },
    // heavy with an octave down: a saw an octave under the pair, the low end let through
    PresetDef { name: "octave heavy", set: &[
        ("o3_wave", 0.0), ("square", 55.0), ("sq_oct", -1.0), ("cutoff", 620.0), ("drive", 45.0), ("tight", 95.0),
        ("mids", -4.0), ("cabinet", 4200.0), ("volume", 0.0),
    ] },
    // a hard-sync growl: synced saws whose sync sweeps down with the filter envelope on every pick
    PresetDef { name: "sync growl", set: &[
        ("sync", 5.0), ("sync_env", 14.0), ("square", 20.0), ("cutoff", 900.0), ("env", 2500.0), ("fdecay", 120.0),
        ("drive", 50.0), ("tight", 170.0), ("mids", -4.0), ("volume", 0.0),
    ] },
    // a thrash scoop: mids dug out, more presence and gain, a fast bright pick
    PresetDef { name: "thrash scoop", set: &[
        ("cutoff", 900.0), ("env", 3800.0), ("fdecay", 70.0), ("decay", 200.0), ("drive", 60.0), ("tight", 200.0),
        ("mids", -12.0), ("presence", 8.0), ("cabinet", 5500.0), ("volume", 1.0),
    ] },
    // a lead-ish harmonised rhythm: three saws that sustain and sing, vibrato, a dotted-8th delay and room
    PresetDef { name: "harmony lead", set: &[
        ("unison", 3.0), ("detune", 10.0), ("width", 70.0), ("cutoff", 1600.0), ("env", 3000.0), ("fdecay", 200.0),
        ("decay", 500.0), ("sustain", 80.0), ("release", 150.0), ("vibrato", 12.0), ("drive", 35.0), ("tight", 140.0),
        ("mids", 2.0), ("presence", 3.0), ("cabinet", 5500.0), ("d_mix", 15.0), ("d_time", 2.0), ("reverb", 18.0), ("volume", -3.0),
    ] },
    // --- these use MONO, TREMOLO on the tempo, CRUSH ---
    // a lead guitar: one voice, hammer-on-like slides from note to note, sustain, vibrato
    PresetDef { name: "mono lead gtr", set: &[
        ("mono_on", 1.0), ("glide", 15.0), ("detune", 6.0), ("width", 40.0), ("cutoff", 1400.0), ("env", 2500.0), ("reso", 15.0),
        ("sustain", 90.0), ("drive", 40.0), ("cabinet", 5000.0), ("vibrato", 22.0), ("d_mix", 20.0), ("reverb", 20.0), ("comp", 25.0),
        ("volume", -2.0),
    ] },
    // a wall of four saws chopped in 16ths of the tempo: a held chord becomes a tremolo-picked riff
    PresetDef { name: "stutter wall", set: &[
        ("unison", 4.0), ("detune", 14.0), ("sustain", 80.0), ("tremolo", 90.0), ("lfo_sync", 5.0), ("volume", 1.5),
    ] },
    // crunch through a crushed, lo-fi box
    PresetDef { name: "lofi crunch", set: &[
        ("crush", 35.0), ("drive", 30.0), ("cabinet", 7000.0), ("volume", -1.0),
    ] },
    // --- 2026-11-24: GATE, DOUBLE, the plucked string wave ---
    // djent: gated dead between notes, very tight low end, a sub octave, scooped and bright, double-tracked
    PresetDef { name: "djent", set: &[("gate", 55.0), ("tight", 260.0), ("drive", 60.0), ("mids", -4.0), ("presence", 6.0), ("square", 40.0),
        ("sq_oct", -1.0), ("cutoff", 900.0), ("fdecay", 70.0), ("sustain", 55.0), ("release", 30.0), ("double", 80.0), ("volume", 2.7)] },
    // the Swedish chainsaw: every mid pushed up into a fuzzy saw, gated, two takes
    PresetDef { name: "chainsaw", set: &[("drive", 80.0), ("mids", 10.0), ("presence", 5.0), ("cabinet", 4500.0), ("gate", 40.0), ("double", 60.0), ("volume", -5.1)] },
    // a plucked string through the amp: a real pick attack, palm mutes that thud; gated, two takes
    PresetDef { name: "string chug", set: &[("wave", 10.0), ("pw", 12.0), ("drive", 50.0), ("gate", 50.0), ("cutoff", 3000.0), ("env", 2000.0),
        ("double", 70.0), ("volume", 0.0)] },
    // a plucked string lead: its vibrato waits (TABLE late vibrato), a dotted-8th echo
    PresetDef { name: "string lead", set: &[("wave", 10.0), ("pw", 20.0), ("drive", 35.0), ("table", 7.0), ("cutoff", 3500.0), ("width", 30.0),
        ("d_mix", 25.0), ("reverb", 18.0), ("volume", -1.5)] },
    // the rhythm wall: the same part twice, hard left and right, never quite together
    PresetDef { name: "double wall", set: &[("double", 100.0), ("gate", 30.0), ("volume", 2.3)] },
    // --- 2026-11-25: on the Digitakt-style modulation, filters and FX ---
    // an auto-wah: ENV 1 sweeps a resonant band pass up at each pick and lets it fall back
    PresetDef { name: "auto wah", set: &[("ftype", 1.0), ("cutoff", 500.0), ("reso", 60.0), ("env", 0.0), ("e1_dest", 10.0), ("e1_attack", 5.0),
        ("e1_decay", 180.0), ("e1_sustain", 10.0), ("e1_depth", 60.0), ("volume", 1.8)] },
    // the legacy low pass, driven hard before it: a woolly, spitting fuzz
    PresetDef { name: "legacy fuzz", set: &[("ftype", 6.0), ("cutoff", 2500.0), ("reso", 40.0), ("od", 60.0), ("od_pre", 1.0), ("volume", -0.5)] },
    // bits taken away on each voice before the filter, the rate after, doubled wide: a broken, digital wall
    PresetDef { name: "crush wall", set: &[("bits", 70.0), ("bits_pre", 1.0), ("srr", 30.0), ("double", 60.0), ("volume", 3.1)] },
    // a lead for a keyboard: brighter played harder, a vibrato when a held key is pressed down, one voice
    PresetDef { name: "pressure lead", set: &[("mono_on", 1.0), ("glide", 20.0), ("sustain", 90.0), ("cutoff", 500.0), ("vel_dest", 10.0),
        ("vel_depth", 35.0), ("l1_dest", 2.0), ("l1_speed", 20.0), ("l1_depth", 0.0), ("at_dest", 19.0), ("at_depth", 45.0), ("volume", 0.0)] },
    // each chord swells in (a slow attack) under a filter that breathes in quarter notes: doom
    PresetDef { name: "doom swell", set: &[("attack", 500.0), ("sustain", 100.0), ("release", 600.0), ("l1_dest", 10.0), ("l1_shape", 0.0),
        ("l1_mode", 0.0), ("l1_speed", 5.0), ("l1_depth", 20.0), ("reverb", 25.0), ("volume", -0.9)] },
    // chugs whose bite follows how hard they are hit: velocity on the cutoff, a quick ENV 1 snap on top
    PresetDef { name: "vel chug", set: &[("cutoff", 400.0), ("env", 1500.0), ("vel_dest", 10.0), ("vel_depth", 45.0), ("e1_dest", 10.0),
        ("e1_attack", 0.0), ("e1_decay", 80.0), ("e1_sustain", 0.0), ("e1_depth", 30.0), ("volume", 0.0)] },

    // 2026-11-25: the phaser and the flanger after the amp, the folder, a sub octave
    PresetDef { name: "phase crunch", set: &[("ph_mix", 75.0), ("ph_rate", 0.5), ("ph_depth", 80.0), ("ph_fb", 45.0), ("volume", 2.6)] },
    PresetDef { name: "jet wall", set: &[("unison", 4.0), ("detune", 14.0), ("width", 90.0), ("fl_mix", 70.0), ("fl_rate", 0.12), ("fl_depth", 90.0),
        ("fl_fb", 75.0), ("volume", 1.3)] },
    // the tight chug with a square an octave down under it: a baritone's weight
    PresetDef { name: "sub chug", set: &[("detune", 8.0), ("cutoff", 520.0), ("env", 4600.0), ("fdecay", 45.0), ("decay", 160.0), ("sustain", 55.0),
        ("release", 30.0), ("drive", 55.0), ("tight", 200.0), ("mids", -3.0), ("presence", 6.0), ("cabinet", 5400.0), ("sub", 45.0), ("volume", -1.2)] },
    // folded triangles into a light drive: a fuzz that is all upper harmonics
    PresetDef { name: "fold fuzz", set: &[("wave", 3.0), ("fold", 55.0), ("drive", 18.0), ("cutoff", 1500.0), ("volume", 0.0)] },

    // 2026-11-25, a fusion set that plays together (fusion legato on guitar and lead, fusion bass, fusion swell and
    // fusion chords on clean). The legato lead: lots of gain for sustain, then the top taken off (a low cabinet, presence
    // down, mids up) and compressed, a soft attack so no note is picked, MONO so overlapping notes slide; a slow late vibrato,
    // a stereo dotted-8th delay and a room around it: smooth and warm, a horn more than a guitar
    PresetDef { name: "fusion legato", set: &[("mono_on", 1.0), ("glide", 25.0), ("unison", 2.0), ("detune", 6.0), ("width", 40.0),
        ("cutoff", 900.0), ("reso", 8.0), ("env", 600.0), ("fdecay", 250.0), ("attack", 18.0), ("decay", 800.0), ("sustain", 85.0),
        ("release", 250.0), ("vibrato", 14.0), ("vib_rate", 4.8), ("drive", 40.0), ("tight", 130.0), ("mids", 4.0), ("presence", -5.0),
        ("cabinet", 3000.0), ("comp", 55.0), ("ch_mix", 18.0), ("d_mix", 20.0), ("d_fb", 40.0), ("d_time", 2.0), ("d_mode", 1.0),
        ("reverb", 35.0), ("volume", -10.4)] },

    // 2026-11-25, the fusion subgroup: a hotter, more cutting fusion lead; a pedal wah (the mod wheel, or a CC 1 column, is the
    // pedal); a guitar through a rotating speaker (the wheel switches it slow / fast)
    PresetDef { name: "burn lead", set: &[("attack", 5.0), ("drive", 55.0), ("mids", 5.0), ("presence", -1.0), ("cabinet", 4500.0), ("tight", 120.0),
        ("comp", 40.0), ("vibrato", 18.0), ("vib_rate", 5.5), ("cutoff", 1100.0), ("d_mix", 18.0), ("d_mode", 1.0), ("reverb", 25.0), ("volume", -9.1)] },
    PresetDef { name: "pedal wah", set: &[("wah_mix", 100.0), ("wah_sens", 0.0), ("wah_base", 350.0), ("wah_range", 3.0), ("wah_reso", 70.0),
        ("mw_dest", 30.0), ("mw_depth", 100.0), ("drive", 35.0), ("d_mix", 12.0), ("volume", 0.5)] },
    PresetDef { name: "rotary lead", set: &[("drive", 30.0), ("presence", -3.0), ("rot_mix", 100.0), ("mw_dest", 31.0), ("mw_depth", 100.0),
        ("reverb", 20.0), ("volume", 2.0)] },

    // 2026-12-16, pads to improvise over for a long time (tabs "pad still": nothing moves; "pad slow": one slow breath): soft on top, levelled on a held Dm9 (example pad_check)
    // a string held by a magnet: a triangle just warming the amp, a dark cabinet
    PresetDef { name: "still ebow", set: &[("env", 0.0), ("mids", 0.0), ("square", 0.0), ("unison", 1.0), ("detune", 0.0),
        ("width", 0.0), ("reso", 0.0), ("drive", 3.0), ("tight", 25.0), ("presence", 0.0), ("cabinet", 2200.0),
        ("wave", 3.0), ("cutoff", 1800.0), ("f_space", 0.5), ("attack", 700.0), ("sustain", 100.0), ("release", 1500.0),
        ("reverb", 40.0), ("volume", 0.5)] },
    // two held strings, one each side, the tone knob turned a little over four bars
    PresetDef { name: "slow ebow", set: &[("env", 0.0), ("mids", 0.0), ("square", 0.0), ("unison", 2.0), ("detune", 3.0),
        ("width", 100.0), ("reso", 0.0), ("drive", 1.5), ("tight", 25.0), ("presence", 0.0), ("cabinet", 2400.0),
        ("wave", 0.0), ("ftype", 5.0), ("cutoff", 700.0), ("key", 40.0), ("l1_dest", 10.0), ("l1_shape", 0.0),
        ("l1_mode", 0.0), ("l1_speed", 0.0), ("l1_depth", 8.0), ("attack", 900.0), ("sustain", 100.0), ("release", 1700.0),
        ("reverb", 45.0), ("volume", 4.5)] },
];

pub(crate) static GUITAR_ARTS: &[Art] = &[
    // pinch harmonic: a squeal an octave and a fifth up on top of the note, brighter (vibrato from the start where the preset has some)
    Art { name: "pinch", vel: 1.1, layer: 0.9, layer_st: 19.0, cutoff: 1.8, fenv: 1.3, sustain: 1.2, vib: 2.0, vib_cents: 25.0, vib_now: true, ..PLAIN },
    // natural harmonic: the octave (and a little of the fifth above it), darker, ringing long
    Art { name: "harmonic", vel: 0.85, pitch: 12.0, layer: 0.3, layer_st: 7.0, cutoff: 0.5, fenv: 0.3, decay: 3.0, sustain: 1.3, release: 4.0, ..PLAIN },
    // pick scrape: noise and a growl sliding down an octave onto the note, the filter closing, falling away after
    Art { name: "scrape", vel: 0.9, noise: 0.7, sync: 7.0, scoop: 12.0, scoop_ms: 400.0, sweep: -1.5, sweep_ms: 300.0, fall: 12.0, release: 4.0, ..PLAIN },
    // staccato: cut short
    Art { name: "staccato", decay: 0.35, sustain: 0.3, release: 0.5, ..PLAIN },
    // slide in: from five semitones below
    Art { name: "slide in", scoop: -5.0, scoop_ms: 110.0, ..PLAIN },
    // fall: drops an octave as it is let go
    Art { name: "fall", fall: 12.0, release: 8.0, ..PLAIN },
    // tremolo picking: fast repicks of the note, each with its own attack
    Art { name: "tremolo", trem: 0.7, trem_hz: 15.0, click: 0.08, ..PLAIN },
    // octave: the note and its octave above (an octave chord)
    Art { name: "octave", layer: 0.8, layer_st: 12.0, ..PLAIN },
    // a dive bomb: the whammy bar pushed all the way down while the note rings, two octaves in under a second
    Art { name: "dive", dive: 24.0, dive_ms: 900.0, sustain: 1.3, release: 2.0, ..PLAIN },
    // a whammy flutter: the bar shaken, the pitch wobbling half a semitone up and down fast
    Art { name: "whammy", flutter: 0.6, flutter_hz: 9.0, sustain: 1.2, ..PLAIN },
];

pub(crate) static CLEAN: &[PresetDef] = &[
    // the sound as it was: pulses, a soft pluck, chorus, a little delay
    PresetDef { name: "chorus pulse", set: &[] },
    // glassy arps: a triangle with a bell-like FM edge, open, a delay for the arpeggio to ring in
    PresetDef { name: "glassy arp", set: &[
        ("wave", 3.0), ("detune", 4.0), ("o3_wave", 4.0), ("square", 30.0), ("sq_oct", 1.0), ("fm", 22.0), ("fm_ratio", 4.0),
        ("cutoff", 4000.0), ("env", 3000.0), ("fdecay", 200.0), ("decay", 700.0), ("sustain", 10.0), ("release", 400.0),
        ("ch_mix", 30.0), ("d_mix", 25.0), ("reverb", 30.0), ("volume", 3.5),
    ] },
    // an 80s clean: brighter pulse, heavy wide chorus, squeezed by the compressor
    PresetDef { name: "80s chorus", set: &[
        ("pw", 40.0), ("cutoff", 2600.0), ("env", 3000.0), ("sustain", 30.0), ("presence", 4.0),
        ("ch_mix", 70.0), ("ch_rate", 1.2), ("ch_depth", 75.0), ("d_mix", 20.0), ("comp", 60.0), ("volume", -1.5),
    ] },
    // a warm jazz box: triangle and sine, dark, round, little chorus, no delay
    PresetDef { name: "jazz warm", set: &[
        ("wave", 3.0), ("detune", 2.0), ("width", 20.0), ("o3_wave", 4.0), ("square", 40.0), ("cutoff", 900.0), ("reso", 5.0),
        ("env", 800.0), ("fdecay", 250.0), ("decay", 1200.0), ("sustain", 30.0), ("mids", 2.0), ("presence", -2.0),
        ("cabinet", 3500.0), ("ch_mix", 10.0), ("d_mix", 0.0), ("reverb", 15.0), ("volume", 0.5),
    ] },
    // a nylon pluck: one saw closed down fast after the pick, a triangle under it, dry
    PresetDef { name: "nylon pluck", set: &[
        ("wave", 0.0), ("unison", 1.0), ("detune", 0.0), ("o3_wave", 3.0), ("square", 40.0), ("cutoff", 600.0), ("reso", 15.0),
        ("env", 4000.0), ("fdecay", 60.0), ("decay", 900.0), ("sustain", 4.0), ("release", 250.0), ("cabinet", 5000.0),
        ("ch_mix", 0.0), ("d_mix", 0.0), ("reverb", 20.0), ("comp", 20.0), ("volume", 7.5),
    ] },
    // a 12-string shimmer: the pulses with a saw an octave up, three copies spread wide, slow deep chorus
    PresetDef { name: "12-string", set: &[
        ("unison", 3.0), ("detune", 9.0), ("width", 80.0), ("o3_wave", 0.0), ("square", 40.0), ("sq_oct", 1.0),
        ("cutoff", 2400.0), ("env", 3500.0), ("decay", 1100.0), ("sustain", 25.0),
        ("ch_mix", 55.0), ("ch_rate", 0.6), ("ch_depth", 60.0), ("reverb", 30.0), ("volume", -2.0),
    ] },
    // a funk stab: a resonant quack, short, compressed, nearly dry
    PresetDef { name: "funk stab", set: &[
        ("wave", 1.0), ("cutoff", 700.0), ("reso", 40.0), ("env", 4500.0), ("fdecay", 70.0), ("decay", 260.0), ("sustain", 8.0),
        ("release", 60.0), ("presence", 5.0), ("ch_mix", 15.0), ("d_mix", 0.0), ("reverb", 8.0), ("comp", 55.0), ("volume", 5.0),
    ] },
    // a baroque lute for Bach-like lines: a thin pulse with a saw an octave up, a quick bright pluck, no sustain
    PresetDef { name: "baroque lute", set: &[
        ("pw", 20.0), ("detune", 3.0), ("width", 40.0), ("o3_wave", 0.0), ("square", 25.0), ("sq_oct", 1.0), ("cutoff", 1500.0),
        ("env", 5000.0), ("fdecay", 120.0), ("decay", 900.0), ("sustain", 5.0), ("release", 300.0),
        ("ch_mix", 20.0), ("d_mix", 10.0), ("reverb", 30.0), ("volume", 1.0),
    ] },
    // --- these use TREMOLO on the tempo, the FM envelope, CRUSH ---
    // an amp's tremolo in 8th-note triplets, a spring of reverb: surf, spaghetti western
    PresetDef { name: "tremolo amp", set: &[
        ("tremolo", 55.0), ("lfo_sync", 7.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("reverb", 40.0), ("volume", 1.0),
    ] },
    // a pluck with a bell's strike (FM at 3×, gone in a fifth of a second)
    PresetDef { name: "bell pluck", set: &[
        ("fm_ratio", 3.0), ("fm_env", 40.0), ("fm_decay", 200.0), ("ch_mix", 30.0), ("volume", 0.5),
    ] },
    // a narrow pulse, crushed: a clean part from an old console
    PresetDef { name: "8-bit clean", set: &[
        ("pw", 25.0), ("unison", 1.0), ("ch_mix", 0.0), ("crush", 40.0), ("cabinet", 12000.0), ("volume", 0.5),
    ] },
    // --- 2026-11-25: on the Digitakt-style modulation, filters and FX ---
    // a comb filter tuned to each note on a short pluck: it rings like a harp string
    PresetDef { name: "comb harp", set: &[("ftype", 8.0), ("cutoff", 262.0), ("key", 100.0), ("reso", 85.0), ("env", 0.0), ("decay", 700.0),
        ("sustain", 0.0), ("release", 600.0), ("ch_mix", 20.0), ("volume", -2.1)] },
    // a funk auto-wah: ENV 1 throws a resonant band pass up at each pick
    PresetDef { name: "funk wah", set: &[("ftype", 1.0), ("cutoff", 600.0), ("reso", 55.0), ("env", 0.0), ("sustain", 40.0), ("e1_dest", 10.0),
        ("e1_attack", 10.0), ("e1_decay", 200.0), ("e1_sustain", 15.0), ("e1_depth", 55.0), ("ch_mix", 0.0), ("volume", 2.1)] },
    // a rotary feel: the level and the place in the stereo field swung together in 8ths
    PresetDef { name: "vibe", set: &[("l1_dest", 14.0), ("l1_mode", 0.0), ("l1_speed", 8.0), ("l1_depth", -35.0), ("l2_dest", 15.0), ("l2_mode", 0.0),
        ("l2_speed", 8.0), ("l2_depth", 50.0), ("ch_mix", 15.0), ("volume", 1.0)] },
    // the EQ type boosting the upper mids, the chorus off: a bright, twangy single-coil
    PresetDef { name: "eq twang", set: &[("ftype", 10.0), ("cutoff", 2500.0), ("reso", 80.0), ("env", 0.0), ("ch_mix", 0.0), ("volume", -3.5)] },
    // the volume pedal: every note fades in, then delay and room: ambient swells
    PresetDef { name: "volume swell", set: &[("attack", 450.0), ("sustain", 80.0), ("release", 900.0), ("d_mix", 35.0), ("d_fb", 50.0),
        ("reverb", 50.0), ("volume", -3.2)] },

    // 2026-11-25: a phaser and a flanger, a pluck that changes with every note
    PresetDef { name: "phase 90", set: &[("ph_mix", 85.0), ("ph_rate", 0.6), ("ph_depth", 75.0), ("ph_fb", 20.0), ("volume", 3.8)] },
    PresetDef { name: "flanged clean", set: &[("fl_mix", 65.0), ("fl_rate", 0.2), ("fl_depth", 70.0), ("fl_fb", 60.0), ("volume", 2.4)] },
    // each pluck a little brighter or darker (RND on the cutoff), as a hand never picks twice the same
    PresetDef { name: "human pluck", set: &[("wave", 3.0), ("detune", 2.0), ("o3_wave", 4.0), ("square", 40.0), ("cutoff", 900.0), ("env", 1500.0),
        ("fdecay", 200.0), ("decay", 900.0), ("sustain", 20.0), ("rnd_dest", 10.0), ("rnd_depth", 20.0), ("reverb", 15.0), ("volume", 2.1)] },

    // 2026-11-25, the fusion set's chords (with fusion legato on guitar and lead, fusion bass): swell = chords faded in as with
    // a volume pedal (played softer, slower still: velocity on ATTACK), wide, chorused, a stereo delay and a big room under
    // the lead; chords = the same tone with a quicker attack for comping
    PresetDef { name: "fusion swell", set: &[("wave", 3.0), ("unison", 3.0), ("detune", 4.0), ("width", 70.0), ("o3_wave", 4.0), ("square", 30.0),
        ("cutoff", 1300.0), ("env", 300.0), ("attack", 250.0), ("decay", 1500.0), ("sustain", 80.0), ("release", 900.0),
        ("vel_dest", 22.0), ("vel_depth", -40.0), ("drive", 4.0), ("presence", -3.0), ("cabinet", 4000.0), ("comp", 40.0),
        ("ch_mix", 40.0), ("ch_depth", 45.0), ("d_mix", 30.0), ("d_fb", 45.0), ("d_time", 2.0), ("d_mode", 1.0), ("reverb", 45.0), ("volume", -9.0)] },
    PresetDef { name: "fusion chords", set: &[("wave", 3.0), ("unison", 3.0), ("detune", 4.0), ("width", 70.0), ("o3_wave", 4.0), ("square", 30.0),
        ("cutoff", 1300.0), ("env", 500.0), ("fdecay", 200.0), ("attack", 25.0), ("decay", 1200.0), ("sustain", 60.0), ("release", 500.0),
        ("drive", 4.0), ("presence", -3.0), ("cabinet", 4000.0), ("comp", 40.0), ("ch_mix", 35.0), ("ch_depth", 40.0), ("d_mix", 18.0),
        ("d_fb", 35.0), ("d_time", 2.0), ("d_mode", 1.0), ("reverb", 30.0), ("volume", -7.5)] },

    // 2026-11-25, the fusion subgroup: comping on the edge of breakup; jazz octaves (a triangle an octave up with each note);
    // chords through a rotating speaker (the wheel: slow / fast); funky 16th chords through an envelope wah
    PresetDef { name: "breakup comp", set: &[("wave", 3.0), ("detune", 3.0), ("o3_wave", 4.0), ("square", 30.0), ("cutoff", 1400.0), ("env", 1500.0),
        ("fdecay", 150.0), ("decay", 900.0), ("sustain", 40.0), ("drive", 10.0), ("mids", 3.0), ("presence", -1.0), ("cabinet", 4500.0),
        ("comp", 30.0), ("ch_mix", 12.0), ("reverb", 20.0), ("volume", -9.0)] },
    PresetDef { name: "octave jazz", set: &[("wave", 3.0), ("unison", 1.0), ("o3_wave", 3.0), ("square", 70.0), ("sq_oct", 1.0), ("cutoff", 1000.0),
        ("env", 600.0), ("fdecay", 200.0), ("attack", 6.0), ("decay", 1100.0), ("sustain", 45.0), ("presence", -4.0), ("cabinet", 3500.0),
        ("comp", 40.0), ("reverb", 22.0), ("volume", -1.8)] },
    PresetDef { name: "rotary chords", set: &[("wave", 3.0), ("unison", 3.0), ("detune", 4.0), ("width", 70.0), ("o3_wave", 4.0), ("square", 30.0),
        ("cutoff", 1300.0), ("env", 500.0), ("fdecay", 200.0), ("attack", 15.0), ("decay", 1200.0), ("sustain", 60.0), ("release", 500.0),
        ("drive", 4.0), ("presence", -3.0), ("cabinet", 4000.0), ("comp", 40.0), ("rot_mix", 100.0), ("mw_dest", 31.0), ("mw_depth", 100.0),
        ("reverb", 25.0), ("volume", -7.0)] },
    PresetDef { name: "wah comp", set: &[("decay", 300.0), ("sustain", 20.0), ("release", 60.0), ("wah_mix", 100.0), ("wah_sens", 80.0),
        ("wah_base", 400.0), ("wah_range", 2.5), ("wah_reso", 55.0), ("comp", 30.0), ("volume", 8.4)] },

    // 2026-12-16, pads to improvise over for a long time (tabs "pad still": nothing moves; "pad slow": one slow breath): soft on top, levelled on a held Dm9 (example pad_check)
    // a clean string that never fades, with its octave
    PresetDef { name: "still ebow", set: &[("env", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("comp", 0.0), ("square", 30.0),
        ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("reso", 0.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 3.0), ("o3_wave", 4.0), ("sq_oct", 1.0), ("cutoff", 1600.0), ("f_space", 0.5),
        ("attack", 600.0), ("sustain", 100.0), ("release", 1500.0), ("reverb", 45.0), ("volume", 2.5)] },
    // a hollow pulse through a dark filter
    PresetDef { name: "still amber", set: &[("env", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("comp", 0.0), ("square", 0.0),
        ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("reso", 0.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 1.0), ("ftype", 5.0), ("cutoff", 600.0), ("key", 50.0), ("f_space", 1.0),
        ("attack", 700.0), ("sustain", 100.0), ("release", 1600.0), ("reverb", 45.0), ("volume", 1.5)] },
    // the same string in a chorus that takes ten seconds to turn
    PresetDef { name: "slow chorus", set: &[("env", 0.0), ("ch_mix", 45.0), ("d_mix", 0.0), ("comp", 0.0), ("square", 20.0),
        ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("reso", 0.0), ("drive", 1.0), ("tight", 25.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("wave", 3.0), ("o3_wave", 0.0), ("sq_oct", 0.0), ("cutoff", 1100.0), ("ch_rate", 0.1),
        ("ch_depth", 45.0), ("attack", 700.0), ("sustain", 100.0), ("release", 1600.0), ("reverb", 45.0), ("volume", 3.0)] },
    // pulses a hair apart, opening and closing over four bars
    PresetDef { name: "slow swell", set: &[("env", 0.0), ("ch_mix", 0.0), ("d_mix", 0.0), ("comp", 0.0), ("square", 0.0),
        ("unison", 2.0), ("detune", 3.0), ("width", 100.0), ("reso", 0.0), ("drive", 1.0), ("tight", 25.0),
        ("presence", 0.0), ("cabinet", 16000.0), ("wave", 2.0), ("pw", 35.0), ("ftype", 5.0), ("cutoff", 750.0),
        ("key", 40.0), ("l1_dest", 10.0), ("l1_shape", 0.0), ("l1_mode", 0.0), ("l1_speed", 0.0), ("l1_depth", 9.0),
        ("attack", 1000.0), ("sustain", 100.0), ("release", 1800.0), ("reverb", 50.0), ("volume", 1.0)] },
];

pub(crate) static CLEAN_ARTS: &[Art] = &[
    // natural harmonic: the octave, bell-like (a little of the fifth above), ringing long
    Art { name: "harmonic", vel: 0.8, pitch: 12.0, layer: 0.25, layer_st: 7.0, cutoff: 0.8, fenv: 0.4, decay: 2.5, sustain: 1.5, release: 2.0, ..PLAIN },
    // staccato: damped right after the pick
    Art { name: "staccato", decay: 0.25, sustain: 0.0, release: 0.25, ..PLAIN },
    // slide in: from three semitones below
    Art { name: "slide in", scoop: -3.0, scoop_ms: 90.0, ..PLAIN },
    // hammer-on: no new pick; a note still ringing moves to this one
    Art { name: "hammer-on", legato: true, glide_ms: 20.0, ..PLAIN },
    // tremolo picking: fast repicks of the note
    Art { name: "tremolo", trem: 0.6, trem_hz: 14.0, ..PLAIN },
    // accent: harder and brighter, with the pick heard
    Art { name: "accent", vel: 1.25, cutoff: 1.3, click: 0.15, click_ms: 3.0, click_hz: 3000.0, ..PLAIN },
    // thumb: played with the thumb, softer and darker, a rounder attack
    Art { name: "thumb", vel: 0.85, cutoff: 0.55, fenv: 0.5, attack: 4.0, ..PLAIN },
];

/// The PRESET list's subgroups (the popup's tabs): each preset in one, the subgroups in the order of their first preset.
pub(crate) static GUITAR_GROUPS: super::Groups = &[
    ("rhythm", &["dual saw", "quad wall", "square crunch", "supersaw buzz", "octave heavy", "double wall", "legacy fuzz", "doom swell", "fold fuzz"]),
    ("chug", &["tight chug", "thrash scoop", "djent", "chainsaw", "string chug", "vel chug", "sub chug"]),
    ("texture", &["sync growl", "stutter wall", "lofi crunch", "auto wah", "crush wall", "phase crunch", "jet wall"]),
    ("lead", &["harmony lead", "mono lead gtr", "string lead", "pressure lead"]),
    ("fusion", &["fusion legato", "burn lead", "pedal wah", "rotary lead"]),
    ("pad still", &["still ebow"]),
    ("pad slow", &["slow ebow"]),
];
pub(crate) static CLEAN_GROUPS: super::Groups = &[
    ("chorus", &["chorus pulse", "glassy arp", "80s chorus", "12-string", "tremolo amp", "vibe", "volume swell", "phase 90", "flanged clean"]),
    ("warm", &["jazz warm", "nylon pluck", "baroque lute", "comb harp"]),
    ("pluck", &["funk stab", "bell pluck", "8-bit clean", "funk wah", "eq twang", "human pluck"]),
    ("fusion", &["fusion swell", "fusion chords", "breakup comp", "octave jazz", "rotary chords", "wah comp"]),
    ("pad still", &["still ebow", "still amber"]),
    ("pad slow", &["slow chorus", "slow swell"]),
];
