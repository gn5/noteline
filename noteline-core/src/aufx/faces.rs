//! The faces: each plugin's window as it is laid out, in face units (the window drawn 900 wide), copied from the
//! plugin's own window (`NOTELINE_AU=shot` saves it; nothing of it is kept: no logo or picture, only where things are).

use super::reads;
use super::{Ctl, Face, Kind, Look, Machine, Plate, Style};

const fn knob(param: &'static str, label: &'static str, x: f32, y: f32, r: f32) -> Ctl { Ctl { param, label, x, y, r, kind: Kind::Knob, alt: None } }
const fn ctl(param: &'static str, label: &'static str, x: f32, y: f32, r: f32, kind: Kind) -> Ctl { Ctl { param, label, x, y, r, kind, alt: None } }
const fn alt(c: Ctl, sync: &'static str, other: &'static str) -> Ctl { Ctl { alt: Some((sync, other)), ..c } }
const fn plate(x: f32, y: f32, w: f32, h: f32, fill: u32, edge: u32, title: &'static str) -> Plate {
    let _ = (fill, edge);   // the plugin's own colours are not used: every plate is the same grey
    Plate { x, y, w, h, fill: Some(0x1c2024), edge: Some(0x343a40), r: 14.0, title }
}
const fn flat(p: Plate, r: f32) -> Plate { Plate { r, ..p } }

/// Every face is drawn in Noteline's own look (2026-12-17, for the public release): only where each plugin keeps its controls is
/// taken from its window, never its colours, knobs or lettering.
const NEUTRAL: Look = Look { style: Style::Disc, back: 0x101214, text: 0xe8e8e8, value: 0x9fd8e0, dim: 0x80868c, accent: 0x4ad8e0,
    knob: 0x000000, pointer: 0xffffff, ring: None, big_fill: None };

static SUPERMASSIVE: Face = Face {
    id: "aufx:sMas:oDin", title: ("Valhalla", "Supermassive", 30.0, 50.0), w: 900.0, h: 405.0,
    look: NEUTRAL,
    plates: &[
        plate(27.0, 93.0, 121.0, 263.0, 0x3b33b4, 0x6a62e0, ""), plate(165.0, 93.0, 340.0, 263.0, 0x3b33b4, 0x6a62e0, ""),
        plate(521.0, 93.0, 121.0, 263.0, 0x3b33b4, 0x6a62e0, ""), plate(658.0, 93.0, 100.0, 263.0, 0x3b33b4, 0x6a62e0, "MOD"),
        plate(774.0, 93.0, 100.0, 263.0, 0x3b33b4, 0x6a62e0, "EQ"),
    ],
    marks: &[("MODE:", 30.0, 386.0, 0, false, false), ("PRESET:", 445.0, 386.0, 0, false, false)],
    ctls: &[
        knob("Mix", "MIX", 88.0, 165.0, 30.0), knob("Width", "WIDTH", 88.0, 291.0, 30.0),
        alt(knob("Delay_Ms", "DELAY", 258.0, 205.0, 68.0), "DelaySync", "DelayNote"), knob("DelayWarp", "WARP", 412.0, 205.0, 68.0),
        ctl("DelaySync", "", 250.0, 336.0, 0.0, Kind::Pill(0.0)), ctl("Clear", "CLEAR", 412.0, 336.0, 0.0, Kind::Button(140.0)),
        knob("Feedback", "FEEDBACK", 581.0, 165.0, 30.0), knob("Density", "DENSITY", 581.0, 291.0, 30.0),
        knob("ModRate", "Rate", 708.0, 186.0, 25.0), knob("ModDepth", "Depth", 708.0, 296.0, 25.0),
        knob("HighCut", "High", 823.0, 186.0, 25.0), knob("LowCut", "Low", 823.0, 296.0, 25.0),
        ctl("Mode", "", 107.0, 386.0, 0.0, Kind::Pick(370.0, false)), ctl("#preset", "", 672.0, 386.0, 0.0, Kind::Pick(850.0, true)),
        ctl("#on", "", 640.0, 47.0, 0.0, Kind::Toggle("ON")),
    ],
    reads: reads::SUPERMASSIVE, hide: &["Reserved"], words: false, meters: [(740.0, 30.0), (740.0, 52.0)], machine: None,
};

static DELAY: Face = Face {
    id: "aufx:dLay:oDin", title: ("Valhalla", "Delay", 25.0, 47.0), w: 900.0, h: 350.0,
    look: NEUTRAL,
    plates: &[
        plate(25.0, 82.0, 103.0, 225.0, 0x3f6b14, 0x5f8f2e, ""), plate(143.0, 82.0, 214.0, 225.0, 0x3f6b14, 0x5f8f2e, ""),
        plate(372.0, 82.0, 103.0, 225.0, 0x3f6b14, 0x5f8f2e, ""), plate(490.0, 82.0, 85.0, 225.0, 0x2f4f12, 0x4f7426, "COLOR"),
        plate(590.0, 82.0, 85.0, 225.0, 0x2f4f12, 0x4f7426, "DIFF"), plate(690.0, 82.0, 85.0, 225.0, 0x2f4f12, 0x4f7426, "MOD"),
        plate(790.0, 82.0, 85.0, 225.0, 0x2f4f12, 0x4f7426, "EQ"),
    ],
    marks: &[("MODE:", 25.0, 334.0, 0, false, false), ("ERA:", 297.0, 334.0, 0, false, false), ("PRESET:", 500.0, 334.0, 0, false, false)],
    ctls: &[
        knob("Mix", "MIX", 77.0, 143.0, 25.0), knob("DelayStyle", "STYLE", 77.0, 250.0, 25.0),
        alt(knob("DelayL_Ms", "DELAY", 202.0, 160.0, 38.0), "DelayLSync", "DelayLNote"), knob("DelaySpread", "SPREAD", 298.0, 148.0, 37.0),
        ctl("DelayLSync", "", 205.0, 236.0, 0.0, Kind::Pill(0.0)),
        ctl("TapA", "TapA", 182.0, 290.0, 0.0, Kind::Toggle("ON")), ctl("TapB", "TapB", 229.0, 290.0, 0.0, Kind::Toggle("ON")),
        ctl("TapC", "TapC", 277.0, 290.0, 0.0, Kind::Toggle("ON")), ctl("TapD", "TapD", 323.0, 290.0, 0.0, Kind::Toggle("ON")),
        knob("Feedback", "FEEDBACK", 423.0, 143.0, 25.0), knob("Width", "WIDTH", 423.0, 255.0, 25.0),
        knob("DriveIn", "Drive", 533.0, 162.0, 20.0), knob("Age", "Age", 533.0, 258.0, 20.0),
        knob("Diffusion", "Amount", 633.0, 162.0, 20.0), knob("DiffSize", "Size", 633.0, 258.0, 20.0),
        knob("Wow", "Wow", 733.0, 158.0, 20.0), knob("Flutter", "Flutter", 733.0, 258.0, 20.0),
        knob("HighCut", "High", 833.0, 158.0, 20.0), knob("LowCut", "Low", 833.0, 258.0, 20.0),
        ctl("Mode", "", 92.0, 334.0, 0.0, Kind::Pick(231.0, false)), ctl("Era", "", 345.0, 334.0, 0.0, Kind::Pick(440.0, false)),
        ctl("#preset", "", 705.0, 334.0, 0.0, Kind::Pick(860.0, true)),
        ctl("#on", "", 560.0, 45.0, 0.0, Kind::Toggle("ON")),
    ],
    reads: reads::DELAY, hide: &["Reserved"], words: false, meters: [(740.0, 28.0), (740.0, 50.0)], machine: None,
};

static PLATE: Face = Face {
    id: "aufx:plat:oDin", title: ("Valhalla", "Plate", 30.0, 50.0), w: 900.0, h: 405.0,
    look: NEUTRAL,
    plates: &[
        plate(27.0, 93.0, 120.0, 263.0, 0x1f4f8c, 0, ""), plate(168.0, 93.0, 220.0, 263.0, 0x1f4f8c, 0, ""),
        plate(410.0, 93.0, 120.0, 263.0, 0x24436b, 0, ""), plate(552.0, 93.0, 206.0, 263.0, 0x2a3b52, 0, "EQ"),
        plate(780.0, 93.0, 95.0, 263.0, 0x2a3b52, 0, "MOD"),
    ],
    marks: &[("MODE:", 30.0, 384.0, 0, false, false), ("PRESETS:", 415.0, 384.0, 0, false, false)],
    ctls: &[
        knob("Mix", "MIX", 88.0, 165.0, 30.0), knob("PreDelay", "PREDELAY", 88.0, 291.0, 30.0),
        knob("Decay", "DECAY", 278.0, 222.0, 88.0),
        knob("Size", "SIZE", 470.0, 165.0, 30.0), knob("Width", "WIDTH", 470.0, 291.0, 30.0),
        knob("LowEQFreq", "LowFreq", 603.0, 186.0, 25.0), knob("HighEQFreq", "HighFreq", 703.0, 186.0, 25.0),
        knob("LowEQGain", "LowGain", 603.0, 293.0, 25.0), knob("HighEQGain", "HighGain", 703.0, 293.0, 25.0),
        knob("ModRate", "Rate", 823.0, 186.0, 25.0), knob("ModDepth", "Depth", 823.0, 293.0, 25.0),
        ctl("Type", "", 105.0, 384.0, 0.0, Kind::Pick(0.0, false)), ctl("#preset", "", 663.0, 384.0, 0.0, Kind::Pick(843.0, true)),
        ctl("#on", "", 560.0, 47.0, 0.0, Kind::Toggle("ON")),
    ],
    reads: reads::PLATE, hide: &["Reserved"], words: false, meters: [(740.0, 30.0), (740.0, 52.0)], machine: None,
};

static FUTUREVERB: Face = Face {
    id: "aufx:Hero:oDin", title: ("Valhalla", "FutureVerb", 22.0, 43.0), w: 900.0, h: 330.0,
    look: NEUTRAL,
    plates: &[
        plate(22.0, 77.0, 78.0, 206.0, 0, 0x5ae08a, ""), plate(115.0, 77.0, 280.0, 206.0, 0, 0x5ae0b0, "ECHO"),
        plate(410.0, 77.0, 280.0, 206.0, 0, 0x4ad8e0, "REVERB"), plate(705.0, 77.0, 82.0, 206.0, 0, 0x4ab8f0, "MOD"),
        plate(797.0, 77.0, 82.0, 206.0, 0, 0x4aa0ff, "EQ"),
        flat(plate(410.0, 35.0, 280.0, 22.0, 0, 0x4ad8e0, ""), 10.0),
    ],
    marks: &[("ECHO MODE:", 22.0, 311.0, 0, false, false), ("REVERB MODE:", 410.0, 311.0, 0, false, false), ("COLOR:", 710.0, 311.0, 0, false, false)],
    ctls: &[
        knob("Mix", "MIX", 61.0, 132.0, 22.0), knob("Width", "WIDTH", 61.0, 230.0, 22.0),
        alt(knob("Echo_Ms", "Delay", 185.0, 180.0, 48.0), "EchoSync", "EchoNote"), ctl("EchoSync", "", 185.0, 270.0, 0.0, Kind::Pill(0.0)),
        knob("EchoFeedback", "Feedback", 282.0, 150.0, 18.0), knob("EchoLevel", "Level", 350.0, 150.0, 18.0),
        knob("EchoDrive", "Drive", 282.0, 240.0, 18.0), knob("EchoSpread", "Spread", 350.0, 240.0, 18.0),
        knob("ReverbDecay", "Decay", 478.0, 180.0, 48.0), ctl("Routing", "", 478.0, 270.0, 0.0, Kind::Pill(104.0)),
        knob("ReverbSize", "Size", 577.0, 150.0, 18.0), knob("ReverbLevel", "Level", 645.0, 150.0, 18.0),
        knob("ReverbEarlyLate", "Early/Late", 577.0, 240.0, 18.0), knob("ReverbDensity", "Density", 645.0, 240.0, 18.0),
        knob("ModRate", "Rate", 746.0, 150.0, 18.0), knob("ModDepth", "Depth", 746.0, 240.0, 18.0),
        knob("HighEQFreq", "HighCut", 838.0, 150.0, 18.0), knob("LowEQFreq", "LowCut", 838.0, 240.0, 18.0),
        ctl("EchoMode", "", 225.0, 311.0, 0.0, Kind::Pick(343.0, true)), ctl("ReverbMode", "", 582.0, 311.0, 0.0, Kind::Pick(660.0, true)),
        ctl("Color", "", 812.0, 311.0, 0.0, Kind::Pick(870.0, true)), ctl("#preset", "", 550.0, 46.0, 0.0, Kind::Pick(703.0, true)),
        ctl("#on", "", 745.0, 46.0, 0.0, Kind::Toggle("ON")),
    ],
    reads: reads::FUTUREVERB, hide: &["Reserved"], words: false, meters: [(778.0, 18.0), (778.0, 36.0)], machine: None,
};

static BIGSKY: Face = Face {
    id: "aufx:dcBS:DcPg", title: ("BigSky", "", 62.0, 92.0), w: 900.0, h: 291.0,
    look: Look { style: Style::Ridged, ..NEUTRAL },
    plates: &[
        flat(plate(0.0, 0.0, 900.0, 34.0, 0x262626, 0, ""), 0.0), flat(plate(277.0, 6.0, 131.0, 22.0, 0x050505, 0, ""), 3.0),
        flat(plate(265.0, 158.0, 503.0, 113.0, 0x161618, 0x3a3a3a, ""), 6.0),
    ],
    marks: &[],
    ctls: &[
        ctl("Input", "INPUT", 22.0, 17.0, 9.0, Kind::Knob), ctl("Output", "OUTPUT", 122.0, 17.0, 9.0, Kind::Knob),
        ctl("#preset", "", 342.0, 17.0, 0.0, Kind::Pick(0.0, true)), ctl("#bypass", "", 673.0, 17.0, 0.0, Kind::Toggle("BYPASS")),
        knob("{M}_Decay", "DECAY", 305.0, 98.0, 28.0), knob("{M}_PreDelay", "PRE-DELAY", 410.0, 98.0, 28.0),
        knob("{M}_Tone", "TONE", 517.0, 98.0, 28.0), knob("{M}_MOD", "MOD", 623.0, 98.0, 28.0),
        knob("{M}_LowEnd", "LOW END", 730.0, 98.0, 28.0), knob("MIX", "MIX", 838.0, 98.0, 28.0),
        ctl("EFFECT TYPE", "", 117.0, 203.0, 25.0, Kind::Dial),
        ctl("{M}_InfFreeze", "", 812.0, 198.0, 0.0, Kind::Lever(&["FREEZE", "INFINITE"])),
        ctl("{M}_Hold", "", 832.0, 247.0, 0.0, Kind::Toggle("HOLD")),
    ],
    reads: &[], hide: &["BYPASS"], words: true, meters: [(48.0, 17.0), (148.0, 17.0)],
    machine: Some(Machine { param: "EFFECT TYPE", panel: (265.0, 158.0, 503.0, 113.0), own: &["Decay", "PreDelay", "Tone", "MOD", "LowEnd", "InfFreeze", "Hold"] }),
};

static BLACKHOLE: Face = Face {
    id: "aufx:HOLE:TIDE", title: ("", "", 0.0, 0.0), w: 900.0, h: 730.0,
    look: Look { style: Style::Ring, ..NEUTRAL },
    plates: &[
        flat(plate(0.0, 0.0, 900.0, 58.0, 0x050505, 0, ""), 0.0), flat(plate(15.0, 12.0, 268.0, 33.0, 0, 0x8a8a8a, ""), 2.0),
        flat(plate(10.0, 62.0, 880.0, 96.0, 0x0b0c0f, 0, ""), 2.0), flat(plate(8.0, 510.0, 884.0, 85.0, 0x111214, 0, ""), 2.0),
        flat(plate(8.0, 596.0, 884.0, 126.0, 0x484b56, 0, ""), 4.0),     ],
    marks: &[("EQ", 701.0, 316.0, 0, false, true), ("MOD", 385.0, 484.0, 0, false, true),
             ("LOAD   SAVE   COMPARE", 470.0, 28.0, 0, false, true)],
    ctls: &[
        ctl("#preset", "", 30.0, 28.0, 0.0, Kind::Pick(307.0, false)), ctl("#on", "", 850.0, 28.0, 0.0, Kind::Toggle("ON")),
        knob("Mix", "MIX", 133.0, 245.0, 42.0), knob("Gravity", "GRAVITY", 260.0, 245.0, 42.0), knob("Size", "SIZE", 387.0, 245.0, 42.0),
        knob("Predelay", "PREDELAY", 512.0, 245.0, 42.0), knob("Low Level", "LOW", 638.0, 245.0, 42.0), knob("Hi Level", "HIGH", 765.0, 245.0, 42.0),
        knob("Mod Depth", "DEPTH", 322.0, 413.0, 42.0), knob("Mod Rate", "RATE", 448.0, 413.0, 42.0),
        knob("Feedback", "FEEDBACK", 575.0, 413.0, 42.0), knob("Resonance", "RESONANCE", 702.0, 413.0, 42.0),
        ctl("In Level", "IN", 35.0, 335.0, 0.0, Kind::Slider(250.0)), ctl("Out Level", "OUT", 862.0, 335.0, 0.0, Kind::Slider(250.0)),
        ctl("TempoSync", "", 217.0, 412.0, 0.0, Kind::Leds(&["OFF", "SYNC", "MANUAL"])), ctl("Tempo", "TEMPO", 197.0, 477.0, 0.0, Kind::Pill(75.0)),
        ctl("Ribbon Controller", "", 450.0, 552.0, 0.0, Kind::Ribbon(744.0)),
        ctl("Kill", "KILL", 133.0, 666.0, 38.0, Kind::Foot), ctl("HotSwitch", "HOTSWITCH", 450.0, 666.0, 38.0, Kind::Foot),
        ctl("Freeze", "FREEZE", 766.0, 666.0, 38.0, Kind::Foot),
    ],
    reads: &[], hide: &["Legacy", "Mix Lock"], words: true, meters: [(20.0, 75.0), (860.0, 75.0)], machine: None,
};

pub static FACES: &[&Face] = &[&SUPERMASSIVE, &DELAY, &PLATE, &FUTUREVERB, &BIGSKY, &BLACKHOLE];
