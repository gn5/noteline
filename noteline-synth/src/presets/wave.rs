//! Presets and articulations: wave (orchestra, choirs, pads), macro (see `presets/mod.rs`).
//!
//! The wave sound plays its voices through the wavetables, so of an articulation it hears the envelope (attack,
//! decay, sustain, release), the velocity, the filter (cutoff, its envelope, a sweep), pitch (scoop, fall, arp),
//! tremolo, a click and legato; not layer, FM, sync or noise (those are the oscillator sounds'). The macro sound
//! the same; its filter is wide open, so a cutoff under 1 darkens it, and the velocity also pushes TIMBRE.

use super::{Art, PresetDef, PLAIN};

/// The first twelve are the wave sound's tables as they were before presets (songs saved then name them by
/// number: "wave.preset 3" is brass): keep them first and in this order.
pub(crate) static WAVE: &[PresetDef] = &[
    PresetDef { name: "strings", set: &[] },
    PresetDef { name: "slow strings", set: &[("table", 1.0)] },
    PresetDef { name: "pizzicato", set: &[("table", 2.0)] },
    PresetDef { name: "brass", set: &[("table", 3.0)] },
    PresetDef { name: "soft horn", set: &[("table", 4.0)] },
    PresetDef { name: "flute", set: &[("table", 5.0)] },
    PresetDef { name: "clarinet", set: &[("table", 6.0)] },
    PresetDef { name: "oboe", set: &[("table", 7.0)] },
    PresetDef { name: "choir aah", set: &[("table", 8.0)] },
    PresetDef { name: "choir ooh", set: &[("table", 9.0)] },
    PresetDef { name: "voice", set: &[("table", 10.0)] },
    PresetDef { name: "glass pad", set: &[("table", 11.0)] },
    // a big choir for the epic parts: the aah spread wide, a bit brighter, a long hall
    PresetDef { name: "epic choir", set: &[("table", 8.0), ("ensemble", 190.0), ("bright", 20.0), ("morph", 15.0), ("attack", 70.0),
        ("reverb", 60.0), ("ch_mix", 20.0), ("volume", -1.0)] },
    // a dark choir: the ooh closed down towards u, slower, wide, in a long hall
    PresetDef { name: "dark choir", set: &[("table", 9.0), ("ensemble", 160.0), ("bright", -35.0), ("vowel", 20.0), ("morph", -20.0),
        ("attack", 150.0), ("release", 150.0), ("reverb", 60.0), ("volume", -2.5)] },
    // short bowed strings for fast baroque runs: quick bite, quick stop, a little brighter
    PresetDef { name: "staccato str", set: &[("attack", 10.0), ("release", 25.0), ("bright", 25.0), ("morph", 15.0), ("ensemble", 120.0),
        ("reverb", 30.0), ("volume", -2.0)] },
    // a full string section: wider and brighter (by the filter, not by drive), held under the riffs
    PresetDef { name: "epic strings", set: &[("ensemble", 190.0), ("bright", 30.0), ("morph", 25.0), ("attack", 60.0), ("release", 130.0),
        ("reverb", 50.0), ("ch_mix", 15.0), ("volume", -2.5)] },
    // a brass section stab: hard and short, bright, compressed so every hit lands the same
    PresetDef { name: "brass stab", set: &[("table", 3.0), ("attack", 25.0), ("release", 40.0), ("bright", 30.0), ("morph", 25.0),
        ("ensemble", 150.0), ("comp", 40.0), ("reverb", 30.0), ("volume", -1.0)] },
    // a synth pad: the glass pad a little crushed, with echoes
    PresetDef { name: "synth pad", set: &[("table", 11.0), ("crush", 25.0), ("attack", 50.0), ("bright", 15.0), ("ensemble", 150.0),
        ("d_mix", 25.0), ("reverb", 45.0), ("volume", -2.5)] },
    // a chiptune choir: one aah voice, crushed to a few bits at a low sample rate
    PresetDef { name: "8-bit choir", set: &[("table", 8.0), ("crush", 65.0), ("ensemble", 0.0), ("attack", 40.0), ("reverb", 20.0)] },
    // a film horn section: the soft horn doubled wide, swelling in, a long hall
    PresetDef { name: "cinematic horn", set: &[("table", 4.0), ("ensemble", 190.0), ("bright", 15.0), ("morph", 20.0), ("attack", 150.0),
        ("release", 150.0), ("reverb", 55.0), ("ch_mix", 15.0), ("volume", 0.5)] },

    // 2026-12-16, pads to improvise over for a long time (tabs "pad still": nothing moves; "pad slow": one slow breath): soft on top, levelled on a held Dm9 (example pad_check)
    // soft horns without vibrato, one player a part
    PresetDef { name: "still horns", set: &[("table", 4.0), ("ensemble", 0.0), ("vibrato", 0.0), ("bright", -20.0),
        ("attack", 400.0), ("release", 300.0), ("reverb", 45.0), ("volume", -0.5)] },
    // low clarinets, no vibrato
    PresetDef { name: "still winds", set: &[("table", 6.0), ("ensemble", 0.0), ("vibrato", 0.0), ("bright", -90.0),
        ("morph", -50.0), ("attack", 400.0), ("release", 400.0), ("reverb", 50.0), ("volume", -3.5)] },
    // the glass table, closed and still
    PresetDef { name: "still bells", set: &[("table", 11.0), ("ensemble", 0.0), ("vibrato", 0.0), ("bright", -70.0),
        ("morph", -60.0), ("attack", 80.0), ("release", 80.0), ("reverb", 50.0), ("volume", -5.0)] },
    // slow strings far back, one a part, a slow chorus
    PresetDef { name: "slow section", set: &[("table", 1.0), ("ensemble", 0.0), ("vibrato", 20.0), ("bright", -70.0),
        ("morph", -50.0), ("attack", 80.0), ("ch_mix", 15.0), ("reverb", 50.0), ("volume", -5.5)] },
    // oohs, one voice a part, no vibrato: the chord itself rocks them
    PresetDef { name: "slow oohs", set: &[("table", 9.0), ("ensemble", 0.0), ("vibrato", 0.0), ("bright", -80.0),
        ("morph", -100.0), ("attack", 140.0), ("release", 150.0), ("reverb", 50.0), ("volume", -3.0)] },
    // a far choir of aahs, one a part, half closed
    PresetDef { name: "slow choir", set: &[("table", 8.0), ("ensemble", 0.0), ("vibrato", 0.0), ("bright", -80.0),
        ("morph", -100.0), ("vowel", 60.0), ("attack", 220.0), ("release", 180.0), ("reverb", 55.0), ("volume", -7.0)] },
    // the glass table opening over the first seconds, then drifting a little
    PresetDef { name: "slow glass", set: &[("table", 11.0), ("ensemble", 0.0), ("vibrato", 0.0), ("bright", -60.0),
        ("morph", -20.0), ("attack", 110.0), ("reverb", 50.0), ("volume", -5.5)] },
];

pub(crate) static WAVE_ARTS: &[Art] = &[
    // plucked with a finger: no sustain, a bright start that closes fast, a soft thump
    Art { name: "pizzicato", vel: 1.0, attack: 0.02, decay: 0.25, sustain: 0.0, release: 0.4, fenv: 2.5, sweep: -1.5, sweep_ms: 150.0,
        click: 0.06, click_ms: 3.0, click_hz: 900.0, ..PLAIN },
    // short bow strokes: quicker start, quick stop
    Art { name: "staccato", vel: 0.95, attack: 0.2, decay: 0.5, sustain: 0.7, release: 0.2, ..PLAIN },
    // an accented, separated note: louder, a hard start, brighter, then it settles
    Art { name: "marcato", vel: 1.2, attack: 0.15, decay: 0.4, sustain: 0.85, release: 0.5, fenv: 2.0, sweep: -0.7, sweep_ms: 250.0, ..PLAIN },
    // a sudden loud start that drops right back (sfz-p): bright, then quiet and darker
    Art { name: "sforzando", vel: 1.15, attack: 0.1, decay: 0.3, sustain: 0.35, fenv: 2.5, sweep: -1.2, sweep_ms: 300.0, ..PLAIN },
    // the note swells in slowly and opens up as it does
    Art { name: "swell", vel: 1.1, attack: 3.0, cutoff: 0.6, sweep: 1.2, sweep_ms: 900.0, ..PLAIN },
    // slurred: a note still sounding slides over to the next one, no new attack
    Art { name: "legato", legato: true, glide_ms: 70.0, ..PLAIN },
    // tremolo bowing: fast repeated strokes on the note
    Art { name: "tremolo", attack: 0.3, trem: 0.65, trem_hz: 14.0, ..PLAIN },
    // a baroque trill: the note and a whole tone above in turn
    Art { name: "trill", vel: 0.85, attack: 0.6, arp: &[0, 2], arp_ms: 65.0, ..PLAIN },
];

pub(crate) static MACRO: &[PresetDef] = &[
    // the macro sound as it was: a folded sine, a little movement
    PresetDef { name: "classic", set: &[] },
    // a harpsichord: a bright string plucked near the bridge, damped on release
    PresetDef { name: "harpsichord", set: &[("model", 3.0), ("timbre", 85.0), ("color", 12.0), ("move", 10.0), ("decay", 3000.0),
        ("sustain", 100.0), ("release", 250.0), ("d_mix", 0.0), ("reverb", 25.0), ("volume", 2.5)] },
    // a kalimba / mallet: FM at 7:1, a bright tine that fades fast into a pure tone
    PresetDef { name: "kalimba", set: &[("model", 2.0), ("timbre", 0.0), ("color", 100.0), ("move", 55.0), ("decay", 350.0),
        ("sustain", 0.0), ("release", 300.0), ("d_mix", 15.0), ("reverb", 30.0), ("volume", 3.0)] },
    // a screaming sync lead: the hidden oscillator tears down as the note starts, glide between notes
    PresetDef { name: "sync scream", set: &[("model", 4.0), ("timbre", 45.0), ("color", 25.0), ("move", 40.0), ("decay", 700.0),
        ("sustain", 85.0), ("release", 150.0), ("glide", 40.0), ("d_mix", 25.0), ("comp", 30.0), ("volume", 3.0)] },
    // a supersaw pad: seven saws spread wide with the octave above, long release, a big hall
    PresetDef { name: "supersaw pad", set: &[("model", 5.0), ("timbre", 55.0), ("color", 35.0), ("move", 0.0), ("decay", 3000.0),
        ("sustain", 100.0), ("release", 1500.0), ("d_mix", 15.0), ("reverb", 50.0), ("volume", -3.0)] },
    // a phase distortion lead: the resonant shape sweeping down over each note, a little glide
    PresetDef { name: "phase lead", set: &[("model", 1.0), ("timbre", 50.0), ("color", 50.0), ("move", 35.0), ("decay", 500.0),
        ("sustain", 75.0), ("release", 150.0), ("glide", 30.0), ("d_mix", 25.0), ("volume", 1.5)] },
    // a fold bass: a snarl on the attack folding back to a round tone, short, dry, compressed
    PresetDef { name: "fold bass", set: &[("model", 0.0), ("timbre", 30.0), ("color", 50.0), ("move", 50.0), ("decay", 250.0),
        ("sustain", 50.0), ("release", 80.0), ("d_mix", 0.0), ("reverb", 5.0), ("comp", 40.0), ("volume", -2.0)] },
    // an 8-bit lead: a plain square, crushed to a few bits
    PresetDef { name: "8-bit lead", set: &[("model", 4.0), ("timbre", 0.0), ("color", 100.0), ("move", 0.0), ("crush", 60.0),
        ("decay", 300.0), ("sustain", 80.0), ("release", 60.0), ("d_mix", 20.0), ("reverb", 15.0), ("volume", -4.5)] },
    // an FM bell: 3.5:1, bright strike fading to a long ring
    PresetDef { name: "fm bell", set: &[("model", 2.0), ("timbre", 25.0), ("color", 62.0), ("move", 45.0), ("decay", 2500.0),
        ("sustain", 0.0), ("release", 2000.0), ("d_mix", 15.0), ("reverb", 45.0), ("volume", -3.5)] },

    // 2026-12-16, pads to improvise over for a long time (tabs "pad still": nothing moves; "pad slow": one slow breath): soft on top, levelled on a held Dm9 (example pad_check)
    // a folded sine, folded very little
    PresetDef { name: "still fold", set: &[("move", 0.0), ("d_mix", 0.0), ("model", 0.0), ("timbre", 14.0), ("color", 50.0),
        ("attack", 600.0), ("sustain", 100.0), ("release", 1600.0), ("reverb", 40.0), ("volume", -5.0)] },
    // a sine leaning a little towards a saw
    PresetDef { name: "still phase", set: &[("move", 0.0), ("d_mix", 0.0), ("model", 1.0), ("timbre", 22.0), ("color", 0.0),
        ("attack", 700.0), ("sustain", 100.0), ("release", 1600.0), ("reverb", 45.0), ("volume", -5.0)] },
    // FM at 1:1, a warm, plain tone
    PresetDef { name: "still fm", set: &[("move", 0.0), ("d_mix", 0.0), ("model", 2.0), ("timbre", 28.0), ("color", 12.0),
        ("attack", 500.0), ("sustain", 100.0), ("release", 1500.0), ("reverb", 40.0), ("volume", -3.5)] },
    // the fold opens as the chord fades in and settles over the next seconds
    PresetDef { name: "slow fold", set: &[("move", 14.0), ("d_mix", 0.0), ("model", 0.0), ("timbre", 8.0), ("color", 60.0),
        ("decay", 3000.0), ("attack", 1800.0), ("sustain", 65.0), ("release", 2000.0), ("reverb", 50.0), ("volume", -2.5)] },
];

pub(crate) static MACRO_ARTS: &[Art] = &[
    // short and clipped
    Art { name: "staccato", decay: 0.4, sustain: 0.5, release: 0.3, ..PLAIN },
    // louder (and so brighter: the velocity pushes TIMBRE)
    Art { name: "accent", vel: 1.2, ..PLAIN },
    // slurred: a note still sounding slides over to the next one, no new attack (shred runs)
    Art { name: "legato", legato: true, glide_ms: 40.0, ..PLAIN },
    // slides up into the note from three semitones under
    Art { name: "slide in", scoop: -3.0, scoop_ms: 80.0, ..PLAIN },
    // played gently: quieter and rounder
    Art { name: "soft", vel: 0.55, cutoff: 0.4, ..PLAIN },
    // muffled: the top taken off
    Art { name: "dark", cutoff: 0.12, vel: 1.1, ..PLAIN },
    // the pitch drops five semitones as the note is let go
    Art { name: "fall", fall: 5.0, release: 2.0, ..PLAIN },
    // a trill: the note and a whole tone above in turn
    Art { name: "trill", arp: &[0, 2], arp_ms: 55.0, ..PLAIN },
];

/// The PRESET list's subgroups (the popup's tabs): each preset in one, the subgroups in the order of their first preset.
pub(crate) static WAVE_GROUPS: super::Groups = &[
    ("strings", &["strings", "slow strings", "pizzicato", "staccato str", "epic strings"]),
    ("brass", &["brass", "soft horn", "brass stab", "cinematic horn"]),
    ("winds", &["flute", "clarinet", "oboe"]),
    ("choir", &["choir aah", "choir ooh", "voice", "epic choir", "dark choir", "8-bit choir"]),
    ("pad", &["glass pad", "synth pad"]),
    ("pad still", &["still horns", "still winds", "still bells"]),
    ("pad slow", &["slow section", "slow oohs", "slow choir", "slow glass"]),
];
pub(crate) static MACRO_GROUPS: super::Groups = &[
    ("lead", &["classic", "sync scream", "phase lead", "8-bit lead"]),
    ("pluck", &["harpsichord", "kalimba", "fm bell"]),
    ("pad", &["supersaw pad"]),
    ("bass", &["fold bass"]),
    ("pad still", &["still fold", "still phase", "still fm"]),
    ("pad slow", &["slow fold"]),
];
