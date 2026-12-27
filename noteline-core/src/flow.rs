//! The SOUNDS page's last page (2026-11-27): a sound's signal flow. Every block the engine (noteline-synth) runs, in its
//! order: what makes each note (the oscillators, FM, the drums), what each note goes through (FX before the filter,
//! FILTER 2 before or after it, the filter, the level envelope, BREATH added), the voices summed, then the channel's
//! effects (NES … the delay, the balance), then the master (the reverb fed by every channel's send, EQ, VOLUME, GLUE,
//! WIDTH, the ceiling). A block lights up when it does something, sits grey when it is off, and shows as a dotted
//! outline where its ROUTE could put it but doesn't (FX and FILTER 2 pre / post, PARA's one filter for the chord): the
//! order changes there as those settings change. The engine's order is written here, by the settings' keys, as
//! `sound::DEST_TARGETS` names the engine's destinations; a test in noteline-synth checks every key is a setting.

use crate::sound::SoundParam;

/// Where a block runs: on each note, on the channel (once for all its notes), or on the master (once for all channels).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lane { Source, Voice, Channel, Master }

/// What D tapped on a block does: flips its ON switch, or (a block shown where its ROUTE doesn't have it) moves it there
/// by setting these settings.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Tap { None, Switch(&'static str), Route(&'static [(&'static str, f32)]) }

/// A setting's value by key, NaN when the sound has no such setting.
pub type Get<'a> = &'a dyn Fn(&str) -> f32;

/// One block of the flow.
pub struct Step {
    pub label: &'static str,
    pub lane: Lane,
    /// its settings: it is there when the sound has the first
    pub keys: &'static [&'static str],
    /// the values written under it; the first the sound has (else its first setting that isn't an ON switch) is what D +
    /// arrows change on the flow page, and where U lands on the settings' pages
    pub show: &'static [&'static str],
    /// its drawing (`sound::LIVE_GROUPS`)
    pub viz: Option<usize>,
    /// it does something now
    pub on: fn(Get) -> bool,
    /// it runs here (false: its ROUTE has it elsewhere; drawn as a place it could go)
    pub here: fn(Get) -> bool,
    pub tap: Tap,
    /// the drum kit's only
    pub drums: bool,
}

/// An ON switch: on, or a sound without one.
fn sw(g: Get, k: &str) -> bool { let v = g(k); v.is_nan() || v >= 0.5 }
fn pos(g: Get, k: &str) -> bool { g(k) > 0.0 }
fn always(_: Get) -> bool { true }

use crate::sound::{LIVE_AMP, LIVE_AMP_ENV, LIVE_BREATH, LIVE_CHORUS, LIVE_DELAY, LIVE_EQ, LIVE_FILTER, LIVE_FILTER2, LIVE_FLANGER,
    LIVE_FORMANT, LIVE_FX, LIVE_GLUE, LIVE_KIT, LIVE_MASTER, LIVE_MIX, LIVE_PHASER, LIVE_REVERB, LIVE_ROTARY, LIVE_WAH, LIVE_WIND};

const fn step(label: &'static str, lane: Lane, keys: &'static [&'static str], show: &'static [&'static str], viz: Option<usize>, on: fn(Get) -> bool) -> Step {
    Step { label, lane, keys, show, viz, on, here: always, tap: Tap::None, drums: false }
}

/// FILTER 2 does something (as the engine's `FiltSet::bw_on`).
fn f2_on(g: Get) -> bool { g("base") > 20.5 || g("bw") < 9.9 }
fn para(g: Get) -> bool { g("para") >= 0.5 }
/// FX's parts on this side of the filter (`pre`): bits, rate, drive, each by its ROUTE.
fn fx_parts(g: Get, pre: bool) -> [bool; 3] { [("bits", "bits_pre"), ("srr", "srr_pre"), ("od", "od_pre")].map(|(a, r)| pos(g, a) && (g(r) >= 0.5) == pre) }

/// FX is on this side of the filter: a part that does something is routed here (none does: a part's ROUTE is).
fn fx_here(g: Get, pre: bool) -> bool {
    let parts = [("bits", "bits_pre"), ("srr", "srr_pre"), ("od", "od_pre")];
    if parts.iter().any(|(a, _)| pos(g, a)) { fx_parts(g, pre).iter().any(|b| *b) } else { parts.iter().any(|(_, r)| (g(r) >= 0.5) == pre) }
}

/// The blocks, in the engine's order (`Chan::tonal`, `Chan::effects`, `Synth::render_from`).
pub static STEPS: [Step; 32] = [
    // each note
    Step { here: |g| fx_here(g, true), tap: Tap::Route(&[("bits_pre", 1.0), ("srr_pre", 1.0), ("od_pre", 1.0)]),
           ..step("FX", Lane::Voice, &["bits", "srr", "od"], &["bits", "od"], Some(LIVE_FX), |g| fx_parts(g, true).iter().any(|b| *b)) },
    Step { here: |g| g("bw_pre") >= 0.5 && !para(g), tap: Tap::Route(&[("bw_pre", 1.0), ("para", 0.0)]),
           ..step("FILTER 2", Lane::Voice, &["base", "bw"], &["base", "bw"], Some(LIVE_FILTER2), f2_on) },
    Step { here: |g| !para(g), tap: Tap::Route(&[("para", 0.0)]), ..step("FILTER", Lane::Voice, &["cutoff", "ftype", "reso"], &["cutoff", "ftype"], Some(LIVE_FILTER), always) },
    Step { here: |g| g("bw_pre") < 0.5 && !para(g), tap: Tap::Route(&[("bw_pre", 0.0), ("para", 0.0)]),
           ..step("FILTER 2", Lane::Voice, &["base", "bw"], &["base", "bw"], Some(LIVE_FILTER2), f2_on) },
    step("ENVELOPE", Lane::Voice, &["release", "attack", "decay", "sustain"], &["attack", "release"], Some(LIVE_AMP_ENV), always),
    step("BREATH", Lane::Voice, &["br_level"], &["br_level"], Some(LIVE_BREATH), |g| pos(g, "br_level")),
    Step { drums: true, ..step("ECHO", Lane::Voice, &["d_time", "d_fb"], &["d_time", "d_fb"], Some(LIVE_KIT), always) },
    // the channel: PARA's one filter for the chord (FILTER 2 with it, by its ROUTE), then the effects
    Step { here: para, tap: Tap::Route(&[("para", 1.0)]), ..step("PARA", Lane::Channel, &["para", "f_space"], &["f_space"], Some(LIVE_FILTER), para) },
    step("NES", Lane::Channel, &["nes"], &["nes"], None, |g| g("nes") >= 0.5),
    step("FORMANT", Lane::Channel, &["fo_mix", "fo_vowel"], &["fo_mix", "fo_vowel"], Some(LIVE_FORMANT), |g| pos(g, "fo_mix")),
    step("CRUSH", Lane::Channel, &["crush"], &["crush"], None, |g| pos(g, "crush")),
    Step { here: |g| fx_here(g, false), tap: Tap::Route(&[("bits_pre", 0.0), ("srr_pre", 0.0), ("od_pre", 0.0)]),
           ..step("FX", Lane::Channel, &["bits", "srr", "od"], &["bits", "od"], Some(LIVE_FX), |g| fx_parts(g, false).iter().any(|b| *b)) },
    step("WAH", Lane::Channel, &["wah_mix", "wah_sens"], &["wah_mix"], Some(LIVE_WAH), |g| pos(g, "wah_mix")),
    step("AMP", Lane::Channel, &["drive", "tight", "mids", "presence", "cabinet", "body", "tone"], &["drive"], Some(LIVE_AMP), always),
    step("VOLUME", Lane::Channel, &["volume"], &["volume"], None, always),
    step("COMP", Lane::Channel, &["comp"], &["comp"], Some(LIVE_MIX), |g| pos(g, "comp")),
    step("GATE", Lane::Channel, &["gate"], &["gate"], Some(LIVE_MIX), |g| pos(g, "gate")),
    step("WIND", Lane::Channel, &["wi_level", "wi_cut", "wi_vib", "wi_drive"], &["wi_level", "wi_cut"], Some(LIVE_WIND), |g| pos(g, "wi_level") || pos(g, "wi_drive") || pos(g, "wi_cut") || pos(g, "wi_vib")),
    step("DOUBLE", Lane::Channel, &["double"], &["double"], None, |g| pos(g, "double")),
    step("PHASER", Lane::Channel, &["ph_mix", "ph_rate"], &["ph_mix"], Some(LIVE_PHASER), |g| pos(g, "ph_mix")),
    step("FLANGER", Lane::Channel, &["fl_mix", "fl_rate"], &["fl_mix"], Some(LIVE_FLANGER), |g| pos(g, "fl_mix")),
    Step { tap: Tap::Switch("ch_on"), ..step("CHORUS", Lane::Channel, &["ch_mix", "ch_on", "ch_rate"], &["ch_mix"], Some(LIVE_CHORUS), |g| sw(g, "ch_on") && pos(g, "ch_mix")) },
    step("ROTARY", Lane::Channel, &["rot_mix", "rot_speed"], &["rot_mix"], Some(LIVE_ROTARY), |g| pos(g, "rot_mix")),
    Step { tap: Tap::Switch("d_on"), ..step("DELAY", Lane::Channel, &["d_mix", "d_on", "d_time", "d_fb"], &["d_mix", "d_time"], Some(LIVE_DELAY), |g| sw(g, "d_on") && pos(g, "d_mix")) },
    step("PAN", Lane::Channel, &["pan"], &["pan"], None, always),
    // what the channel sends to the master's reverb (drawn under the master, into REVERB)
    step("SEND", Lane::Channel, &["reverb"], &["reverb"], None, |g| pos(g, "reverb")),
    // the master
    Step { tap: Tap::Switch("rev_on"), ..step("REVERB", Lane::Master, &["room", "rev_on", "rev_type", "wet"], &["room", "rev_type"], Some(LIVE_REVERB), |g| sw(g, "rev_on")) },
    step("EQ", Lane::Master, &["eq_low", "eq_high", "eq_low_f", "eq_high_f"], &["eq_low", "eq_high"], Some(LIVE_EQ), |g| g("eq_low") != 0.0 || g("eq_high") != 0.0),
    step("VOLUME", Lane::Master, &["volume"], &["volume"], None, always),
    step("GLUE", Lane::Master, &["comp", "g_attack", "g_release", "g_ratio"], &["comp", "g_ratio"], Some(LIVE_GLUE), |g| pos(g, "comp")),
    step("WIDTH", Lane::Master, &["m_width"], &["m_width"], None, |g| g("m_width") != 100.0),
    step("CEILING", Lane::Master, &["ceiling"], &["ceiling"], Some(LIVE_MASTER), always),
];

/// What makes each note, top to bottom (the first is what the sound is): (label, its settings, does it sound now).
/// A source: its label, its keys (the first decides whether the sound has it), whether it sounds.
pub type Source = (&'static str, &'static [&'static str], fn(Get) -> bool);
pub static SOURCES: [Source; 10] = [
    ("OSC", &["wave", "pw", "detune"], always),
    ("WAVE", &["morph", "table"], always),
    ("MACRO", &["model", "timbre"], always),
    ("OSC 3", &["square", "o3_wave", "noise", "ring"], |g| pos(g, "square") || pos(g, "noise") || pos(g, "ring")),
    ("OSC 4", &["o4_level", "o4_wave"], |g| pos(g, "o4_level")),
    ("FM", &["fm", "fm_ratio"], |g| pos(g, "fm")),
    ("FM 2", &["fm2", "fm2_ratio"], |g| pos(g, "fm2")),
    ("SYNC", &["sync", "sync_env"], |g| pos(g, "sync")),
    ("TIMBRE", &["fold", "pd", "sub"], |g| pos(g, "fold") || pos(g, "pd") || pos(g, "sub")),
    ("KIT", &["kick_level"], always),
];

/// What a place on the flow page holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Item { Source(usize), Step(usize), Drum(usize) }
/// A block placed on the page (page coordinates, as the SOUNDS page's: left, top, width, height).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Placed { pub item: Item, pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl Placed {
    pub fn cx(&self) -> f32 { self.x + self.w / 2.0 }
    pub fn cy(&self) -> f32 { self.y + self.h / 2.0 }
}

/// The pages' right edge (page coordinates: the view's RIGHT less PAGE_OX; the view checks it).
pub const RIGHT: f32 = 1144.0;
/// The page's sizes: where it starts across, a block's width and height, the gap between blocks, a source's row.
pub const X0: f32 = 250.0;
pub const BW: f32 = 84.0;
pub const BH: f32 = 48.0;
pub const GAP: f32 = 16.0;
pub const SRC_H: f32 = 15.0;
pub const SRC_W: f32 = 92.0;
/// The top of the first lane (its name above it), and the room between lanes (their names) and between a lane's rows.
pub const TOP: f32 = 100.0;
pub const LANE_GAP: f32 = 44.0;
pub const ROW_GAP: f32 = 30.0;

/// Whether a block (by its settings) is the sound's: it has the first of them.
pub fn has(params: &[SoundParam], keys: &[&str]) -> bool { keys.first().is_some_and(|k| params.iter().any(|p| p.key == *k)) }

/// The flow page's blocks for a sound with `params` (`drums`: the kit), `right` the page's right edge; the master's own
/// page (`master`) has the master lane alone, under its `inputs` (the channels, a row each). The places depend only on which settings the sound has, not their values:
/// a block that turns off or moves by its ROUTE keeps its place (the cursor stays put).
pub fn layout(params: &[SoundParam], master_params: &[SoundParam], drums: bool, master: bool, inputs: usize, right: f32) -> Vec<Placed> {
    let mut out = vec![];
    let mut y = if master { TOP + inputs as f32 * SRC_H + LANE_GAP } else { TOP };
    if !master {
        // what makes the notes: a column of rows
        let srcs: Vec<Item> = if drums { (0..12).map(Item::Drum).collect() } else {
            SOURCES.iter().enumerate().filter(|(_, s)| s.0 != "KIT" && has(params, s.1)).map(|(i, _)| Item::Source(i)).collect()
        };
        let per_col = srcs.len().max(1);
        for (i, it) in srcs.iter().enumerate() {
            out.push(Placed { item: *it, x: X0 + (i / per_col) as f32 * (SRC_W + 6.0), y: y + (i % per_col) as f32 * SRC_H, w: SRC_W, h: SRC_H - 2.0 });
        }
        let cols = srcs.len().div_ceil(per_col).max(1) as f32;
        let stack_h = per_col as f32 * SRC_H;
        // each note's way: beside the sources, centred on them
        let mut x = X0 + cols * (SRC_W + 6.0) + GAP + 10.0;
        let vy = y + (stack_h - BH).max(0.0) / 2.0;
        for (i, s) in STEPS.iter().enumerate() {
            if s.lane != Lane::Voice || s.drums != drums || !has(params, s.keys) { continue; }
            out.push(Placed { item: Item::Step(i), x, y: vy, w: BW, h: BH });
            x += BW + GAP;
        }
        y += stack_h.max(BH) + LANE_GAP;
        // the channel's effects, as many to a row as fit
        let per_row = (((right - X0) + GAP) / (BW + GAP)).floor().max(1.0) as usize;
        let chan: Vec<usize> = STEPS.iter().enumerate().filter(|(_, s)| s.lane == Lane::Channel && s.label != "SEND" && has(params, s.keys)).map(|(i, _)| i).collect();
        for (k, i) in chan.iter().enumerate() {
            out.push(Placed { item: Item::Step(*i), x: X0 + (k % per_row) as f32 * (BW + GAP), y: y + (k / per_row) as f32 * (BH + ROW_GAP), w: BW, h: BH });
        }
        y += chan.len().div_ceil(per_row).max(1) as f32 * (BH + ROW_GAP) - ROW_GAP + LANE_GAP;
    }
    // the master: from the sum, the reverb's return joining, EQ … the ceiling; the reverb under it, fed by the send
    let step_i = |l: &str, lane: Lane| STEPS.iter().position(|s| s.label == l && s.lane == lane).unwrap();
    let rx = X0 + BW + GAP + 12.0;
    let mut x = rx + BW + GAP + 24.0;
    for s in ["EQ", "VOLUME", "GLUE", "WIDTH", "CEILING"] {
        let i = step_i(s, Lane::Master);
        if !has(master_params, STEPS[i].keys) { continue; }
        out.push(Placed { item: Item::Step(i), x, y, w: BW, h: BH });
        x += BW + GAP;
    }
    let ry = y + BH + ROW_GAP;
    if !master && has(params, &["reverb"]) { out.push(Placed { item: Item::Step(step_i("SEND", Lane::Channel)), x: X0, y: ry, w: BW, h: BH }); }
    out.push(Placed { item: Item::Step(step_i("REVERB", Lane::Master)), x: rx, y: ry, w: BW, h: BH });
    out
}

/// The flow page's cursor moved one way (`dx`, `dy`) from block `at`: the nearest block that way (sideways: the same row
/// first, else on in reading order); None: nothing there (← from the left edge, ↑ from the top: off the page).
pub fn step_to(places: &[Placed], at: usize, dx: i32, dy: i32) -> Option<usize> {
    let a = places.get(at)?;
    let cost = |p: &Placed| -> Option<f32> {
        let (ddx, ddy) = (p.cx() - a.cx(), p.cy() - a.cy());
        if dx != 0 {
            if ddx * dx as f32 <= 1.0 || ddy.abs() > a.h.max(p.h) { return None; }
            Some(ddx.abs() + 3.0 * ddy.abs())
        } else {
            if ddy * dy as f32 <= 1.0 { return None; }
            Some(ddy.abs() + 1.5 * ddx.abs())
        }
    };
    let best = places.iter().enumerate().filter(|(i, _)| *i != at).filter_map(|(i, p)| cost(p).map(|c| (i, c)))
        .min_by(|x, y| x.1.total_cmp(&y.1)).map(|(i, _)| i);
    // sideways past a row's end: on to the next row's first (back: the row before's last)
    best.or_else(|| match dx {
        1 => places.iter().enumerate().filter(|(_, p)| p.cy() > a.cy() + 1.0).min_by(|x, y| (x.1.cy(), x.1.x).partial_cmp(&(y.1.cy(), y.1.x)).unwrap()).map(|(i, _)| i),
        -1 if a.x > X0 + 1.0 => None,
        _ => None,
    })
}

/// The setting D + arrows change on a block (and where U lands): the first it shows that the sound has, else its first
/// setting that isn't an ON switch.
pub fn main_key(params: &[SoundParam], show: &[&'static str], keys: &[&'static str]) -> Option<usize> {
    show.iter().chain(keys).filter_map(|k| params.iter().position(|p| p.key == *k)).find(|i| !crate::sound::is_on_switch(&params[*i]))
}

/// The live things a flow page draws (bits of `sound::LIVE_GROUPS`): its channel's blocks' (the master's on the master).
pub fn live_mask(places: &[Placed], master: bool) -> crate::sound::LiveMask {
    places.iter().filter_map(|p| match p.item {
        Item::Step(i) if (STEPS[i].lane == Lane::Master) == master => STEPS[i].viz,
        Item::Drum(k) if !master => Some(crate::sound::LIVE_DRUM + k),
        _ => None,
    }).fold(0, |m, k| m | 1 << k)
}
