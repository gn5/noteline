//! Presets: the multi sound (2026-11-28). The multisample is the sound; these only shape it, as an Elektron's sound
//! presets do over a sample: open and plain first, then envelopes, filters, colour and space. MULTI is kept through a
//! preset change (it isn't one of these settings).

use super::PresetDef;

pub(crate) static MULTI: &[PresetDef] = &[
    // the samples as they are
    PresetDef { name: "init", set: &[] },
    // plucked: let go of the sustain, a short decay
    PresetDef { name: "pluck", set: &[("decay", 450.0), ("sustain", 0.0), ("release", 180.0)] },
    // a slow swell and a long tail
    PresetDef { name: "swell", set: &[("attack", 900.0), ("release", 1800.0), ("reverb", 35.0)] },
    // the high end taken off, opened a little by the velocity
    PresetDef { name: "dark", set: &[("cutoff", 1400.0), ("reso", 10.0), ("env", 1500.0), ("fdecay", 600.0), ("key", 50.0)] },
    // a filter that closes behind each note, resonant
    PresetDef { name: "sweep", set: &[("cutoff", 500.0), ("reso", 55.0), ("env", 6000.0), ("fdecay", 700.0), ("key", 30.0)] },
    // old tape: drifting pitch, a wobbling BBD echo, a little crunch
    PresetDef { name: "tape", set: &[("dr_pitch", 35.0), ("dr_speed", 20.0), ("cutoff", 6500.0), ("d_mix", 25.0), ("d_fb", 35.0),
        ("bbd_tone", 40.0), ("bbd_wow", 45.0), ("od", 15.0)] },
    // lo-fi: fewer bits and a lower rate, after the filter
    PresetDef { name: "lofi", set: &[("bits", 45.0), ("srr", 40.0), ("cutoff", 7000.0)] },
    // played backwards, swelling into the next note
    PresetDef { name: "reverse", set: &[("s_dir", 1.0), ("s_start", 40.0), ("attack", 60.0), ("release", 600.0), ("reverb", 30.0)] },
    // wide and far: chorus, the hall
    PresetDef { name: "space", set: &[("ch_mix", 45.0), ("ch_rate", 0.6), ("ch_depth", 55.0), ("reverb", 55.0), ("release", 900.0)] },

    // 2026-12-16, pads to improvise over for a long time (tabs "pad still": nothing moves; "pad slow": one slow breath): soft on top, levelled on a held Dm9 (example pad_check)
    // any sample held: looped if its pack doesn't, faded in, the top off
    PresetDef { name: "still", set: &[("s_loop", 3.0), ("ftype", 0.0), ("cutoff", 2600.0), ("key", 30.0), ("attack", 500.0),
        ("sustain", 100.0), ("release", 1500.0), ("reverb", 35.0), ("volume", 6.0)] },
    // the same behind a four-pole filter: only the body is left
    PresetDef { name: "still dark", set: &[("s_loop", 3.0), ("ftype", 5.0), ("cutoff", 900.0), ("key", 50.0),
        ("f_space", 0.75), ("attack", 800.0), ("sustain", 100.0), ("release", 1800.0), ("reverb", 45.0), ("volume", 7.0)] },
    // held, the filter opening and closing once in four bars
    PresetDef { name: "slow", set: &[("s_loop", 3.0), ("ftype", 5.0), ("cutoff", 1300.0), ("key", 40.0), ("l1_dest", 10.0),
        ("l1_shape", 0.0), ("l1_mode", 0.0), ("l1_speed", 0.0), ("l1_depth", 10.0), ("attack", 800.0), ("sustain", 100.0),
        ("release", 1800.0), ("reverb", 45.0), ("volume", 6.5)] },
    // held, dark, with dark echoes and a long room behind
    PresetDef { name: "slow haze", set: &[("s_loop", 3.0), ("ftype", 5.0), ("cutoff", 1100.0), ("key", 40.0),
        ("d_mix", 25.0), ("d_fb", 45.0), ("bbd_tone", 30.0), ("l1_dest", 10.0), ("l1_shape", 0.0), ("l1_mode", 0.0),
        ("l1_speed", 0.0), ("l1_depth", 8.0), ("attack", 1200.0), ("sustain", 100.0), ("release", 2500.0), ("reverb", 60.0),
        ("volume", 6.0)] },
];

pub(crate) static MULTI_GROUPS: super::Groups = &[
    ("plain", &["init", "pluck", "swell"]),
    ("filter", &["dark", "sweep"]),
    ("colour", &["tape", "lofi", "reverse"]),
    ("space", &["space"]),
    ("pad still", &["still", "still dark"]),
    ("pad slow", &["slow", "slow haze"]),
];
