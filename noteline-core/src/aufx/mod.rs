//! Audio Unit effects as the tracker's own (2026-11-27): each plugin it knows gets a face, a drawing in the tracker's
//! style that follows the plugin's own window (its panels, knobs, names, where each sits), on a SOUNDS page of its own;
//! every setting is edited there with the same keys as the built-in sounds, without opening the plugin's window.
//!
//! A face is data (`faces.rs`): plates (panels), marks (fixed words), controls (`Ctl`: a setting by its name, how it is
//! drawn, where). `spots` resolves them against what the plugin reports (`AuInfo`): a name it doesn't have draws dim
//! and the cursor passes it by; BigSky's knobs follow its machine (`{M}` in a name), and the machine's other settings
//! fill its panel. `shown` says what a value reads (`Read` tables where the plugin gives only the bare 0..1 value, as
//! Valhalla's do: `reads.rs`, from `NOTELINE_AU=sweep` reading the plugin's own window), `step` what D + arrows make of
//! it. A plugin without a face still gets the page: its settings in columns (`settings`).

mod faces;
pub mod files;
mod reads;

use crate::canvas::Color;
use crate::sound::{AuInfo, AuParam};
pub use faces::FACES;

/// How a plugin's setting reads where the plugin itself doesn't say.
#[derive(Clone, Copy, Debug)]
pub enum Read {
    /// a + b · v, then its unit, with that many decimals
    Lin(f32, f32, &'static str, u8),
    /// points (value, shown), read in a straight line between them; its unit, decimals
    Table(&'static [(f32, f32)], &'static str, u8),
    /// named runs of values (from, to, name), in order
    Names(&'static [(f32, f32, &'static str)]),
}

fn num(x: f32, unit: &str, dec: u8) -> String {
    // Valhalla shows its higher frequencies to ten hertz (4500 Hz, not 4498)
    let x = if unit == "Hz" && dec == 0 && x >= 1000.0 { (x / 10.0).round() * 10.0 } else { x };
    let s = format!("{:.*}", dec as usize, x);
    let s = if s.starts_with('-') && s[1..].chars().all(|c| c == '0' || c == '.') { s[1..].to_string() } else { s };
    if unit.is_empty() { s } else { format!("{s} {unit}") }
}

impl Read {
    pub fn text(&self, v: f32) -> String {
        match *self {
            Read::Lin(a, b, u, d) => num(a + b * v, u, d),
            Read::Table(pts, u, d) => {
                let x = match pts.iter().position(|p| p.0 >= v) {
                    Some(0) | None if pts.is_empty() => v,
                    Some(0) => pts[0].1,
                    None => pts[pts.len() - 1].1,
                    Some(i) => { let (a, b) = (pts[i - 1], pts[i]); a.1 + (b.1 - a.1) * (v - a.0) / (b.0 - a.0).max(1e-9) }
                };
                num(x, u, d)
            }
            Read::Names(runs) => self.index(v).map_or(String::new(), |i| runs[i].2.to_string()),
        }
    }
    /// The run `v` is in (between two: the nearer).
    pub fn index(&self, v: f32) -> Option<usize> {
        let Read::Names(runs) = *self else { return None };
        runs.iter().enumerate().min_by(|a, b| dist(a.1, v).total_cmp(&dist(b.1, v))).map(|(i, _)| i)
    }
    /// The value choice `k` is set to: its run's middle (the first run's start when that is 0, the last's end when 1).
    pub fn pick(&self, k: usize) -> Option<f32> {
        let Read::Names(runs) = *self else { return None };
        let r = runs.get(k)?;
        Some(if r.0 <= 0.0 { 0.0 } else if r.1 >= 1.0 { 1.0 } else { (r.0 + r.1) / 2.0 })
    }
}
fn dist(r: &(f32, f32, &str), v: f32) -> f32 { if v < r.0 { r.0 - v } else if v > r.1 { v - r.1 } else { 0.0 } }

/// How a control is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// a knob of radius `r`
    Knob,
    /// a name; its ◀ ▶ at that x (0: none); centred on x, else from it
    Pick(f32, bool),
    /// a name in a pill that wide (0: the name with ⇕, Valhalla's sync choice); its label in it instead when it has one
    Pill(f32),
    /// a button lit while on, these words in it (its label above)
    Toggle(&'static str),
    /// the choices as a column of lights, the last on top (Blackhole's tempo switch), named so (else as the plugin names them)
    Leds(&'static [&'static str]),
    /// an upright fader this long (Blackhole's IN / OUT)
    Slider(f32),
    /// a round footswitch (Blackhole)
    Foot,
    /// a ribbon this wide, a glowing line where it is set (Blackhole)
    Ribbon(f32),
    /// BigSky's machine knob, the machines' names around it
    Dial,
    /// a small lever, its choices beside it (these words, else the plugin's names)
    Lever(&'static [&'static str]),
    /// drawn only (Supermassive's CLEAR: pressing it is the plugin window's business)
    Button(f32),
}

/// A control on a face: the setting it shows (a plugin's name, `#preset`, `#on` = not bypassed, `#bypass`; `{M}` = the
/// machine BigSky is on), its label, where (the face's units: the plugin window at 900 wide) and its radius.
#[derive(Clone, Copy, Debug)]
pub struct Ctl { pub param: &'static str, pub label: &'static str, pub x: f32, pub y: f32, pub r: f32, pub kind: Kind,
    /// (a sync choice, the setting shown instead when it isn't its first: Valhalla's DELAY in notes)
    pub alt: Option<(&'static str, &'static str)> }

/// A panel: where, its fill and edge (none: not drawn), corner radius, a title at its top.
#[derive(Clone, Copy, Debug)]
pub struct Plate { pub x: f32, pub y: f32, pub w: f32, pub h: f32, pub fill: Option<Color>, pub edge: Option<Color>, pub r: f32, pub title: &'static str }
/// Words always there: text, x, y, colour (0: the face's dim), large, centred.
pub type Mark = (&'static str, f32, f32, Color, bool, bool);

/// How the knobs and words look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Style {
    /// a flat disc and a thick pointer; label above, value under
    Disc,
    /// a ridged knob, a line from the middle; value above, label under
    Ridged,
    /// a knob in a ring, a dot on the ring where it is set; value above, label under
    Ring,
}
#[derive(Clone, Copy, Debug)]
pub struct Look {
    pub style: Style,
    pub back: Color, pub text: Color, pub value: Color, pub dim: Color, pub accent: Color,
    pub knob: Color, pub pointer: Color,
    /// a ring round each knob (FutureVerb's small ones: the plate's edge colour when this is 0)
    pub ring: Option<Color>,
    /// knobs this big or more are filled with the colour (FutureVerb: 40 and its plate's edge colour)
    pub big_fill: Option<f32>,
}

/// BigSky: the setting that picks the machine, the panel its own settings fill, the ones the face places itself.
#[derive(Clone, Copy, Debug)]
pub struct Machine { pub param: &'static str, pub panel: (f32, f32, f32, f32), pub own: &'static [&'static str] }

/// A plugin's face.
pub struct Face {
    /// its Audio Unit id ("aufx:sMas:oDin")
    pub id: &'static str,
    /// its name in two colours (text, accent), where
    pub title: (&'static str, &'static str, f32, f32),
    /// its size in face units (the plugin window, 900 wide)
    pub w: f32, pub h: f32,
    pub look: Look,
    pub plates: &'static [Plate],
    pub marks: &'static [Mark],
    pub ctls: &'static [Ctl],
    /// how its settings read where the plugin doesn't say
    pub reads: &'static [(&'static str, Read)],
    /// settings left off the settings page (names starting so: Reserved, Legacy)
    pub hide: &'static [&'static str],
    /// the plugin's own words for a value are what its window shows (BigSky's, Blackhole's; Valhalla's give the bare value)
    pub words: bool,
    /// where the IN / OUT meters go (top left of each)
    pub meters: [(f32, f32); 2],
    pub machine: Option<Machine>,
}

impl Face {
    pub fn read(&self, name: &str) -> Option<&Read> { self.reads.iter().find(|(n, _)| *n == name).map(|(_, r)| r) }
    pub fn hides(&self, name: &str) -> bool { self.hide.iter().any(|h| name.starts_with(h)) }
}

/// The face of a plugin, by its id.
/// How much of what goes into effect `id` comes out of it as it was, at MIX `mix` (0..1): what is left once that is taken away is its
/// reverb or its echoes alone, so those can be turned down by themselves (`rig::StepBack`). None: not known, it can't. Measured on
/// the plugins (`NOTELINE_AU=mixlaw`): the Valhallas cross-fade by a quarter of a sine, to four decimals, with no delay.
pub fn dry_at(id: &str, mix: f32) -> Option<f32> { (id.starts_with("aufx:") && id.ends_with(":oDin")).then(|| (mix.clamp(0.0, 1.0) * std::f32::consts::FRAC_PI_2).cos()) }

pub fn face(id: &str) -> Option<&'static Face> { FACES.iter().copied().find(|f| f.id == id) }

/// What a control on the page sets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum What { Param(usize), Preset, On, Bypass, Nothing }

/// A control placed: what it sets, its label, where, how drawn.
#[derive(Clone, Debug, PartialEq)]
pub struct Spot { pub what: What, pub label: String, pub x: f32, pub y: f32, pub r: f32, pub kind: Kind }
impl Spot {
    /// The cursor stops on it.
    pub fn editable(&self) -> bool { self.what != What::Nothing && !matches!(self.kind, Kind::Button(_)) }
}

/// A setting by name (BigSky writes one "BLOOM LowEnd" with a space).
pub fn find(info: &AuInfo, name: &str) -> Option<usize> {
    info.params.iter().position(|p| p.name == name)
        .or_else(|| name.find('_').and_then(|i| { let alt = format!("{} {}", &name[..i], &name[i + 1..]); info.params.iter().position(|p| p.name == alt) }))
}

/// BigSky's machine now: its name as the plugin says it.
pub fn machine(face: &Face, info: &AuInfo, val: &dyn Fn(usize) -> f32) -> Option<String> {
    let m = face.machine?;
    let i = find(info, m.param)?;
    let p = &info.params[i];
    let k = (val(i) - p.min).round().max(0.0) as usize;
    p.names.get(k).map(|s| s.trim().replace(['-', ' '], ""))
}

/// "RoomSize" → "ROOM SIZE".
pub(crate) fn spaced(s: &str) -> String {
    let mut out = String::new();
    let cs: Vec<char> = s.chars().collect();
    for (i, c) in cs.iter().enumerate() {
        if i > 0 && c.is_uppercase() && (cs[i - 1].is_lowercase() || cs.get(i + 1).is_some_and(|n| n.is_lowercase()) && cs[i - 1].is_uppercase()) { out.push(' '); }
        out.push(c.to_ascii_uppercase());
    }
    out
}

/// The face's controls against what the plugin has (`val`: a setting's value now).
pub fn spots(face: &Face, info: &AuInfo, val: &dyn Fn(usize) -> f32) -> Vec<Spot> {
    let m = machine(face, info, val);
    let name_of = |n: &str| -> Option<String> {
        if n.contains("{M}") { m.as_ref().map(|m| n.replace("{M}", m)) } else { Some(n.to_string()) }
    };
    let mut out: Vec<Spot> = face.ctls.iter().map(|c| {
        let what = match c.param {
            "#preset" => What::Preset,
            "#on" => What::On,
            "#bypass" => What::Bypass,
            "" => What::Nothing,
            n => {
                let mut i = name_of(n).and_then(|n| find(info, &n));
                // shown in notes instead (the sync choice past its first)
                if let (Some((sync, alt)), Some(_)) = (c.alt, i) {
                    if let Some(s) = find(info, sync) {
                        let first = face.read(sync).and_then(|r| r.index(val(s))).unwrap_or(0);
                        if first > 0 { i = find(info, alt).or(i); }
                    }
                }
                i.map_or(What::Nothing, What::Param)
            }
        };
        Spot { what, label: c.label.to_string(), x: c.x, y: c.y, r: c.r, kind: c.kind }
    }).collect();
    // BigSky: the machine's other settings across its panel
    if let (Some(mc), Some(m)) = (face.machine, m.as_ref()) {
        let extra: Vec<usize> = info.params.iter().enumerate().filter_map(|(i, p)| {
            let rest = p.name.strip_prefix(m.as_str())?.strip_prefix(['_', ' '])?;
            (!mc.own.contains(&rest)).then_some(i)
        }).collect();
        let (px, py, pw, ph) = mc.panel;
        let n = extra.len().max(1) as f32;
        for (k, &i) in extra.iter().enumerate() {
            let p = &info.params[i];
            let rest = &p.name[m.len() + 1..];
            let x = px + pw * (k as f32 + 0.5) / n;
            let lever = !p.names.is_empty() && p.names.len() <= 3 && p.names.iter().any(|s| s.trim().parse::<f32>().is_err());
            out.push(Spot { what: What::Param(i), label: spaced(rest), x, y: py + ph * 0.5, r: 20.0,
                kind: if lever { Kind::Lever(&[]) } else { Kind::Knob } });
        }
    }
    out
}

/// The next control from `at` going (dx, dy): the nearest one that way (straight on counts more than across); None:
/// nothing that way.
pub fn step_to(spots: &[Spot], at: usize, dx: i32, dy: i32) -> Option<usize> {
    let a = spots.get(at)?;
    spots.iter().enumerate().filter(|(i, s)| *i != at && s.editable()).filter_map(|(i, s)| {
        let (ex, ey) = (s.x - a.x, s.y - a.y);
        let (along, across) = (ex * dx as f32 + ey * dy as f32, (ex * dy as f32 - ey * dx as f32).abs());
        (along > 4.0 && across <= along * 2.0).then_some((i, along + across * 2.5))
    }).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
}

/// What a value reads: the face's table, else the plugin's own words for it (`plugin`: what it said for `v`), else
/// its list's name, else a share of its range.
pub fn shown(face: Option<&Face>, p: &AuParam, v: f32, plugin: Option<&str>) -> String {
    if let Some(r) = face.and_then(|f| f.read(&p.name)) { return r.text(v); }
    // the plugin's own words, where they are what its window shows
    if face.is_some_and(|f| f.words) {
        if let Some(t) = plugin.map(str::trim).filter(|t| !t.is_empty()) { return t.to_string(); }
    }
    if !p.names.is_empty() {
        let k = (v - p.min).round().max(0.0) as usize;
        if let Some(n) = p.names.get(k.min(p.names.len() - 1)) { return n.trim().to_string(); }
    }
    // words of its own (a bare number that is the value itself says nothing: Valhalla's)
    if let Some(t) = plugin.map(str::trim).filter(|t| !t.is_empty()) {
        if t.parse::<f32>().map_or(true, |x| (x - v).abs() > 1e-3 || p.max - p.min > 1.5) { return t.to_string(); }
    }
    if p.unit == 2 { return if v >= 0.5 { "on".into() } else { "off".into() }; }
    if (p.max - p.min - 1.0).abs() < 1e-6 && p.min == 0.0 { return format!("{:.0} %", v * 100.0); }
    if (p.max - p.min).abs() <= 2.0 { format!("{v:.2}") } else if (p.max - p.min).abs() <= 100.0 { format!("{v:.1}") } else { format!("{v:.0}") }
}

/// A list's choices: (how many, which one `v` is), for drawing levers and lights.
pub fn choices(face: Option<&Face>, p: &AuParam, v: f32) -> (Vec<String>, usize) {
    if let Some(r @ Read::Names(runs)) = face.and_then(|f| f.read(&p.name)) {
        return (runs.iter().map(|r| r.2.to_string()).collect(), r.index(v).unwrap_or(0));
    }
    if !p.names.is_empty() {
        let k = ((v - p.min).round().max(0.0) as usize).min(p.names.len() - 1);
        return (p.names.iter().map(|s| s.trim().to_string()).collect(), k);
    }
    (vec!["off".into(), "on".into()], usize::from(v >= (p.min + p.max) / 2.0))
}

/// D + arrows on a setting: ←→ a step (a hundredth of the range, a list's next), ↑↓ ten (a list: one).
pub fn step(face: Option<&Face>, p: &AuParam, v: f32, dx: i32, dy: i32) -> f32 {
    let up = if dx != 0 { dx } else { -dy };
    if let Some(r @ Read::Names(runs)) = face.and_then(|f| f.read(&p.name)) {
        let k = (r.index(v).unwrap_or(0) as i32 + up.signum()).clamp(0, runs.len() as i32 - 1) as usize;
        return r.pick(k).unwrap_or(v) * (p.max - p.min) + p.min;
    }
    let (lo, hi) = (p.min.min(p.max), p.max.max(p.min));
    if p.unit == 2 { return if up > 0 { hi } else { lo }; }
    if p.is_list() {
        let numeric = p.names.iter().all(|s| s.trim().parse::<f32>().is_ok());
        let n = if dx == 0 && numeric && hi - lo > 20.0 { 10.0 } else { 1.0 };
        return (v.round() + up.signum() as f32 * n).clamp(lo, hi);
    }
    let s = (p.max - p.min) / 100.0 * if dx != 0 { dx as f32 } else { -dy as f32 * 10.0 };
    (((v + s) * 1e4).round() / 1e4).clamp(lo, hi)
}

// ----- one page (2026-11-27, the Valhallas): the settings in groups as a built-in sound's, the face small under them -----

impl Face {
    /// Drawn as one page: its settings in columns of groups, the face small under them (the Valhallas, whose windows
    /// are a row of panels); else the face, then a page of all its settings.
    pub fn one_page(&self) -> bool { self.look.style == Style::Disc }
}

/// A setting on the one page: what it edits, its name as shown, the control it is on the face (what D tapped does).
#[derive(Clone, Debug, PartialEq)]
pub struct Item { pub what: What, pub label: String, pub kind: Kind }
/// A group of them: the face's panel they sit on (its title, else its first control's), or MAIN (ON, PRESET, the lists
/// under the face), or MORE (what the face doesn't show; it may go on into the next column).
#[derive(Clone, Debug, PartialEq)]
pub struct Group { pub title: String, pub items: Vec<Item>, pub more: bool }

/// The one page's groups: MAIN, then a group a panel of the face in its order, then MORE.
pub fn panel(face: &Face, info: &AuInfo, spots: &[Spot], rest: &[usize]) -> Vec<Group> {
    let words = |n: &str| spaced(n).replace('_', " ").split_whitespace().collect::<Vec<_>>().join(" ");
    let label = |sp: &Spot| match sp.what {
        _ if !sp.label.is_empty() => words(&sp.label),
        What::Param(i) => words(&info.params[i].name),
        What::Preset => "PRESET".into(),
        _ => "ON".into(),
    };
    let item = |sp: &Spot| Item { what: sp.what, label: label(sp), kind: sp.kind };
    let usable = |sp: &&Spot| sp.what != What::Nothing && !matches!(sp.kind, Kind::Button(_));
    let main_kind = |sp: &Spot| matches!(sp.what, What::On | What::Bypass | What::Preset) || matches!(sp.kind, Kind::Pick(..));
    let mut main: Vec<Item> = vec![];
    for w in [What::On, What::Bypass, What::Preset] { if let Some(sp) = spots.iter().find(|s| s.what == w) { main.push(item(sp)); } }
    main.extend(spots.iter().filter(usable).filter(|s| matches!(s.what, What::Param(_)) && main_kind(s)).map(item));
    let plate_of = |sp: &Spot| face.plates.iter().rposition(|p| sp.x >= p.x && sp.x <= p.x + p.w && sp.y >= p.y && sp.y <= p.y + p.h);
    let mut out = vec![Group { title: "MAIN".into(), items: main, more: false }];
    for (k, pl) in face.plates.iter().enumerate() {
        let items: Vec<Item> = spots.iter().filter(usable).filter(|s| !main_kind(s) && plate_of(s) == Some(k)).map(item).collect();
        if items.is_empty() { continue; }
        let title = if pl.title.is_empty() { items[0].label.clone() } else { pl.title.to_uppercase() };
        out.push(Group { title, items, more: false });
    }
    // on no panel: with MAIN
    let loose: Vec<Item> = spots.iter().filter(usable).filter(|s| !main_kind(s) && plate_of(s).is_none()).map(item).collect();
    out[0].items.extend(loose);
    // what the face doesn't show (a control's other setting, shown in its place by the sync choice, counts as shown)
    let mut shown: Vec<usize> = spots.iter().filter_map(|s| match s.what { What::Param(i) => Some(i), _ => None }).collect();
    for c in face.ctls { for n in [Some(c.param), c.alt.map(|a| a.1)].into_iter().flatten() { if let Some(i) = find(info, n) { shown.push(i); } } }
    let more: Vec<Item> = rest.iter().filter(|i| !shown.contains(i)).map(|&i| {
        let p = &info.params[i];
        Item { what: What::Param(i), label: words(&p.name), kind: if p.is_list() || face.read(&p.name).is_some_and(|r| matches!(r, Read::Names(_))) { Kind::Leds(&[]) } else { Kind::Knob } }
    }).collect();
    if !more.is_empty() { out.push(Group { title: "MORE".into(), items: more, more: true }); }
    out
}

/// The one page's columns: room for a group's title and `PANEL_ROWS` settings under it.
pub const PANEL_ROWS: usize = 9;
/// From a group's title to its first setting, from setting to setting, and between two groups in a column (px).
pub const PANEL_HEAD: f32 = 28.0;
pub const PANEL_ROW: f32 = 24.0;
pub const PANEL_GAP: f32 = 16.0;
/// A group placed: its column, its title's y (from the top of the columns), each setting (its place in the page's list,
/// all groups' settings in order) and its y. A MORE group that goes on into the next column is placed twice.
#[derive(Clone, Debug, PartialEq)]
pub struct Placed { pub title: String, pub col: usize, pub y: f32, pub items: Vec<(usize, f32)> }

/// The groups in columns, top to bottom, each starting a column when it doesn't fit under the one before (MORE fills
/// what is left, then goes on); the number of columns.
pub fn panel_layout(groups: &[Group]) -> (Vec<Placed>, usize) {
    let last = PANEL_HEAD + (PANEL_ROWS - 1) as f32 * PANEL_ROW;      // the lowest a setting may sit
    let fit = |y: f32| if y + PANEL_HEAD > last { 0 } else { ((last - y - PANEL_HEAD) / PANEL_ROW) as usize + 1 };
    let (mut out, mut col, mut y, mut flat) = (vec![], 0, 0.0f32, 0usize);
    for g in groups {
        let mut left = g.items.len();
        while left > 0 {
            let room = fit(y);
            // (MORE fills what is left of a column when that is a few rows; else, and any other group, a new column)
            let take = if left <= room { left } else if y > 0.0 && (!g.more || room < 3) { col += 1; y = 0.0; continue } else { room.max(1) };
            let items = (0..take).map(|k| (flat + k, y + PANEL_HEAD + k as f32 * PANEL_ROW)).collect();
            out.push(Placed { title: g.title.clone(), col, y, items });
            flat += take; left -= take;
            if left > 0 { col += 1; y = 0.0; } else { y += PANEL_HEAD + take as f32 * PANEL_ROW + PANEL_GAP; }
        }
    }
    let cols = out.last().map_or(1, |p: &Placed| p.col + 1);
    (out, cols)
}

/// The one page's next setting from `at` going (dx, dy): ↑↓ in its column, ←→ the nearest one in the next column;
/// None: nothing that way.
pub fn panel_step(placed: &[Placed], at: usize, dx: i32, dy: i32) -> Option<usize> {
    let pos: Vec<(usize, usize, f32)> = placed.iter().flat_map(|p| p.items.iter().map(move |(i, y)| (*i, p.col, *y))).collect();
    let &(_, c, y) = pos.iter().find(|p| p.0 == at)?;
    if dy != 0 {
        let same = pos.iter().filter(|p| p.1 == c && (p.2 - y) * dy as f32 > 0.0);
        return same.min_by(|a, b| (a.2 - y).abs().total_cmp(&(b.2 - y).abs())).map(|p| p.0);
    }
    let to = c as i32 + dx;
    if to < 0 { return None; }
    pos.iter().filter(|p| p.1 == to as usize).min_by(|a, b| (a.2 - y).abs().total_cmp(&(b.2 - y).abs())).map(|p| p.0)
}

/// The settings page: every setting the face doesn't hide (BigSky: the machine's and the global ones), in the
/// plugin's order.
pub fn settings(face: Option<&Face>, info: &AuInfo, val: &dyn Fn(usize) -> f32) -> Vec<usize> {
    let m = face.and_then(|f| machine(f, info, val));
    let machines: Vec<String> = face.and_then(|f| f.machine).and_then(|mc| find(info, mc.param)).map_or(vec![], |i| info.params[i].names.iter().map(|s| s.trim().replace(['-', ' '], "")).collect());
    info.params.iter().enumerate().filter(|(_, p)| {
        if face.is_some_and(|f| f.hides(&p.name)) { return false; }
        // another machine's
        let owner = machines.iter().find(|mm| p.name.strip_prefix(mm.as_str()).is_some_and(|r| r.starts_with(['_', ' '])));
        owner.is_none() || owner == m.as_ref()
    }).map(|(i, _)| i).collect()
}

/// What a plugin with a face reports (as it did on this Mac, 2026-11-27: `NOTELINE_AU=list` with `NOTELINE_AU_DETAIL`), for
/// tests and the README's pictures where it isn't installed: its settings, and what each read at its default.
pub fn sample(id: &str) -> Option<(AuInfo, Vec<String>)> {
    let text = match id {
        "aufx:sMas:oDin" => include_str!("samples/supermassive.tsv"),
        "aufx:dLay:oDin" => include_str!("samples/delay.tsv"),
        "aufx:plat:oDin" => include_str!("samples/plate.tsv"),
        "aufx:Hero:oDin" => include_str!("samples/futureverb.tsv"),
        "aufx:dcBS:DcPg" => include_str!("samples/bigsky.tsv"),
        "aufx:HOLE:TIDE" => include_str!("samples/blackhole.tsv"),
        _ => return None,
    };
    let mut info = AuInfo::default();
    let mut said = vec![];
    for l in text.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if f.len() < 8 { continue; }
        let n = |i: usize| f[i].parse::<f32>().unwrap_or(0.0);
        let names: Vec<String> = if f[7].is_empty() { vec![] } else { f[7].split('\u{1f}').map(String::from).collect() };
        // a numbered list (0..127) has no names in the sample: its numbers
        let names = if names.is_empty() && f[4] == "1" && n(2) - n(1) <= 127.0 { (n(1) as i32..=n(2) as i32).map(|k| k.to_string()).collect() } else { names };
        info.params.push(AuParam { name: f[0].into(), min: n(1), max: n(2), default: n(3), unit: f[4].parse().unwrap_or(0), names, log: f[5] == "1" });
        said.push(f[6].to_string());
    }
    Some((info, said))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn p(name: &str, min: f32, max: f32, names: &[&str]) -> AuParam {
        AuParam { name: name.into(), min, max, default: min, unit: if names.is_empty() { 0 } else { 1 }, names: names.iter().map(|s| s.to_string()).collect(), log: false }
    }
    #[test]
    fn reads_and_steps() {
        let f = face("aufx:sMas:oDin").unwrap();
        assert_eq!(shown(Some(f), &p("Mix", 0.0, 1.0, &[]), 0.5, Some("0.5")), "50.0 %");
        assert_eq!(shown(Some(f), &p("Delay_Ms", 0.0, 1.0, &[]), 0.5, None), "300.0 ms");
        assert_eq!(shown(Some(f), &p("Mode", 0.0, 1.0, &[]), 0.041666668, None), "Gemini");
        let m = step(Some(f), &p("Mode", 0.0, 1.0, &[]), 0.041666668, 1, 0);
        assert_eq!(shown(Some(f), &p("Mode", 0.0, 1.0, &[]), m, None), "Hydra");
        // a plugin's own words, a list's names, a bare value as a share
        assert_eq!(shown(None, &p("Gravity", 0.0, 1.0, &[]), 0.12, Some("12")), "12");
        assert_eq!(shown(None, &p("X", 0.0, 1.0, &[]), 0.25, Some("0.25")), "25 %");
        assert_eq!(shown(None, &p("TYPE", 0.0, 2.0, &["A", "B", "C"]), 1.0, None), "B");
        assert_eq!(step(None, &p("TYPE", 0.0, 2.0, &["A", "B", "C"]), 1.0, 1, 0), 2.0);
        assert_eq!(step(None, &p("X", 0.0, 1.0, &[]), 0.5, 0, -1), 0.6);
    }
    #[test]
    fn every_face_fits_and_reads_in_order() {
        for f in FACES {
            for c in f.ctls { assert!(c.x >= 0.0 && c.x <= f.w && c.y >= 0.0 && c.y <= f.h, "{} {} off its face", f.id, c.label); }
            for (n, r) in f.reads {
                if let Read::Table(pts, ..) = r { assert!(pts.windows(2).all(|w| w[0].0 < w[1].0), "{} {n}", f.id); }
                if let Read::Names(runs) = r { assert!(runs.windows(2).all(|w| w[0].1 < w[1].0), "{} {n}", f.id); }
            }
        }
    }
    #[test]
    fn every_face_finds_its_settings() {
        for f in FACES {
            let (info, _) = sample(f.id).unwrap();
            let val = |i: usize| info.params[i].default;
            let spots = spots(f, &info, &val);
            let missing: Vec<&str> = spots.iter().filter(|s| s.what == What::Nothing && !s.label.is_empty()).map(|s| s.label.as_str()).collect();
            assert!(missing.is_empty(), "{}: {missing:?}", f.id);
            // every control reachable from the first by arrows
            let mut seen = vec![spots.iter().position(Spot::editable).unwrap()];
            let mut k = 0;
            while k < seen.len() {
                for (dx, dy) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    if let Some(n) = step_to(&spots, seen[k], dx, dy) { if !seen.contains(&n) { seen.push(n); } }
                }
                k += 1;
            }
            let lost: Vec<&str> = spots.iter().enumerate().filter(|(i, s)| s.editable() && !seen.contains(i)).map(|(_, s)| s.label.as_str()).collect();
            assert!(lost.is_empty(), "{}: out of reach {lost:?}", f.id);
        }
    }
    #[test]
    fn camel_case_spaced() {
        assert_eq!(spaced("RoomSize"), "ROOM SIZE");
        assert_eq!(spaced("MOD"), "MOD");
        assert_eq!(spaced("WowAndFlutter"), "WOW AND FLUTTER");
    }
}
