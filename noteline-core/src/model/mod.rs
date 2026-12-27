//! Song data: tracks, patterns, rows, notes and the sequence.
//!
//! Time inside a bar is exact: `Tk`, whole numbers, `TK` (63000) a 16th (`time`). Each voice of a pattern has its own
//! list of rows (cursor stops). By default the rows are the ticks of the bar; dividing replaces some rows with `n`
//! equal rows (triplets, quintuplets, ratchets). Song text keeps 16ths and % (`text`).

use std::collections::{BTreeMap, BTreeSet};

mod demos;
pub use demos::{BACH, PIANO_PRESET};   // the songs the app ships with (their text in noteline-core/songs)
mod text;    // song text: saving and loading
mod time;    // exact time: Tk, 16ths, lengths in %, grids
mod voice;   // a column of a pattern: rows, splits, notes, points, links
mod tempo;   // the tempo column: tempo points, holds and ramps, bar by bar
mod marks;   // repeats, endings, D.C. / D.S., Fine, Coda on the sequence's slots
pub use marks::*;
pub use text::*;
pub use time::*;
pub use voice::*;
pub use tempo::*;

/// 16ths in a 4/4 bar: the most a bar has, and the unit of note lengths (100% = a whole note, in any meter).
pub const STEPS: usize = 16;
pub const STEPS_F: f64 = STEPS as f64;
/// A tolerance for the screen's f64 16ths (drawing only: the song's own times are exact, `Tk`).
pub const EPS: f64 = 1e-4;

/// Display names of the 12 pitch classes, relative to C (1 = C).
pub const NAMES: [&str; 12] = ["1", "2b", "2", "3b", "3", "4", "5b", "5", "6b", "6", "7b", "7"];
pub const ROOTS: [&str; 12] = ["C", "Db", "D", "Eb", "E", "F", "Gb", "G", "Ab", "A", "Bb", "B"];
pub const NATURAL: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];

/// The chromatic scale's place in `SCALES`: drum columns start in C chromatic, so every semitone is a drum.
pub fn chromatic() -> usize { SCALES.iter().position(|s| s.0 == "chromatic").unwrap() }
pub const SCALES: [(&str, &[i32]); 17] = [
    ("major", &[0, 2, 4, 5, 7, 9, 11]),
    ("minor", &[0, 2, 3, 5, 7, 8, 10]),
    ("dorian", &[0, 2, 3, 5, 7, 9, 10]),
    ("phrygian", &[0, 1, 3, 5, 7, 8, 10]),
    ("lydian", &[0, 2, 4, 6, 7, 9, 11]),
    ("mixolyd", &[0, 2, 4, 5, 7, 9, 10]),
    ("locrian", &[0, 1, 3, 5, 6, 8, 10]),
    ("maj pent", &[0, 2, 4, 7, 9]),
    ("min pent", &[0, 3, 5, 7, 10]),
    ("chromatic", &[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11]),
    // Messiaen's modes of limited transposition
    ("messiaen 1", &[0, 2, 4, 6, 8, 10]),
    ("messiaen 2", &[0, 1, 3, 4, 6, 7, 9, 10]),
    ("messiaen 3", &[0, 2, 3, 4, 6, 7, 8, 10, 11]),
    ("messiaen 4", &[0, 1, 2, 5, 6, 7, 8, 11]),
    ("messiaen 5", &[0, 1, 5, 6, 7, 11]),
    ("messiaen 6", &[0, 2, 4, 5, 6, 8, 10, 11]),
    ("messiaen 7", &[0, 1, 2, 3, 5, 6, 7, 8, 9, 11]),
];

pub fn pc_of(m: i32) -> i32 { m.rem_euclid(12) }
/// A note's name as on a score ("D5", "Cb3", "F#4"; C4 = MIDI 60): `degree` is its place from the root in semitones (the
/// stored note's `pc_of`), `pitch` the MIDI note it sends, `root` the key's root as heard (with the transpose), `scale`
/// the scale in force. The letter counts up from the root's letter by the degree's number (NAMES: 3b is a third,
/// 5b a fifth), so a key's notes are spelt in it: Cb in Gb major, E# in C# minor. The root is spelt as keys usually are:
/// flats in major keys (Db Eb Ab Bb, and F#), sharps in minor ones (C# F# G#, and Eb Bb).
pub fn spell(degree: i32, pitch: i32, root: i32, scale: usize) -> String {
    const MAJOR: [(u8, i32); 12] = [(0, 0), (1, -1), (1, 0), (2, -1), (2, 0), (3, 0), (3, 1), (4, 0), (5, -1), (5, 0), (6, -1), (6, 0)];
    const MINOR: [(u8, i32); 12] = [(0, 0), (0, 1), (1, 0), (2, -1), (2, 0), (3, 0), (3, 1), (4, 0), (4, 1), (5, 0), (6, -1), (6, 0)];
    const NATURAL: [i32; 7] = [0, 2, 4, 5, 7, 9, 11];
    let (name, iv) = SCALES.get(scale).map_or(("", &[][..]), |s| (s.0, s.1));
    let minor = matches!(name, "minor" | "dorian" | "phrygian" | "locrian" | "min pent");
    let (letter, _) = if minor { MINOR } else { MAJOR }[root.rem_euclid(12) as usize];
    let d = degree.rem_euclid(12);
    // a raised 4th where the scale has no plain 4th (lydian, whole tone): #4, not 5b
    let number = if d == 6 && !iv.contains(&5) { 3 } else { NAMES[d as usize].as_bytes()[0] - b'1' };
    let acc_of = |l: usize| { let a = (pitch - NATURAL[l]).rem_euclid(12); if a > 6 { a - 12 } else { a } };
    let mut l = ((letter + number) % 7) as usize;
    let mut acc = acc_of(l);
    // never a double flat or sharp: the letter next to it (Bbb → A, Fx → G)
    if acc.abs() >= 2 { l = (l + if acc > 0 { 1 } else { 6 }) % 7; acc = acc_of(l); }
    let sign = match acc { -1 => "b", 0 => "", 1 => "#", _ => "?" };
    format!("{}{sign}{}", ["C", "D", "E", "F", "G", "A", "B"][l], oct_of(pitch - acc))
}
pub fn oct_of(m: i32) -> i32 { m.div_euclid(12) - 1 }
/// A MIDI note by its sharp-less name and octave, C4 = 60 (a pitch with no key to spell it in: SOUNDS, captures, zones).
pub fn note_name(m: i32) -> String { format!("{}{}", ROOTS[m.rem_euclid(12) as usize], oct_of(m)) }
/// The same time (16ths are rounded to `Tk` first).
pub fn near(a: impl AsTk, b: impl AsTk) -> bool { a.tk() == b.tk() }

#[derive(Clone, Debug, PartialEq)]
pub struct Note {
    pub midi: i32,
    /// Velocity in percent, 0..=100.
    pub vel: i32,
    /// Length (`WHOLE` = 100 %, shown and saved as % of a whole note): exact, so a note can end right on a tuplet row.
    pub len: Tk,
    /// Nudge (`Tk`): N+arrows go to half a tick either way (±0.5 with 4 ticks a beat); new ticks in `exact` mode up to `NUDGE_LIMIT`.
    pub off: Tk,
    /// Effects on this trigger, shown right of the note (at most MAX_FX).
    pub fx: Vec<Fx>,
}

/// A blank note (typed with 0, shown as 0): a trigger that sends nothing, so a chord can have fewer notes.
pub const BLANK: i32 = -1;
pub const DEFAULT_NOTE: Note = Note { midi: 60, vel: 80, len: TK, off: 0, fx: Vec::new() };
pub const MAX_FX: usize = 3;

/// A per-trigger effect, M8 style: a command and a value.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FxKind {
    /// Play the note `val` times, evenly over its length (ratchets).
    Ret,
    /// Play it with a `val` % chance.
    Cha,
    /// From this note on (in this column and pattern), the scale is SCALES[val].
    Scl,
    /// From this note on, the root is ROOTS[val]. (Older songs; new ones use Ton for both.)
    Key,
    /// The key: from this note on, root and scale together (`ton_parts`). Shown as the root counted
    /// from C in one character and the scale letter: 2M D major, am Db minor, 5dor G dorian, 1M3 C Messiaen 3.
    Ton,
    /// Bend: the pitch goes `val` semitones up (or down) over the start of the note, then stays there.
    Bnd,
    /// Glide in: the note starts `val` semitones off and slides onto its pitch.
    Gls,
    /// Palm mute, `val` %: the built-in guitar / bass sounds close the filter and choke the note.
    Pm,
    /// A dead note: a short muffled "chk" instead of the pitch (built-in sounds).
    Ded,
    /// Roll: `val` hits per 16th for the note's whole length (2: 32nds), swelling from 60 % to full velocity.
    Rol,
    /// A rolled (arpeggiated) chord: the chord group's notes start `val` ms apart, low to high (below 0: high to low).
    Arp,
    /// Re-pedal: the sustain pedal (CC 64) lifts as the note starts and goes down again `val` ms later.
    Ped,
    /// An articulation of the column's built-in instrument (ghost, slap, harmonic, flam…): `val` is its place in
    /// `sound::ARTS`, the one list every instrument picks its own from (an instrument without it plays the note plain).
    Art,
    /// Crossfade: the note fades in over `val` tenths of a second, the notes let go as it starts fading out under it
    /// (built-in sounds; the sound's own NOTES setting otherwise).
    Xfd,
}
/// The kinds X+↑↓ steps through on an fx slot.
pub const FX_KINDS: [FxKind; 12] = [FxKind::Ret, FxKind::Cha, FxKind::Rol, FxKind::Arp, FxKind::Bnd, FxKind::Gls, FxKind::Pm, FxKind::Ded, FxKind::Ped, FxKind::Xfd, FxKind::Art, FxKind::Ton];
/// The kinds as a map (M8 style), a row per family: time (retrigger, roll, chance, rolled chord), pitch (bend, glide in,
/// key), touch (palm mute, dead note, re-pedal, crossfade); under them the column's instrument's articulations (`App::fx_map_rows`).
/// Edit tapped on an fx opens it; the arrows walk it, edit picks.
pub const FX_MAP: [&[FxKind]; 3] = [&[FxKind::Ret, FxKind::Rol, FxKind::Cha, FxKind::Arp], &[FxKind::Bnd, FxKind::Gls, FxKind::Ton], &[FxKind::Pm, FxKind::Ded, FxKind::Ped, FxKind::Xfd]];
pub const FX_MAP_ROWS: [&str; 3] = ["TIME", "PITCH", "TOUCH"];
/// Where a kind sits on `FX_MAP` (row, column).
pub fn fx_map_pos(k: FxKind) -> Option<(usize, usize)> { FX_MAP.iter().enumerate().find_map(|(r, row)| row.iter().position(|x| *x == k).map(|c| (r, c))) }
/// Every kind a saved song may contain (Scl and Key: from before the key fx did both).
pub const FX_ALL: [FxKind; 14] = [FxKind::Ret, FxKind::Cha, FxKind::Scl, FxKind::Key, FxKind::Ton, FxKind::Bnd, FxKind::Gls, FxKind::Pm, FxKind::Ded, FxKind::Rol, FxKind::Arp, FxKind::Ped, FxKind::Art, FxKind::Xfd];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fx { pub kind: FxKind, pub val: i32 }

impl FxKind {
    pub fn range(self) -> (i32, i32) {
        match self { FxKind::Ret => (1, 16), FxKind::Cha => (0, 100), FxKind::Scl => (0, SCALES.len() as i32 - 1), FxKind::Key => (0, 11), FxKind::Ton => (0, 12 * 32 - 1), FxKind::Bnd | FxKind::Gls => (-12, 12), FxKind::Pm => (0, 100), FxKind::Ded => (1, 1), FxKind::Rol => (2, 8), FxKind::Arp => (-100, 100), FxKind::Ped => (10, 500), FxKind::Art => (0, crate::sound::ARTS.len() as i32 - 1), FxKind::Xfd => (1, 100) }
    }
    pub fn default_val(self) -> i32 { match self { FxKind::Ret => 2, FxKind::Cha => 50, FxKind::Bnd => 2, FxKind::Gls => -2, FxKind::Pm => 70, FxKind::Ded => 1, FxKind::Rol => 2, FxKind::Arp => 30, FxKind::Ped => 80, FxKind::Xfd => 10, _ => 0 } }
    /// The letter in the saved text.
    pub fn code(self) -> &'static str { match self { FxKind::Ret => "R", FxKind::Cha => "C", FxKind::Scl => "S", FxKind::Key => "K", FxKind::Ton => "T", FxKind::Bnd => "B", FxKind::Gls => "G", FxKind::Pm => "P", FxKind::Ded => "D", FxKind::Rol => "O", FxKind::Arp => "A", FxKind::Ped => "E", FxKind::Art => "X", FxKind::Xfd => "F" } }
    pub fn from_code(s: &str) -> Option<FxKind> { FX_ALL.iter().copied().find(|k| k.code() == s) }
    pub fn name(self) -> &'static str { match self { FxKind::Ret => "retrigger", FxKind::Cha => "chance", FxKind::Scl => "scale", FxKind::Key => "root", FxKind::Ton => "key", FxKind::Bnd => "bend", FxKind::Gls => "glide in", FxKind::Pm => "palm mute", FxKind::Ded => "dead note", FxKind::Rol => "roll", FxKind::Arp => "rolled chord", FxKind::Ped => "re-pedal", FxKind::Art => "articulation", FxKind::Xfd => "crossfade" } }
}

impl Fx {
    pub fn new(kind: FxKind) -> Fx { Fx { kind, val: kind.default_val() } }
    /// What the screen shows right of the note: R4, 50%, dor, kD.
    pub fn label(&self) -> String {
        match self.kind {
            FxKind::Ret => format!("R{}", self.val),
            FxKind::Cha => format!("{}%", self.val),
            FxKind::Scl => SCALE_SHORT[self.val.clamp(0, SCALES.len() as i32 - 1) as usize].to_string(),
            FxKind::Key => format!("k{}", ROOTS[self.val.rem_euclid(12) as usize]),
            FxKind::Ton => { let (r, s) = ton_parts(self.val); format!("{}{}", DEG1[r as usize], KEY_SCALE[s]) }
            FxKind::Bnd => format!("B{:+}", self.val),
            FxKind::Gls => format!("G{:+}", self.val),
            FxKind::Pm => format!("PM{}", self.val),
            FxKind::Ded => "×".into(),
            FxKind::Rol => format!("RL{}", self.val),
            FxKind::Arp => format!("A{}", self.val),
            FxKind::Ped => format!("RP{}", self.val),
            FxKind::Art => crate::sound::art(self.val).0.to_string(),
            FxKind::Xfd => if self.val % 10 == 0 { format!("XF{}", self.val / 10) } else { format!("XF{}.{}", self.val / 10, self.val % 10) },
        }
    }
}

/// Three-letter scale names for the fx labels.
pub const SCALE_SHORT: [&str; 17] = ["maj", "min", "dor", "phr", "lyd", "mix", "loc", "mjP", "mnP", "chr", "M1", "M2", "M3", "M4", "M5", "M6", "M7"];
/// The key fx's scale letters: M major, m minor, the modes, P / p major / minor pentatonic, C chromatic,
/// M1–M7 Messiaen's modes.
pub const KEY_SCALE: [&str; 17] = ["M", "m", "dor", "phr", "lyd", "mix", "loc", "P", "p", "C", "M1", "M2", "M3", "M4", "M5", "M6", "M7"];
/// A pitch class in one character, counted from C: 1–7, and the five flats a (2b) b (3b) x (5b) y (6b) z (7b).
pub const DEG1: [&str; 12] = ["1", "a", "2", "b", "3", "4", "x", "5", "y", "6", "z", "7"];
/// The key fx's value for a root (0–11, 0 = C) and a scale, and back.
pub fn ton_val(root: i32, scale: usize) -> i32 { root.rem_euclid(12) * 32 + scale as i32 }
pub fn ton_parts(v: i32) -> (i32, usize) { ((v / 32).rem_euclid(12), ((v % 32).max(0) as usize).min(SCALES.len() - 1)) }

/// A point of a CC column: a value 0..=127, and how smoothly the line goes on to the next point
/// (0: straight, 100: an S-curve that leaves and arrives flat, so alternating points make a wave).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Point { pub val: i32, pub smooth: i32 }
pub const DEFAULT_POINT: Point = Point { val: 64, smooth: 100 };

impl Note {
    pub fn new(pc: i32, oct: i32, steps: f64, vel127: i32) -> Note {
        Note {
            midi: (oct + 1) * 12 + pc,
            vel: (vel127 as f64 / 127.0 * 100.0).round() as i32,
            len: len_of_pct((steps * 6.25).round()),
            off: 0,
            fx: vec![],
        }
    }
    pub fn with_fx(mut self, fx: &[(FxKind, i32)]) -> Note { self.fx = fx.iter().map(|(kind, val)| Fx { kind: *kind, val: *val }).collect(); self }
    pub fn midi_velocity(&self) -> u8 { midi_velocity(self.vel) }
    /// Length in 16th steps.
    pub fn len_steps(&self) -> f64 { time_of(self.len) }
    pub fn fx_val(&self, k: FxKind) -> Option<i32> { self.fx.iter().find(|f| f.kind == k).map(|f| f.val) }
    pub fn is_blank(&self) -> bool { self.midi < 0 }
    /// What this note's key fx (or an older song's scale / root fx) set from here on: (root, scale), each if it changes.
    pub fn tonality_fx(&self) -> (Option<i32>, Option<usize>) {
        if let Some(v) = self.fx_val(FxKind::Ton) { let (r, s) = ton_parts(v); return (Some(r), Some(s)); }
        (self.fx_val(FxKind::Key).map(|k| k.rem_euclid(12)), self.fx_val(FxKind::Scl).map(|s| (s.max(0) as usize).min(SCALES.len() - 1)))
    }
    pub fn changes_tonality(&self) -> bool { self.tonality_fx() != (None, None) }
}

/// A velocity 0–100 as MIDI (1–127; 0 stays 0: nothing is sent).
pub fn midi_velocity(vel: i32) -> u8 { if vel <= 0 { 0 } else { ((vel as f64 * 127.0 / 100.0).round() as i32).clamp(1, 127) as u8 } }

/// A pattern: a voice per column. Shared, copied on write: an undo step, the saved song or the session autosave hold
/// it without copying, and the first change copies only that pattern (so a key costs the same in a song of 99
/// patterns as in one). Reads and writes go through it as through the `Vec<Voice>`; two copies of the same pattern
/// compare equal at once.
#[derive(Clone, Default)]
pub struct Pattern(std::sync::Arc<Vec<Voice>>);

impl Pattern {
    /// Whether two patterns are the same copy (then they are equal without looking).
    pub fn same(&self, other: &Pattern) -> bool { std::sync::Arc::ptr_eq(&self.0, &other.0) }
}
impl std::ops::Deref for Pattern {
    type Target = Vec<Voice>;
    fn deref(&self) -> &Vec<Voice> { &self.0 }
}
impl std::ops::DerefMut for Pattern {
    fn deref_mut(&mut self) -> &mut Vec<Voice> { std::sync::Arc::make_mut(&mut self.0) }
}
impl PartialEq for Pattern {
    fn eq(&self, other: &Pattern) -> bool { self.same(other) || *self.0 == *other.0 }
}
impl PartialEq<Vec<Voice>> for Pattern {
    fn eq(&self, other: &Vec<Voice>) -> bool { *self.0 == *other }
}
impl std::fmt::Debug for Pattern {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { self.0.fmt(f) }
}
impl From<Vec<Voice>> for Pattern {
    fn from(v: Vec<Voice>) -> Pattern { Pattern(std::sync::Arc::new(v)) }
}
impl FromIterator<Voice> for Pattern {
    fn from_iter<I: IntoIterator<Item = Voice>>(it: I) -> Pattern { Pattern::from(it.into_iter().collect::<Vec<_>>()) }
}
impl<'a> IntoIterator for &'a Pattern {
    type Item = &'a Voice;
    type IntoIter = std::slice::Iter<'a, Voice>;
    fn into_iter(self) -> Self::IntoIter { self.0.iter() }
}
impl<'a> IntoIterator for &'a mut Pattern {
    type Item = &'a mut Voice;
    type IntoIter = std::slice::IterMut<'a, Voice>;
    fn into_iter(self) -> Self::IntoIter { std::sync::Arc::make_mut(&mut self.0).iter_mut() }
}

#[derive(Clone, Debug, PartialEq)]
/// A column. `ch`: its MIDI channel, 0..=15 (shown as 1–16).
pub struct Track { pub scale: usize, pub root: i32, pub ch: u8, pub kind: TrackKind,
    /// Silenced (Alt+M). With any column soloed (Alt+S), only soloed ones play.
    pub mute: bool, pub solo: bool,
    /// Which built-in sound plays it (an index into `SOUNDS`; 0: none, the notes go out as MIDI). Only a
    /// build with the sound engine plays them; any build keeps the choice in the song.
    pub sound: u8,
    /// Its own name (tracks page, X + arrows), shown in the headers; empty: an automatic one (`Song::track_name`).
    pub name: String,
    /// What a new note gets when no note above it has any (this pattern or an earlier slot): velocity 0–100 and length
    /// (% of a whole note), tracks page VEL / LEN.
    pub vel: i32, pub len: f64 }

/// What a track's own name may hold (no spaces: the song text is words), and how long it may be.
pub const TRACK_NAME_CHARS: &str = " ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-";
pub const TRACK_NAME_LEN: usize = 8;

/// A sound's three letters, for automatic track names (DRM1, GTR2, …).
pub fn sound_code(sound: u8) -> &'static str {
    ["MID", "LED", "GTR", "BAS", "DRM", "CLN", "FRT", "SYN", "MAC", "WAV", "CHP", "KEY", "MLT", "WND"][sound as usize % SOUNDS.len()]
}

/// The velocity and length (% of a whole note) new notes get on an instrument that wants its own (no note above).
pub fn sound_defaults(instrument: &str) -> Option<(i32, f64)> {
    instrument.to_lowercase().contains("pianoteq").then_some((40, 25.0))
}

/// The built-in sounds a note column can use (the first: none, MIDI out). Saved by name.
pub const SOUNDS: [&str; 14] = ["midi", "lead", "guitar", "bass", "drums", "clean", "fretless", "synth", "macro", "wave", "chip", "keys", "multi", "wind"];

/// What a column holds: notes, a CC curve (points) sent as controller `cc` on the track's channel (CC 64 / 66 / 67: a
/// pedal, stepped: `is_pedal`), or the song's tempo (points in bpm: `tempo`; the first such column plays).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrackKind { Notes, Cc(u8), Tempo }
/// The pedals: sustain, sostenuto, una corda. Their columns step (a value holds until the next point) and draw as pedals.
pub fn is_pedal(cc: u8) -> bool { matches!(cc, 64 | 66 | 67) }

impl Track {
    pub fn notes(scale: usize, ch: u8) -> Track { Track { scale, root: 0, ch, kind: TrackKind::Notes, mute: false, solo: false, sound: 0, name: String::new(), vel: DEFAULT_NOTE.vel, len: pct_of_len(DEFAULT_NOTE.len) } }
    pub fn cc(&self) -> Option<u8> { match self.kind { TrackKind::Cc(n) => Some(n), _ => None } }
    /// A column of points (a CC curve, a pedal, the tempo), not notes.
    pub fn points(&self) -> bool { self.kind != TrackKind::Notes }
    pub fn is_tempo(&self) -> bool { self.kind == TrackKind::Tempo }
    /// Played by the built-in drum kit (its pitch classes pick the drums): the global transpose leaves it alone.
    pub fn is_drums(&self) -> bool { SOUNDS.get(self.sound as usize) == Some(&"drums") }
    /// What its points may be: bpm on a tempo column, 0–127 on a CC one.
    pub fn point_range(&self) -> (i32, i32) { if self.is_tempo() { (TEMPO_MIN, TEMPO_MAX) } else { (0, 127) } }
    pub fn pedal(&self) -> bool { self.cc().is_some_and(is_pedal) }
}

pub const MAX_TRACKS: usize = 64;
/// The columns a view shows side by side (the screen holds seven).
pub const VIEW_COLS: usize = 7;

/// An Audio Unit in a channel's chain. `id` = "aumu:Pt9q:Mdrt": its type (aumu an instrument, aufx an effect),
/// subtype and manufacturer codes (a space in a code written as `_`); `name` as the system lists it, after the maker
/// ("Pianoteq 9"). `preset`: one of its own factory presets; `params`: settings by the plugin's names for them;
/// `state`: everything it keeps, as it was when its own window closed: the name of a file in the library's
/// `.plugstates` (a hash of it; the standalone app writes and reads those), set before the rest.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Plug { pub id: String, pub name: String, pub preset: Option<i32>, pub params: Vec<(String, f32)>, pub state: String,
    /// A preset the plugin keeps as a file (2026-11-27, Valhalla's `.vpreset`s: `aufx::files`), by its place under the
    /// plugin's presets folder; its settings are in `params` too, so the song plays the same without the file.
    pub file: String,
    /// What the preset in `state` is called (2026-12-15: a patch brought over from a host; " *" once the window changed it).
    pub called: String,
    /// An effect switched off (SOUNDS: its ON row): the chain plays past it.
    pub bypass: bool,
    /// Settings locked (2026-11-27, by the plugin's names; SOUNDS: A tapped on one): another preset leaves them as they
    /// are, so a mix (or any setting) stays put while the presets are explored.
    pub locks: Vec<String> }

impl Plug {
    pub fn new(id: &str, name: &str) -> Plug { Plug { id: id.into(), name: name.into(), ..Plug::default() } }
    pub fn is_instrument(&self) -> bool { self.id.starts_with("aumu") }
    /// Its rows on the SOUNDS page before its settings: an effect's ON, then PRESET (an instrument: PRESET only).
    pub fn head_rows(&self) -> usize { if self.is_instrument() { 1 } else { 2 } }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Song {
    pub tracks: Vec<Track>,
    pub patterns: Vec<Pattern>,
    pub seq: Vec<usize>,
    /// Inclusive range of sequence slots to loop.
    pub loop_range: Option<(usize, usize)>,
    pub bpm: f64,
    /// Time signature: 4 (4/4) or 3 (3/4), the same for every bar.
    pub beats_per_bar: u32,
    /// Ticks (rows) a beat: 1 to 9 (4: 16ths).
    pub ticks: u32,
    /// The built-in sounds' settings (the SOUNDS page): (channel, "sound.setting") -> value; channel
    /// `MASTER_CH` holds the master ones ("master.room"). Only what differs from the defaults is kept, and
    /// any build keeps them, the MIDI-only one too. Keyed by sound, so switching a channel's sound back
    /// brings its settings back.
    pub sound_set: BTreeMap<(u8, String), f32>,
    /// Built-in sound settings locked against presets (2026-11-27; SOUNDS: A tapped on one): (channel, "sound.setting").
    /// Another preset leaves their values as they were (`App::snd_set_preset`). Text `lock 0 guitar.d_mix`.
    pub sound_locks: BTreeSet<(u8, String)>,
    /// The multisample each channel playing the "multi" sound has (2026-11-28): its `.elmulti` path under the library's
    /// `Multisamples` folder (`multis::DIR`). Text `multi 0 VSCO Community Edition/FHornSus/FHornSus.elmulti`.
    pub multis: BTreeMap<u8, String>,
    /// Audio Units on a channel (the standalone app hosts them on macOS; elsewhere they are kept, and the
    /// channel's notes go out as MIDI): an instrument first, then effects, in order.
    pub plugins: BTreeMap<u8, Vec<Plug>>,
    /// Views: the columns the pattern shows together (up to `VIEW_COLS`, in screen order), cycled with
    /// Shift+V; a column can be in several. Empty: made from the song's order, seven at a time (`views`).
    pub views: Vec<Vec<usize>>,
    /// Sections of the sequence (the SEQ list's coloured bookmarks): each runs from its `start` slot to the next one's;
    /// sorted, the first at slot 0, never empty (`fix_sections`). Text: `section start colour [fold]`.
    pub sections: Vec<Section>,
    /// Global transpose (2026-12-08, the PLAY line's TRANSPOSE field): semitones added to every note sent, after the
    /// column's root and key fx, on every note column but drum ones (`Song::shift_of`); ±`MAX_TRANSPOSE`, 0 by default.
    /// The notes stay as written. Text `transpose -3` (only when not 0).
    pub transpose: i32,
    /// Bars on screen (2026-12-12, the PLAY line's BARS field): how many patterns of the sequence the columns layout shows
    /// at once, one under the other (a short bar, 3/8 say, shows two or three on a page); 1..=`MAX_SHOWN`, 1 by default.
    /// Text `shown 2` (only when not 1).
    pub bars_shown: u32,
    /// How the score writes its staves (2026-12-14, the PLAY line's STAFF field): staves and clefs, each staff's written
    /// octave; all automatic by default. Text `score grand 1 a` (only when not all automatic).
    pub score_set: ScoreSet,
    /// Repeats and jumps on the sequence's slots, by slot (`marks.rs`; shorter than the sequence: the rest have none).
    pub marks: Vec<Marks>,
}

/// The staves and clefs the score uses: automatic (as a pianist would: one staff or two, clefs changing where a hand stays
/// high or low), or fixed. Text names: auto grand treble bass trebles basses.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum StaffLayout { #[default] Auto, Grand, Treble, Bass, Trebles, Basses }

impl StaffLayout {
    pub const ALL: [StaffLayout; 6] = [StaffLayout::Auto, StaffLayout::Grand, StaffLayout::Treble, StaffLayout::Bass, StaffLayout::Trebles, StaffLayout::Basses];
    pub fn name(self) -> &'static str {
        ["auto", "grand", "treble", "bass", "trebles", "basses"][self as usize]
    }
    /// What the status line calls it.
    pub fn label(self) -> &'static str {
        ["auto", "grand staff", "treble staff", "bass staff", "two treble staves", "two bass staves"][self as usize]
    }
    /// Its staves' clefs from the top (true = treble), None when automatic.
    pub fn trebles(self) -> Option<&'static [bool]> {
        match self {
            StaffLayout::Auto => None, StaffLayout::Grand => Some(&[true, false]), StaffLayout::Treble => Some(&[true]),
            StaffLayout::Bass => Some(&[false]), StaffLayout::Trebles => Some(&[true, true]), StaffLayout::Basses => Some(&[false, false]),
        }
    }
}

/// The furthest a staff is written from where it sounds, in octaves (15ma / 15mb).
pub const MAX_STAFF_OCT: i32 = 2;

/// The score's staves: `layout`, and per staff (top first) how many octaves its notes are written above where they sound
/// (`Some(1)`: an octave higher, its clef marked 8vb; `Some(0)`: as played; `None`: automatic, an 8va / 8vb line over
/// a passage that would need many ledger lines).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct ScoreSet { pub layout: StaffLayout, pub oct: [Option<i8>; 2] }

impl ScoreSet {
    pub fn is_auto(&self) -> bool { *self == ScoreSet::default() }
    /// Text tokens: the layout, then each staff's octave ("a" automatic).
    pub fn tokens(&self) -> String {
        let o = |x: Option<i8>| x.map_or("a".to_string(), |n| n.to_string());
        format!("{} {} {}", self.layout.name(), o(self.oct[0]), o(self.oct[1]))
    }
    pub fn read<'a>(mut it: impl Iterator<Item = &'a str>) -> ScoreSet {
        let layout = it.next().and_then(|n| StaffLayout::ALL.into_iter().find(|l| l.name() == n)).unwrap_or_default();
        let mut oct = [None; 2];
        for o in &mut oct { *o = it.next().and_then(|t| t.parse::<i8>().ok()).map(|n| n.clamp(-MAX_STAFF_OCT as i8, MAX_STAFF_OCT as i8)); }
        ScoreSet { layout, oct }
    }
}

/// A section of the sequence: where it starts, its colour (one of `SECTION_COLORS`), whether its slots are folded away
/// in the SEQ list (shown as one row).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Section { pub start: usize, pub color: u8, pub fold: bool }
/// How many section colours there are (the view has them).
pub const SECTION_COLORS: u8 = 8;
/// A song's one section when it has none of its own.
pub const FIRST_SECTION: Section = Section { start: 0, color: 0, fold: false };

/// The channel under which the master settings (reverb, level) are kept in `Song::sound_set`.
pub const MASTER_CH: u8 = 16;

/// How far the global transpose goes either way, in semitones.
pub const MAX_TRANSPOSE: i32 = 24;
/// The most bars the columns layout shows at once.
pub const MAX_SHOWN: u32 = 4;

pub const MAX_PAT: usize = 99;

/// Notes and CC points in a pattern, hidden ones too (an edit that only moves notes tells by this how many it merged).
pub fn pattern_notes(p: &Pattern) -> usize {
    fn of(v: &Voice) -> usize { v.notes.len() + v.points.len() + v.hidden.as_deref().map_or(0, of) }
    p.iter().map(of).sum()
}

impl Song {
    /// The sections in order: sorted, one at slot 0, each with slots (a start past the end goes, of two at the same
    /// slot the later one stays, since the earlier has none left).
    pub fn fix_sections(&mut self) {
        let len = self.seq.len().max(1);
        self.sections.sort_by_key(|s| s.start);
        let mut out: Vec<Section> = vec![];
        for s in self.sections.iter().copied().filter(|s| s.start < len) {
            match out.last_mut() { Some(l) if l.start == s.start => *l = s, _ => out.push(s) }
        }
        match out.first_mut() { Some(f) => f.start = 0, None => out.push(FIRST_SECTION) }
        self.sections = out;
    }
    /// The section slot `slot` is in.
    pub fn section_of(&self, slot: usize) -> usize { self.sections.iter().rposition(|s| s.start <= slot).unwrap_or(0) }
    /// Section `i`'s first and last slot.
    pub fn section_span(&self, i: usize) -> (usize, usize) {
        let a = self.sections[i].start;
        let b = self.sections.get(i + 1).map_or(self.seq.len(), |s| s.start).saturating_sub(1);
        (a, b.max(a))
    }
    /// Patterns put into the sequence at slot `at` (they take the slots from `at` on). `join_below`: they belong to the
    /// section of the slot that was at `at` (else to the one above); the loop range goes with its slots.
    pub fn insert_slots(&mut self, at: usize, pats: &[usize], join_below: bool) {
        let n = pats.len();
        if n == 0 { return; }
        let at = at.min(self.seq.len());
        for (i, p) in pats.iter().enumerate() { self.seq.insert(at + i, *p); }
        if self.marks.len() > at { self.marks.splice(at..at, std::iter::repeat_n(Marks::NONE, n)); }
        for s in &mut self.sections { if s.start > at || (s.start == at && at > 0 && !join_below) { s.start += n; } }
        if let Some((la, lb)) = self.loop_range { if lb >= at { self.loop_range = Some((if la >= at { la + n } else { la }, lb + n)); } }
        self.fix_sections();
    }
    /// Slots `a..=b` taken out of the sequence (never all of it): sections and the loop range follow.
    pub fn remove_slots(&mut self, a: usize, b: usize) {
        let n = b - a + 1;
        if n >= self.seq.len() { return; }
        self.seq.drain(a..=b);
        if self.marks.len() > a { let e = (b + 1).min(self.marks.len()); self.marks.drain(a..e); }
        self.fix_marks();
        for s in &mut self.sections { s.start = if s.start <= a { s.start } else if s.start > b { s.start - n } else { a }; }
        // the loop keeps what is left of it (gone only when all its slots are)
        if let Some((la, lb)) = self.loop_range {
            let la2 = if la > b { la - n } else if la >= a { a } else { la };
            let lb2 = if lb > b { Some(lb - n) } else if lb >= a { a.checked_sub(1) } else { Some(lb) };
            self.loop_range = lb2.filter(|l| *l >= la2).map(|l| (la2, l));
        }
        self.fix_sections();
    }
    pub fn empty_pattern(&self) -> Pattern { self.tracks.iter().map(|_| Voice::grid_bar(self.bar_end(), self.grid())).collect() }
    /// One tick (4 / ticks 16ths: exact, `TK` divides by 1 to 9).
    pub fn grid(&self) -> Tk { 4 * TK / self.ticks.clamp(1, 9) as Tk }
    /// Ticks a beat, 1 to 9: every note goes onto the new ticks (`exact`: at its time, nudged; else on the nearest one).
    pub fn set_ticks(&mut self, ticks: u32, exact: bool) {
        let ticks = ticks.clamp(1, 9);
        if ticks == self.ticks { return; }
        self.ticks = ticks;
        let g = self.grid();
        for p in &mut self.patterns { for v in p.iter_mut() { v.regrid(g, exact); } }
        self.settle_rows();                                    // a follower's own row (exact) goes: its leader's rows
    }
    /// 16ths in a bar: 16 in 4/4, 12 in 3/4.
    pub fn bar_steps(&self) -> usize { self.beats_per_bar as usize * 4 }
    /// Where a bar ends.
    pub fn bar_end(&self) -> Tk { self.bar_steps() as Tk * TK }
    /// Beats a bar for the whole song, 1 to 7 (every pattern, and the meter new patterns start in): fewer hide the
    /// last beats (kept: more bring them back), more add empty ones.
    pub fn set_meter(&mut self, beats: u32) {
        let beats = beats.clamp(1, 7);
        if beats == self.beats_per_bar && self.patterns.iter().all(|p| p.first().is_none_or(|v| v.end == self.bar_end())) { return; }
        self.beats_per_bar = beats;
        let end = self.bar_end();
        for p in &mut self.patterns { if p.iter().any(|v| v.end != end) { for v in p.iter_mut() { v.set_end(end); } } }
        self.settle_rows();
    }
    /// Where pattern `p`'s bar ends: its own meter (2026-12-18, a meter per bar: every voice of a pattern ends there).
    pub fn pat_end(&self, p: usize) -> Tk { self.patterns.get(p).and_then(|p| p.first()).map_or_else(|| self.bar_end(), |v| v.end) }
    /// Where the bar of slot `s` ends.
    pub fn slot_end(&self, s: usize) -> Tk { self.seq.get(s).map_or_else(|| self.bar_end(), |p| self.pat_end(*p)) }
    /// Pattern `p`'s beats (its meter: n / 4).
    pub fn pat_beats(&self, p: usize) -> u32 { (self.pat_end(p) / (4 * TK)) as u32 }
    /// Slot `s`'s beats.
    pub fn slot_beats(&self, s: usize) -> u32 { (self.slot_end(s) / (4 * TK)) as u32 }
    /// Is every pattern in the song's meter?
    pub fn one_meter(&self) -> bool { let e = self.bar_end(); self.patterns.iter().all(|p| p.first().is_none_or(|v| v.end == e)) }
    /// Pattern `p` in `beats` / 4, 1 to 7 (every slot that plays it): as `set_meter`, for its bar only.
    pub fn set_pat_meter(&mut self, p: usize, beats: u32) {
        let end = beats.clamp(1, 7) as Tk * 4 * TK;
        let Some(pat) = self.patterns.get_mut(p) else { return };
        if pat.iter().all(|v| v.end == end) { return; }
        for v in pat.iter_mut() { v.set_end(end); }
        self.settle_rows();
    }
    /// Where slot `s` starts, from the sequence's start (16ths in `Tk`): the bars before it, each its own length.
    pub fn slot_start(&self, s: usize) -> Tk { (0..s.min(self.seq.len())).map(|i| self.slot_end(i)).sum() }
    pub fn ensure_pattern(&mut self, i: usize) { while self.patterns.len() <= i { let p = self.empty_pattern(); self.patterns.push(p); } }
    /// A pattern added: its number (the next one; past MAX_PAT an empty one no slot plays and not in `taken`), None
    /// when all are in use.
    pub fn add_pattern(&mut self, p: Pattern, taken: &[usize]) -> Option<usize> {
        if self.patterns.len() <= MAX_PAT { self.patterns.push(p); return Some(self.patterns.len() - 1); }
        let free = (0..self.patterns.len()).find(|i| !self.seq.contains(i) && !taken.contains(i) && pattern_notes(&self.patterns[*i]) == 0)?;
        self.patterns[free] = p;
        Some(free)
    }
    /// The patterns at the end that no slot plays and that hold nothing go (made on the way to a pattern number).
    pub fn trim_patterns(&mut self) {
        while self.patterns.len() > 1 && !self.seq.contains(&(self.patterns.len() - 1)) && self.patterns.last().is_some_and(|p| pattern_notes(p) == 0) {
            self.patterns.pop();
        }
    }
    /// Notes and CC points in every pattern, hidden ones too.
    pub fn note_count(&self) -> usize { self.patterns.iter().map(pattern_notes).sum() }
    /// The root and scale column `vi` is in as slot `slot` starts: the track's, changed by every scale / key
    /// fx in that column in the slots before it, in sequence order. So a change lasts until the next one,
    /// across bars (a loop back to an earlier slot starts in what that slot is in, not what the loop ended in).
    pub fn tonality_entering(&self, slot: usize, vi: usize) -> (i32, usize) {
        let Some(t) = self.tracks.get(vi) else { return (0, 0) };
        let (r, s) = self.tonality_set_before(slot, vi);
        (r.unwrap_or(t.root), s.unwrap_or(t.scale))
    }
    /// What the key fx in column `vi` of the slots before `slot` set: (root, scale), each only if one sets it (else
    /// the track's own counts, as it is then).
    pub fn tonality_set_before(&self, slot: usize, vi: usize) -> (Option<i32>, Option<usize>) {
        let mut acc = (None, None);
        for s in 0..slot.min(self.seq.len()) {
            if let Some(v) = self.patterns.get(self.seq[s]).and_then(|p| p.get(vi)) { v.tonality_through(None, &mut acc); }
        }
        acc
    }
    /// The root and scale in force at time `k` of column `vi` in slot `slot`: what the column came into the slot in
    /// (`tonality_entering`), changed by the key fx of its notes up to and including `k`.
    pub fn tonality_at(&self, slot: usize, vi: usize, k: Tk) -> (i32, usize) {
        let Some(t) = self.tracks.get(vi) else { return (0, 0) };
        let mut acc = self.tonality_set_before(slot, vi);
        if let Some(v) = self.seq.get(slot).and_then(|p| self.patterns.get(*p)).and_then(|p| p.get(vi)) { v.tonality_through(Some(k), &mut acc); }
        (acc.0.unwrap_or(t.root), acc.1.unwrap_or(t.scale))
    }

    /// Add a note column after `after` (same scale and root, the first free MIDI channel), empty in every
    /// pattern. Returns its index, or None at MAX_TRACKS.
    pub fn add_track(&mut self, after: usize) -> Option<usize> {
        if self.tracks.len() >= MAX_TRACKS { return None; }
        let at = (after + 1).min(self.tracks.len());
        let mut like = self.tracks.get(after).cloned().unwrap_or(Track::notes(0, 0));
        // next to a drum column (C chromatic, a drum a semitone) a new tuned column starts in C major
        if SOUNDS.get(like.sound as usize) == Some(&"drums") || like.scale == chromatic() { (like.scale, like.root) = (0, 0); }
        let ch = (0..16u8).find(|c| !self.tracks.iter().any(|t| t.ch == *c)).unwrap_or(like.ch);
        self.tracks.insert(at, Track { ch, kind: TrackKind::Notes, mute: false, solo: false, sound: 0, name: String::new(), vel: DEFAULT_NOTE.vel, len: pct_of_len(DEFAULT_NOTE.len), ..like });   // always a note column (the tracks page turns it into CC)
        let grid = self.grid();
        for p in &mut self.patterns { let end = p.first().map_or(self.beats_per_bar as Tk * 4 * TK, |v| v.end); p.insert(at, Voice::grid_bar(end, grid)); }   // in its pattern's meter, the song's ticks
        // own views: the columns after it move up one; the new one goes beside the one it follows
        if !self.views.is_empty() {
            for v in &mut self.views { for c in v.iter_mut() { if *c >= at { *c += 1; } } }
            match self.views.iter().position(|v| v.contains(&after) && v.len() < VIEW_COLS) {
                Some(i) => { let p = self.views[i].iter().position(|c| *c == after).unwrap(); self.views[i].insert(p + 1, at); }
                None => self.views.push(vec![at]),
            }
        }
        self.unlink(at + 1);                       // the column after it no longer has its old left neighbour
        Some(at)
    }
    /// Remove a column (and its notes in every pattern); the last one stays.
    pub fn delete_track(&mut self, i: usize) -> bool {
        if self.tracks.len() <= 1 || i >= self.tracks.len() { return false; }
        self.tracks.remove(i);
        for p in &mut self.patterns { p.remove(i); }
        for v in &mut self.views { v.retain(|c| *c != i); for c in v.iter_mut() { if *c > i { *c -= 1; } } }
        self.views.retain(|v| !v.is_empty());
        self.unlink(i);
        true
    }
    /// Swap column `i` with its neighbour (`dir` -1 left / +1 right), in every pattern.
    /// Returns the column's new index.
    pub fn move_track(&mut self, i: usize, dir: i32) -> usize {
        let j = i as i32 + dir;
        if j < 0 || j as usize >= self.tracks.len() { return i; }
        let j = j as usize;
        self.tracks.swap(i, j);
        for p in &mut self.patterns { p.swap(i, j); }
        for v in &mut self.views { for c in v.iter_mut() { if *c == i { *c = j } else if *c == j { *c = i } } }
        for c in [i.min(j), i.max(j), i.max(j) + 1] { self.unlink(c); }   // chord groups don't survive reordering
        j
    }

    /// The views as shown: the song's own (columns that exist, each once, seven at most; empty ones
    /// dropped), else the columns in order, seven at a time.
    pub fn views(&self) -> Vec<Vec<usize>> {
        let n = self.tracks.len();
        let own: Vec<Vec<usize>> = self.views.iter().map(|v| {
            let mut out: Vec<usize> = vec![];
            for &c in v { if c < n && !out.contains(&c) && out.len() < VIEW_COLS { out.push(c); } }
            out
        }).filter(|v| !v.is_empty()).collect();
        if !own.is_empty() { return own; }
        (0..n).collect::<Vec<_>>().chunks(VIEW_COLS).map(|c| c.to_vec()).collect()
    }
    /// The views to edit: the automatic ones become the song's own at the first edit.
    pub fn own_views(&mut self) -> &mut Vec<Vec<usize>> { self.views = self.views(); &mut self.views }

    /// Undo column `i`'s chord links (in every pattern).
    pub fn unlink(&mut self, i: usize) { for p in &mut self.patterns { if let Some(v) = p.get_mut(i) { v.links.clear(); } } }

    /// Whether column `i` plays: not muted, and soloed if any column is.
    pub fn audible(&self, i: usize) -> bool {
        let Some(t) = self.tracks.get(i) else { return false };
        !t.mute && (t.solo || !self.tracks.iter().any(|t| t.solo))
    }

    /// Channel `ch` plays the built-in kit: its first note column with a sound has "drums" (as the synth picks a
    /// channel's patch). A MIDI column moved onto it plays drums too.
    pub fn kit_ch(&self, ch: u8) -> bool {
        self.tracks.iter().find(|t| t.ch == ch && !t.points() && t.sound != 0).is_some_and(|t| t.is_drums())
    }
    /// Channel `ch` is unpitched: it plays the kit, or it is MIDI channel 10 with no sound on it (General MIDI's drums).
    pub fn unpitched_ch(&self, ch: u8) -> bool {
        self.kit_ch(ch) || (ch == 9 && !self.tracks.iter().any(|t| t.ch == 9 && !t.points() && t.sound != 0))
    }
    /// The one drum rule, by the column's channel. `kit_col`: its notes play the built-in kit, drums by pitch class
    /// (the drum grid, the status line's drum names).
    pub fn kit_col(&self, i: usize) -> bool { self.tracks.get(i).is_some_and(|t| !t.points() && self.kit_ch(t.ch)) }
    /// `tuned`: a note column that plays pitches (not unpitched): the transpose moves it, NOTES names it.
    pub fn tuned(&self, i: usize) -> bool { self.tracks.get(i).is_some_and(|t| !t.points() && !self.unpitched_ch(t.ch)) }
    /// What the global transpose adds to column `i`'s notes: `transpose` on a tuned column, else 0 (drums' pitches pick
    /// the drum; CC / tempo columns have none).
    pub fn shift_of(&self, i: usize) -> i32 { if self.tuned(i) { self.transpose } else { 0 } }
    /// The same for a note played straight on channel `ch` (the SOUNDS page's test note).
    pub fn shift_of_ch(&self, ch: u8) -> i32 { if self.unpitched_ch(ch) { 0 } else { self.transpose } }

    pub fn step_dur(&self) -> f64 { 60.0 / self.bpm / 4.0 }
    pub fn bar_dur(&self) -> f64 { self.step_dur() * time_of(self.bar_end()) }
}

/// Move `midi` one scale step up (dir = 1) or down (dir = -1) in the track's scale.
/// Notes are kept as degrees counted from C (C = the root); the root only transposes what is sent,
/// so stepping in the scale ignores it.
pub fn scale_step(track: &Track, midi: i32, dir: i32) -> i32 {
    let set: Vec<i32> = SCALES[track.scale].1.to_vec();
    let mut m = midi;
    for _ in 0..24 { m += dir; if set.contains(&pc_of(m)) { break; } }
    if (0..=127).contains(&m) { m } else { midi }            // nothing in the scale that way: it stays
}

// ----- saving -----
//
// A plain text format, one line per thing, so a song survives inside a host project (plugin state)
// and could be read and diffed by hand:
//
//   tracker 1
//   bpm 120
//   meter 3             (3/4; left out in 4/4)
//   loop 1 2            (or: loop -)
//   seq 0 1 0 1
//   track 0 0 0         (scale index, root, MIDI channel 0-15; old saves without it: the column number)
//   track 0 0 0 cc 74   (a CC column sending controller 74; "mute" / "solo" at the end when set)
//   track 1 4 1 sound guitar   (played by a built-in sound: lead, guitar, bass, drums)
//   set 3 guitar.drive 30      (a built-in sound's setting on MIDI channel 3, 0-15; "set master master.room 80")
//   pattern
//   voice
//   rows 0 1 2 ... 12 13.3333 14.6667
//   split 12 16 3
//   note 12 69 88 8 0   (time in 16ths, midi, velocity %, length %, nudge, then fx pairs: R 4 C 50 S 2 K 7)
//   point 4 100 100     (CC column: time in 16ths, value 0-127, smoothing %)

impl Song {
    /// Every column's points within its kind's range (`Track::point_range`): after a load, and when a column becomes a CC or
    /// a tempo column (2026-11-26: a tempo of 160 came back as 127, a CC column's 0 became a tempo of 0). Patterns with nothing
    /// out of range stay shared.
    pub fn clamp_points(&mut self) {
        let range = |t: &[Track], vi: usize| t.get(vi).map_or((0, 127), Track::point_range);
        let out = |v: &Voice, (lo, hi): (i32, i32)| v.points.values().chain(v.hidden.iter().flat_map(|h| h.points.values())).any(|p| p.val < lo || p.val > hi);
        for p in 0..self.patterns.len() {
            if !self.patterns[p].iter().enumerate().any(|(vi, v)| out(v, range(&self.tracks, vi))) { continue; }
            for (vi, v) in self.patterns[p].iter_mut().enumerate() {
                let (lo, hi) = range(&self.tracks, vi);
                for pt in v.points.values_mut().chain(v.hidden.iter_mut().flat_map(|h| h.points.values_mut())) { pt.val = pt.val.clamp(lo, hi); }
            }
        }
    }

    /// Chord groups' rows, the song's own rule (kept after every edit and on every load): over a span where a column
    /// is chained to its left neighbour it has its leader's rows and splits, its notes moved onto them; a chain to or
    /// from a CC column goes. Left to right, so a chain of three follows its first column.
    pub fn settle_rows(&mut self) { for p in 0..self.patterns.len() { self.settle_pattern_rows(p); } }
    /// `settle_rows` for one pattern. It reads first and writes only what is out of line, so a pattern already
    /// settled stays the same copy (`Pattern::same`).
    pub fn settle_pattern_rows(&mut self, p: usize) {
        let Some(n) = self.patterns.get(p).map(|pat| pat.len()) else { return };
        let cc = |tracks: &[Track], vi: usize| tracks.get(vi).is_some_and(|t| t.points());
        for vi in 1..n {
            if self.patterns[p][vi].links.is_empty() { continue; }
            if cc(&self.tracks, vi) || cc(&self.tracks, vi - 1) { self.patterns[p][vi].links.clear(); continue; }
            for li in 0..self.patterns[p][vi].links.len() {
                let pat = &self.patterns[p];
                let (t0, t1) = pat[vi].links[li];
                let inside = |t: &&Tk| **t >= t0 && **t < t1;
                let (lead, v) = (&pat[vi - 1], &pat[vi]);
                if !lead.rows.iter().any(|t| inside(&t)) || lead.rows.iter().filter(inside).eq(v.rows.iter().filter(inside)) { continue; }
                let pat = &mut *self.patterns[p];
                let (left, right) = pat.split_at_mut(vi);
                let (lead, v) = (&left[vi - 1], &mut right[0]);
                let lead_rows: Vec<Tk> = lead.rows.iter().filter(inside).copied().collect();
                snap_into(&mut v.notes, t0, t1, &lead_rows);
                let mut rows: Vec<Tk> = v.rows.iter().filter(|t| !inside(t)).copied().collect();
                rows.extend(lead_rows);
                rows.sort();
                v.rows = rows;
                v.splits.retain(|s| s.t1 <= t0 || s.t0 >= t1);
                v.splits.extend(lead.splits.iter().filter(|s| s.t0 >= t0 && s.t1 <= t1).cloned());
            }
        }
    }
    /// Chord groups in pattern `p` trigger as one: a trigger in one column of a group is one in all (the others get a
    /// blank 0 where they have a row, and play it legato), with the nudge, retrigger, chance, palm mute, dead note, roll and
    /// crossfade of the group's note in column `src` (the column just edited), else of its first. Velocity, length and pitch
    /// stay each note's. Writes only what differs, so a settled pattern stays the same copy.
    pub fn settle_triggers(&mut self, p: usize, src: usize) {
        let Some(pat) = self.patterns.get(p) else { return };
        let n = pat.len();
        let shared_kind = |k: FxKind| matches!(k, FxKind::Ret | FxKind::Cha | FxKind::Pm | FxKind::Ded | FxKind::Rol | FxKind::Art | FxKind::Xfd);
        let mut keys: Vec<Tk> = vec![];
        for vi in 1..n {
            if pat[vi].links.is_empty() { continue; }
            for k in pat[vi - 1].notes.keys().chain(pat[vi].notes.keys()) { if pat[vi].linked_at(*k) { keys.push(*k); } }
        }
        if keys.is_empty() { return; }
        keys.sort(); keys.dedup();
        let group = |pat: &Pattern, vi: usize, t: Tk| group_at(pat, vi, t);
        let mut placed: Vec<(usize, Tk)> = vec![];
        for k in keys {
            let mut vi = 0;
            while vi < n {
                let (a, b) = group(&self.patterns[p], vi, k);
                vi = b + 1;
                if a == b { continue; }
                let pat = &self.patterns[p];
                let refc = if (a..=b).contains(&src) && pat[src].notes.contains_key(&k) { Some(src) } else { (a..=b).find(|g| pat[*g].notes.contains_key(&k)) };
                let Some(r) = refc else { continue };
                let rn = pat[r].notes[&k].clone();
                let shared: Vec<Fx> = rn.fx.iter().filter(|f| shared_kind(f.kind)).copied().collect();
                for g in a..=b {
                    if g == r { continue; }
                    let v = &self.patterns[p][g];
                    let fx: Vec<Fx> = match v.notes.get(&k) {
                        Some(m) => {
                            let fx: Vec<Fx> = shared.iter().copied().chain(m.fx.iter().copied().filter(|f| !shared_kind(f.kind))).take(MAX_FX).collect();
                            if m.off == rn.off && m.fx == fx { continue; }       // in line already
                            fx
                        }
                        // no row there in that column (its rows weren't synced: none starts in the span): no note it can't show
                        None if !v.rows.contains(&k) => continue,
                        None => { placed.push((g, k)); shared.iter().copied().take(MAX_FX).collect() }
                    };
                    let m = self.patterns[p][g].notes.entry(k).or_insert_with(|| Note { midi: BLANK, fx: vec![], ..rn.clone() });
                    m.off = rn.off;                    // one trigger time; velocity and length stay each note's
                    m.fx = fx;
                }
            }
        }
        for (g, k) in placed { self.patterns[p][g].place_len(k); }     // a chord note added by the group: legato too
    }
    /// The velocity and length a new note gets on channel `ch` by default: its instrument's own (Pianoteq: 40, a beat),
    /// else 80 and a 16th.
    pub fn note_defaults(&self, ch: u8) -> (i32, f64) {
        self.plugins.get(&ch).and_then(|c| c.first()).filter(|p| p.is_instrument()).and_then(|p| sound_defaults(&p.name))
            .unwrap_or((DEFAULT_NOTE.vel, pct_of_len(DEFAULT_NOTE.len)))
    }
}

/// A track name as it may be kept: upper case, only `TRACK_NAME_CHARS`, no spaces at the ends (inside: a dash), at most
/// `TRACK_NAME_LEN` characters.
pub fn clean_name(s: &str) -> String {
    let up: String = s.to_uppercase().chars().filter(|c| TRACK_NAME_CHARS.contains(*c)).collect();
    up.trim().replace(' ', "-").chars().take(TRACK_NAME_LEN).collect()
}

impl Song {
    /// A track's name: its own, else automatic: a CC column "CC74", a notes column its sound's three letters and how
    /// many columns up to it have them (DRM1 DRM2 GTR1 …; no sound: MID1).
    pub fn track_name(&self, i: usize) -> String {
        let Some(t) = self.tracks.get(i) else { return String::new() };
        if !t.name.is_empty() { return t.name.clone(); }
        match t.kind {
            TrackKind::Cc(64) => "PED".into(),
            TrackKind::Cc(66) => "SOST".into(),
            TrackKind::Cc(67) => "UNA".into(),
            TrackKind::Cc(n) => format!("CC{n}"),
            TrackKind::Tempo => "TEMPO".into(),
            TrackKind::Notes => {
                let k = self.tracks[..=i].iter().filter(|u| !u.points() && u.sound == t.sound).count();
                format!("{}{k}", sound_code(t.sound))
            }
        }
    }
}
