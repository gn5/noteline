//! Editor state and keyboard handling. Everything is driven by `key_down` / `key_up`;
//! there is no mouse anywhere.

pub use crate::input::Act;
use crate::model::*;
use crate::rig::{rig_of, RIGS};
use crate::player::*;
use crate::library::{self, Entry, EntryKind, Sort};
use std::path::{Path, PathBuf};

mod cursor;      // where the cursor and the screen are: views, selections, drum lanes, areas
mod dispatch;    // keys in: the keyboard layer, held keys, the pattern keys
mod files;       // the files page, saving and loading
mod helppage;    // the help page and the key remap
mod history;     // the one edit pass (settle, commit) and undo / redo
mod maps;        // the layout map, the page map, the utility pages
mod pages;       // the tracks, SOUNDS (Audio Units too), SETUP and MIXER pages
mod plugs;       // Audio Unit effects on the SOUNDS page: list rows, their own pages
pub use plugs::PLUG_ROWS;
mod pattern;     // editing notes, CC points, fx, chord groups, auditions, mute / solo
pub use pattern::{CursorAt, CursorNote};
mod multi;       // the multi sound: MULTI and its browser on the SOUNDS page
mod own;         // the app's own sounds on the EWI's page: their browser, the phrase going round
mod rigs;        // the EWI and SL88 pages: the rigs they play, their MIXER strips
pub use rigs::{RigPage, RigRow};
pub use own::{own_row, own_spot, OWN_ACROSS, OWN_ALL, OWN_MINE, OWN_ROWS, OWN_TALL};
mod capture;     // the SAMPLE page: capturing a sound as a multisample
mod sequence;    // the sequence list and the PLAY line
mod marks;       // the marks map: repeats and jumps on the SEQ list's slots
pub use marks::{mark_help, MarkCell, MARK_ROWS};
mod rhythm;      // the RHY page: one-bar drum programs and their chains, beside the song
mod rhythm_set;  // the rhythms its pages come with
pub use rhythm::{Chain, Inner, RhyRow, RhyZone, RhythmSave, CHAINS, HITS, PAGES, PAGE_BARS, PAGE_CHAINS, PER_ROW, PROGRAMS, STEPS};
use rhythm::Ask;
mod perform;     // play mode: edit and velocity (pad A / B) play the notes and step on
pub(crate) use perform::{PerfAt, BACK_AFTER};
pub use perform::RING;
mod session;     // the session text kept between launches
mod sessions;    // the sessions page: eight pages of eight, each with its songs and the place in each
pub mod tour;     // the first launch's six steps on the status line
pub use sessions::{SessCol, SessConfirm, SessPage};
pub use files::{FileAction, Files, FILE_ACTIONS};
pub use session::{HistoryStep, Session};
pub use pages::snd_auto_note;
pub use sequence::octave_words;
pub use capture::{cap_place, cap_slot, CAP_LINES};

/// Keys by physical position (the shell maps platform key codes to these).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Up, Down, Left, Right,
    X, Z, C, V, S, N, B, D, L, F, H,
    /// A: what the cursor does after ENTER (stay, next note in view, next note in the column).
    A,
    /// K: what ENTER plays (the note + its chord, every note on the tick, + each column's last note above).
    K,
    /// I / O: set (or clear) the start / end lock at the cursor: play starts at I, loops back at O.
    I, O,
    /// G: the seam view on / off (half a bar + half of the next one, around the cursor).
    G,
    /// P: the paper theme (ink on cream) on / off.
    P,
    /// M + arrows: move the column (pattern: ←→, tracks page: ↑↓).
    M,
    /// J + arrows: jump between related pages (the column → its instrument → its mixer strip; `App::jump`).
    J,
    /// Tab / Shift+Tab: next / previous area (pattern, sequence, PLAY, tracks).
    Tab,
    /// The piano row: Q W E R T Y U type the scale degrees 1–7 (and 2 3 5 6 7 above them the flats).
    Q, W, E, R, T, Y, U,
    /// `-` and `=`/`+`: typed before a note, force the octave below / above the previous note's.
    Minus, Plus,
    /// `;` `,` `.`: the right hand's → on the home row, ↑ and → on the row below (see `App::key_down`).
    Semicolon, Comma, Period,
    /// `/`: the help page.
    Slash,
    Space, Enter, Escape, Backspace,
    Digit(u8),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Mods { pub shift: bool, pub alt: bool, /// Cmd on macOS: Cmd+Z/⇧Z undo/redo, Cmd+C/V copy/paste
    pub cmd: bool }

/// X+arrows on a note: ↑↓ an octave, ←→ a step in the column's scale (with N held: a semitone).
fn pitch_step(t: &Track, midi: i32, dx: i32, dy: i32, semis: bool) -> i32 {
    // past the ends of the MIDI range it stays (an octave clamped there would be another note)
    let keep = |m: i32| if (0..=127).contains(&m) { m } else { midi };
    if dy != 0 { keep(midi - dy * 12) } else if semis { keep(midi + dx) } else { scale_step(t, midi, dx) }
}

/// The note a key types, as semitones above C: the piano layout of a tracker keyboard.
pub fn note_key(k: Act) -> Option<i32> {
    Some(match k {
        Act::Degree(1) => 0, Act::Num(2) => 1, Act::Degree(2) => 2, Act::Num(3) => 3, Act::Degree(3) => 4, Act::Degree(4) => 5,
        Act::Num(5) => 6, Act::Degree(5) => 7, Act::Num(6) => 8, Act::Degree(6) => 9, Act::Num(7) => 10, Act::Degree(7) => 11,
        _ => return None,
    })
}

/// The pitch with pitch class `pc` that a typed note gets, given the previous note `prev`:
/// `force` +1 / -1 puts it in the octave above / below the previous note's; otherwise the closest one
/// (going up on a tie), so after a 7 a typed 1 is the 1 just above.
pub fn pick_octave(prev: i32, pc: i32, force: Option<i32>) -> i32 {
    let mut m = match force {
        Some(d) => (oct_of(prev) + d + 1) * 12 + pc,
        None => {
            let below = prev - (prev - pc).rem_euclid(12);
            if below == prev || below + 12 - prev > prev - below { below } else { below + 12 }
        }
    };
    while m > 127 { m -= 12; }
    while m < 0 { m += 12; }
    m
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Focus { Pattern, Sequence, Tracks, Files, Sounds, Mixer, Setup, Capture, /** a rig's page (`crate::rig`) */ Rig(u8), /** the RHY page (`rhythm`) */ Rhythm }

/// A key remap on the help page: none, waiting for the new key of a letter's job, or (that key
/// already has a job) waiting for ENTER to swap the two.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HelpMode { Browse, Waiting(Key), Confirm(Key, Key) }

/// What ENTER plays (see `App::audition_notes`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Audition { Chord, Tick, Above }
impl Audition {
    pub const ALL: [Audition; 3] = [Audition::Chord, Audition::Tick, Audition::Above];
    pub fn label(self) -> &'static str { match self { Audition::Chord => "chord", Audition::Tick => "tick", Audition::Above => "all sounding" } }
}

/// Where the cursor goes after ENTER (A cycles): `Stay`; `Any`: the next time any column in view has a
/// note; `Column`: the cursor's column's next note. Both look on into the next bar of the sequence.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Advance { Stay, Any, Column }
impl Advance {
    pub const ALL: [Advance; 3] = [Advance::Stay, Advance::Any, Advance::Column];
    pub fn label(self) -> &'static str { match self { Advance::Stay => "stay", Advance::Any => "next note", Advance::Column => "next in column" } }
}

/// The places the cursor can be, in Tab order (Alt+1…4 jumps straight to one).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Area { Pattern, Sequence, Play, Tracks, Files, Sounds, Mixer, Setup, Capture, Rig(u8), Rhythm }
/// Sounds (Alt+6) and Mixer (Alt+7) only in a build with the sound engine (`App::sound_on`). Setup (Alt+8) only where the
/// shell fills `App::setup` (the standalone app).
pub const AREAS: [Area; 12] = [Area::Pattern, Area::Sequence, Area::Play, Area::Tracks, Area::Files, Area::Sounds, Area::Mixer, Area::Setup, Area::Capture, Area::Rig(0), Area::Rig(1), Area::Rhythm];

/// Columns of the tracks page.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrkField { Name, Kind, Ch, Scale, Root, Cc, Vel, Len, Sound, Fx }
pub const TRK_FIELDS: [TrkField; 10] = [TrkField::Name, TrkField::Kind, TrkField::Ch, TrkField::Scale, TrkField::Root, TrkField::Cc, TrkField::Vel, TrkField::Len, TrkField::Sound, TrkField::Fx];

/// How many columns the pattern shows at once; the rest scroll into view with the cursor.
/// How many bars the bars view and the overview show side by side, and how many voices the overview packs in each.
pub const BARS_SHOWN: usize = 6;
pub const OV_VOICES: usize = 7;

/// The pattern's main layouts (V cycles them): every column on one bar; the cursor's column across
/// six bars of the sequence; six bars of up to seven columns (the view's note columns), each note only as two characters.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Layout { Columns, Bars, Overview, Drums }
impl Layout {
    pub const ALL: [Layout; 4] = [Layout::Columns, Layout::Bars, Layout::Overview, Layout::Drums];
    pub fn label(self) -> &'static str { match self { Layout::Columns => "multitrack", Layout::Bars => "mono", Layout::Overview => "harmonic", Layout::Drums => "drum grid" } }
}

/// The drum grid's lanes: at most this many columns (two views of six).
pub const DRUM_LANES: usize = 12;

/// Something worked out from a song, kept until the song (or as heard / as written) changes.
struct Seen<T> { song: Song, heard: bool, what: std::sync::Arc<T> }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field { Mode, Beats, Bpm, Meter, Ticks, Snap, Listen, Advance, Follow, Hold, Cue, Perform, Ring, Signs, Names, Score, ScoreKey, Staff, Shown, Transpose }
/// In ←→ order = left to right as `view::play` draws them (a test looks: play_line_order.rs).
const FIELDS: [Field; 20] = [Field::Mode, Field::Beats, Field::Listen, Field::Advance, Field::Follow, Field::Cue, Field::Hold, Field::Perform, Field::Ring, Field::Signs, Field::Names, Field::Score, Field::ScoreKey, Field::Staff, Field::Shown, Field::Transpose, Field::Bpm, Field::Meter, Field::Ticks, Field::Snap];

/// Keys that act as "hold this, then press arrows".
const HOLD_KEYS: [Act; 8] = [Act::Edit, Act::Velocity, Act::Length, Act::Scale, Act::Nudge, Act::Divide, Act::MoveCol, Act::PageMap];

/// N+←→ / N+↑↓: a 20th / a quarter of a 16th.
pub const NUDGE_SMALL: Tk = TK / 20;
pub const NUDGE_BIG: Tk = TK / 4;
/// N+arrows nudge up to half a tick either way: half a 16th with 4 ticks a beat (`nudge_step`'s `max`).
pub const NUDGE_MAX: Tk = TK / 2;
/// One N+arrow step of a nudge: never past ±`max`, and a step that would cross the grid stops on it (so getting back
/// to no nudge is easy).
fn nudge_step(off: Tk, dn: Tk, max: Tk) -> Tk {
    let n = (off + dn).clamp(-max, max);
    if off.signum() * n.signum() < 0 { 0 } else { n }
}
pub const UNDO_MAX: usize = 200;

/// What undo restores: the song and where the cursor was.
#[derive(Clone)]
struct Snapshot { id: u64, song: Song, cur_v: usize, cur_s: usize, seq_cur: usize, focus: Focus, pat_anchor: Option<(usize, Tk)>, locks: Locks,
    /// RHY: the setting / the list of pages the cursor was on (not in the text: that page's steps aren't kept)
    row: (Option<RhyRow>, bool) }
/// An undo / redo step: made here, or one of the last run's, left where the shell keeps it until it is gone back to (200 of
/// them read before the window opened took up to seconds on a huge song).
enum Step { Here(Box<Snapshot>), Kept(u64) }
impl Step { fn id(&self) -> u64 { match self { Step::Here(s) => s.id, Step::Kept(id) => *id } } }
/// Reads the text of an undo / redo step the shell keeps, by id (`App::restore_session_later`).
pub type ReadStep = Box<dyn Fn(u64) -> Option<String> + Send>;
/// The play locks (start, end): undo puts them back with the slots they were on.
type Locks = (Option<(usize, Tk)>, Option<(usize, Tk)>);

const FOCI: [Focus; 11] = [Focus::Pattern, Focus::Sequence, Focus::Tracks, Focus::Files, Focus::Sounds, Focus::Mixer, Focus::Setup, Focus::Capture, Focus::Rig(0), Focus::Rig(1), Focus::Rhythm];

impl Snapshot {
    /// One undo step as text (the autosave writes each once, under its id).
    fn to_text(&self) -> String {
        let f = FOCI.iter().position(|x| *x == self.focus).unwrap_or(0);
        let a = self.pat_anchor.map_or("-".to_string(), |(v, t)| format!("{v} {}", time_of(t)));
        let lk = |l: Option<(usize, Tk)>| l.map_or("- -".to_string(), |(s, t)| format!("{s} {}", time_of(t)));
        format!("undo-step 2\n{} {} {} {f} {a}\nlocks {} {}\n{}", self.cur_v, self.cur_s, self.seq_cur, lk(self.locks.0), lk(self.locks.1), self.song.to_text())
    }
    fn from_text(id: u64, text: &str) -> Option<Snapshot> {
        let v2 = text.starts_with("undo-step 2\n");
        let old = crate::model::old_text(text);
        let mut it = text.splitn(if v2 { 4 } else { 3 }, '\n');
        if !matches!(it.next()?, "undo-step 1" | "undo-step 2") { return None; }
        let w: Vec<&str> = it.next()?.split_whitespace().collect();
        let locks = if v2 {
            let l: Vec<&str> = it.next()?.split_whitespace().collect();
            let lk = |i: usize| -> Option<(usize, Tk)> { Some((l.get(i)?.parse().ok()?, crate::model::text_tk(l.get(i + 1)?, old)?)) };
            (lk(1), lk(3))
        } else { (None, None) };
        let song = Song::from_text(it.next()?)?;
        let n = |i: usize| w.get(i).and_then(|x| x.parse::<usize>().ok());
        let pat_anchor = match (n(4), w.get(5).and_then(|x| crate::model::text_tk(x, old))) { (Some(v), Some(t)) => Some((v, t)), _ => None };
        Some(Snapshot { id, song, cur_v: n(0)?, cur_s: n(1)?, seq_cur: n(2)?, focus: FOCI[n(3)?.min(FOCI.len() - 1)], pat_anchor, locks, row: (None, false) })
    }
}

/// Copied rows: for each copied column (left to right), its notes relative to the start of the
/// selection; and the selection's length.
#[derive(Clone, Debug, PartialEq)]
pub struct Clip { pub span: Tk, pub voices: Vec<ClipVoice>, pub rows: usize }

#[derive(Clone, Debug, PartialEq)]
pub struct ClipVoice { pub notes: Vec<(Tk, Note)>, pub points: Vec<(Tk, Point)> }


/// The tracks page (Alt+4).
#[derive(Clone, Debug)]
pub struct TrkPage {
    /// the cursor: a track, or `tracks.len()` for the "+" row, and its field
    pub cur: usize,
    pub field: TrkField,
    /// A track's name being edited (X + arrows): its characters and the one the cursor is on.
    pub name: Option<(Vec<char>, usize)>,
    /// The cursor in the VIEWS block above the tracks (view line, or the "+" line at `views().len()`; slot, the "+"
    /// slot at the view's length), and the first view line / track shown.
    pub view: Option<(usize, usize)>,
    pub vfirst: usize,
    pub first: usize,
}
impl Default for TrkPage {
    fn default() -> Self { TrkPage { cur: 0, field: TrkField::Ch, name: None, view: None, vfirst: 0, first: 0 } }
}

/// Peaks kept by the SOUNDS page: (path, take, from, to (their bits), how many, the peaks).
pub(crate) type PeaksKept = (String, crate::sound::Take, u64, u64, usize, std::sync::Arc<Vec<(f32, f32)>>);

/// The SOUNDS page (Alt+6).
#[derive(Clone, Debug, Default)]
pub struct SndPage {
    /// the cursor: an instrument (`sound::instruments`), then on its list (None) or on setting i
    pub inst: usize,
    pub param: Option<usize>,
    /// The cursor is in a modulation source's target beside it (2026-11-26): that source's group (`sound::Slot::Target`);
    /// None: in the setting's own group (`App::snd_spot`).
    pub via: Option<usize>,
    /// On an Audio Unit channel: (the plugin in the chain, its row: 0 the preset, then its settings).
    pub au: (usize, usize),
    /// The setting D + arrows are changing and its value when they began: (channel, key, value), till D goes up (the edit
    /// popups draw how it was, grey, under how it is).
    pub(crate) before: Option<(u8, &'static str, f32)>,
    /// On the flow page (2026-11-27, the page after the settings' last: `flow::layout`): the block the cursor is on.
    pub flow: Option<usize>,
    /// Where the cursor was on each page a page turn left (U / P, pad left stick ←→): (instrument, page, setting, via),
    /// so turning back lands where it was. Not kept with the session.
    pub(crate) page_at: Vec<(usize, usize, usize, Option<usize>)>,
    /// The note ENTER holds: (channel, pitch), off when ENTER goes up.
    pub(crate) note: Option<(u8, u8)>,
    /// The test note per channel, set on the TEST line above the settings: (pitch, None = auto: the setting's own
    /// note, a drum's key, else the sound's), velocity. A channel at (auto, `TEST_VEL`) isn't kept. In the session.
    pub test: std::collections::BTreeMap<u8, TestNote>,
    /// The cursor on the TEST line (↑ from the settings' top row): 0 the note, 1 its velocity, 2 what ENTER plays.
    pub test_at: Option<usize>,
    /// ENTER / G (pad: LT) on SOUNDS and MIXER plays the pattern's row at its cursor, as ENTER there does (the PLAY
    /// line's enter and then), instead of the test note: the TEST line's third field, the same on every sound. In the session.
    pub from_pattern: bool,
    /// The live drawings (`App::live_moves`): the engine's block count when it last changed, then, and what was shown
    /// at the last frame.
    pub(crate) live_seen: std::cell::Cell<(u32, f64, crate::sound::LiveMask)>,
    /// the sampler voices last drawn: (the engine's block count, how many sounded): `smp_moves`
    pub(crate) smp_seen: std::cell::Cell<(u32, u32)>,
    /// waveform peaks the drawings asked the engine for, kept (a moving frame asks again): `view::multi::peaks`
    pub(crate) peaks: std::cell::RefCell<Vec<PeaksKept>>,
    /// The live things on the page shown (`App::live_shown`), by (channel, its settings' list, the cursor's setting).
    pub(crate) live_mask: std::cell::Cell<Option<(LiveKey, crate::sound::LiveMask)>>,
    /// An Audio Unit effect of the cursor's instrument (2026-11-27): its place in the channel's chain, its row on the list
    /// and its own page (`App::plug_key`); `ADD_FX` the row that adds one. None: the instrument itself.
    pub plug: Option<usize>,
    /// On an effect's page: the control the cursor is on (`aufx::spots`), or on its settings page (`fx_list`) the row.
    pub fx_at: usize,
    /// The effect's settings page (all of them in columns) instead of its face.
    pub fx_list: bool,
    /// On the add row (2026-11-27): the installed effect chosen (`shell.au_effects`), put in by D (tapped, or let go after
    /// D + arrows chose it: `fx_picked`).
    pub fx_pick: usize,
    pub(crate) fx_picked: bool,
    /// The effect's meters: the rack's block count when it last changed, then.
    pub(crate) plug_seen: std::cell::Cell<(u32, f64)>,
    /// The multisample browser (2026-11-28, D tapped on a multi sound's MULTI): open over the settings.
    pub browse: Option<Browse>,
}
/// The multisample browser: the channel it picks for, the instrument the cursor is on (`Shell.multis`; landing on one
/// plays it: the song has it), and what the channel had when it opened (ESC puts that back).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Browse { pub ch: u8, pub at: usize, pub before: Option<String>,
    /// asking whether to move the instrument under the cursor to the trash: Some(yes chosen), opened on no
    pub confirm: Option<bool>,
    /// what the last move to the trash did (the browser says so under its title)
    pub msg: Option<String> }
/// `SndPage.plug` on the list's row that adds an effect.
pub const ADD_FX: usize = usize::MAX;
/// What the SOUNDS page's live things depend on: (channel, its settings' list as an address, the cursor's setting, and
/// its slot when it is in a target).
pub(crate) type LiveKey = (u8, usize, Option<usize>, Option<Option<crate::sound::Slot>>);
/// The test note's velocity until one is set.
pub const TEST_VEL: u8 = 110;
/// A channel's test note on the SOUNDS page: (pitch, None = auto), velocity.
pub type TestNote = (Option<u8>, u8);

/// The MIXER page (Alt+7): the strip (an instrument, as on the SOUNDS page) and its row (`sound::strip_rows`).
#[derive(Clone, Debug, Default)]
pub struct MixPage { pub inst: usize, pub row: usize,
    /// the strip it was on after the last key: its place, its channel (`App::mix_at`)
    pub(crate) on: Option<(usize, u8)>,
    /// the meters as last seen, and when they last changed (`App::meters_move`)
    pub(crate) seen: std::cell::Cell<(u32, f64)> }

/// The SAMPLE page (2026-11-28, above SOUNDS on the page map): which instruments to capture, the settings, the captures
/// under way. The cursor: on the list (`param` None, its instrument `inst`), on setting i (`capture::SETTINGS`), or on
/// the CAPTURE button (`CAP_GO`).
#[derive(Clone, Debug)]
pub struct CapPage {
    pub inst: usize,
    pub param: Option<usize>,
    /// the channels picked (D tapped on the list); none: the cursor's
    pub on: std::collections::BTreeSet<u8>,
    /// each setting's value, by its place in `capture::SETTINGS`
    pub vals: Vec<f32>,
    /// the captures started, newest last (finished ones stay until the next CAPTURE)
    pub jobs: Vec<std::sync::Arc<crate::capture::Progress>>,
    /// a setting's value when D + arrows began (the page shows what it was)
    pub before: Option<(usize, f32)>,
    /// the setting the cursor left the settings from (→ from the list comes back to it)
    pub last: usize,
    /// D + arrows changed something since D went down (D let go then is no tap)
    pub moved: bool,
    /// captures done when the library was last listed again; captures over when last drawn (one frame more after)
    pub seen: usize,
    pub over_drawn: std::cell::Cell<usize>,
}
impl Default for CapPage {
    fn default() -> Self { CapPage { inst: 0, param: None, on: Default::default(), vals: crate::capture::defaults(), jobs: vec![], before: None, last: 0, moved: false, seen: 0, over_drawn: Default::default() } }
}
/// `CapPage.param` on the CAPTURE button.
pub const CAP_GO: usize = crate::capture::SETTINGS.len();

/// The help page.
#[derive(Clone, Debug)]
pub struct HelpPage {
    pub open: bool,
    /// the cursor (an index into `help::stops`)
    pub cur: usize,
    /// Which page: 0 the keyboard, 1 the controller, 2 its combos, 3 piano (`HELP_PAGES`); `SOUND_PAGE` a sound's own.
    pub page: usize,
    /// a remap under way, and what it last said
    pub mode: HelpMode,
    pub msg: Option<String>,
    /// On `SOUND_PAGE`: the built-in sound it explains.
    pub sound: &'static str,
}
impl Default for HelpPage {
    fn default() -> Self { HelpPage { open: false, cur: 0, page: 0, mode: HelpMode::Browse, msg: None, sound: "" } }
}

/// What the shells (standalone app, plugin) fill in and take out; tests leave it as it starts.
pub struct Shell {
    /// When false, tempo comes from the host (plugin) and can't be edited.
    pub bpm_editable: bool,
    /// Built with the sound engine: the tracks page offers built-in sounds.
    pub sound_on: bool,
    /// The sound engine's settings for each sound under each of its presets (none without it); use `App::params_of`.
    pub sound_params: crate::sound::ParamsOf,
    /// The articulations each built-in sound plays (the fx kinds map's ART rows).
    pub sound_arts: crate::sound::ArtsOf,
    /// What the SOUNDS page's drawings read from the engine: its waves, tables, formants (`sound::PLAIN` without one).
    pub shapes: crate::sound::Shapes,
    /// live levels from the sound engine (the shell hands the same ones to it)
    pub meters: crate::sound::Meters,
    /// The Audio Units the shell can play (the standalone app on macOS): (id "aumu:Pt9q:Mdrt", name). Instruments
    /// join the built-in sounds on the tracks page's SOUND field; effects are its AU FX field (only shown when there are some).
    pub au_instruments: Vec<(String, String)>,
    pub au_effects: Vec<(String, String)>,
    /// What each Audio Unit offers, by id, and the settings as the playing ones have them, by (channel, slot in its
    /// chain): the shell writes both once a plugin is loaded (and after a preset changes them).
    pub au_info: std::collections::BTreeMap<String, crate::sound::AuInfo>,
    pub au_values: std::collections::BTreeMap<(u8, usize), Vec<f32>>,
    /// Each setting's value as the plugin writes it (2026-11-27: "400 mS", "Freeze"), for its values now, by (channel,
    /// slot); asked by the shell's manager thread after each change (a plugin that writes only bare numbers has none).
    pub au_texts: std::collections::BTreeMap<(u8, usize), Vec<String>>,
    /// The presets a plugin keeps as files (2026-11-27, Valhalla's: `aufx::files`), by id: PRESET walks them. The shell
    /// reads them once the effects are listed.
    pub au_files: std::collections::BTreeMap<String, std::sync::Arc<Vec<crate::aufx::files::FilePreset>>>,
    /// The multisamples in the library (`multis::scan` of `<library>/Multisamples`; the shells fill it, `App::rescan_multis`).
    pub multis: Vec<crate::multis::Entry>,
    /// D tapped on the SOUNDS page on an Audio Unit: open (or close) its own window, (channel, slot in the chain);
    /// the shell takes it. `au_open`: the one the shell has open.
    pub au_window: Option<(u8, usize)>,
    pub au_open: Option<(u8, usize)>,
    /// Both sticks pressed in on a controller: the standalone app quits (`Host::can_quit`); the plugin clears it.
    pub quit_asked: bool,
    /// Set by a shell when something it changed is on screen (a plugin's settings arrived): one frame.
    pub redraw: std::cell::Cell<bool>,
    /// No block of sound is asked for just now (a host that suspended the plugin): a playback that waits moves nothing.
    pub asleep: bool,
    /// Whether the song and RHY's chain played at the last look (`frame_due`).
    pub(crate) play_seen: std::cell::Cell<(bool, bool)>,
    /// Songs loaded so far (`load_song`): a host-synced shell restarts from the host's position after one.
    pub loads: u64,
    /// Makes the sound of a channel for a capture (the SAMPLE page): the shells that can (built-in sounds, Audio Units)
    /// set it; None: no SAMPLE page.
    pub capture: Option<crate::capture::MakeRender>,
    /// What the rigs share with the MIDI-in and audio threads (`crate::rig`); empty: this shell has no such pages.
    pub rigs: Vec<std::sync::Arc<crate::rig::RigIn>>,
}
impl Default for Shell {
    fn default() -> Self {
        Shell { bpm_editable: true, sound_on: false, sound_params: crate::sound::no_params, sound_arts: crate::sound::no_arts, shapes: crate::sound::PLAIN, meters: crate::sound::new_meters(),
            au_instruments: vec![], au_effects: vec![], au_info: Default::default(), au_values: Default::default(), au_texts: Default::default(), au_files: Default::default(), multis: vec![],
            au_window: None, au_open: None, quit_asked: false, redraw: Default::default(), asleep: false, play_seen: Default::default(), loads: 0, capture: None, rigs: vec![] }
    }
}

pub struct App {
    pub song: Song,
    pub player: Player,
    pub cur_v: usize,
    /// The cursor's time in its column (the row is the one holding it, `cur_s()`): edits that add, remove or move rows
    /// leave it at its time, never off the rows.
    pub cur_t: Tk,
    /// On a note row: the cursor is on the note (None) or on its fx slot i (→ from the note).
    pub cur_fx: Option<usize>,
    /// The fx kinds map (`FX_MAP`) open over the cursor's fx, at this (row, column): edit tapped on an fx opens it.
    pub fx_map: Option<(usize, usize)>,
    /// The marks map on the SEQ list (B tapped on a slot), its cursor (row, cell): `marks.rs`.
    pub marks_map: Option<(usize, usize)>,
    /// The slots the marks map was opened on (it closes when the selection moves) and, while its velocity key is down,
    /// whether that key has done something (velocity + edit = clear) or closes it when let go.
    marks_at: (usize, usize),
    marks_x: Option<bool>,
    /// the fx slot the cursor stays in while ↑↓ move it, over empty rows and notes with fewer fx
    pub fx_col: Option<usize>,
    /// Where a Shift+arrows selection started: (column, row time). It spans columns and time.
    pub pat_anchor: Option<(usize, Tk)>,
    /// What the cursor does after ENTER (A).
    pub advance: Advance,
    /// What ENTER plays (K).
    pub listen: Audition,
    /// New ticks a beat (the PLAY line's last field): false = snap, each note on the nearest tick, no nudge; true =
    /// exact, each note keeps its time, nudged off its tick where it needs to be. Kept in the session.
    pub tick_exact: bool,
    /// The SETUP page (Alt+8): filled by the standalone app (devices, ports), None in the plugin and tests.
    pub setup: Option<crate::setup::Setup>,
    pub setup_row: usize,
    /// When the view last changed under the cursor (V, G, back into the pattern): the cursor's halo
    /// shines from then until it fades or the next key.
    pub halo_at: Option<f64>,
    /// What the last mute / solo key did, for the status line: (the key's time, the text); shown until the next key.
    pub ms_msg: Option<(f64, String)>,
    /// The score and the staves' plan last worked out, with the song (its patterns shared, not copied) and as heard /
    /// as written they are of (`score_now`, `score_plan`).
    score_seen: std::cell::RefCell<Option<Seen<crate::score::Score>>>,
    plan_seen: std::cell::RefCell<Option<Seen<crate::score::Plan>>>,
    /// Notes the last key merged onto others (several on one row): (the key's time, how many), for `ms_msg`.
    merged: (f64, usize),
    /// When the last key went down (messages such as mute / solo show until the next key).
    pub last_key_at: f64,
    /// The view on screen (`Song::views`, Shift+V), and the column the cursor was last on in each.
    pub view: usize,
    view_pos: Vec<usize>,
    /// A game controller (`pad.rs`): what it holds, the command menu.
    pub pad: crate::pad::Pad,
    /// The page `/` left for the rarely used ones (help, files, setup), where ESC or a page-map step goes back.
    pub util_back: Option<Area>,
    pub focus: Focus,
    pub seq_cur: usize,
    pub seq_anchor: Option<usize>,
    pub seq_field: Option<Field>,
    pub last_slot: usize,
    /// which keyboard letter does which letter's job, and the file it is kept in (set by the shells)
    pub keys: crate::keys::KeyMap,
    pub keys_file: Option<PathBuf>,
    pub follow: bool,
    /// Play mode (pad X + Y, keyboard H; the PLAY line's EDIT / PLAY): on the pattern, edit plays the cursor's column and
    /// velocity every column, each going on to the next note, instead of editing.
    pub perform: bool,
    /// STOP on the PLAY line: the notes play mode plays stop by themselves `RING[ring]` after their key is let go (0: they don't).
    pub ring: usize,
    /// SIGNS on the PLAY line: degrees, octaves and velocities as symbols (`signs`) instead of numbers and squares.
    pub signs: bool,
    /// NOTES on the PLAY line: each note's name as heard (D5, Cb3) where its fx labels go, on tuned columns.
    pub names: bool,
    /// SCORE on the PLAY line (2026-12-14): the song as a pianist's score over the lower half of the pattern screen (`view::score`).
    pub score: bool,
    /// The first launch's tour, while it is on (`tour.rs`).
    pub tour: Option<tour::Tour>,
    /// (2026-12-14) the score as written: the notes before the global transpose (false: as heard, the transpose counted).
    /// The PLAY line's box right of SCORE, F+T, pad Y + R3, the command menu's PLAY.
    pub score_written: bool,
    /// Play mode's keys down (edit / velocity / again), each with the notes it struck (latch ids): their ups are play mode's too.
    pub(crate) perf: Vec<(Act, Vec<u32>)>,
    /// When the last key came up, where the shell says (`key_up_at`).
    pub(crate) up_at: f64,
    /// Play mode's places: `last` = what the last A / B played (B: every column), `trail` = where each A / B played (Y walks back).
    pub(crate) perf_at: PerfAt,
    /// The seam view (G): the screen shows the second half of one pattern and the first half of the next.
    pub seam: bool,
    /// Minimal (F+H, pad RB + R3, the command menu's PLAY): the pattern screen shows only the sequence and the pattern, each column
    /// by its colour alone (`view::bare`).
    pub minimal: bool,
    /// The light "paper" theme (P): ink on cream instead of the dark screen.
    pub paper: bool,
    /// The pattern's layout (V): columns, bars, overview.
    pub layout: Layout,
    pub play_mode: PlayMode,
    pub pre_beats: u32,
    pub clip: Option<Clip>,
    /// `-` or `+` was just typed: the next typed note goes in the octave below / above.
    pub pending_oct: Option<i32>,
    /// the pitch a typed degree's octave is picked near, instead of the note above (the pad's degrees over a note)
    pub(crate) type_ref: Option<i32>,
    pub files: Files,
    /// The sessions page (pad L3, F+S) and the list of them read last.
    pub sess: SessPage,
    /// The keys down and the taps armed (`input::Input`).
    pub(crate) input: crate::input::Input,
    /// Where the steps of the last run are (`Step::Kept`).
    kept: Option<ReadStep>,
    undo: Vec<Step>,
    redo: Vec<Step>,
    /// The hold key whose edits are merged into one undo step (X+→→→ undoes in one go).
    edit_group: Option<Act>,
    /// The patterns (and which columns are CC) as the last edit pass left them: a pattern still the same copy needs
    /// no pass (`settle_groups`).
    settled: (Vec<Pattern>, Vec<bool>),
    /// The sequence the player's slots refer to: when the song's differs (slots put in or taken out by any edit, undo, redo), the
    /// edit pass moves the player's slots after it (`follow_seq`).
    slots_seen: Vec<usize>,
    /// Ids for undo steps (unique, also across restarts).
    next_id: std::cell::Cell<u64>,
    /// The tracks, SOUNDS, MIXER and help pages' cursors and state.
    pub trk: TrkPage,
    pub snd: SndPage,
    pub mix: MixPage,
    pub cap: CapPage,
    pub help: HelpPage,
    /// What the shell (standalone app, plugin) fills in and takes out.
    pub shell: Shell,
    /// What the EWI and the SL88 play (kept by the app, not in the song), and their pages.
    pub rigs: [crate::rig::Rig; RIGS],
    pub rig_page: RigPage,
    /// the song the engine plays the EWI's own sound from, and what it was made of
    own_song: Song,
    own_was: Option<crate::rig::Own>,
    /// The RHY page (`rhythm`): an app of its own for its programs and their chain; `inner` in that one, None in the app itself.
    /// `rhythm_live`: it has the keys and the pad now; `nested`: a key is being handled (`side`).
    pub rhythm: Option<Box<App>>,
    pub inner: Option<Inner>,
    rhythm_live: bool,
    nested: bool,
}

/// One step on a map (the page map, the layout map): the index in `cells` of where (dx, dy) goes from `at`.
/// Sideways: the nearest cell that way in the same row, else in the nearest row. Up / down: the nearest row that way,
/// its cell closest across. Nothing that way: round to the far side (right of the last: the first in the row; down
/// from the bottom row: the top row).
pub fn map_step(cells: &[(i32, i32)], at: (i32, i32), (dx, dy): (i32, i32)) -> Option<usize> {
    let key = |&(x, y): &(i32, i32)| {
        let (along, across) = if dx != 0 { ((x - at.0) * dx, (y - at.1).abs()) } else { ((y - at.1) * dy, (x - at.0).abs()) };
        (along, across, x)
    };
    let others = || cells.iter().enumerate().filter(|(_, c)| **c != at);
    let fwd = others().filter(|(_, c)| key(c).0 > 0)
        .min_by_key(|(_, c)| { let (a, b, x) = key(c); if dx != 0 { (b, a, x) } else { (a, b, x) } });
    fwd.or_else(|| others()                                   // round: the far end that way
        .min_by_key(|(_, c)| { let (a, b, x) = key(c); if dx != 0 { (b, a, x) } else { (a, b, x) } }))
        .map(|(i, _)| i)
}

/// Arrows on a map of rows of cells (`lens`: how many each row has: the fx kinds map, the marks map), round at the edges;
/// ↑↓ keep the column as near as the row allows.
fn grid_step(lens: &[usize], (r, c): (usize, usize), (dx, dy): (i32, i32)) -> (usize, usize) {
    let r2 = if dy != 0 { (r as i32 + dy).rem_euclid(lens.len() as i32) as usize } else { r.min(lens.len() - 1) };
    let n = lens[r2] as i32;
    (r2, if dx != 0 { (c as i32 + dx).rem_euclid(n) as usize } else { c.min(n as usize - 1) })
}

fn dir(k: Act) -> Option<(i32, i32)> {
    match k { Act::Up => Some((0, -1)), Act::Down => Some((0, 1)), Act::Left => Some((-1, 0)), Act::Right => Some((1, 0)), _ => None }
}

impl App {
    pub fn new(song: Song) -> App {
        let mut a = App::bare(song);
        a.rhythm = Some(Box::new(App::rhythm_app()));
        a.rhythm_sync();
        a
    }
    /// An app without the RHY page (that page's own is one).
    fn bare(song: Song) -> App {
        let files = Files::new(&song);
        let mut a = App {
            song, player: Player::new(),
            cur_v: 0, cur_t: 0, cur_fx: None, fx_map: None, marks_map: None, marks_at: (0, 0), marks_x: None, fx_col: None, pat_anchor: None, view: 0, view_pos: vec![], pad: Default::default(), util_back: None, trk: TrkPage::default(), snd: SndPage::default(), mix: MixPage::default(), cap: CapPage::default(), help: HelpPage::default(), shell: Shell::default(), rigs: Default::default(), rig_page: Default::default(), own_song: own::small_song(), own_was: None, setup: None, setup_row: 0, focus: Focus::Pattern,
            seq_cur: 0, seq_anchor: None, seq_field: None, last_slot: 0,
            keys: Default::default(), keys_file: None, follow: true, perform: false, ring: 0, signs: false, names: false, score: false, tour: None, score_written: false, perf: vec![], up_at: f64::NEG_INFINITY, perf_at: PerfAt::default(), seam: false, paper: false, minimal: false, layout: Layout::Columns, advance: Advance::Stay, listen: Audition::Chord, tick_exact: false, halo_at: None, ms_msg: None, merged: (f64::NEG_INFINITY, 0), last_key_at: f64::NEG_INFINITY, play_mode: PlayMode::BarStart, pre_beats: 1,
            clip: None, pending_oct: None, type_ref: None, input: Default::default(), files, sess: Default::default(),
            kept: None, undo: vec![], redo: vec![], edit_group: None, settled: Default::default(), slots_seen: vec![], next_id: std::cell::Cell::new(1), score_seen: Default::default(), plan_seen: Default::default(),
            rhythm: None, inner: None, rhythm_live: false, nested: false,
        };
        a.mark_settled();
        a.set_row(10);                                         // row 10 (beat 3), or the last of a shorter bar
        a
    }

    /// Has the song changed since it was saved / loaded? In a plugin the tempo is the host's, not a change.
    /// The song as saved and the song now share every pattern not changed since, so this looks only at those.
    pub fn differs_from_saved(&self) -> bool {
        let Some(saved) = &self.files.saved else { return true };
        if self.shell.bpm_editable || self.song.bpm == saved.bpm { return self.song != *saved; }
        Song { bpm: saved.bpm, ..self.song.clone() } != *saved
    }
    /// After a key: whether the song has unsaved changes. When it has none, the saved song takes the song's own
    /// copies of the patterns (equal, perhaps not the same copy after an undo), so the next look is quick again.
    pub(super) fn update_dirty(&mut self) {
        self.files.dirty = self.differs_from_saved();
        let shared = |a: &Song, b: &Song| a.patterns.len() == b.patterns.len() && a.patterns.iter().zip(&b.patterns).all(|(x, y)| x.same(y));
        if !self.files.dirty && !self.files.saved.as_ref().is_some_and(|s| shared(s, &self.song)) {
            let bpm = self.files.saved.as_ref().map_or(self.song.bpm, |s| s.bpm);
            self.files.saved = Some(Song { bpm, ..self.song.clone() });
        }
    }

    /// Replace the song (loading a saved one): playback stops, the cursor goes home, undo is cleared.
    pub fn load_song(&mut self, song: Song, now: f64) {
        self.shell.loads += 1;
        self.player.stop(now);
        self.player.reset_controllers(now);                      // what CCs drove goes back to the new song's settings
        self.player.lock_start = None; self.player.lock_end = None;   // a new song: no locks
        self.locks_settled();
        self.song = song;
        self.seq_cur = 0; self.last_slot = 0; self.cur_v = 0; self.cur_t = 0; self.view = 0; self.view_pos.clear(); self.trk.cur = 0; self.trk.view = None;
        self.pat_anchor = None; self.seq_anchor = None; self.seq_field = None; self.focus = Focus::Pattern;
        self.undo.clear(); self.redo.clear(); self.edit_group = None;
        self.cur_fx = None; self.fx_map = None; self.fx_col = None;   // no fx slot, kinds map or layout carried from the old song
        self.perf.clear(); self.perf_at = PerfAt::default();     // play mode's places were the old song's
        self.files.mark_saved(&self.song); self.files.confirm = None;
        self.mark_settled();
        self.scroll_cols();
        if !self.nested { self.rhythm_side(); }
    }

    /// The song a host hands back (a project opened, its undo, a preset), at the host's tempo. It is no longer the file that was open
    /// here, unless it is that file's very song: SAVE, and the session that file is in, would put this song in that one's place.
    pub fn load_host_song(&mut self, song: Song, now: f64) {
        let bpm = self.song.bpm;
        let same = self.files.saved.as_ref().is_some_and(|s| *s == Song { bpm: s.bpm, ..song.clone() });
        self.load_song(song, now);
        self.song.bpm = bpm;
        if !same { self.files.file = None; }
    }

    /// Call once per frame (and from the MIDI thread is fine too): keeps the view following playback.
    pub fn update(&mut self, now: f64) { self.update_seen(now, now) }
    /// The same from an audio block: `now` is when it is heard, `seen` the time on the screen's clock. The page turns with the
    /// playhead (it turned the output's latency early: 180 ms on Bluetooth, no playhead on it meanwhile).
    pub(crate) fn update_seen(&mut self, now: f64, seen: f64) {
        self.player.built_in_sounds = self.shell.sound_on;
        self.nested = false;                                     // (a key that panicked left it set)
        self.player.schedule(&self.song, now);
        self.rhythm_along(now, LOOKAHEAD);
        self.rhythm_follow(seen);
        if let Some(np) = self.player.now_playing(seen) {
            if !np.pre && self.follow && self.seq_cur != np.slot && np.slot < self.song.seq.len() && self.marks_map.is_none() {
                self.seq_cur = np.slot; self.last_slot = np.slot;
                self.edit_group = None;                       // (a key held on: what it does to this bar is a step of its own)
                self.seq_anchor = None; self.pat_anchor = None; self.seq_field = None;
                self.clamp_row();
            }
            // the seam view pages by halves: the cursor goes to the playing half (the seam shows the cursor's)
            if !np.pre && self.follow && self.seam && !self.score && self.layout == Layout::Columns && np.slot == self.seq_cur {
                let (g, end) = (self.song.grid(), self.song.slot_end(self.seq_cur));
                let half = (end / g / 2) * g;
                let (play_2nd, cur_2nd) = (key(np.step as f64) >= half, self.row_time() >= half);
                if play_2nd != cur_2nd {
                    let to = self.row_time() + if play_2nd { half } else { -half };
                    self.set_row(self.voice(self.cur_v).nearest_row(to));
                    self.pat_anchor = None;
                }
            }
            // over the score the page shows half of itself: the cursor goes to the playing half, as far on as it was
            // (when that is in another bar than the one playing: onto the playhead)
            if let (false, true, Some((_, h))) = (np.pre, self.follow, self.half_cut()) {
                if np.slot == self.seq_cur {
                    let (at, len) = (self.page_pos(np.slot, 0), self.song.slot_end(np.slot));
                    let (pp, cp) = (self.page_pos(np.slot, key(np.step as f64)), self.page_pos(self.seq_cur, self.cur_t));
                    if (pp >= h) != (cp >= h) {
                        let mut to = if pp >= h { cp + h } else { cp - h };
                        if to < at || to >= at + len { to = pp; }
                        let t = to - at;
                        self.set_row(self.voice(self.cur_v).nearest_row(t));
                        self.pat_anchor = None;
                    }
                }
            }
            // (no key pass after these: an fx slot the row it came to doesn't have is left)
            if self.cur_fx.is_some_and(|i| i >= self.fx_slots()) { self.cur_fx = None; }
        }
    }
}

/// The two songs are the same apart from mute / solo.
/// Every field is named (no `..`): one added to `Song` fails to build until it is compared here too.
pub(crate) fn same_but_mute(a: &Song, b: &Song) -> bool {
    let Song { tracks, patterns, seq, loop_range, bpm, beats_per_bar, ticks, sound_set, sound_locks, multis, plugins, views, sections, transpose, bars_shown, score_set, marks } = a;
    let plain = |t: &Track| Track { mute: false, solo: false, ..t.clone() };
    *seq == b.seq && *loop_range == b.loop_range && *bpm == b.bpm && *beats_per_bar == b.beats_per_bar && *ticks == b.ticks && *transpose == b.transpose && *bars_shown == b.bars_shown && *score_set == b.score_set && *marks == b.marks
        && tracks.len() == b.tracks.len() && tracks.iter().zip(&b.tracks).all(|(x, y)| plain(x) == plain(y))
        && *patterns == b.patterns && *sound_set == b.sound_set && *sound_locks == b.sound_locks && *multis == b.multis && *views == b.views && *plugins == b.plugins && *sections == b.sections
}

/// C+arrows: the length `d` % of a whole note longer / shorter. It grows up to `cap` (the next note, or a whole note);
/// a fresh press there (not the key repeating) goes on past it, up to `MAX_LEN` (`over` does too).
fn grow_c(len: Tk, d: i32, cap: Tk, over: bool, fresh: bool) -> Tk {
    let past = over || (fresh && d > 0 && len >= cap);
    grow(len, d, if past { MAX_LEN } else { cap })
}
/// A note length changed by `d`: growing stops at `cap` (unless it is already longer), shrinking is free.
fn grow(len: Tk, d: i32, cap: Tk) -> Tk {
    let to = len_of_pct(pct_of_len(len) + d as f64);
    if d > 0 { to.min(cap.max(len)).min(MAX_LEN) } else { to.max(0) }
}




/// The help's pages (TAB, and VIEW on a controller, go round them).
pub const HELP_PAGES: [&str; 4] = ["KEYBOARD", "CONTROLLER", "COMBOS", "PIANO"];
/// The help's piano page (F on SOUNDS over Pianoteq).
pub const PIANO_PAGE: usize = 3;
/// A built-in sound's own page (its articulations): F on its SOUNDS page, outside the round of `HELP_PAGES`.
pub const SOUND_PAGE: usize = HELP_PAGES.len();

/// A letter key's name.
fn key_name(k: Key) -> char { crate::keys::char_of(k).unwrap_or('?') }



/// Column numbers for the status line: "col 3", "cols 3 4 5" (1-based).
fn list_cols(cols: &[usize]) -> String {
    let run = cols.len() > 2 && cols.windows(2).all(|w| w[1] == w[0] + 1);
    if run { return format!("cols {}–{}", cols[0] + 1, cols[cols.len() - 1] + 1); }
    let n: Vec<String> = cols.iter().map(|i| (i + 1).to_string()).collect();
    format!("{} {}", if cols.len() == 1 { "col" } else { "cols" }, n.join(" "))
}
