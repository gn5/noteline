//! What the SOUNDS page edits, described by the sound engine (noteline-synth) so the core knows no
//! sound: each sound's settings as a list of `SoundParam`s, handed to the app as `App::sound_params`.
//! A build without the engine hands none and the page stays away. Values live in `Song::sound_set`.

/// How a value is shown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fmt {
    /// a plain number with this many decimals and a unit after it ("1400 Hz", "2.5 s")
    Num(u8, &'static str),
    /// one of these names (the value is the index)
    Pick(&'static [&'static str]),
    /// a pan position, -100..100: "L40", "C", "R40"
    Pan,
    /// a signed amount named by its side: below 0 the first word, above the second ("in 40", "out 25"), 0 "off"
    Sides(&'static str, &'static str),
    /// a MIDI note, by name and octave ("C4" = 60)
    Note,
}

/// One setting of a sound: shown under `group` as `label`, stored as "sound.key".
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SoundParam {
    pub key: &'static str,
    pub label: &'static str,
    pub group: &'static str,
    pub min: f32,
    pub max: f32,
    /// what X+←→ adds (X+↑↓ ten times as much)
    pub step: f32,
    pub default: f32,
    pub fmt: Fmt,
    /// the MIDI note ENTER plays while the cursor is on it (a drum's own key; 0: none)
    pub note: u8,
    /// steps and shows on a log scale (frequencies, times): each step the same ratio, about 3 % (×10: a third of an octave)
    pub log: bool,
    /// a pick's choices in subgroups (PRESET: "lead", "pad", "sfx" …): each choice's, by its place; empty: none. The
    /// subgroups come in the order their first choice does; the popup shows them as tabs.
    pub sub: &'static [&'static str],
    /// a pick's choices in the order shown (and stepped through), by their places; empty: as they are numbered. Lets a
    /// list that grows at its end (songs keep the number) show its new choices where they belong (the delay's TIME).
    pub order: &'static [u8],
    /// a pick's choices in a few words each, by their places (the wind sound's presets, for the EWI page's list); empty: none
    pub about: &'static [&'static str],
}

impl SoundParam {
    pub fn show(&self, v: f32) -> String {
        match self.fmt {
            Fmt::Num(d, unit) => {
                let s = format!("{:.*}", d as usize, v);
                let s = if s.starts_with('-') && s[1..].chars().all(|c| c == '0' || c == '.') { s[1..].to_string() } else { s };   // no "-0"
                if unit.is_empty() { s } else { format!("{s} {unit}") }
            }
            Fmt::Pick(names) => names.get(v.round().max(0.0) as usize).copied().unwrap_or("?").to_string(),
            Fmt::Pan => { let p = v.round() as i32; if p == 0 { "C".into() } else if p < 0 { format!("L{}", -p) } else { format!("R{p}") } }
            Fmt::Sides(neg, pos) => { let p = v.round() as i32; if p == 0 { "off".into() } else if p < 0 { format!("{neg} {}", -p) } else { format!("{pos} {p}") } }
            Fmt::Note => crate::model::note_name(v.round().clamp(0.0, 127.0) as i32),
        }
    }
    /// Where `v` sits in the range, 0..1 (on a log scale for a log setting).
    pub fn place(&self, v: f32) -> f32 {
        if self.max <= self.min { return 0.0; }
        let f = if self.log && self.min > 0.0 { (v.max(self.min) / self.min).ln() / (self.max / self.min).ln() } else { (v - self.min) / (self.max - self.min) };
        f.clamp(0.0, 1.0)
    }
    /// One step up or down (`n` steps), kept in range and on the step grid.
    pub fn nudge(&self, v: f32, n: i32) -> f32 {
        if self.log && self.min > 0.0 && n != 0 {
            let x = ((v * 2f32.powf(n as f32 / 24.0)) / self.step).round() * self.step;
            let x = if x == v { v + self.step * n.signum() as f32 } else { x };   // always moves, low down too
            return x.clamp(self.min, self.max);
        }
        let x = v + self.step * n as f32;
        let x = (x / self.step).round() * self.step;
        x.clamp(self.min, self.max)
    }
}

/// The settings of a sound by name ("lead", "guitar", "bass", "drums", "master") under one of its presets: the
/// engine's list. Every preset's list has the same settings in the same order; only the defaults differ (a preset
/// is its defaults: fixed in the engine, never saved; the song keeps only what differs from them). The first
/// setting of a sound with presets is PRESET (`PRESET_KEY`); a sound without (the master) ignores the number.
pub type ParamsOf = fn(&str, usize) -> &'static [SoundParam];

/// No sound engine: no settings.
pub fn no_params(_: &str, _: usize) -> &'static [SoundParam] { &[] }

/// The articulations a sound plays (places in `ARTS`), in the order the fx kinds map shows them.
pub type ArtsOf = fn(&str) -> &'static [u8];
/// No sound engine: none.
pub fn no_arts(_: &str) -> &'static [u8] { &[] }

/// The setting that picks a sound's preset.
pub const PRESET_KEY: &str = "preset";
/// The multi sound's MULTI setting (2026-11-28): picks a multisample from the library (`multis`); the song keeps its path in
/// `Song.multis`, not as a value.
pub const MULTI_KEY: &str = "multi";

/// The preset a channel's sound is on (0: the first).
pub fn preset_of(song: &Song, ch: u8, sound: &str) -> usize {
    song.sound_set.get(&(ch, format!("{sound}.{PRESET_KEY}"))).map_or(0, |v| v.round().max(0.0) as usize)
}

/// The CROSSFADE settings' keys start so. They say how one sound gives way to the next, so they belong to the channel rather
/// than to a preset or an instrument: another one keeps them.
pub const XFADE_KEYS: &str = "xf_";
/// Channel `ch` plays `to` instead of `from` now: its CROSSFADE settings go along.
pub fn carry_xfade(song: &mut Song, ch: u8, from: &str, to: &str) {
    if from == to || from.is_empty() || to.is_empty() { return; }
    let key = |s: &str| format!("{s}.{XFADE_KEYS}");
    let (a, b) = (key(from), key(to));
    let had: Vec<(String, f32)> = song.sound_set.iter().filter_map(|((c, k), v)| (*c == ch).then(|| k.strip_prefix(&a)).flatten().map(|k| (format!("{b}{k}"), *v))).collect();
    song.sound_set.retain(|(c, k), _| !(*c == ch && k.starts_with(&b)));
    for (k, v) in had { song.sound_set.insert((ch, k), v); }
}

/// Another preset: the channel's own changes to the sound go (they were made on the old one), the preset's
/// values are its defaults.
pub fn set_preset(song: &mut Song, ch: u8, sound: &str, preset: usize) {
    let pre = format!("{sound}.");
    song.sound_set.retain(|(c, k), _| !(*c == ch && k.strip_prefix(&pre).is_some_and(|k| !k.starts_with(XFADE_KEYS))));
    if preset > 0 { song.sound_set.insert((ch, format!("{pre}{PRESET_KEY}")), preset as f32); }
}

/// Every articulation any built-in instrument plays, as (fx label, name): an articulation fx (`FxKind::Art`) stores
/// its place here, so the list only ever grows at the end. Each instrument plays its own few (`ArtsOf`; the engine
/// says what each does there); a note whose instrument lacks it plays plain.
pub const ARTS: [(&str, &str); 46] = [
    ("GH", "ghost"), ("AC", "accent"), ("ST", "staccato"), ("LG", "legato"), ("SL", "slide in"), ("FL", "fall"),
    ("SP", "slap"), ("PP", "pop"), ("HA", "harmonic"), ("PH", "pinch"), ("SC", "scrape"), ("VB", "vibrato"),
    ("OC", "octave"), ("P5", "fifth"), ("SW", "swell"), ("SB", "stab"), ("SF", "sforzando"), ("PZ", "pizzicato"),
    ("MA", "marcato"), ("TR", "trill"), ("A47", "arp major"), ("A37", "arp minor"), ("A7C", "arp power"), ("AOC", "arp octave"),
    ("A57", "arp sus"), ("A36", "arp dim"), ("FLM", "flam"), ("DRG", "drag"), ("RIM", "rim"), ("CHK", "choke"),
    ("BZ", "buzz"), ("PRC", "percussion"), ("SOF", "soft"), ("BRT", "bright"), ("DRK", "dark"), ("SUB", "sub"),
    ("ZAP", "zap"), ("BLP", "blip"), ("HMR", "hammer-on"), ("TAP", "tap"), ("PCK", "pick"), ("THM", "thumb"),
    ("TRM", "tremolo"), ("WAH", "wah"), ("DV", "dive"), ("WHM", "whammy"),
];
/// An articulation by its place in `ARTS` ("?" past the end).
pub fn art(i: i32) -> (&'static str, &'static str) { ARTS.get(i.max(0) as usize).copied().unwrap_or(("?", "?")) }
/// The place of an articulation in `ARTS` by its name.
pub fn art_index(name: &str) -> Option<usize> { ARTS.iter().position(|(_, n)| *n == name) }

use crate::model::{Song, MASTER_CH, SOUNDS};

/// An Audio Unit's setting as the shell found it (`App::au_info`): its name and range; (2026-11-27) its unit as the
/// plugin gives it (`AuParam::unit`: AudioUnitParameterUnit, 1 a list, 2 on / off …), the names of a list's choices
/// (BigSky's machines), whether it moves on a log scale.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AuParam { pub name: String, pub min: f32, pub max: f32, pub default: f32, pub unit: u32, pub names: Vec<String>, pub log: bool }
impl AuParam {
    /// A choice from a list (its unit says so, or it names its values): stepped one at a time.
    pub fn is_list(&self) -> bool { self.unit == 1 || self.unit == 2 || !self.names.is_empty() }
    /// Where `v` sits in its range, 0..1.
    pub fn frac(&self, v: f32) -> f32 { if self.max > self.min { ((v - self.min) / (self.max - self.min)).clamp(0.0, 1.0) } else { 0.0 } }
}
/// What an Audio Unit offers: its settings (in its own order) and factory presets (number, name).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct AuInfo { pub params: Vec<AuParam>, pub presets: Vec<(i32, String)> }
/// The sound name `instruments` gives a channel that plays Audio Units (the SOUNDS page shows its plugins).
pub const AU: &str = "au";

/// An effect's ON switch ("d_on", "rev_on"…: a pick of off / on): D tapped flips it.
pub fn is_on_switch(p: &SoundParam) -> bool { p.key.ends_with("_on") && matches!(p.fmt, Fmt::Pick(n) if n.len() == 2) }

/// The instruments of a song, in column order: each MIDI channel one of whose note columns uses a
/// built-in sound or an Audio Unit instrument (`AU`; the first such column picks it), as (channel, sound name);
/// then the master.
pub fn instruments(song: &Song) -> Vec<(u8, &'static str)> {
    let mut out: Vec<(u8, &'static str)> = vec![];
    for t in &song.tracks {
        if t.points() || out.iter().any(|(c, _)| *c == t.ch) { continue; }
        if song.plugins.get(&t.ch).and_then(|c| c.first()).is_some_and(|p| p.is_instrument()) { out.push((t.ch, AU)); continue; }
        if t.sound == 0 { continue; }
        out.push((t.ch, SOUNDS[t.sound as usize % SOUNDS.len()]));
    }
    out.push((MASTER_CH, "master"));
    out
}

fn key_of(sound: &str, p: &SoundParam) -> String { format!("{sound}.{}", p.key) }

/// A setting's value in the song (its default when not set).
pub fn value(song: &Song, ch: u8, sound: &str, p: &SoundParam) -> f32 {
    song.sound_set.get(&(ch, key_of(sound, p))).copied().unwrap_or(p.default)
}

/// Set a setting; at its default it is dropped from the song.
pub fn set_value(song: &mut Song, ch: u8, sound: &str, p: &SoundParam, v: f32) {
    let k = (ch, key_of(sound, p));
    if (v - p.default).abs() < p.step * 0.01 { song.sound_set.remove(&k); } else { song.sound_set.insert(k, v); }
}

/// How many groups the SOUNDS page puts side by side; more go on the next line.
pub const GRID_COLS: usize = 4;
/// Groups to a line for a sound's settings (three lines fit): the drum kit's fourteen seven to a line (their labels
/// are short), a tonal sound's fourteen five to a line, up to twelve four.
pub fn grid_cols(params: &[SoundParam]) -> usize {
    let n = groups(params).len();
    if n > 12 && by_note(params) { 7 } else if n > 12 { 5 } else { GRID_COLS }
}
/// The SOUNDS page's pages (2026-11-25: a tonal sound's LFOs went past the room): each line of groups (`rows`: its tallest
/// group's settings) goes on the page it starts on, a new page when it wouldn't fit above the piano. The page with
/// the cursor's line is shown.
pub fn page_of_lines(rows: &[usize]) -> Vec<usize> {
    let (mut page, mut y) = (0, SND_TOP);
    rows.iter().map(|&r| {
        let h = SND_LINE_GAP + r as f32 * 24.0;
        // its last setting's line (header 28 px, a row 24) and the bar under it
        if y > SND_TOP && y + 14.0 + r as f32 * 24.0 > SND_BOTTOM { page += 1; y = SND_TOP; }
        y += h;
        page
    }).collect()
}
/// Where the SOUNDS page's groups start, and the lowest a line's last setting may reach (the piano is under it).
pub const SND_TOP: f32 = 80.0;
pub const SND_BOTTOM: f32 = 584.0;
/// From one line of groups to the next: the header and the gap, plus 24 px a setting.
pub const SND_LINE_GAP: f32 = 40.0;
/// Groups that start a line of their own (2026-11-25: LFO 1 under TIMBRE, FM 2, PHASER, FLANGER; ENV 1 under the LFOs and MOD).
pub const LINE_STARTS: [&str; 3] = ["LFO 1", "ENV 1", "DELAY 2"];
/// The SOUNDS page's lines: the groups (by their place in `groups`) on each, `grid_cols` to a line, a new one at
/// `LINE_STARTS`.
pub fn grid_lines(params: &[SoundParam]) -> Vec<Vec<usize>> {
    let cols = grid_cols(params);
    let mut lines: Vec<Vec<usize>> = Vec::new();
    for (g, (name, _)) in groups(params).iter().enumerate() {
        match lines.last_mut() {
            Some(l) if l.len() < cols && !LINE_STARTS.contains(name) => l.push(g),
            _ => lines.push(vec![g]),
        }
    }
    lines
}
/// The kind a SOUNDS group plays, when it is one of the kit's ("KICK" → 0).
pub fn drum_group(group: &str) -> Option<usize> { DRUM_KINDS.iter().position(|k| k.eq_ignore_ascii_case(group)) }

/// A sound's settings by group, in order: (group name, indices into `params`).
pub fn groups(params: &[SoundParam]) -> Vec<(&'static str, Vec<usize>)> {
    let mut out: Vec<(&'static str, Vec<usize>)> = vec![];
    for (i, p) in params.iter().enumerate() {
        // a group's settings mostly come together: the last one first
        if let Some((_, v)) = out.last_mut().filter(|(g, _)| *g == p.group) { v.push(i); continue; }
        match out.iter_mut().find(|(g, _)| *g == p.group) { Some((_, v)) => v.push(i), None => out.push((p.group, vec![i])) }
    }
    out
}

/// Live readings from the sound engine for the screen: the MIXER page's levels (`peaks`: per channel 0..16, the
/// master (16) and the rigs (17 EWI, 18 SL88: `crate::rig`, written by the standalone's rack), the peak of what it plays as a linear gain in f32 bits, falling back over a few hundred ms) and what
/// moves in the sound the SOUNDS page shows (`live`). The app makes one (`App::meters`) and the shell hands the same one
/// to the engine (`Synth::share_meters`), which only ever stores into it (relaxed atomics: no lock, no allocation).
pub type Meters = std::sync::Arc<Readings>;
pub struct Readings { pub peaks: [std::sync::atomic::AtomicU32; 17 + crate::rig::RIGS], pub live: Live, pub au: AuLive, pub smp: SmpLive }

pub fn new_meters() -> Meters {
    std::sync::Arc::new(Readings { peaks: std::array::from_fn(|_| std::sync::atomic::AtomicU32::new(0)), live: Live::default(), au: AuLive::default(), smp: SmpLive::default() })
}

/// How many sampler voices the multi sound's drawings follow (the engine's voices a channel).
pub const SMP_VOICES: usize = 16;
const SMP_PER: usize = 8;

/// The multi sound's voices now (2026-11-28, the browser and the SAMPLE / PLAY drawings; written by the engine after
/// each block, relaxed stores only, for the channel in `watch` (+ 1; 0: none)): per voice [zone, layer, sample, place
/// in its sample 0..1, velocity 0..1, level now, key, let go]; `n` how many sound, `blocks` counts the blocks.
pub struct SmpLive { pub watch: std::sync::atomic::AtomicU32, pub n: std::sync::atomic::AtomicU32, pub blocks: std::sync::atomic::AtomicU32,
    pub v: [[std::sync::atomic::AtomicU32; SMP_PER]; SMP_VOICES] }
impl Default for SmpLive {
    fn default() -> SmpLive { SmpLive { watch: Default::default(), n: Default::default(), blocks: Default::default(), v: std::array::from_fn(|_| std::array::from_fn(|_| Default::default())) } }
}
/// One sampler voice as the screen sees it (`SmpLive::read`).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct SmpNow { pub zone: usize, pub layer: usize, pub slot: usize, pub at: f32, pub vel: f32, pub level: f32, pub note: u8, pub released: bool }
impl SmpLive {
    /// The engine's side: channel `ch` (the watched one) has these voices sounding.
    pub fn store(&self, voices: &[SmpNow]) {
        use std::sync::atomic::Ordering::Relaxed;
        let n = voices.len().min(SMP_VOICES);
        for (k, v) in voices.iter().take(n).enumerate() {
            let x = [v.zone as f32, v.layer as f32, v.slot as f32, v.at, v.vel, v.level, v.note as f32, if v.released { 1.0 } else { 0.0 }];
            for (j, a) in x.iter().enumerate() { self.v[k][j].store(a.to_bits(), Relaxed); }
        }
        self.n.store(n as u32, Relaxed);
        self.blocks.fetch_add(1, Relaxed);
    }
    /// The voices of channel `ch` now (another channel watched: none).
    pub fn read(&self, ch: u8) -> Vec<SmpNow> {
        use std::sync::atomic::Ordering::Relaxed;
        if self.watch.load(Relaxed) != ch as u32 + 1 { return vec![]; }
        (0..(self.n.load(Relaxed) as usize).min(SMP_VOICES)).map(|k| {
            let g = |j: usize| f32::from_bits(self.v[k][j].load(Relaxed));
            SmpNow { zone: g(0) as usize, layer: g(1) as usize, slot: g(2) as usize, at: g(3), vel: g(4), level: g(5), note: g(6) as u8, released: g(7) > 0.5 }
        }).collect()
    }
    /// The channel the screen follows (None: nothing), for the engine.
    pub fn watched(&self) -> Option<usize> { let w = self.watch.load(std::sync::atomic::Ordering::Relaxed); (w > 0).then(|| w as usize - 1) }
}

/// How many of a chain's Audio Unit effects report what they do (`AuLive`).
pub const AU_SLOTS: usize = 6;

/// STEP BACK, a sample on: how far down the echoes (or a plugin's reverb) are, 0 to `full`, `since` samples after the note
/// changed. Down within 6 ms as it does, for 0.22 s; up again over 0.35 s on a note still held, 0.12 s when nothing plays.
pub fn step_back(back: f32, full: f32, playing: bool, since: usize, sr: f32) -> f32 {
    let (to, secs) = if !playing { (0.0, 0.12) } else if since < (0.22 * sr) as usize { (full, 0.006) } else { (0.0, 0.35) };
    let b = back + (to - back) / (secs * sr);
    if to == 0.0 && b < 1e-4 { 0.0 } else { b }
}

/// What each Audio Unit effect is doing (2026-11-27, written by the standalone's rack after each block, relaxed stores
/// only): per channel (16: the master) and place in its chain, [its input's peak, its output's peak, seconds since its
/// input last went over -40 dB]; `blocks` counts the rack's blocks (a stream that stops, stops it).
pub struct AuLive { pub v: [[[std::sync::atomic::AtomicU32; 3]; AU_SLOTS]; 17 + crate::rig::RIGS], pub blocks: std::sync::atomic::AtomicU32 }
impl Default for AuLive {
    fn default() -> AuLive { AuLive { v: std::array::from_fn(|_| std::array::from_fn(|_| std::array::from_fn(|_| std::sync::atomic::AtomicU32::new(0)))), blocks: Default::default() } }
}
impl AuLive {
    /// [input peak, output peak, seconds since the input's last hit] of channel `ch`'s effect at `slot`.
    pub fn get(&self, ch: u8, slot: usize) -> [f32; 3] {
        let Some(v) = self.v.get(ch as usize).and_then(|c| c.get(slot)) else { return [0.0; 3] };
        std::array::from_fn(|k| f32::from_bits(v[k].load(std::sync::atomic::Ordering::Relaxed)))
    }
    pub fn set(&self, ch: u8, slot: usize, x: [f32; 3]) {
        if let Some(v) = self.v.get(ch as usize).and_then(|c| c.get(slot)) {
            for k in 0..3 { v[k].store(x[k].to_bits(), std::sync::atomic::Ordering::Relaxed); }
        }
    }
}

/// A meter's level (linear peak).
pub fn meter(m: &Meters, ch: u8) -> f32 { m.peaks.get(ch as usize).map_or(0.0, |a| f32::from_bits(a.load(std::sync::atomic::Ordering::Relaxed))) }

// ----- what moves (2026-11-26): the SOUNDS page draws each LFO's shape, each envelope, the vibrato, the phaser's and
// flanger's sweeps and the rotary's horn, with a dot where the sound is in it now -----

/// The things the SOUNDS page draws, by bit (`LIVE_GROUPS`: the group each sits in). Each is drawn from its settings
/// (redrawn as they change); the engine adds where the sound is in it now for those it has values for (`Live`).
pub const LIVE_GROUPS: [&str; LIVE_KINDS] = ["LFO 1", "LFO 2", "LFO 3", "ENV 1", "ENV 2", "ENV 3", "VIBRATO", "PHASER", "FLANGER", "ROTARY",
    // 2026-11-26, the second round: the level envelope, the filters, the pitch envelope and sync, FM, the oscillators,
    // WAH, BREATH
    "ENVELOPE", "FILTER", "FILTER 2", "PITCH", "FM", "FM 2", "OSC", "OSC 3", "OSC 4", "WAH", "BREATH",
    // the third: TIMBRE, FX, the amp, the compressor and gate, the chorus, the delay and its echoes, BBD, FORMANT, DRIFT,
    // the step tables, the voices, the modulation sources; the kit's delay and each drum
    "TIMBRE", "FX", "AMP", "MIX", "CHORUS", "DELAY", "BBD", "FORMANT", "DRIFT", "STEPS", "VOICE", "MOD", "MOD 2",
    "KIT", "KICK", "STICK", "SNARE", "CLAP", "TOM", "CONGA", "RIDE", "HAT", "SHAKER", "CHINA", "BELL", "CRASH",
    // 2026-11-27, the master: its reverb's tail, EQ, glue, and the width and ceiling
    "REVERB", "EQ", "GLUE", "MASTER",
    // 2026-12-16: how one sound (or chord) gives way to the next
    "CROSSFADE",
    // 2026-12-23: what a wind controller's breath and thumb plate do
    "WIND"];
pub const LIVE_KINDS: usize = 53;
/// The amp's BODY, one shape a choice (append only: songs keep the place): how many dB less above which frequency. "guitar" is
/// Allan Holdsworth's lead on "0274" as measured from the recording; used by the engine and by the amp's drawing.
pub const BODIES: [(f32, f32); 6] = [(0.0, 1180.0), (12.0, 1050.0), (9.0, 1250.0), (8.0, 1260.0), (5.0, 1180.0), (7.0, 1550.0)];
pub const LIVE_LFO: usize = 0;
pub const LIVE_ENV: usize = 3;
pub const LIVE_VIB: usize = 6;
pub const LIVE_PHASER: usize = 7;
pub const LIVE_FLANGER: usize = 8;
pub const LIVE_ROTARY: usize = 9;
pub const LIVE_AMP_ENV: usize = 10;
pub const LIVE_FILTER: usize = 11;
pub const LIVE_FILTER2: usize = 12;
pub const LIVE_PITCH: usize = 13;
pub const LIVE_FM: usize = 14;
pub const LIVE_FM2: usize = 15;
pub const LIVE_OSC: usize = 16;
pub const LIVE_OSC3: usize = 17;
pub const LIVE_OSC4: usize = 18;
pub const LIVE_WAH: usize = 19;
pub const LIVE_BREATH: usize = 20;
pub const LIVE_TIMBRE: usize = 21;
pub const LIVE_FX: usize = 22;
pub const LIVE_AMP: usize = 23;
pub const LIVE_MIX: usize = 24;
pub const LIVE_CHORUS: usize = 25;
pub const LIVE_DELAY: usize = 26;
pub const LIVE_BBD: usize = 27;
pub const LIVE_FORMANT: usize = 28;
pub const LIVE_DRIFT: usize = 29;
pub const LIVE_STEPS: usize = 30;
pub const LIVE_VOICE: usize = 31;
pub const LIVE_MOD: usize = 32;
pub const LIVE_MOD2: usize = 33;
pub const LIVE_KIT: usize = 34;
/// the drums, by kind (`DRUM_KINDS`): KICK … CRASH
pub const LIVE_DRUM: usize = 35;
pub const LIVE_REVERB: usize = 47;
pub const LIVE_EQ: usize = 48;
pub const LIVE_GLUE: usize = 49;
pub const LIVE_MASTER: usize = 50;
pub const LIVE_CROSS: usize = 51;
pub const LIVE_WIND: usize = 52;
/// Each thing's values (`Live::vals`, `LIVE_PER` each): an LFO its phase (0..1), value (-1..1) and how much of it its FADE
/// lets through (0..1); an envelope (ENV 1–3, ENVELOPE, BREATH's) its level (0..1) and stage (1 attack, 2 decay, 3
/// release); the vibrato its phase and how far its onset has come (0..1); the phaser and flanger their sweep's phase; the
/// rotary its horn's and drum's phases; FILTER the cutoff now (Hz), the resonance (0..0.95) and the filter envelope
/// (0..1); FILTER 2 its BASE (Hz) and WIDTH (octaves) now; PITCH the note's age (s), the sync now (semitones) and the
/// pitch envelope now (semitones); FM / FM 2 the amount now (0..1) and the note's age; OSC the pulse width now (0..1) and
/// the wave (the step table can change it); WAH its cutoff now (Hz); TIMBRE the fold, PD and sub now (0..1); MIX the
/// level the compressor follows (linear), the gain it applies (dB) and how open the gate is (0..1); CHORUS its sweep's
/// phase; DELAY, BBD and KIT the seconds since the channel's last note and the delay's time (s); FORMANT the vowel
/// (0..4), shift and resonance now; DRIFT the pitch's and the filter's wander now (-1..1); STEPS the step it is on;
/// VOICE how many voices sound, how many are held and the newest's level; MOD the newest note's velocity and
/// aftertouch; MOD 2 its key ((note - 60) / 48), its random value and the wheel (0..1); a drum the seconds since its
/// newest hit and that hit's velocity; REVERB the seconds since the send last rose; GLUE the level it follows and its
/// gain (dB); MASTER the peak going into the ceiling and the peak out; CROSSFADE how far the one under way has come (0..1); WIND the
/// breath and the plate now (0..1).
pub const LIVE_PER: usize = 3;
pub const LIVE_VALS: usize = LIVE_PER * LIVE_KINDS;
/// A set of `LIVE_GROUPS` things, by bit.
pub type LiveMask = u64;

/// What moves in one channel's sound, from the engine. The app says which channel and which things it shows
/// (`watch`: channel + 1, 0 none, and the things' bits from bit 8: `watch_word`); after each block the engine stores
/// those things' values (`vals`), which are shown (`on`: the dot means something now, a note is sounding or the channel
/// is awake), which move (`moving`) and the channel they are of (`who`, + 1), then counts the block (`blocks`). When the
/// app watches nothing the engine stores nothing.
pub struct Live {
    pub watch: std::sync::atomic::AtomicU64,
    pub on: std::sync::atomic::AtomicU64,
    pub moving: std::sync::atomic::AtomicU64,
    pub who: std::sync::atomic::AtomicU32,
    pub blocks: std::sync::atomic::AtomicU32,
    pub vals: [std::sync::atomic::AtomicU32; LIVE_VALS],
}

impl Default for Live {
    fn default() -> Self {
        Live { watch: Default::default(), on: Default::default(), moving: Default::default(), who: Default::default(), blocks: Default::default(),
               vals: std::array::from_fn(|_| Default::default()) }
    }
}

/// The engine's last word on one channel (`Live::read_for`): the things shown and moving, and their values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LiveNow { pub on: LiveMask, pub moving: LiveMask, pub v: [f32; LIVE_VALS] }
impl Default for LiveNow { fn default() -> Self { LiveNow { on: 0, moving: 0, v: [0.0; LIVE_VALS] } } }
impl LiveNow {
    /// Thing `k` shown (its values mean something now).
    pub fn shown(&self, k: usize) -> bool { self.on & 1 << k != 0 }
    /// Thing `k`'s values.
    pub fn of(&self, k: usize) -> [f32; LIVE_PER] { std::array::from_fn(|j| self.v[LIVE_PER * k + j]) }
}

impl Live {
    /// What the engine last stored for channel `ch`: nothing shown when its last store was another's.
    pub fn read_for(&self, ch: u8) -> LiveNow {
        use std::sync::atomic::Ordering::Relaxed;
        let v = std::array::from_fn(|i| f32::from_bits(self.vals[i].load(Relaxed)));
        if self.who.load(Relaxed) != ch as u32 + 1 { return LiveNow { v, ..LiveNow::default() }; }
        LiveNow { on: self.on.load(Relaxed), moving: self.moving.load(Relaxed), v }
    }
    /// Only which things are shown and which move for channel `ch` (none: another's), without the values.
    pub fn flags_for(&self, ch: u8) -> (LiveMask, LiveMask) {
        use std::sync::atomic::Ordering::Relaxed;
        if self.who.load(Relaxed) != ch as u32 + 1 { (0, 0) } else { (self.on.load(Relaxed), self.moving.load(Relaxed)) }
    }
    /// The channel and things the app watches (None: nothing).
    pub fn watched(&self) -> Option<(usize, LiveMask)> {
        let w = self.watch.load(std::sync::atomic::Ordering::Relaxed);
        if w & 255 == 0 { None } else { Some(((w & 255) as usize - 1, w >> 8)) }
    }
    /// The engine's side, after a block: channel `ch`'s things in `mask`, shown (`on`) and moving, with their values.
    pub fn store(&self, ch: usize, on: LiveMask, moving: LiveMask, vals: &[f32; LIVE_VALS], mask: LiveMask) {
        use std::sync::atomic::Ordering::Relaxed;
        for k in 0..LIVE_KINDS {
            if mask & 1 << k == 0 { continue; }
            for j in 0..LIVE_PER { self.vals[LIVE_PER * k + j].store(vals[LIVE_PER * k + j].to_bits(), Relaxed); }
        }
        self.on.store(on & mask, Relaxed);
        self.moving.store(moving & mask, Relaxed);
        self.who.store(ch as u32 + 1, Relaxed);
        self.blocks.fetch_add(1, Relaxed);
    }
}
/// Which sample of a multisample: its zone, and its layer and place in the layer (None: the one the zone draws, its
/// loudest layer's first).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Take { pub zone: usize, pub layer: Option<usize>, pub slot: usize }
/// `Shapes.multi_peaks`: (path, take, from, to, n) → n (min, max) peaks of that sample's frames [from, to) (`to` past
/// its end: to its end).
pub type PeaksFn = fn(&str, Take, f64, f64, usize) -> Vec<(f32, f32)>;

/// What the drawings read from the engine (`Shell.shapes`, from the engine: `noteline_synth::SHAPES`), so they draw what
/// it plays; `PLAIN` without one (plain waves, no tables).
#[derive(Clone, Copy)]
pub struct Shapes {
    /// wave `w` (the engine's WAVE list) at phase `p` (0..1) with pulse width `pw` (0..1), -1..1
    pub wave: fn(u8, f32, f32) -> f32,
    /// step table `t`'s step `i` (STEPS: TABLE): what it sets there
    pub step: fn(u8, usize) -> StepAt,
    /// FORMANT's four bands at vowel `v` (0..4), shift (semitones), resonance (0..1): (Hz, gain, bandwidth / Hz)
    pub formant: fn(f32, f32, f32) -> Bands,
    /// the delay's TIME choice `i` in beats
    pub delay_beats: fn(usize) -> f32,
    /// a drum kind's (`DRUM_KINDS`) own variation: its body's pitch (Hz, 0 noise), how long it rings (s, at DECAY 100)
    /// and how far its pitch falls at the strike (octaves)
    pub drum: fn(usize) -> (f32, f32, f32),
    /// the master reverb's TYPE `k` at SIZE `s` (0..1): how long its tail takes to fall 60 dB (s)
    pub reverb: fn(u8, f32) -> f32,
    /// a multisample (its path under `multis::DIR`, as the song keeps it): what the engine has of it
    pub multi: fn(&str) -> crate::multis::State,
    /// a multisample's zone's drawn sample: `n` (min, max) peaks of its frames [from, to) (not loaded: none)
    pub multi_peaks: PeaksFn,
}
/// FORMANT's four bands: (Hz, gain, bandwidth / Hz) each.
pub type Bands = [(f32, f32, f32); 4];
/// One step of a step table: the level (0..1), the note (semitones), the pulse width (0..1), the cutoff (semitones); None
/// where the table leaves it alone.
#[derive(Clone, Copy, Default, PartialEq, Debug)]
pub struct StepAt { pub vol: Option<f32>, pub note: Option<f32>, pub duty: Option<f32>, pub cut: Option<f32> }
pub const PLAIN: Shapes = Shapes { wave: plain_wave, step: |_, _| StepAt::default(), formant: |_, _, _| [(0.0, 0.0, 1.0); 4],
    delay_beats: |i| [0.25, 0.5, 0.75, 1.0, 1.5, 2.0, 1.0 / 3.0, 2.0 / 3.0, 0.0625, 0.125, 0.1875, 0.375, 1.0 / 12.0, 1.0 / 6.0, 4.0 / 3.0, 0.0].get(i).copied().unwrap_or(0.5), drum: |_| (0.0, 0.3, 0.0), reverb: |_, s| 0.5 + 3.0 * s, multi: |_| crate::multis::State::None, multi_peaks: |_, _, _, _, _| Vec::new() };
/// The plain waves without an engine (saw square pulse triangle sine, then a sine): for builds and tests without one.
pub fn plain_wave(w: u8, p: f32, pw: f32) -> f32 {
    match w {
        0 => 2.0 * p - 1.0,
        1 => if p < 0.5 { 1.0 } else { -1.0 },
        2 => if p < pw { 1.0 } else { -1.0 },
        3 => 4.0 * (p - 0.5).abs() - 1.0,
        _ => (p * std::f32::consts::TAU).sin(),
    }
}

/// An RBJ shelf's gain (dB) at `hz` (the master's EQ, at 48 kHz as the engine's): `db` under `f` (`high` false) or over it.
pub fn shelf_db(high: bool, hz: f32, f: f32, db: f32) -> f32 {
    if db == 0.0 { return 0.0; }
    let sr = 48000.0f64;
    let a = 10f64.powf(db as f64 / 40.0);
    let w0 = std::f64::consts::TAU * (f as f64).min(sr * 0.45) / sr;
    let (c, k) = (w0.cos(), 2.0 * a.sqrt() * w0.sin() / 2.0 * std::f64::consts::SQRT_2);
    let s = if high { -1.0 } else { 1.0 };
    let b = [a * ((a + 1.0) - s * (a - 1.0) * c + k), s * 2.0 * a * ((a - 1.0) - s * (a + 1.0) * c), a * ((a + 1.0) - s * (a - 1.0) * c - k)];
    let q = [(a + 1.0) + s * (a - 1.0) * c + k, -s * 2.0 * ((a - 1.0) + s * (a + 1.0) * c), (a + 1.0) + s * (a - 1.0) * c - k];
    let w = std::f64::consts::TAU * (hz as f64).min(sr * 0.49) / sr;
    let h = |x: [f64; 3]| { let (re, im) = (x[0] + x[1] * w.cos() + x[2] * (2.0 * w).cos(), -x[1] * w.sin() - x[2] * (2.0 * w).sin()); (re * re + im * im).sqrt() };
    (20.0 * (h(b) / h(q)).max(1e-9).log10()) as f32
}

/// A state-variable filter's gain (dB) at `hz`, cut off at `fc`, damping `k` (2 - 2 × resonance): `mode` 0 low, 1 band
/// (as the engine's: times max(k, 0.3)), 2 high, 3 notch, 4 peak. The analog filter it models (the engine's digital one
/// bends a little near the top: a test holds them within a dB or two).
pub fn svf_db(mode: u8, hz: f32, fc: f32, k: f32) -> f32 {
    let w = hz / fc.max(1.0);
    let d = ((1.0 - w * w).powi(2) + (k * w).powi(2)).sqrt().max(1e-9);
    let num = match mode { 0 => 1.0, 1 => w * k.max(0.3), 2 => w * w, 3 => (1.0 - w * w).abs(), _ => 1.0 + w * w };
    20.0 * (num / d).max(1e-6).log10()
}
/// The filter TYPE `ty` (the engine's FILTERS: low band high notch peak, low 4, legacy lp / hp, comb + / −, eq, ladder) at `hz`,
/// cut off at `fc`, resonance `res` (0..0.95): its gain in dB, as the engine's filter shapes the sound.
pub fn filter_db(ty: u8, hz: f32, fc: f32, res: f32) -> f32 {
    let k = 2.0 - 2.0 * res;
    match ty {
        5 => svf_db(0, hz, fc, k) + svf_db(0, hz, fc, 1.2),
        6 | 7 => svf_db(if ty == 6 { 0 } else { 2 }, hz, fc, 2.0 - 2.0 * (res * 1.04).min(0.985)),
        8 | 9 => {
            // x + sign · res · (the output one period of the cutoff ago): peaks at the cutoff's harmonics (+) or between them (−)
            let sign = if ty == 8 { 1.0 } else { -1.0 };
            let ph = std::f32::consts::TAU * hz / fc.max(1.0);
            let (re, im) = (1.0 - sign * res * ph.cos(), sign * res * ph.sin());
            -10.0 * (re * re + im * im).max(1e-9).log10()
        }
        10 => {
            let db = if res <= 0.5 { -18.0 + 36.0 * res } else { 18.0 * (res - 0.5) / 0.45 };
            let a = 10f32.powf(db / 40.0);
            let kk = 1.0 / (0.9 * a);
            // 1 + kk (a² − 1) · band, band = s / (s² + kk s + 1) at s = j w
            let w = hz / fc.max(1.0);
            let (dr, di) = (1.0 - w * w, kk * w);
            let g = kk * (a * a - 1.0);
            // band = j w / (dr + j di) = (w di + j w dr) / (dr² + di²)
            let m = (dr * dr + di * di).max(1e-9);
            let (br, bi) = (w * di / m, w * dr / m);
            let (re, im) = (1.0 + g * br, g * bi);
            10.0 * (re * re + im * im).max(1e-9).log10()
        }
        11 => {
            // four one-pole low passes (1 + j w)^4, the last fed back 4.1 res times (`dsp::ladder`)
            let (w, fb) = (hz / fc.max(1.0), 4.1 * res);
            let (re, im) = (1.0 - w * w, 2.0 * w);                          // (1 + j w)²
            let (re, im) = (re * re - im * im + fb, 2.0 * re * im);         // ^4, + the feedback
            20.0 * (1.0 + 0.5 * fb).log10() - 10.0 * (re * re + im * im).max(1e-9).log10()
        }
        m => svf_db(m.min(4), hz, fc, k),
    }
}

/// An LFO SHAPE's value at phase `p` (0..1), -1..1: the engine's own (noteline-synth `modlfo::shape`, which a test
/// holds it to), for the drawing; random (6) has none.
pub fn lfo_shape(s: u8, p: f32) -> f32 {
    match s {
        1 => if p < 0.25 { 4.0 * p } else if p < 0.75 { 2.0 - 4.0 * p } else { 4.0 * p - 4.0 },
        2 => if p < 0.5 { 1.0 } else { -1.0 },
        3 => 1.0 - 2.0 * p,
        4 => p,
        5 => { const E: f32 = 0.018_315_64; ((-4.0 * p).exp() - E) / (1.0 - E) }
        _ => (p * std::f32::consts::TAU).sin(),
    }
}
/// The `watch` word for channel `ch` and the things `mask` (bits).
pub fn watch_word(ch: Option<u8>, mask: LiveMask) -> u64 { ch.filter(|c| *c <= crate::model::MASTER_CH).map_or(0, |c| (c as u64 + 1) | mask << 8) }
/// The live things a page of SOUNDS groups shows (bits of `LIVE_GROUPS`).
pub fn live_mask<'a>(groups: impl IntoIterator<Item = &'a str>) -> LiveMask {
    groups.into_iter().filter_map(|g| LIVE_GROUPS.iter().position(|x| *x == g)).fold(0, |m, k| m | 1 << k)
}

// ----- the modulation page (2026-11-26): each LFO and envelope with what it moves beside it -----

/// A place on the SOUNDS page's grid: one of the sound's groups (by its place in `groups`), or the target of a
/// modulation source (`SOURCES`, by its group's place): a copy of the group its DEST moves, beside it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot { Group(usize), Target(usize) }
/// One line of the grid: its slots, how many go side by side (`cols`) and the rows it makes room for.
#[derive(Clone, Debug, PartialEq)]
pub struct Line { pub slots: Vec<Slot>, pub cols: usize, pub rows: usize }
/// The groups that get their target beside them, each taking two columns: the modulation page's line of LFOs and
/// line of envelopes, six columns each.
pub const SOURCES: [&str; 6] = ["LFO 1", "LFO 2", "LFO 3", "ENV 1", "ENV 2", "ENV 3"];
/// The rows a target column has room for, whatever it shows (the tallest group, 7, and a readout): the modulation
/// page keeps its shape as the DESTs change.
pub const TARGET_ROWS: usize = 8;

/// The SOUNDS page's grid: `grid_lines`, but a line of `SOURCES` becomes source, target, source, target… six to a
/// line, and the other groups on it (MOD, MOD 2) go up onto the line before when there is room (else a line of their own).
pub fn layout(params: &[SoundParam]) -> Vec<Line> {
    let gs = groups(params);
    let cols = grid_cols(params);
    let tall = |l: &[usize]| l.iter().map(|g| gs[*g].1.len()).max().unwrap_or(0);
    let mut out: Vec<Line> = vec![];
    for l in grid_lines(params) {
        let (src, rest): (Vec<usize>, Vec<usize>) = l.iter().partition(|g| SOURCES.contains(&gs[**g].0));
        if src.is_empty() { out.push(Line { slots: l.iter().map(|g| Slot::Group(*g)).collect(), cols, rows: tall(&l) }); continue; }
        if !rest.is_empty() {
            match out.last_mut() {
                Some(prev) if prev.cols == cols && prev.slots.len() + rest.len() <= cols => {
                    prev.slots.extend(rest.iter().map(|g| Slot::Group(*g)));
                    prev.rows = prev.rows.max(tall(&rest));
                }
                _ => out.push(Line { slots: rest.iter().map(|g| Slot::Group(*g)).collect(), cols, rows: tall(&rest) }),
            }
        }
        out.push(Line { slots: src.iter().flat_map(|g| [Slot::Group(*g), Slot::Target(*g)]).collect(), cols: 2 * src.len().max(3), rows: tall(&src).max(TARGET_ROWS) });
    }
    out
}

/// The SOUNDS page's grid (`layout`) and the page each line is on (`page_of_lines`), and the page with the cursor's
/// slot (`spot`; None: the first).
pub fn sound_pages(params: &[SoundParam], spot: Option<Slot>) -> (Vec<Line>, Vec<usize>, usize) {
    let lines = layout(params);
    let pages = page_of_lines(&lines.iter().map(|l| l.rows).collect::<Vec<_>>());
    let cur_line = spot.and_then(|s| lines.iter().position(|l| l.slots.contains(&s))).unwrap_or(0);
    let page = pages.get(cur_line).copied().unwrap_or(0);
    (lines, pages, page)
}
/// The live things on the SOUNDS page shown with the cursor's slot `spot` (bits).
pub fn live_on_page(params: &[SoundParam], spot: Option<Slot>) -> LiveMask {
    let gs = groups(params);
    let (lines, pages, page) = sound_pages(params, spot);
    live_mask(lines.iter().zip(&pages).filter(|(_, p)| **p == page)
        .flat_map(|(l, _)| l.slots.iter().filter_map(|s| match s { Slot::Group(g) => Some(gs[*g].0), _ => None })))
}

/// How far a source's whole depth moves what it is sent to, in that setting's own terms (as the engine does it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Swing {
    /// adds this much (pulse width +45 %, a level +100 %)
    Add(f32),
    /// multiplies by 2 to the power of this many octaves (cutoff: 4)
    Octaves(f32),
    /// multiplies by this to the power of the modulation (the level envelope's times: 16)
    Times(f32),
    /// the level: × (1 + m), on a dB setting
    Gain,
    /// no setting of its own: this many semitones (pitch 12, fine pitch 1)
    Semis(f32),
    /// no setting of its own: a share 0..1 (WAH's pedal)
    Share,
}
/// What each DEST moves (noteline-synth `modlfo::DESTS` by name: a test holds the two together): the setting (its key;
/// "" none: a readout), the group shown for it when it has no setting ("": none), and how far. As `CC_KEYS`, the core
/// names the engine's settings here.
pub const DEST_TARGETS: [(&str, &str, &str, Swing); 33] = [
    ("pitch", "", "", Swing::Semis(12.0)), ("fine pitch", "", "", Swing::Semis(1.0)), ("pulse width", "pw", "", Swing::Add(45.0)),
    ("detune", "detune", "", Swing::Add(50.0)), ("osc 3", "square", "", Swing::Add(100.0)), ("noise", "noise", "", Swing::Add(100.0)),
    ("ring", "ring", "", Swing::Add(100.0)), ("sync", "sync", "", Swing::Add(36.0)), ("fm", "fm", "", Swing::Add(100.0)),
    ("cutoff", "cutoff", "", Swing::Octaves(4.0)), ("resonance", "reso", "", Swing::Add(95.0)), ("base", "base", "", Swing::Octaves(4.0)),
    ("width", "bw", "", Swing::Add(5.0)), ("level", "volume", "", Swing::Gain), ("pan", "pan", "", Swing::Add(100.0)),
    ("bits", "bits", "", Swing::Add(100.0)), ("rate", "srr", "", Swing::Add(100.0)), ("overdrive", "od", "", Swing::Add(100.0)),
    ("lfo 1 depth", "l1_depth", "", Swing::Add(100.0)), ("lfo 2 depth", "l2_depth", "", Swing::Add(100.0)), ("lfo 3 depth", "l3_depth", "", Swing::Add(100.0)),
    ("attack", "attack", "", Swing::Times(16.0)), ("decay", "decay", "", Swing::Times(16.0)), ("release", "release", "", Swing::Times(16.0)),
    ("fm 2", "fm2", "", Swing::Add(100.0)), ("feedback", "fm_fb", "", Swing::Add(100.0)), ("fold", "fold", "", Swing::Add(100.0)),
    ("pd", "pd", "", Swing::Add(100.0)), ("sub", "sub", "", Swing::Add(100.0)), ("wah", "", "WAH", Swing::Share),
    ("rotary", "rot_speed", "", Swing::Add(100.0)), ("vowel", "fo_vowel", "", Swing::Add(2.0)), ("breath", "br_level", "", Swing::Add(100.0)),
];

/// A source's target (`Slot::Target`): the DEST's name, how far it moves (`swing`), its setting (an index into
/// `params`) and the group shown (its place in `groups`; the setting's own, or the one named when it has none).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Target { pub dest: &'static str, pub swing: Swing, pub param: Option<usize>, pub group: Option<usize> }

/// Source group `src`'s target with its DEST at `dest` (the setting's value), in a sound with these settings; None
/// when it goes nowhere (off, or a name this table lacks).
pub fn target_of(params: &[SoundParam], src: usize, dest: f32) -> Option<Target> {
    let gs = groups(params);
    let d = gs.get(src)?.1.iter().map(|i| &params[*i]).find(|p| p.key.ends_with("_dest"))?;
    let Fmt::Pick(names) = d.fmt else { return None };
    let name = *names.get(dest.round().max(0.0) as usize)?;
    let &(_, key, group, swing) = DEST_TARGETS.iter().find(|t| t.0 == name)?;
    let param = params.iter().position(|p| !key.is_empty() && p.key == key);
    let group = match param { Some(i) => gs.iter().position(|(_, v)| v.contains(&i)), None => gs.iter().position(|(g, _)| !group.is_empty() && *g == group) };
    Some(Target { dest: name, swing, param, group })
}
/// The DEST setting of a source group (an index into `params`).
pub fn dest_param(params: &[SoundParam], gs: &[(&'static str, Vec<usize>)], src: usize) -> Option<usize> {
    gs.get(src)?.1.iter().copied().find(|i| params[*i].key.ends_with("_dest"))
}
/// The value a setting `p` at `v` is moved to by modulation `m` (-1..1 the whole depth either way; sums go past) by `swing`.
pub fn modulated(p: &SoundParam, v: f32, m: f32, swing: Swing) -> f32 {
    let x = match swing {
        Swing::Add(k) => v + k * m,
        Swing::Octaves(n) => v * 2f32.powf(n * m),
        Swing::Times(f) => v * f.powf(m),
        Swing::Gain => v + 20.0 * (1.0 + m).max(1e-3).log10(),
        Swing::Semis(_) | Swing::Share => v,
    };
    x.clamp(p.min, p.max)
}
/// A source's modulation now (-1..1 at full depth): an LFO's value × its depth × its fade, an envelope's level × its
/// depth, from the engine's live values (`Live`) for its kind (`LIVE_GROUPS`); None when not shown live.
pub fn source_mod(kind: usize, live: &LiveNow, depth: f32) -> Option<f32> {
    if !live.shown(kind) { return None; }
    let v = live.of(kind);
    Some(if (LIVE_LFO..LIVE_LFO + 3).contains(&kind) { v[1] * v[2] } else { v[0] } * depth)
}

/// The MIXER page's settings, in strip order, as (key, label): those a sound has.
/// The third value is the line it sits on, the same on every strip (a strip without one leaves a gap).
pub const MIX_KEYS: [(&str, &str, usize); 9] = [("volume", "VOLUME", 0), ("pan", "PAN", 1), ("reverb", "REVERB", 2), ("wet", "REVERB", 2), ("room", "ROOM", 3), ("d_mix", "DELAY", 3), ("comp", "COMP", 4), ("main", "MAIN REV", 3), ("on", "ON", 6)];

/// A strip's rows: the sound's mix settings (indices into `params`, with the mixer's label); a
/// channel's strip then has MUTE and SOLO (see `MixRow`).
pub fn mix_rows(params: &[SoundParam]) -> Vec<(usize, &'static str)> {
    MIX_KEYS.iter().filter_map(|(k, l, _)| params.iter().position(|p| p.key == *k).map(|i| (i, if params[i].label == "GLUE" { "GLUE" } else { *l }))).collect()
}

/// A row of a mixer strip.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum MixRow { Param(usize, &'static str), Mute, Solo }

/// Every row of a strip: its settings, then (not on the master) mute and solo (a rig's: mute, with its ON last).
pub fn strip_rows(ch: u8, params: &[SoundParam]) -> Vec<MixRow> {
    let mut v: Vec<MixRow> = mix_rows(params).into_iter().map(|(i, l)| MixRow::Param(i, l)).collect();
    if ch != MASTER_CH { v.push(MixRow::Mute); }
    if ch < MASTER_CH { v.push(MixRow::Solo); }
    v.sort_by_key(|r| row_line(*r, params));
    v
}

/// The line a row is drawn on (`MIX_KEYS`; MUTE and SOLO after them), so strips line up.
pub fn row_line(r: MixRow, params: &[SoundParam]) -> usize {
    match r { MixRow::Mute => 5, MixRow::Solo => 6, MixRow::Param(i, _) => MIX_KEYS.iter().find(|m| m.0 == params[i].key).map_or(0, |m| m.2) }
}

/// A channel's columns all muted / all soloed (the mixer's MUTE / SOLO are the columns' flags).
pub fn ch_muted(song: &Song, ch: u8) -> bool { let mut t = song.tracks.iter().filter(|t| t.ch == ch).peekable(); t.peek().is_some() && t.all(|t| t.mute) }
pub fn ch_soloed(song: &Song, ch: u8) -> bool { let mut t = song.tracks.iter().filter(|t| t.ch == ch).peekable(); t.peek().is_some() && t.all(|t| t.solo) }
/// Mute / solo every column on a channel, or (when they all are) none.
pub fn toggle_ch(song: &mut Song, ch: u8, solo: bool) {
    let on = !if solo { ch_soloed(song, ch) } else { ch_muted(song, ch) };
    for t in song.tracks.iter_mut().filter(|t| t.ch == ch) { if solo { t.solo = on } else { t.mute = on } }
}

/// CC numbers that drive a built-in sound's settings (a CC column on that sound's channel, or any MIDI
/// CC to it): the value 0–127 sweeps the setting over its whole range (on its log scale where it has
/// one), over what the SOUNDS page says, until the sound changes. The usual numbers where MIDI has
/// them (1 mod wheel, 5 glide, 7 volume, 10 pan, 71 resonance, 74 cutoff, 91 reverb, 93 chorus);
/// a number listed twice takes the first setting the sound has (74: drums' tone).
pub const CC_KEYS: [(u8, &str); 38] = [
    (1, "vibrato"), (5, "glide"), (7, "volume"), (10, "pan"),
    // general purpose 16–19: the tonal sounds' sync, pulse-width wobble, filter wobble, noise
    (16, "sync"), (17, "pwm"), (18, "lfo_cut"), (19, "noise"),
    // undefined 80–82: crush (every sound that has it), the tonal sounds' FM envelope and tremolo
    (80, "crush"), (81, "fm_env"), (82, "tremolo"),
    (70, "drive"), (71, "reso"), (72, "release"), (73, "attack"), (74, "cutoff"), (74, "tone"), (75, "decay"),
    (76, "fm"), (77, "detune"), (78, "pw"), (79, "env"),
    (85, "mids"), (86, "presence"), (87, "comp"), (88, "tight"),
    (91, "reverb"), (93, "ch_mix"), (94, "d_mix"), (95, "d_fb"),
    // the macro sound: its two macros where filter cutoff / resonance usually are, crush where drive is
    (74, "timbre"), (71, "color"), (70, "crush"), (79, "move"),
    // the wave sound: BRIGHT where cutoff is, VOWEL where resonance is, MORPH, ENSEMBLE where detune is
    (74, "bright"), (71, "vowel"), (79, "morph"), (77, "ensemble"),
];

/// The setting CC `cc` drives in a sound with these settings (an index into `params`).
pub fn cc_param(params: &[SoundParam], cc: u8) -> Option<usize> {
    CC_KEYS.iter().filter(|(n, _)| *n == cc).find_map(|(_, k)| params.iter().position(|p| p.key == *k))
}

/// A setting's name on its own, for a CC column: "cutoff", "delay mix", "fm amount".
pub fn long_name(p: &SoundParam) -> String {
    let generic = ["MIX", "AMOUNT", "LEVEL", "RATE", "DEPTH", "FEEDBACK", "TIME", "RATIO", "TYPE", "WAVE", "ENV", "ENV TIME", "FILTER"];
    if generic.contains(&p.label) { format!("{} {}", p.group, p.label).to_lowercase() } else { p.label.to_lowercase() }
}

impl SoundParam {
    /// A pick's subgroups, in the order their first choice comes.
    pub fn subs(&self) -> Vec<&'static str> {
        let mut gs: Vec<&'static str> = Vec::new();
        for i in self.shown_order() { if let Some(s) = self.sub.get(i) { if !gs.contains(s) { gs.push(s); } } }
        gs
    }
    /// The choices by `order`, else by number.
    fn shown_order(&self) -> Vec<usize> {
        if self.order.is_empty() { (0..=self.max.max(0.0) as usize).collect() } else { self.order.iter().map(|i| *i as usize).collect() }
    }
    /// A pick's choices as they are shown: subgroup by subgroup (`subs`), each in its own order.
    pub fn pick_order(&self) -> Vec<usize> {
        let o = self.shown_order();
        if self.sub.is_empty() { return o; }
        self.subs().iter().flat_map(|g| o.iter().copied().filter(move |i| self.sub.get(*i) == Some(g))).collect()
    }
    /// `d` choices on from `v` in the shown order (stops at the ends).
    pub fn pick_step(&self, v: usize, d: i32) -> usize {
        let o = self.pick_order();
        let at = o.iter().position(|x| *x == v).unwrap_or(0) as i32;
        o[(at + d).clamp(0, o.len() as i32 - 1) as usize]
    }
    /// `v` changed by D + arrows: ←→ a step (a list in subgroups: the next one's first), ↑↓ ten (a list: one).
    pub fn arrows(&self, v: f32, dx: i32, dy: i32) -> f32 {
        if !self.sub.is_empty() {
            let at = v.round().max(0.0) as usize;
            (if dx != 0 { self.sub_jump(at, dx) } else { self.pick_step(at, -dy) }) as f32
        } else { self.nudge(v, if dx != 0 { dx } else if matches!(self.fmt, Fmt::Pick(_)) { -dy } else { -dy * 10 }) }
    }
    /// The first choice of the subgroup `d` on from `v`'s (stops at the ends).
    pub fn sub_jump(&self, v: usize, d: i32) -> usize {
        let gs = self.subs();
        let Some(cur) = self.sub.get(v) else { return v };
        let gi = gs.iter().position(|g| g == cur).unwrap_or(0) as i32;
        let g = gs[(gi + d).clamp(0, gs.len() as i32 - 1) as usize];
        self.pick_order().into_iter().find(|i| self.sub.get(*i) == Some(&g)).unwrap_or(v)
    }
    /// The value at `f` (0..1) of the range, on the log scale for a log setting; a pick rounds.
    pub fn at(&self, f: f32) -> f32 {
        let f = f.clamp(0.0, 1.0);
        let v = if self.log && self.min > 0.0 { self.min * (self.max / self.min).powf(f) } else { self.min + (self.max - self.min) * f };
        if matches!(self.fmt, Fmt::Pick(_)) { v.round() } else { v }
    }
}

/// Common MIDI CC numbers, named, for a CC column whose channel plays no built-in sound (an outside synth).
pub const MIDI_CCS: [(u8, &str); 14] = [
    (1, "mod wheel"), (2, "breath"), (4, "foot"), (5, "portamento"), (7, "volume"), (10, "pan"), (11, "expression"),
    (64, "sustain"), (71, "resonance"), (72, "release"), (73, "attack"), (74, "brightness"), (91, "reverb"), (93, "chorus"),
];

/// Does this sound play different things on different notes (the drums), so its settings name their note?
pub fn by_note(params: &[SoundParam]) -> bool { params.first().is_some_and(|f| params.iter().any(|p| p.note != f.note)) }

/// The setting a MIDI note plays in a sound that plays by note (`by_note`): the first one on that
/// very note, else the first on its pitch class (the kit's kinds: every octave of a note is a variation
/// of the same drum).
pub fn param_for_note(params: &[SoundParam], midi: i32) -> Option<usize> {
    if !by_note(params) { return None; }
    params.iter().position(|p| p.note as i32 == midi)
        .or_else(|| params.iter().position(|p| p.note > 0 && (p.note as i32).rem_euclid(12) == midi.rem_euclid(12)))
}

// ----- the built-in drum kit's names (noteline-synth plays them; the drum grid and the status line name them) -----

/// The twelve kinds, by pitch class (C = 0): the degree that types each in a C chromatic column is
/// 1, 2b, 2, 3b, 3, 4, 5b, 5, 6b, 6, 7b, 7.
pub const DRUM_KINDS: [&str; 12] = ["kick", "stick", "snare", "clap", "tom", "conga", "ride", "hat", "shaker", "china", "bell", "crash"];
/// Each kind's variations: the octave below the kit's, the kit's own, one up, two up.
pub const DRUM_VARIATIONS: [[&str; 4]; 12] = [
    ["sub kick", "kick", "tight kick", "beater"],
    ["low block", "cross stick", "high block", "claves"],
    ["fat snare", "snare", "rimshot", "brush"],
    ["room clap", "clap", "snap", "tight clap"],
    ["floor tom", "low tom", "mid tom", "high tom"],
    ["low conga", "high conga", "bongo", "timbale"],
    ["ride wash", "ride", "ride bell", "ride ping"],
    ["pedal hat", "closed hat", "open hat", "half-open hat"],
    ["long shaker", "shaker", "tambourine", "tambourine roll"],
    ["big china", "china", "small china", "stack"],
    ["low cowbell", "cowbell", "agogo", "triangle"],
    ["big crash", "crash", "splash", "choked crash"],
];
/// The kit's own octave starts at MIDI 36 (C2).
pub const DRUM_BASE: u8 = 36;

/// A note's kind (0..12) and variation (0..4: below, own, up, two up).
pub fn drum_of(note: u8) -> (usize, usize) {
    let var = (note as i32 / 12 - DRUM_BASE as i32 / 12 + 1).clamp(0, 3) as usize;
    ((note % 12) as usize, var)
}
/// "snare · rimshot"-style name of what a note plays.
pub fn drum_name(note: u8) -> &'static str { let (k, v) = drum_of(note); DRUM_VARIATIONS[k][v] }

#[cfg(test)]
mod page_tests {
    use super::page_of_lines;
    #[test]
    fn lines_go_onto_pages_that_fit() {
        // short lists stay on one page; a line too tall for what is left starts the next; one alone always fits
        assert_eq!(page_of_lines(&[5, 5, 5]), vec![0, 0, 0]);
        assert_eq!(page_of_lines(&[5, 5, 5, 5, 5, 5]), vec![0, 0, 0, 1, 1, 1]);
        assert_eq!(page_of_lines(&[30, 2]), vec![0, 1]);
        assert!(page_of_lines(&[]).is_empty());
    }
}
