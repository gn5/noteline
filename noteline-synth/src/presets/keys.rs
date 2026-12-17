//! Presets and articulations: keys (see `presets/mod.rs`).
//!
//! Keyboards for the baroque and epic parts: harpsichords, organs, a piano, an electric piano, a clavinet, bells.
//! The filter's envelope does the work a key's hammer or plectrum does (there is no key tracking: a preset is
//! voiced for the middle of the keyboard).

use super::{Art, PresetDef, PLAIN};

pub(crate) static KEYS: &[PresetDef] = &[
    // a harpsichord: a bright, thin pulse with a saw an octave up (the 4' choir), plucked: no sustain
    PresetDef { name: "harpsichord", set: &[] },
    // the lute stop: the strings damped by felt, darker and shorter
    PresetDef { name: "lute stop", set: &[("cutoff", 700.0), ("env", 2600.0), ("fdecay", 150.0), ("square", 15.0), ("decay", 450.0),
        ("release", 120.0), ("volume", 4.0)] },
    // a church organ: a square and a square an octave up (8' + 4'), no decay, a slow speak, a big room
    PresetDef { name: "church organ", set: &[("wave", 1.0), ("o3_wave", 1.0), ("square", 55.0), ("detune", 1.5), ("width", 30.0),
        ("cutoff", 2400.0), ("reso", 0.0), ("env", 0.0), ("attack", 30.0), ("decay", 3000.0), ("sustain", 100.0), ("release", 350.0),
        ("reverb", 45.0), ("volume", -6.5)] },
    // a rock organ: sines with a fifth-ish FM and an octave drawbar, a key click, overdriven, a fast rotary chorus
    PresetDef { name: "rock organ", set: &[("wave", 4.0), ("o3_wave", 4.0), ("square", 60.0), ("fm", 18.0), ("fm_ratio", 1.5),
        ("cutoff", 5000.0), ("reso", 0.0), ("env", 4000.0), ("fdecay", 20.0), ("attack", 1.0), ("decay", 3000.0), ("sustain", 100.0),
        ("release", 60.0), ("drive", 7.0), ("tight", 80.0), ("presence", 2.0), ("cabinet", 7000.0),
        ("ch_mix", 50.0), ("ch_rate", 4.5), ("ch_depth", 35.0), ("reverb", 15.0), ("volume", -9.0)] },
    // a piano: three slightly detuned saws (the strings), a hammer that opens the filter and lets it fall, a long decay
    PresetDef { name: "piano", set: &[("wave", 0.0), ("unison", 3.0), ("detune", 4.0), ("width", 50.0), ("o3_wave", 4.0), ("square", 40.0),
        ("sq_oct", 0.0), ("cutoff", 500.0), ("reso", 0.0), ("env", 5000.0), ("fdecay", 350.0), ("decay", 2500.0), ("release", 350.0),
        ("comp", 20.0), ("reverb", 25.0), ("volume", -3.0)] },
    // an electric piano: a sine with FM at the same pitch (the tine's bark), the filter mellowing it, a stereo chorus
    PresetDef { name: "e piano", set: &[("wave", 4.0), ("o3_wave", 4.0), ("square", 15.0), ("fm", 30.0), ("fm_ratio", 1.0),
        ("cutoff", 1200.0), ("reso", 0.0), ("env", 4000.0), ("fdecay", 200.0), ("decay", 2000.0), ("sustain", 15.0), ("release", 300.0),
        ("ch_mix", 35.0), ("ch_depth", 40.0), ("reverb", 18.0), ("volume", 2.5)] },
    // a clavinet: a narrow pulse through a resonant filter that snaps shut, short and funky
    PresetDef { name: "clavinet", set: &[("pw", 12.0), ("square", 0.0), ("cutoff", 700.0), ("reso", 55.0), ("env", 5000.0), ("fdecay", 120.0),
        ("decay", 700.0), ("sustain", 10.0), ("release", 60.0), ("tight", 120.0), ("presence", 3.0), ("reverb", 10.0), ("volume", 2.5)] },
    // a music box / celesta: a sine with FM at 3.5× (a bell's uneven partials), short, an octave sine on top
    PresetDef { name: "music box", set: &[("wave", 4.0), ("o3_wave", 4.0), ("square", 20.0), ("fm", 40.0), ("fm_ratio", 3.5),
        ("cutoff", 12000.0), ("reso", 0.0), ("env", 0.0), ("decay", 900.0), ("release", 600.0), ("d_mix", 15.0), ("reverb", 35.0), ("volume", 1.0)] },
    // bells: deeper FM at 2.5× and a hum tone an octave down, ringing for seconds
    PresetDef { name: "bells", set: &[("wave", 4.0), ("o3_wave", 4.0), ("square", 25.0), ("sq_oct", -1.0), ("fm", 60.0), ("fm_ratio", 2.5),
        ("cutoff", 12000.0), ("reso", 0.0), ("env", 0.0), ("decay", 3000.0), ("release", 2500.0), ("reverb", 45.0), ("volume", -4.0)] },
    // --- these use the FM envelope, TREMOLO, CRUSH ---
    // the DX electric piano: a sine whose FM barks at the strike and mellows, a suitcase tremolo
    PresetDef { name: "fm e piano", set: &[("wave", 4.0), ("o3_wave", 4.0), ("square", 10.0), ("fm", 6.0), ("fm_ratio", 1.0),
        ("fm_env", 55.0), ("fm_decay", 500.0), ("cutoff", 6000.0), ("reso", 0.0), ("env", 0.0), ("decay", 2000.0), ("sustain", 20.0),
        ("release", 400.0), ("tremolo", 25.0), ("vib_rate", 4.5), ("ch_mix", 25.0), ("reverb", 20.0), ("volume", 3.2)] },
    // a rock organ through a spinning speaker: the level and pitch wobbling fast
    PresetDef { name: "leslie organ", set: &[("wave", 4.0), ("o3_wave", 4.0), ("square", 60.0), ("fm", 18.0), ("fm_ratio", 1.5),
        ("cutoff", 5000.0), ("reso", 0.0), ("env", 4000.0), ("fdecay", 20.0), ("attack", 1.0), ("decay", 3000.0), ("sustain", 100.0),
        ("release", 60.0), ("drive", 7.0), ("cabinet", 7000.0), ("tremolo", 30.0), ("vib_rate", 6.5), ("vibrato", 8.0),
        ("ch_mix", 40.0), ("ch_rate", 5.0), ("reverb", 15.0), ("volume", -8.0)] },
    // a marimba: a sine with an FM knock at 4×, short
    PresetDef { name: "fm marimba", set: &[("wave", 4.0), ("square", 0.0), ("fm", 0.0), ("fm_ratio", 4.0), ("fm_env", 50.0),
        ("fm_decay", 30.0), ("cutoff", 8000.0), ("reso", 0.0), ("env", 0.0), ("decay", 500.0), ("release", 300.0), ("reverb", 25.0),
        ("volume", 4.0)] },
    // the piano, crushed: a sampler from the 80s
    PresetDef { name: "lofi piano", set: &[("wave", 0.0), ("unison", 3.0), ("detune", 4.0), ("width", 50.0), ("o3_wave", 4.0),
        ("square", 40.0), ("sq_oct", 0.0), ("cutoff", 500.0), ("reso", 0.0), ("env", 5000.0), ("fdecay", 350.0), ("decay", 2500.0),
        ("release", 350.0), ("crush", 35.0), ("comp", 20.0), ("reverb", 25.0), ("volume", -3.5)] },
    // --- 2026-11-25: on the Digitakt-style modulation, filters and FX ---
    // a Wurlitzer: its amp's tremolo (a free LFO on the level), brighter played harder
    PresetDef { name: "wurli trem", set: &[("wave", 4.0), ("fm", 12.0), ("fm_ratio", 1.0), ("cutoff", 1200.0), ("sustain", 20.0), ("vel_dest", 10.0),
        ("vel_depth", 40.0), ("l1_dest", 14.0), ("l1_mode", 0.0), ("l1_speed", 20.0), ("l1_depth", -30.0), ("volume", 0.7)] },
    // the minus comb at twice each note (it rings an octave under its cutoff, odd harmonics only) on a short pluck:
    // the hollow, nasal clavinet
    PresetDef { name: "comb clav", set: &[("ftype", 9.0), ("cutoff", 524.0), ("key", 100.0), ("reso", 70.0), ("env", 0.0), ("decay", 500.0),
        ("release", 80.0), ("volume", 4.2)] },
    // a vibraphone: sine bars, the motor's tremolo on the level, a long ring
    PresetDef { name: "vibraphone", set: &[("wave", 4.0), ("o3_wave", 4.0), ("square", 20.0), ("sq_oct", 1.0), ("fm", 8.0), ("fm_ratio", 4.0),
        ("cutoff", 5000.0), ("env", 0.0), ("decay", 2500.0), ("release", 1200.0), ("l1_dest", 14.0), ("l1_mode", 0.0), ("l1_speed", 19.0),
        ("l1_depth", -35.0), ("reverb", 30.0), ("volume", -1.5)] },
    // an organ with percussion: OSC 3 an octave up struck loud and gone in 200 ms (ENV 1 on its level)
    PresetDef { name: "organ perc", set: &[("wave", 4.0), ("o3_wave", 4.0), ("square", 10.0), ("sq_oct", 1.0), ("cutoff", 4000.0), ("env", 0.0),
        ("attack", 5.0), ("decay", 3000.0), ("sustain", 100.0), ("release", 120.0), ("e1_dest", 5.0), ("e1_attack", 0.0), ("e1_decay", 200.0),
        ("e1_sustain", 0.0), ("e1_depth", 70.0), ("volume", -2.0)] },
    // the EQ type lifting the presence of a piano: brighter, closer, without the filter's sweep
    PresetDef { name: "eq piano", set: &[("ftype", 10.0), ("cutoff", 3000.0), ("reso", 70.0), ("env", 0.0), ("decay", 1800.0), ("volume", -2.3)] },

    // 2026-11-25: the e piano through a phaser; a DX-style tine (FM 2 beside FM, very high, very short); the clavinet
    // through a jet flanger; the rock organ with a sine an octave under it (a pedal stop)
    PresetDef { name: "phased rhodes", set: &[("wave", 4.0), ("o3_wave", 4.0), ("square", 15.0), ("fm", 30.0), ("fm_ratio", 1.0),
        ("cutoff", 1200.0), ("reso", 0.0), ("env", 4000.0), ("fdecay", 200.0), ("decay", 2000.0), ("sustain", 15.0), ("release", 300.0),
        ("ph_mix", 70.0), ("ph_rate", 0.4), ("ph_depth", 70.0), ("ph_fb", 30.0), ("reverb", 18.0), ("volume", 5.2)] },
    PresetDef { name: "fm tine", set: &[("wave", 4.0), ("o3_wave", 4.0), ("square", 10.0), ("fm", 10.0), ("fm_ratio", 1.0), ("fm_env", 30.0),
        ("fm_decay", 500.0), ("fm2_route", 1.0), ("fm2_ratio", 14.0), ("fm2_env", 40.0), ("fm2_decay", 25.0), ("cutoff", 6000.0), ("reso", 0.0),
        ("env", 0.0), ("decay", 2200.0), ("sustain", 10.0), ("release", 300.0), ("ch_mix", 30.0), ("reverb", 18.0), ("volume", 2.4)] },
    PresetDef { name: "jet clav", set: &[("pw", 12.0), ("square", 0.0), ("cutoff", 700.0), ("reso", 55.0), ("env", 5000.0), ("fdecay", 120.0),
        ("decay", 700.0), ("sustain", 10.0), ("release", 60.0), ("tight", 120.0), ("presence", 3.0), ("fl_mix", 65.0), ("fl_rate", 0.25),
        ("fl_depth", 70.0), ("fl_fb", -60.0), ("reverb", 10.0), ("volume", 4.9)] },
    PresetDef { name: "pedal organ", set: &[("wave", 4.0), ("o3_wave", 4.0), ("square", 60.0), ("fm", 18.0), ("fm_ratio", 1.5),
        ("cutoff", 5000.0), ("reso", 0.0), ("env", 4000.0), ("fdecay", 20.0), ("attack", 1.0), ("decay", 3000.0), ("sustain", 100.0),
        ("release", 60.0), ("drive", 7.0), ("tight", 40.0), ("presence", 2.0), ("cabinet", 7000.0), ("sub", 45.0), ("sub_wave", 1.0),
        ("ch_mix", 50.0), ("ch_rate", 4.5), ("ch_depth", 35.0), ("reverb", 15.0), ("volume", -9.4)] },

    // 2026-11-25, the fusion subgroup: a suitcase e piano (its stereo tremolo: LFO 1 on pan); a clavinet through an envelope
    // wah; a jazz organ through a rotating speaker (the mod wheel, or a CC 1 column: slow / fast); a driven organ, rotor fast
    PresetDef { name: "suitcase", set: &[("wave", 4.0), ("o3_wave", 4.0), ("square", 15.0), ("fm", 30.0), ("fm_ratio", 1.0),
        ("cutoff", 1200.0), ("reso", 0.0), ("env", 4000.0), ("fdecay", 200.0), ("decay", 2000.0), ("sustain", 15.0), ("release", 300.0),
        ("l1_dest", 15.0), ("l1_mode", 0.0), ("l1_speed", 20.0), ("l1_depth", 70.0), ("reverb", 18.0), ("volume", 3.6)] },
    PresetDef { name: "mutron clav", set: &[("pw", 12.0), ("square", 0.0), ("cutoff", 1500.0), ("reso", 20.0), ("env", 3000.0), ("fdecay", 120.0),
        ("decay", 700.0), ("sustain", 10.0), ("release", 60.0), ("tight", 120.0), ("wah_mix", 100.0), ("wah_sens", 90.0), ("wah_base", 350.0),
        ("wah_range", 3.0), ("wah_reso", 70.0), ("reverb", 10.0), ("volume", 9.4)] },
    PresetDef { name: "jazz organ", set: &[("wave", 4.0), ("o3_wave", 4.0), ("square", 60.0), ("fm", 18.0), ("fm_ratio", 1.5),
        ("cutoff", 5000.0), ("reso", 0.0), ("env", 4000.0), ("fdecay", 20.0), ("attack", 1.0), ("decay", 3000.0), ("sustain", 100.0),
        ("release", 60.0), ("drive", 3.0), ("tight", 80.0), ("cabinet", 7000.0), ("rot_mix", 100.0), ("mw_dest", 31.0), ("mw_depth", 100.0),
        ("reverb", 20.0), ("volume", -7.8)] },
    PresetDef { name: "scream organ", set: &[("wave", 4.0), ("o3_wave", 4.0), ("square", 60.0), ("fm", 18.0), ("fm_ratio", 1.5),
        ("cutoff", 5000.0), ("reso", 0.0), ("env", 4000.0), ("fdecay", 20.0), ("attack", 1.0), ("decay", 3000.0), ("sustain", 100.0),
        ("release", 60.0), ("drive", 14.0), ("tight", 80.0), ("presence", 3.0), ("cabinet", 7000.0), ("rot_mix", 100.0), ("rot_speed", 100.0),
        ("reverb", 15.0), ("volume", -10.4)] },

    // the metronome's (2026-12-15, the RHY page's hits: short, dry, in the middle, their sound up where a kit leaves room): voiced
    // for E5 (note 76, General MIDI's high wood block). A tick: a sine two octaves up, bent by a fast FM 2 (its phase starts with each hit: they are all alike) at the strike, a breath of noise
    PresetDef { name: "tick", set: &[("wave", 4.0), ("square", 0.0), ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("o4_level", 100.0), ("o4_wave", 4.0), ("o4_st", 24.0),
        ("fm", 0.0), ("fm2_route", 1.0), ("fm2_env", 45.0), ("fm2_decay", 12.0), ("fm2_ratio", 3.5), ("noise", 6.0), ("cutoff", 12000.0), ("env", 0.0), ("reso", 0.0), ("base", 1300.0),
        ("attack", 0.0), ("decay", 45.0), ("sustain", 0.0), ("release", 45.0), ("drive", 1.0), ("tight", 400.0), ("mids", 0.0), ("presence", 0.0), ("cabinet", 16000.0), ("reverb", 0.0), ("volume", 6.5)] },
    // a wood block: two sines a tenth and an octave apart (a block's first modes), falling a little as it is struck
    PresetDef { name: "wood block", set: &[("wave", 4.0), ("square", 0.0), ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("o4_level", 60.0), ("o4_wave", 4.0), ("o4_st", 16.0),
        ("p_env", 5.0), ("p_decay", 6.0), ("fm", 0.0), ("fm2_route", 1.0), ("fm2_env", 20.0), ("fm2_decay", 8.0), ("fm2_ratio", 2.5), ("cutoff", 9000.0), ("env", 0.0), ("reso", 0.0), ("base", 300.0),
        ("attack", 0.0), ("decay", 60.0), ("sustain", 0.0), ("release", 60.0), ("drive", 1.0), ("tight", 250.0), ("mids", 0.0), ("presence", 0.0), ("cabinet", 14000.0), ("reverb", 0.0), ("volume", 7.5)] },
    // claves: one pure high tone that rings
    PresetDef { name: "clave", set: &[("wave", 4.0), ("square", 0.0), ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("o4_level", 100.0), ("o4_wave", 4.0), ("o4_st", 23.0),
        ("fm", 0.0), ("cutoff", 12000.0), ("env", 0.0), ("reso", 0.0), ("base", 2000.0), ("attack", 0.0), ("decay", 110.0), ("sustain", 0.0), ("release", 110.0),
        ("drive", 1.0), ("tight", 600.0), ("mids", 0.0), ("presence", 0.0), ("cabinet", 16000.0), ("reverb", 0.0), ("volume", 3.5)] },
    // a click: a few milliseconds of bright noise
    PresetDef { name: "click", set: &[("wave", 4.0), ("square", 0.0), ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("noise", 100.0), ("fm", 0.0), ("cutoff", 6000.0), ("env", 0.0), ("reso", 20.0),
        ("base", 1200.0), ("attack", 0.0), ("decay", 24.0), ("sustain", 0.0), ("release", 24.0), ("drive", 5.0), ("tight", 300.0), ("mids", 0.0), ("presence", 0.0),
        ("cabinet", 16000.0), ("reverb", 0.0), ("volume", 6.0)] },
    // a digital metronome's beep: a steady tone, as long as the note (an octave over it)
    PresetDef { name: "beep", set: &[("wave", 4.0), ("square", 0.0), ("unison", 1.0), ("detune", 0.0), ("width", 0.0), ("o4_level", 100.0), ("o4_wave", 3.0), ("o4_st", 12.0), ("fm", 0.0),
        ("cutoff", 9000.0), ("env", 0.0), ("reso", 0.0), ("base", 900.0), ("attack", 1.0), ("decay", 3000.0), ("sustain", 100.0), ("release", 8.0), ("drive", 1.0), ("tight", 400.0),
        ("mids", 0.0), ("presence", 0.0), ("cabinet", 16000.0), ("reverb", 0.0), ("volume", 1.5)] },

    // 2026-12-16, pads to improvise over for a long time (tabs "pad still": nothing moves; "pad slow": one slow breath): soft on top, levelled on a held Dm9 (example pad_check)
    // organ flutes: 8', 4' and 2 2/3', no tremulant
    PresetDef { name: "still flutes", set: &[("env", 0.0), ("square", 40.0), ("unison", 1.0), ("detune", 0.0),
        ("width", 0.0), ("reso", 0.0), ("tight", 25.0), ("wave", 4.0), ("o3_wave", 4.0), ("sq_oct", 1.0), ("o4_level", 20.0),
        ("o4_wave", 4.0), ("o4_st", 19.0), ("attack", 120.0), ("sustain", 100.0), ("release", 700.0), ("reverb", 45.0),
        ("volume", 1.5)] },
    // stopped pipes, hollow and dark, in a church
    PresetDef { name: "still pipes", set: &[("env", 0.0), ("square", 40.0), ("unison", 1.0), ("detune", 0.0), ("width", 0.0),
        ("reso", 0.0), ("tight", 25.0), ("wave", 14.0), ("o3_wave", 4.0), ("sq_oct", -1.0), ("cutoff", 1500.0),
        ("key", 40.0), ("attack", 200.0), ("sustain", 100.0), ("release", 900.0), ("reverb", 55.0), ("volume", 3.5)] },
    // a harmonium with the box shut
    PresetDef { name: "still reeds", set: &[("env", 0.0), ("square", 45.0), ("unison", 1.0), ("detune", 0.0), ("width", 0.0),
        ("reso", 0.0), ("tight", 25.0), ("wave", 15.0), ("o3_wave", 3.0), ("sq_oct", -1.0), ("ftype", 5.0),
        ("cutoff", 550.0), ("key", 50.0), ("f_space", 0.5), ("attack", 250.0), ("sustain", 100.0), ("release", 700.0),
        ("reverb", 40.0), ("volume", 7.0)] },
    // two reeds a hair apart, the bellows filling and emptying over four bars
    PresetDef { name: "slow harmonium", set: &[("env", 0.0), ("square", 45.0), ("unison", 2.0), ("detune", 1.5),
        ("width", 100.0), ("reso", 0.0), ("tight", 25.0), ("wave", 15.0), ("o3_wave", 3.0), ("sq_oct", 0.0), ("ftype", 5.0),
        ("cutoff", 600.0), ("key", 50.0), ("l1_dest", 10.0), ("l1_shape", 0.0), ("l1_mode", 0.0), ("l1_speed", 0.0),
        ("l1_depth", 7.0), ("attack", 400.0), ("sustain", 100.0), ("release", 900.0), ("reverb", 45.0), ("volume", 7.5)] },
];

pub(crate) static KEYS_ARTS: &[Art] = &[
    // short and detached: the note dies fast and lets go quickly
    Art { name: "staccato", decay: 0.25, sustain: 0.3, release: 0.3, ..PLAIN },
    // a little harder and brighter
    Art { name: "accent", vel: 1.2, cutoff: 1.2, fenv: 1.25, ..PLAIN },
    // quiet and darker
    Art { name: "soft", vel: 0.55, cutoff: 0.7, fenv: 0.6, ..PLAIN },
    // an organ's key click on top of the attack
    Art { name: "percussion", click: 0.5, click_ms: 4.0, click_hz: 2200.0, fenv: 1.4, ..PLAIN },
    // an octave coupler: the same wave an octave up as well
    Art { name: "octave", layer: 0.7, layer_st: 12.0, vel: 0.9, ..PLAIN },
    // struck hard, then drops back quickly to a quiet sustain
    Art { name: "sforzando", vel: 1.3, fenv: 1.5, decay: 0.2, sustain: 0.35, click: 0.12, ..PLAIN },
    // connected: each note held on into the next one (a finger legato), struck a little softer
    Art { name: "legato", release: 4.0, vel: 0.95, fenv: 0.85, ..PLAIN },
];

/// The PRESET list's subgroups (the popup's tabs): each preset in one, the subgroups in the order of their first preset.
pub(crate) static KEYS_GROUPS: super::Groups = &[
    ("early", &["harpsichord", "lute stop", "clavinet", "comb clav", "jet clav"]),
    ("organ", &["church organ", "rock organ", "leslie organ", "organ perc", "pedal organ"]),
    ("piano", &["piano", "e piano", "fm e piano", "lofi piano", "wurli trem", "eq piano", "phased rhodes", "fm tine"]),
    ("mallet", &["music box", "bells", "fm marimba", "vibraphone"]),
    ("fusion", &["suitcase", "mutron clav", "jazz organ", "scream organ"]),
    ("metronome", &["tick", "wood block", "clave", "click", "beep"]),
    ("pad still", &["still flutes", "still pipes", "still reeds"]),
    ("pad slow", &["slow harmonium"]),
];
