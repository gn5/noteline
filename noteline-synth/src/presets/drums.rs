//! Presets and articulations: drums (see `presets/mod.rs`).
//!
//! A kit preset sets each kind's LEVEL / TUNE / DECAY / DRIVE / DELAY, the kick's PUNCH and the snare's SNAP, then
//! the kit's amp (DRIVE, TONE), its delay and its mix. Articulations on drums only touch the hit: velocity, decay,
//! tuning, a click on top, and grace hits before it (flam, drag, buzz).

use super::{Art, PresetDef, PLAIN};

pub(crate) static DRUMS: &[PresetDef] = &[
    // the kit as it was: a rounded rock / metal kit, some room
    PresetDef { name: "classic", set: &[] },
    // triggered metal: a clicky, short kick that keeps up with double-kick runs, a cracking snare, short hats, dry
    PresetDef { name: "tight metal", set: &[
        ("kick_level", 1.0), ("kick_tune", 2.0), ("kick_decay", 55.0), ("kick_punch", 150.0), ("kick_drive", 15.0),
        ("snare_tune", 1.0), ("snare_decay", 70.0), ("snare_snap", 140.0), ("snare_drive", 25.0),
        ("tom_decay", 80.0), ("hat_level", -2.0), ("hat_decay", 60.0), ("ride_decay", 70.0),
        ("china_decay", 80.0), ("crash_decay", 80.0),
        ("drive", 1.8), ("tone", 14000.0), ("reverb", 35.0), ("comp", 25.0), ("volume", -8.0),
    ] },
    // arena / epic: a big room, lower and longer toms, crashes that ring on
    PresetDef { name: "arena", set: &[
        ("kick_tune", -2.0), ("kick_decay", 130.0), ("snare_tune", -1.0), ("snare_decay", 140.0),
        ("tom_level", 2.0), ("tom_tune", -2.0), ("tom_decay", 190.0), ("ride_decay", 140.0),
        ("china_decay", 150.0), ("crash_level", 1.0), ("crash_decay", 170.0),
        ("reverb", 185.0), ("comp", 30.0), ("volume", -3.0),
    ] },
    // industrial: everything driven, a dark distorted amp, a low clap that cuts, hard compression
    PresetDef { name: "industrial", set: &[
        ("kick_drive", 60.0), ("kick_decay", 120.0), ("kick_punch", 120.0),
        ("snare_tune", -3.0), ("snare_drive", 70.0), ("clap_level", 2.0), ("clap_tune", -2.0), ("clap_drive", 50.0),
        ("tom_drive", 40.0), ("hat_drive", 45.0), ("hat_decay", 80.0), ("china_drive", 40.0), ("crash_drive", 30.0),
        ("drive", 6.0), ("tone", 5500.0), ("reverb", 60.0), ("comp", 30.0), ("volume", -13.0),
    ] },
    // 8-bit / chip: short, crushed through a hard amp and a dull speaker, like a console's noise channel
    PresetDef { name: "8-bit chip", set: &[
        ("kick_tune", 4.0), ("kick_decay", 50.0), ("kick_punch", 180.0), ("kick_drive", 80.0),
        ("snare_tune", 3.0), ("snare_decay", 50.0), ("snare_snap", 160.0), ("snare_drive", 90.0),
        ("tom_decay", 60.0), ("tom_drive", 80.0), ("hat_decay", 45.0), ("hat_drive", 90.0), ("hat_level", -3.0),
        ("ride_decay", 50.0), ("china_decay", 45.0), ("crash_decay", 45.0), ("crash_drive", 80.0),
        ("drive", 9.0), ("tone", 10000.0), ("reverb", 15.0), ("volume", -9.0),
    ] },
    // blast beats: a very short kick and snare so 16ths at speed stay apart, the hats and ride back
    PresetDef { name: "blast beat", set: &[
        ("kick_tune", 3.0), ("kick_decay", 40.0), ("kick_punch", 130.0), ("kick_level", 1.5),
        ("snare_tune", 2.0), ("snare_decay", 45.0), ("snare_snap", 120.0), ("snare_level", 1.0),
        ("hat_level", -6.0), ("hat_decay", 50.0), ("ride_level", -4.0), ("crash_decay", 90.0),
        ("drive", 1.6), ("reverb", 45.0), ("comp", 30.0), ("volume", -3.0),
    ] },
    // synthwave / 80s: a big, low snare and clap with an echo, deep toms, a large room, pumped by the compressor
    PresetDef { name: "synthwave 80s", set: &[
        ("kick_decay", 110.0), ("kick_punch", 80.0), ("snare_tune", -2.0), ("snare_decay", 220.0), ("snare_delay", 30.0),
        ("clap_level", 1.0), ("clap_decay", 170.0), ("clap_delay", 30.0), ("tom_tune", -3.0), ("tom_decay", 160.0),
        ("tom_delay", 20.0), ("hat_delay", 12.0), ("d_time", 2.0), ("d_fb", 40.0),
        ("tone", 12000.0), ("reverb", 170.0), ("comp", 65.0), ("volume", -1.5),
    ] },
    // doom: tuned way down, slow decays, everything rings into a big dark room
    PresetDef { name: "doom", set: &[
        ("kick_tune", -4.0), ("kick_decay", 200.0), ("kick_punch", 70.0),
        ("snare_tune", -4.0), ("snare_decay", 170.0), ("tom_tune", -4.0), ("tom_decay", 220.0),
        ("ride_tune", -2.0), ("ride_decay", 160.0), ("china_tune", -3.0), ("china_decay", 200.0),
        ("crash_tune", -3.0), ("crash_decay", 250.0),
        ("drive", 2.5), ("tone", 9000.0), ("reverb", 150.0), ("comp", 25.0), ("volume", -7.0),
    ] },
    // drum machine: a long boomy kick, clap up front, longer hats, little room
    PresetDef { name: "808 machine", set: &[
        ("kick_tune", -2.0), ("kick_decay", 260.0), ("kick_punch", 50.0), ("snare_level", -3.0),
        ("clap_level", 3.0), ("hat_decay", 120.0), ("bell_level", 2.0),
        ("drive", 1.2), ("reverb", 60.0), ("volume", 1.0),
    ] },
    // --- these use the kit's CRUSH ---
    // the classic kit through a lo-fi sampler: fewer bits, a lower rate
    PresetDef { name: "lofi crush", set: &[("crush", 45.0), ("tone", 9000.0), ("reverb", 60.0), ("volume", -1.0)] },
    // the 8-bit kit crushed further: a console's noise channel
    PresetDef { name: "8-bit crushed", set: &[
        ("kick_tune", 4.0), ("kick_decay", 50.0), ("kick_punch", 180.0), ("kick_drive", 80.0),
        ("snare_tune", 3.0), ("snare_decay", 50.0), ("snare_snap", 160.0), ("snare_drive", 90.0),
        ("tom_decay", 60.0), ("tom_drive", 80.0), ("hat_decay", 45.0), ("hat_drive", 90.0), ("hat_level", -3.0),
        ("ride_decay", 50.0), ("china_decay", 45.0), ("crash_decay", 45.0), ("crash_drive", 80.0),
        ("drive", 9.0), ("tone", 10000.0), ("crush", 65.0), ("reverb", 15.0), ("volume", -9.0),
    ] },
    // tight metal with a little crush: sharper, more machine
    PresetDef { name: "crushed metal", set: &[
        ("kick_level", 1.0), ("kick_tune", 2.0), ("kick_decay", 55.0), ("kick_punch", 150.0), ("kick_drive", 15.0),
        ("snare_tune", 1.0), ("snare_decay", 70.0), ("snare_snap", 140.0), ("snare_drive", 25.0),
        ("tom_decay", 80.0), ("hat_level", -2.0), ("hat_decay", 60.0), ("ride_decay", 70.0),
        ("china_decay", 80.0), ("crash_decay", 80.0),
        ("drive", 1.8), ("tone", 14000.0), ("crush", 25.0), ("reverb", 35.0), ("comp", 25.0), ("volume", -8.0),
    ] },
    // --- 2026-11-24 ---
    // tight metal with the kick's beater click (it cuts through fast double kicks) and cymbals that choke each other
    PresetDef { name: "click metal", set: &[
        ("kick_level", 1.0), ("kick_tune", 2.0), ("kick_decay", 50.0), ("kick_punch", 150.0), ("kick_drive", 15.0), ("kick_click", 70.0),
        ("snare_tune", 1.0), ("snare_decay", 70.0), ("snare_snap", 140.0), ("snare_drive", 25.0),
        ("tom_decay", 80.0), ("hat_level", -2.0), ("hat_decay", 60.0), ("ride_decay", 70.0),
        ("china_decay", 80.0), ("crash_decay", 80.0), ("choke", 1.0),
        ("drive", 1.8), ("tone", 14000.0), ("reverb", 35.0), ("comp", 25.0), ("volume", -8.0),
    ] },
    // 2026-11-25, the fusion subgroup: a jazz-fusion kit: a higher, rounder kick, a crisp snare with plenty of snap, toms tuned up and
    // ringing, the ride forward, a medium room
    PresetDef { name: "fusion kit", set: &[
        ("kick_tune", 3.0), ("kick_decay", 70.0), ("kick_punch", 70.0), ("snare_tune", 2.0), ("snare_decay", 80.0), ("snare_snap", 130.0),
        ("tom_tune", 4.0), ("tom_decay", 110.0), ("ride_level", 2.0), ("ride_decay", 140.0), ("hat_decay", 80.0), ("crash_decay", 120.0),
        ("tone", 14000.0), ("reverb", 60.0), ("comp", 35.0), ("volume", -3.1),
    ] },

];

pub(crate) static DRUMS_ARTS: &[Art] = &[
    // ghost: a light tap between the backbeats, shorter
    Art { name: "ghost", vel: 0.3, decay: 0.7, ..PLAIN },
    // accent: hit harder, with a stick click on top
    Art { name: "accent", vel: 1.2, click: 0.15, ..PLAIN },
    // flam: one soft grace hit just before the stroke
    Art { name: "flam", flam: 1, flam_ms: 22.0, flam_vel: 0.45, ..PLAIN },
    // drag: two quick grace hits (a ruff) before the stroke
    Art { name: "drag", flam: 2, flam_ms: 28.0, flam_vel: 0.4, ..PLAIN },
    // buzz: a press roll, a run of quick soft bounces into the stroke
    Art { name: "buzz", vel: 0.9, decay: 0.7, flam: 6, flam_ms: 14.0, flam_vel: 0.35, ..PLAIN },
    // rim: the stick catching the rim: a crack on top, higher and a little shorter
    Art { name: "rim", vel: 1.05, pitch: 4.0, decay: 0.8, click: 0.9, ..PLAIN },
    // choke: grabbed right after the hit (cymbals stopped short; on drums a dead, muffled hit)
    Art { name: "choke", decay: 0.12, ..PLAIN },
    // soft: a lighter touch, a hair lower, the same length
    Art { name: "soft", vel: 0.6, pitch: -0.5, ..PLAIN },
];

/// The PRESET (KIT) list's subgroups (the popup's tabs): each kit in one, the subgroups in the order of their first kit.
pub(crate) static DRUMS_GROUPS: super::Groups = &[
    ("rock", &["classic", "arena"]),
    ("metal", &["tight metal", "blast beat", "doom", "crushed metal", "click metal"]),
    ("electronic", &["industrial", "synthwave 80s", "808 machine"]),
    ("lofi", &["8-bit chip", "lofi crush", "8-bit crushed"]),
    ("fusion", &["fusion kit"]),
];
