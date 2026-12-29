//! A game controller (an Xbox pad over Bluetooth), M8 style: hold a button, and the D-pad does something else.
//! Each button stands for a key of the keyboard (its job, after any remap), so tap-or-hold, holds + arrows and
//! the help all work as they do on the keyboard:
//!
//! D-pad = the cursor (J K L ;), left stick = the song (U I O P; Y held: ←→ the start / end lock, F+I / F+O),
//! L3 the sessions (RB held: undo, View held: redo), R3 the score on / off (View: the last action again), R3 held + L3 quit · A = D (edit; tapped: add / do it) · B = X (velocity; B+A
//! delete) · X = S (select) · Y = F (the extra layer) · LB held + D-pad = N M , . (the page map, as SHIFT on
//! the M8), LB held + another button = A (the whole chord), LB tapped = link · RB = V (move the column; tapped:
//! the next layout) · LT = C (length; tapped: G, hear) · RT = B (nudge) · Menu = Space (play / stop) ·
//! View tapped = / (help), View held + D-pad = U I O P (the song), right stick flicked ← mute (F+M) → solo
//! (F+N) ↓ mute the other views (F+.) ↑ all on (F+,), View + Menu = the command menu: a popup with submenus for what has no button (degrees, divide,
//! lead-in, undo / redo / copy / paste / save, mute / solo, locks, pages, …): ↑↓ pick, → or A open / do it,
//! ← or B back, Menu or View close.
//!
//! The shell turns its controller's button changes into `App::pad_down` / `pad_up` and calls `App::pad_tick`
//! from its frame timer (the D-pad repeats like a held key).

use crate::app::{Act, App, Focus, Key, Mods};

/// The buttons, as an Xbox pad names them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Button { Up, Down, Left, Right, A, B, X, Y, LB, RB, LT, RT, Menu, View,
    /// the right stick pushed one way (a flick: mute / solo)
    RUp, RDown, RLeft, RRight,
    /// the left stick: the song (pattern ←→, view ↑↓); with Y held ←→ the start / end lock
    LUp, LDown, LLeft, LRight,
    /// the sticks pressed in: L3 the sessions (RB + L3 undo, View + L3 redo), R3 the score on / off (View + R3 the last action again)
    L3, R3,
    /// Share: the edit step (tapped on / off; held + left stick: its rows, off, on); A held: degree 0
    Share }

impl Button {
    pub const ALL: [Button; 25] = [Button::Up, Button::Down, Button::Left, Button::Right, Button::A, Button::B, Button::X,
        Button::Y, Button::LB, Button::RB, Button::LT, Button::RT, Button::Menu, Button::View,
        Button::RUp, Button::RDown, Button::RLeft, Button::RRight,
        Button::LUp, Button::LDown, Button::LLeft, Button::LRight, Button::L3, Button::R3, Button::Share];
    /// The right stick's flicks: the keys they press (F+M mute, F+N solo, F+. mute the other views, F+, all on).
    fn flick(self) -> Option<&'static [Key]> {
        Some(match self {
            Button::RLeft => &[Key::F, Key::M], Button::RRight => &[Key::F, Key::N],
            Button::RDown => &[Key::F, Key::Period], Button::RUp => &[Key::F, Key::Comma],
            _ => return None,
        })
    }
    fn right_stick(self) -> Option<Key> {
        Some(match self { Button::RUp => Key::Up, Button::RDown => Key::Down, Button::RLeft => Key::Left, Button::RRight => Key::Right, _ => return None })
    }
    fn stick(self) -> Option<Key> {
        Some(match self { Button::LUp => Key::Up, Button::LDown => Key::Down, Button::LLeft => Key::Left, Button::LRight => Key::Right, _ => return None })
    }
    fn dir(self) -> Option<Key> {
        Some(match self { Button::Up => Key::Up, Button::Down => Key::Down, Button::Left => Key::Left, Button::Right => Key::Right, _ => return None })
    }
}

/// A held D-pad starts repeating after this long, then every `REPEAT_EVERY` (as a held key does).
pub const REPEAT_AFTER: f64 = 0.35;
pub const REPEAT_EVERY: f64 = 0.055;

/// What a command menu entry does: keys of the keyboard (by their job), pressed in order and let go in reverse.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    /// these keys down in order, then up in reverse (a hold and a tap: [F, N] = F+N)
    Keys(&'static [Key]),
    /// Cmd+key (undo Z, copy C, paste V, save S)
    Cmd(Key),
    Redo,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Item {
    Sub(&'static str, &'static [Item]),
    /// name, what it does, a short description; `stay` keeps the menu open (an octave sign before a degree)
    Do { name: &'static str, cmd: Cmd, about: &'static str, stay: bool },
}

impl Item {
    pub fn name(&self) -> &'static str { match self { Item::Sub(n, _) => n, Item::Do { name, .. } => name } }
    pub fn about(&self) -> &'static str { match self { Item::Sub(..) => "", Item::Do { about, .. } => about } }
}

const fn d(name: &'static str, keys: &'static [Key], about: &'static str) -> Item { Item::Do { name, cmd: Cmd::Keys(keys), about, stay: false } }

use Key::*;
const NOTE: &[Item] = &[
    d("1", &[Digit(1)], "degree 1"), d("2", &[Digit(2)], "degree 2"), d("3", &[Digit(3)], "degree 3"),
    d("4", &[Digit(4)], "degree 4"), d("5", &[Digit(5)], "degree 5"), d("6", &[Digit(6)], "degree 6"),
    d("7", &[Digit(7)], "degree 7"),
    d("2b", &[Q], "flat 2"), d("3b", &[W], "flat 3"), d("5b", &[E], "flat 5"), d("6b", &[R], "flat 6"), d("7b", &[T], "flat 7"),
    d("0", &[Digit(0)], "blank: the chord's empty place"),
    Item::Do { name: "-", cmd: Cmd::Keys(&[Minus]), about: "the next degree an octave lower", stay: true },
    Item::Do { name: "+", cmd: Cmd::Keys(&[Plus]), about: "the next degree an octave higher", stay: true },
];
const DIVIDE: &[Item] = &[
    d("2", &[Z, Digit(2)], "the row into 2"), d("3", &[Z, Digit(3)], "into 3"), d("4", &[Z, Digit(4)], "into 4"),
    d("5", &[Z, Digit(5)], "into 5"), d("6", &[Z, Digit(6)], "into 6"), d("7", &[Z, Digit(7)], "into 7"),
    d("8", &[Z, Digit(8)], "into 8"), d("9", &[Z, Digit(9)], "into 9"),
    d("1", &[Z, Digit(1)], "merge into one"), d("0", &[Z, Digit(0)], "back to 16ths"),
];
const LEAD_IN: &[Item] = &[
    d("2", &[A, Z, Digit(2)], "2 rows before the row"), d("3", &[A, Z, Digit(3)], "3 before it"), d("4", &[A, Z, Digit(4)], "4 before it"),
    d("5", &[A, Z, Digit(5)], "5 before it"), d("6", &[A, Z, Digit(6)], "6 before it"), d("7", &[A, Z, Digit(7)], "7 before it"),
    d("8", &[A, Z, Digit(8)], "8 before it"), d("9", &[A, Z, Digit(9)], "9 before it"),
];
const EDIT: &[Item] = &[
    Item::Do { name: "undo", cmd: Cmd::Cmd(Z), about: "Cmd+Z", stay: false },
    Item::Do { name: "redo", cmd: Cmd::Redo, about: "Cmd+Y", stay: false },
    Item::Do { name: "copy", cmd: Cmd::Cmd(C), about: "Cmd+C", stay: false },
    Item::Do { name: "paste", cmd: Cmd::Cmd(V), about: "Cmd+V", stay: false },
    d("delete", &[Backspace], "BKSP"),
    d("hear", &[G], "G: the note and its chord, held until play"),
    Item::Do { name: "save", cmd: Cmd::Cmd(S), about: "Cmd+S", stay: false },
];
const MIX: &[Item] = &[
    d("solo", &[F, N], "F+N: the column, its view, off"),
    d("mute", &[F, M], "F+M: the column or the selection"),
    d("mute others", &[F, Period], "F+.: every column off screen"),
    d("all on", &[F, Comma], "F+,: no mute, no solo"),
];
const PLAY: &[Item] = &[
    d("start lock", &[F, I], "F+I: play starts here"),
    d("end lock", &[F, O], "F+O: play loops back here"),
    d("next area", &[Tab], "TAB"),
    d("back", &[Escape], "ESC"),
    d("hold", &[Key::Y], "Y: held chords ring on over the loop"),
    d("cue", &[F, Key::Y], "F+Y: each bar goes round until G or your MIDI cue"),
    d("rhythm", &[F, U], "F+U: the RHY page's chain of hits plays with the song"),
    d("paper", &[F, P], "F+P: ink on cream"),
    d("minimal", &[F, H], "F+H: only the sequence and the pattern"),
];
const SCORE: &[Item] = &[
    Item::Do { name: "staves", cmd: Cmd::Keys(&[F, W]), about: "F+W: auto, grand, treble, bass, two of either", stay: true },
    Item::Do { name: "octave +", cmd: Cmd::Keys(&[F, R]), about: "F+R: the cursor's staff written higher", stay: true },
    Item::Do { name: "octave -", cmd: Cmd::Keys(&[F, E]), about: "F+E: the cursor's staff written lower", stay: true },
    d("automatic", &[F, Q], "F+Q: staves, clefs, octaves automatic"),
    d("transpose", &[F, T], "F+T: the score as heard or as written"),
];
const PAGES: &[Item] = &[
    d("sessions", &[F, S], "F+S, L3: your songs and your place in each"),
    d("pattern", &[F, Digit(1)], "F+1"), d("sequence", &[F, Digit(2)], "F+2"), d("play", &[F, Digit(3)], "F+3"),
    d("tracks", &[F, Digit(4)], "F+4"), d("files", &[F, Digit(5)], "F+5"), d("sounds", &[F, Digit(6)], "F+6"),
    d("mixer", &[F, Digit(7)], "F+7"), d("setup", &[F, Digit(8)], "F+8"), d("help", &[Slash], "/"),
];
const fn b(name: &'static str, about: &'static str) -> Item { Item::Do { name, cmd: Cmd::Keys(&[]), about, stay: true } }
/// What each button does (doing one does nothing: it is the controller's help).
const BUTTONS: &[Item] = &[
    b("D-pad", "cursor · held: repeats"),
    b("A", "edit: ←→ small ↑↓ big · tapped: add / do it"),
    b("A+RT", "pitch: RT tapped flat / natural · RT held + ←→ semitones"),
    b("A+stick", "degree ↓1 ←2 →3 ↑4 · A+LB 5 · A+RB 6 · A+MENU (VIEW) 7 · A+SHARE 0"),
    b("A+LT", "hear the note, the cursor stays"),
    b("B", "velocity · B+A: delete"),
    b("X", "select"),
    b("Y", "extra layer: Y+←→ the fx · Y+↑↓ next / previous note (column) · tap: kinds"),
    b("LB", "+D-pad: the page map · +A B LT RT: the whole chord · tapped: link"),
    b("RB", "move the column · tapped: next layout"),
    b("LT", "length · tapped: hear (ENTER) · SOUNDS: held"),
    b("RT", "nudge"),
    b("MENU", "play / stop"),
    b("VIEW", "+D-pad: the song ←→ pattern ↑↓ view"),
    b("VIEW+MENU", "this menu · VIEW tapped: help"),
    b("left stick", "the song: ←→ pattern ↑↓ view · Y+←→ start / end lock"),
    b("L3", "the sessions · RB+L3 undo · VIEW+L3 redo · Y+L3 hold · LB+L3 cue · R3 held + L3: quit"),
    b("R3", "the score on / off · Y+R3 as heard / as written · RB+R3 minimal · VIEW+R3 the last menu, cross or combo again"),
    b("A then B", "cut (hold A, tap B)"),
    b("A then X", "duplicate right after itself"),
    b("RB+B", "DIVIDE cross (LB too: lead-in)"),
    b("RB+X", "copy the selection"),
    b("RB+A", "paste at the cursor"),
    b("RB+Y", "select: row → bar → all columns → none"),
    b("LT + RT", "PLAY cross: from, follow, then, enter"),
    b("SHARE", "edit step on / off · held + right stick: ↑↓ rows, ← off, → on"),
    b("SEQ: RB+B", "SEQUENCE cross: ↑↓ copy above / below, ←→ new patterns above / below"),
    b("SEQ: A then X", "copy the slot(s) under it"),
    b("SEQ: Y", "tap: fold / open the section · +D-pad: → section here, ← join above, ↑↓ go"),
    b("right stick", "← mute · → solo: column, view, off · ↓ mute other views · ↑ all on"),
];
/// The command menu (View + Menu).
pub const MENU: &[Item] = &[
    Item::Sub("NOTE", NOTE), Item::Sub("DIVIDE", DIVIDE), Item::Sub("LEAD-IN", LEAD_IN), Item::Sub("EDIT", EDIT),
    Item::Sub("MIX", MIX), Item::Sub("PLAY", PLAY), Item::Sub("SCORE", SCORE), Item::Sub("PAGES", PAGES), Item::Sub("BUTTONS", BUTTONS),
];

/// What was held as a stick was pressed in.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum StickWith { #[default] Nothing, View, Y, Lb, Rb }

/// The controller's state in the app.
#[derive(Clone, Debug, Default)]
pub struct Pad {
    /// buttons down: the key each one pressed (None: one the pad keeps to itself: View, LB on its own) and
    /// whether another button went down meanwhile (then it is no tap)
    down: Vec<(Button, Option<Key>, bool)>,
    /// View is down
    view: bool,
    /// what was down when a stick was pressed in (it says what its release does, whichever is let go first)
    stick_with: StickWith,
    /// the D-pad direction held and when it next repeats
    rep: Option<(Button, f64)>,
    /// the command menu: the chosen entry at each open level (empty: closed)
    pub menu: Vec<usize>,
    /// a controller was used
    pub seen: bool,
    /// (2026-11-27) the controller was the last used (a key on the keyboard: false): hints name its buttons (`App::hint`)
    pub active: bool,
    /// a cross popup is open
    pub cross: Option<Cross>,
    /// the last menu entry, cross pick or combo (View + R3 does it again)
    pub last: Option<PadAct>,
    /// edit step: after A (edit) is let go on a note it made or changed, the cursor goes this many rows down (tuplet
    /// rows count one each), while `step_on`; 0 = not set yet, read it by `step()`
    pub(crate) step: u8,
    pub step_on: bool,
    /// Share is held: what its release does to the edit step
    pub share: Option<StepHold>,
    /// the song when A went down (its release steps on only if A changed it)
    a_song: Option<Box<crate::model::Song>>,
    /// a degree was typed since A went down (A's own edit on the way down was taken back for the first)
    a_typed: bool,
}

/// The most rows an edit step goes.
pub const STEP_MAX: u8 = 16;

/// What letting go of Share does to the edit step: flip it, or (the left stick moved meanwhile) turn it on / off.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StepHold { Flip, On, Off, Keep }

impl Pad {
    /// What edit changed is no longer looked at when it is let go (another app has the pad now).
    pub(crate) fn forget_song(&mut self) { self.a_song = None; self.a_typed = false; }
    /// The edit step's rows (1 if never set).
    pub fn step(&self) -> u8 { self.step.clamp(1, STEP_MAX) }
    /// Whether the edit step will be on once Share is let go (while held: the colour shown), else whether it is.
    pub fn step_will_be_on(&self) -> bool {
        match self.share { Some(StepHold::Flip) => !self.step_on, Some(StepHold::On) => true, Some(StepHold::Off) => false, Some(StepHold::Keep) | None => self.step_on }
    }
}

/// The cross popups: four arms of choices round a centre, the D-pad picks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CrossKind { Divide, Play, Seq }

/// An open cross: which arm (0 ↑, 1 →, 2 ↓, 3 ←) and which of its choices; `held` = the button whose release
/// does it (None: A does it, the cross stays open until then).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Cross { pub kind: CrossKind, pub arm: Option<usize>, pub idx: usize, pub held: Option<Button> }

/// What View + R3 repeats.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum PadAct { Menu(Cmd), Cross(CrossKind, usize, usize, bool), Cut, Copy, Paste, Duplicate }

/// The face buttons whose order makes a combo (the first one held, the second tapped).
fn face(b: Button) -> bool { matches!(b, Button::A | Button::B | Button::X | Button::Y) }

/// A cross's centre title and its four arms (↑ → ↓ ←): each a name and its choices, the first nearest the centre.
pub fn cross_arms(app: &App, kind: CrossKind) -> (String, [(&'static str, Vec<String>); 4]) {
    let strs = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    match kind {
        CrossKind::Divide => {
            let lead = app.pad.down.iter().any(|d| d.0 == Button::LB);
            (if lead { "LEAD-IN" } else { "DIVIDE" }.into(), [("", strs(&["2", "3", "4"])), ("", strs(&["5", "6", "7"])), ("", strs(&["8", "9"])), ("", strs(&["merge", "16ths"]))])
        }
        CrossKind::Seq => ("SEQUENCE".into(), [
            ("copy above", strs(&["×1", "×2", "×3", "×4"])),
            ("new below", strs(&["1", "2", "3", "4"])),
            ("copy below", strs(&["×1", "×2", "×3", "×4"])),
            ("new above", strs(&["1", "2", "3", "4"])),
        ]),
        CrossKind::Play => ("PLAY".into(), [
            ("play from", crate::player::PlayMode::ALL.iter().map(|m| m.label().to_string()).collect()),
            ("follow", strs(&["on", "off"])),
            ("then", crate::app::Advance::ALL.iter().map(|a| a.label().to_string()).collect()),
            ("enter plays", crate::app::Audition::ALL.iter().map(|a| a.label().to_string()).collect()),
        ]),
    }
}

/// Where an arm starts: the PLAY arms on what is set now, the others on their first choice.
fn arm_start(app: &App, kind: CrossKind, arm: usize) -> usize {
    if kind != CrossKind::Play { return 0; }
    match arm {
        0 => crate::player::PlayMode::ALL.iter().position(|m| *m == app.play_mode).unwrap_or(0),
        1 => !app.follow as usize,
        2 => crate::app::Advance::ALL.iter().position(|a| *a == app.advance).unwrap_or(0),
        _ => crate::app::Audition::ALL.iter().position(|a| *a == app.listen).unwrap_or(0),
    }
}

impl Pad {
    pub fn menu_open(&self) -> bool { !self.menu.is_empty() }
    pub fn cross_open(&self) -> bool { self.cross.is_some() }
    pub fn view_held(&self) -> bool { self.view }
    /// LB held on its own: the D-pad steps on the page map.
    pub fn page_held(&self) -> bool { self.down.iter().any(|d| d.0 == Button::LB && d.1.is_none()) && !self.a_edit() }
    /// A held as edit (D): the D-pad stays relative, LB / RB / … type degrees.
    fn a_edit(&self) -> bool { self.down.iter().any(|d| d.0 == Button::A && d.1 == Some(Key::D)) }
    /// Each open level of the menu: its entries and the chosen one.
    pub fn menu_levels(&self) -> Vec<(&'static [Item], usize)> {
        let mut out = vec![];
        let mut items = MENU;
        for &i in &self.menu {
            out.push((items, i));
            match items.get(i) { Some(Item::Sub(_, sub)) => items = sub, _ => break }
        }
        out
    }
}

impl App {
    /// A controller button pressed.
    pub fn pad_down(&mut self, b: Button, now: f64) { self.side(|a| { if a.inner.is_some() { a.last_key_at = now; } a.pad_down_on(b, now) }) }
    fn pad_down_on(&mut self, b: Button, now: f64) {
        if self.pad.down.iter().any(|d| d.0 == b) { return; }
        self.pad.seen = true;
        if !self.pad.active { self.pad.active = true; self.shell.redraw.set(true); }
        if self.help_waiting() {                              // the help waits for a keyboard key: B or View leave it as it was
            if matches!(b, Button::B | Button::View) {
                self.pad.down.push((b, None, true));
                self.act_down(Act::Back, Mods::default(), false, now);
                self.act_up(Act::Back);
            }
            return;
        }
        for d in &mut self.pad.down { d.2 = true; }          // another button: the ones down are no taps
        // Share held, another button (not the right stick, which sets the step): no tap, the step stays as it is
        if self.pad.share == Some(StepHold::Flip) && b.right_stick().is_none() { self.pad.share = Some(StepHold::Keep); }
        if self.pad.menu_open() { self.pad.down.push((b, None, true)); return self.menu_key(b, now); }
        if self.pad.cross.is_some() { self.pad.down.push((b, None, true)); return self.cross_key(b, now); }
        if self.sess.open { return self.sess_pad(b, now); }
        // X + Y (either first): play mode on / off
        if matches!(b, Button::X | Button::Y) && !self.pad.view && !self.help.open {
            let other = if b == Button::X { Button::Y } else { Button::X };
            if self.pad.down.iter().any(|d| d.0 == other) {
                self.consume_taps();
                self.toggle_perform(now);
                self.pad.down.push((b, None, true));
                return;
            }
        }
        // play mode: A plays the cursor's column, B every column, X again what they played, each held while down;
        // Y tapped (back up to the last A / B) goes as the keyboard's F
        if self.perform_here() && !self.pad.view {
            if matches!(b, Button::A | Button::B | Button::X) { self.input.mods_used(); }   // a modifier held with them: no tap job
            match b {
                Button::A | Button::B => {
                    self.pad.down.push((b, None, true));
                    return self.perform_down(if b == Button::A { Act::Edit } else { Act::Velocity }, now);
                }
                Button::X => { self.pad.down.push((b, None, true)); return self.perform_again(Act::Length, now); }
                _ => {}
            }
        }
        // A held (edit) on the pattern: the left stick, LB, RB, Menu and Share type a degree absolutely (the closest
        // octave): stick ↓ 1 ← 2 → 3 ↑ 4, LB 5, RB 6, Menu 7, Share 0 (blank); the D-pad stays relative, RT the
        // accidentals; LT hears the note (chord, tick) without moving the cursor
        let a_held = self.pad.down.iter().any(|d| d.0 == Button::A && d.1 == Some(Key::D));
        if a_held && self.focus == Focus::Pattern && !self.help.open && !self.pad.view {
            if b == Button::LT {
                self.pad.down.push((b, None, true));
                self.consume_taps();
                return self.hear_here(now);
            }
            let deg = match b {
                Button::LDown => Some(1), Button::LLeft => Some(2), Button::LRight => Some(3), Button::LUp => Some(4),
                Button::LB => Some(5), Button::RB => Some(6), Button::Menu | Button::View => Some(7), Button::Share => Some(0),
                _ => None,
            };
            if let Some(n) = deg {
                self.pad.down.push((b, None, true));
                // A goes up for the note (no tap job), the degree is typed, A goes down again
                for d in &mut self.pad.down { if d.0 == Button::A { d.1 = None; d.2 = true; } }
                self.consume_taps();
                // what A did on its way down (a note added, an fx on a + slot) is taken back: the degree is the edit,
                // one undo step, the keyboard's digit
                if !std::mem::replace(&mut self.pad.a_typed, true) {
                    if let Some(s0) = self.pad.a_song.as_deref() {
                        if !crate::app::same_but_mute(s0, &self.song) { self.logical_up(Key::D); self.undo_quietly(); }
                    }
                }
                // over a note: the closest octave to that note (typing 1, 4, 5 over it stays near it), else to the one above
                self.type_ref = self.note_at().filter(|n| !n.is_blank()).map(|n| n.midi);
                self.logical_up(Key::D);
                self.press(&[Key::Digit(n)], now);
                self.type_ref = None;
                if let Some(d) = self.pad.down.iter_mut().find(|d| d.0 == Button::A) { d.1 = Some(Key::D); }
                // held again, without its down's edit (an fx on a + slot)
                self.without_edit(|a| a.logical_down(Key::D, Mods::default(), false, now));
                self.consume_taps();
                return;
            }
        }
        if b == Button::Share {                               // the edit step: on / off when let go
            self.pad.down.push((b, None, true));
            self.pad.share = Some(StepHold::Flip);
            self.last_key_at = now;
            return;
        }
        if let (Some(_), Some(dir)) = (self.pad.share, b.right_stick()) {   // Share held + right stick: ↑↓ the step's rows, ← off, → on
            self.pad.down.push((b, None, true));
            self.last_key_at = now;
            self.pad.share = Some(match dir {
                Key::Up => { self.pad.step = (self.pad.step() + 1).min(STEP_MAX); StepHold::On }
                Key::Down => { self.pad.step = self.pad.step().saturating_sub(1).max(1); StepHold::On }
                Key::Left => StepHold::Off,
                _ => StepHold::On,
            });
            return;
        }
        if self.combo(b, now) { return; }
        if let Some(keys) = b.flick() { self.pad.down.push((b, None, true)); return self.press(keys, now); }
        if matches!(b, Button::L3 | Button::R3) {             // a stick pressed in: its job when let go alone (`pad_up`)
            // R3 held, then L3: quit (the app; the plugin ignores it); L3 held, then R3: nothing
            if self.pad.down.iter().any(|d| matches!(d.0, Button::L3 | Button::R3)) {
                self.pad.down.push((b, None, true));
                if b == Button::L3 { self.shell.quit_asked = true; }
                return;
            }
            let down = |b: Button| self.pad.down.iter().any(|d| d.0 == b);
            self.pad.stick_with = if self.pad.view { StickWith::View }
                else if self.pad.down.iter().any(|d| d.0 == Button::Y && d.1 == Some(Key::F)) { StickWith::Y }
                else if b == Button::L3 && down(Button::LB) { StickWith::Lb }
                else if down(Button::RB) || (b == Button::L3 && down(Button::A)) { StickWith::Rb }
                else { StickWith::Nothing };
            if self.pad.stick_with != StickWith::Nothing { self.consume_taps(); }     // (none of those does its tap job, nor Y its going back)
            self.pad.down.push((b, None, false));
            return;
        }
        if let Some(dir) = b.stick() {                        // the left stick: the song; Y held: the locks
            let y = self.pad.down.iter().any(|d| d.0 == Button::Y && d.1 == Some(Key::F));
            let key = if y { match dir { Key::Left => Some(Key::I), Key::Right => Some(Key::O), _ => None } }
                else { Some([Key::U, Key::I, Key::O, Key::P][dir_index(dir)]) };
            if !y { self.pad.rep = Some((b, now + REPEAT_AFTER)); }
            self.pad.down.push((b, key, false));
            if let Some(k) = key { self.logical_down(k, Mods::default(), false, now); }
            return;
        }
        let lb = self.pad.down.iter().position(|d| d.0 == Button::LB && d.1.is_none()).filter(|_| !self.pad.a_edit());
        let key = match b {
            Button::View => { self.pad.view = true; None }
            Button::Menu if self.pad.view => {                // View + Menu: the command menu
                self.consume_taps();                          // what is held does no tap job on the way out
                self.release_pad_keys();
                self.pad.menu = vec![0];
                self.last_key_at = now;
                None
            }
            Button::LB => None,                               // on its own: the page map; with another button: the chord
            _ => match b.dir() {
                Some(dir) => {
                    self.pad.rep = Some((b, now + REPEAT_AFTER));
                    Some(if self.pad.view { [Key::U, Key::I, Key::O, Key::P][dir_index(dir)] }
                        else if lb.is_some() { [Key::N, Key::M, Key::Comma, Key::Period][dir_index(dir)] }
                        else { dir })
                }
                None => {
                    // LB held, then an edit button: LB is the whole chord (A held), as on the keyboard
                    if let (Some(i), false) = (lb, b == Button::Menu) {
                        self.pad.down[i].1 = Some(Key::A);
                        self.logical_down(Key::A, Mods::default(), false, now);
                        self.phys_used();
                    }
                    Some(match b {
                        Button::A => Key::D, Button::B => Key::X, Button::X => Key::S, Button::Y => Key::F,
                        Button::RB => Key::V, Button::RT => Key::B,
                        // on SOUNDS / MIXER LT is the test note while held (a tap would let it go before it sounds); in the fx
                        // kinds map it hears the kind under the cursor (as length it would close the map)
                        Button::LT if (matches!(self.focus, Focus::Sounds | Focus::Mixer | Focus::Capture | Focus::Rig(_)) || self.fx_map.is_some()) && !self.help.open => Key::G,
                        Button::LT => Key::C,
                        _ => Key::Space,
                    })
                }
            },
        };
        if b == Button::A && key == Some(Key::D) { self.pad.a_song = Some(Box::new(self.song.clone())); self.pad.a_typed = false; }
        self.pad.down.push((b, key, false));
        if let Some(k) = key { self.logical_down(k, Mods::default(), false, now); }
    }

    /// A button while the sessions page is open: the D-pad and the left stick move (the stick ←→ the pages), A does it (held:
    /// the name), B back (with A: delete), RB held moves, LT as A, Menu plays, L3 or View closes it; the rest nothing.
    fn sess_pad(&mut self, b: Button, now: f64) {
        let key = match b {
            Button::A => Some(Key::D), Button::B => Some(Key::X), Button::RB => Some(Key::V), Button::LT => Some(Key::G), Button::Menu => Some(Key::Space),
            _ => match (b.dir(), b.stick()) {
                // LB held: a step on the page map (it closes the page)
                (Some(d), _) if self.pad.down.iter().any(|d| d.0 == Button::LB) => Some([Key::N, Key::M, Key::Comma, Key::Period][dir_index(d)]),
                (Some(d), _) => Some(d),
                (_, Some(d)) => Some([Key::U, Key::I, Key::O, Key::P][dir_index(d)]),
                _ => None,
            },
        };
        self.pad.down.push((b, key, true));
        if matches!(b, Button::L3 | Button::View) {
            if b == Button::L3 && self.pad.down.iter().any(|d| d.0 == Button::R3) { self.shell.quit_asked = true; return; }
            self.last_key_at = now;
            return self.sess_close();
        }
        if b.dir().is_some() || b.stick().is_some() { self.pad.rep = Some((b, now + REPEAT_AFTER)); }
        if let Some(k) = key { self.logical_down(k, Mods::default(), false, now); }
    }

    /// A combo of buttons that did nothing more than its last button alone (so nothing that works today changes),
    /// only the ones a thumb or two fingers reach: A held then B (cut) or X (duplicate); RB held then B (the DIVIDE
    /// cross), X (copy), A (paste), Y (widen the selection); both triggers (the PLAY cross).
    /// Returns whether it was one.
    fn combo(&mut self, b: Button, now: f64) -> bool {
        if self.marks_map.is_some() { return false; }       // the marks map takes the buttons as keys
        // play mode: A, B and X play; held, they start no combo
        if self.perform_here() && self.pad.down.iter().any(|d| matches!(d.0, Button::A | Button::B | Button::X) && d.1.is_none()) { return false; }
        let trigger = |x: Button| matches!(x, Button::LT | Button::RT);
        let a_edit = self.pad.a_edit() && self.focus == Focus::Pattern && !self.help.open;
        if self.inner.is_none() && trigger(b) && !a_edit && self.pad.down.iter().any(|d| trigger(d.0) && d.0 != b) {
            self.open_cross(CrossKind::Play, Some(b), now);
            self.pad.down.push((b, None, true));
            return true;
        }
        let rb = self.pad.down.iter().any(|d| d.0 == Button::RB);
        let first = self.pad.down.iter().map(|d| d.0).find(|x| face(*x));
        // the sequence: RB + B the SEQUENCE cross (copies, new patterns above / below), A then X a copy under it
        if face(b) && self.focus == Focus::Sequence && self.seq_field.is_none() && !self.pad.view && !self.help.open && self.seq_cur < self.song.seq.len() {
            match (rb, first, b) {
                (true, None, Button::B) => self.open_cross(CrossKind::Seq, Some(b), now),
                (_, Some(Button::A), Button::X) => { self.consume_taps(); self.pad_do(PadAct::Cross(CrossKind::Seq, 2, 0, false), now); }
                _ => return false,
            }
            self.pad.down.push((b, None, true));
            return true;
        }
        if !face(b) || self.focus != Focus::Pattern || self.pad.view || self.help.open { return false; }
        match (rb, first, b) {
            (true, None, Button::B) => self.open_cross(CrossKind::Divide, Some(b), now),
            (true, None, Button::X) => { self.consume_taps(); self.pad_do(PadAct::Copy, now); }
            (true, None, Button::A) => { self.consume_taps(); self.pad_do(PadAct::Paste, now); }
            (true, None, Button::Y) => { self.consume_taps(); self.last_key_at = now; self.widen(); }
            (_, Some(Button::A), Button::B) => { self.consume_taps(); self.pad_do(PadAct::Cut, now); }
            (_, Some(Button::A), Button::X) => { self.consume_taps(); self.pad_do(PadAct::Duplicate, now); }
            _ => return false,
        }
        self.pad.down.push((b, None, true));
        true
    }

    fn open_cross(&mut self, kind: CrossKind, held: Option<Button>, now: f64) {
        self.consume_taps();
        self.release_pad_keys();
        self.last_key_at = now;
        self.pad.cross = Some(Cross { kind, arm: None, idx: 0, held });
    }

    /// The keys while a cross is open: the D-pad picks (a direction opens that arm, again: the next choice along it,
    /// back: the one before, past the first: the centre), the held button let go does it (or A), B shuts it.
    fn cross_key(&mut self, b: Button, now: f64) {
        self.last_key_at = now;
        let Some(mut c) = self.pad.cross else { return };
        if let Some(d) = b.dir() {
            let d = match d { Key::Up => 0, Key::Right => 1, Key::Down => 2, _ => 3 };
            let n = cross_arms(self, c.kind).1[d].1.len();
            match c.arm {
                Some(a) if a == d => c.idx = (c.idx + 1).min(n - 1),
                Some(a) if (a + 2) % 4 == d => if c.idx == 0 { c.arm = None } else { c.idx -= 1 },
                _ => { c.arm = Some(d); c.idx = arm_start(self, c.kind, d); }
            }
            self.pad.cross = Some(c);
            if self.pad.rep.is_none() { self.pad.rep = Some((b, now + REPEAT_AFTER)); }
            return;
        }
        match b {
            Button::B | Button::Menu | Button::View => self.pad.cross = None,
            Button::A if c.held.is_none() => self.cross_done(now),
            _ => {}
        }
    }

    /// The cross's choice done (nothing when it is on its centre), the cross shut.
    fn cross_done(&mut self, now: f64) {
        let Some(c) = self.pad.cross.take() else { return };
        let Some(arm) = c.arm else { return };
        let lead = self.pad.down.iter().any(|d| d.0 == Button::LB);
        self.pad_do(PadAct::Cross(c.kind, arm, c.idx, lead), now);
    }

    /// One action (a menu entry, a cross's choice, a combo), remembered for R3.
    fn pad_do(&mut self, a: PadAct, now: f64) {
        let tap = |app: &mut App, k: Act, m: Mods| { app.act_down(k, m, false, now); app.act_up(k); };
        // the pattern's edits only on the pattern (View + R3 repeats them from anywhere)
        let edit = matches!(a, PadAct::Cut | PadAct::Paste | PadAct::Duplicate | PadAct::Cross(CrossKind::Divide, ..));
        if edit && (self.focus != crate::app::Focus::Pattern || self.help.open) { return; }
        if matches!(a, PadAct::Cross(CrossKind::Seq, ..)) && (self.focus != Focus::Sequence || self.help.open) { return; }
        match a {
            PadAct::Menu(cmd) => match cmd {
                Cmd::Keys(keys) => self.press(keys, now),
                Cmd::Cmd(k) => self.act_down(k, Mods { cmd: true, ..Mods::default() }, false, now),
                Cmd::Redo => self.redo(),
            },
            PadAct::Cut => self.cut(now),
            PadAct::Copy => self.copy(),
            PadAct::Paste => self.act_down(Key::V, Mods { cmd: true, ..Mods::default() }, false, now),
            PadAct::Duplicate => self.duplicate(now),
            PadAct::Cross(kind, arm, idx, lead) => match kind {
                CrossKind::Divide => {
                    const N: [[u8; 3]; 4] = [[2, 3, 4], [5, 6, 7], [8, 9, 9], [1, 0, 0]];
                    let m = Mods { shift: lead, ..Mods::default() };
                    self.act_down(Act::Divide, m, false, now);
                    tap(self, Act::Num(N[arm][idx.min(2)]), m);
                    self.act_up(Act::Divide);
                }
                CrossKind::Seq => {
                    // ↑ copy above · → new below · ↓ copy below · ← new above
                    let (copy, above) = [(true, true), (false, false), (true, false), (false, true)][arm.min(3)];
                    self.as_edit(now, |a| a.seq_add(copy, above, idx.min(3) + 1));
                }
                CrossKind::Play => {
                    self.last_key_at = now;
                    match arm {
                        0 => {
                            self.play_mode = crate::player::PlayMode::ALL[idx.min(crate::player::PlayMode::ALL.len() - 1)];
                            if !self.player.playing { self.toggle_play(now); }
                        }
                        1 => self.follow = idx == 0,
                        2 => self.advance = crate::app::Advance::ALL[idx.min(2)],
                        _ => self.listen = crate::app::Audition::ALL[idx.min(2)],
                    }
                }
            },
        }
        if !matches!(a, PadAct::Menu(Cmd::Keys(&[]))) { self.pad.last = Some(a); }
    }

    /// A controller button let go.
    pub fn pad_up(&mut self, b: Button, now: f64) { self.side(|a| { if a.inner.is_some() { a.last_key_at = now; } a.pad_up_on(b, now) }) }
    fn pad_up_on(&mut self, b: Button, now: f64) {
        let Some(i) = self.pad.down.iter().position(|d| d.0 == b) else { return };
        let (_, key, used) = self.pad.down.remove(i);
        if key.is_none() && matches!(b, Button::A | Button::B | Button::X) {
            let k = match b { Button::A => Act::Edit, Button::B => Act::Velocity, _ => Act::Length };
            if self.perform_up(k, now) { return; }
        }
        if matches!(self.pad.rep, Some((r, _)) if r == b) { self.pad.rep = None; }
        if self.pad.cross.is_some_and(|c| c.held == Some(b)) { return self.cross_done(now); }   // hold, aim, let go
        let tap = !used && !self.pad.menu_open();
        if b == Button::View {
            // tapped: help (not when it closed the menu: the menu kept that press)
            // the help on the controller's page, then its next pages, then files, setup and back where it started (as `/`)
            // not while a key swap waits for its ENTER (the keyboard's TAB neither)
            if std::mem::replace(&mut self.pad.view, false) && tap && !(self.help.open && self.help.mode != crate::app::HelpMode::Browse) {
                self.last_key_at = now;
                if self.help.open && self.help.page == crate::app::SOUND_PAGE { self.util_leave(); }   // a sound's own page: back to it
                else if self.help.open && self.help.page + 1 < crate::app::PIANO_PAGE { self.help.page += 1;   // the controller's pages (PIANO: ←→, TAB, F on SOUNDS)
                self.help.msg = None; }
                else if self.help.open || matches!(self.focus, crate::app::Focus::Files | crate::app::Focus::Setup) { self.util_cycle(); }
                else { self.open_help(1); }
            }
        }
        if b == Button::Share {                                                       // the edit step on / off
            self.pad.step_on = self.pad.step_will_be_on();
            self.pad.share = None;
            self.last_key_at = now;
        }
        if let Some(k) = key { self.came_up(now); self.logical_up(k); }
        if b == Button::A && key == Some(Key::D) {
            // the edit step: A let go on a note it made or changed, the cursor goes down that many rows
            let before = self.pad.a_song.take();
            let changed = before.is_some_and(|s| !crate::app::same_but_mute(&s, &self.song));
            if changed && self.pad.step_on && self.focus == Focus::Pattern && !self.help.open && self.note_at().is_some() {
                for _ in 0..self.pad.step() { self.act_down(Act::Down, Mods::default(), false, now); self.act_up(Act::Down); }
            }
        }
        if tap && b == Button::LB && key.is_none() { self.press(&[Key::A], now); }   // LB tapped: link
        if tap && b == Button::LT && key != Some(Key::G) { self.press(&[Key::G], now); }   // LT tapped: hear (ENTER)
        if tap && matches!(b, Button::L3 | Button::R3) {                              // the sessions · undo / redo · the score · the last action again
            let cmd = Mods { cmd: true, ..Mods::default() };
            match (b, self.pad.stick_with) {
                // Y (the extra layer) held: held chords ring on over the loop, or are struck again
                (Button::L3, StickWith::Y) => self.toggle_hold(now),
                // LB held: playback waits for a cue on each bar, or goes on by itself
                (Button::L3, StickWith::Lb) => self.toggle_cue(now),
                // RB held: undo (2026-12-16: it was L3 alone, the sessions now); A held too, as RB types a degree then
                (Button::L3, StickWith::Rb) => self.act_down(Key::Z, cmd, false, now),
                (Button::L3, StickWith::Nothing) => self.toggle_sessions(now),
                (Button::L3, StickWith::View) => { self.last_key_at = now; self.redo() }
                // Y held: the score as heard / as written (no kinds map when Y is let go)
                (_, StickWith::Y) => self.score_written = !self.score_written,
                // RB held: only the sequence and the pattern, or all of the screen
                (_, StickWith::Rb) => self.toggle_minimal(now),
                (_, StickWith::View) => if let Some(a) = self.pad.last { self.pad_do(a, now); },
                _ => if self.inner.is_none() { self.score = !self.score },
            }
            // A held: what this did is no change of A's (its release steps on only for its own)
            if let Some(s) = self.pad.a_song.as_mut() { **s = self.song.clone(); }
        }
    }

    /// The frame timer: a held D-pad repeats. Returns whether it did something (draw).
    pub fn pad_tick(&mut self, now: f64) -> bool {
        if self.files.read_on() && self.focus == crate::app::Focus::Files { self.shell.redraw.set(true); }
        self.side(|a| a.pad_tick_on(now))
    }
    fn pad_tick_on(&mut self, now: f64) -> bool {
        if self.perf_back_held(now) { return true; }
        let Some((b, at)) = self.pad.rep else { return false };
        if now < at { return false; }
        // counted from when it was due, not from the frame that saw it: else each repeat came up to a frame later, and
        // a held arrow went at 15 a second instead of 18 (after a hold-up: on from now, no burst)
        self.pad.rep = Some((b, if now - at < REPEAT_EVERY { at } else { now } + REPEAT_EVERY));
        if self.pad.menu_open() { if matches!(b, Button::Up | Button::Down) { self.menu_key(b, now); } return true; }
        if self.pad.cross.is_some() { if b.dir().is_some() { self.cross_key(b, now); } return true; }
        match self.pad.down.iter().find(|d| d.0 == b) {
            Some((_, Some(k), _)) => { let k = *k; self.logical_down(k, Mods::default(), true, now); true }
            _ => false,
        }
    }

    /// Everything the controller holds let go (the window lost the keyboard).
    pub fn pad_release_all(&mut self) { self.side(|a| a.pad_release_all_on()) }
    fn pad_release_all_on(&mut self) {
        self.consume_taps();
        self.release_pad_keys();
        self.pad.down.clear();
        self.perf_keys_up();                                 // play mode's A / B / X held: let go too
        self.pad.view = false; self.pad.rep = None; self.pad.cross = None; self.pad.share = None; self.pad.a_song = None;
    }

    fn release_pad_keys(&mut self) {
        let keys: Vec<Key> = self.pad.down.iter_mut().filter_map(|d| d.1.take()).collect();
        for k in keys.into_iter().rev() { self.logical_up(k); }
        self.pad.rep = None;
    }

    /// Keys pressed in order and let go in reverse (a menu entry).
    /// A modifier already held (by a button or the keyboard) is left as it is.
    fn press(&mut self, keys: &[Key], now: f64) {
        let held: Vec<bool> = keys.iter().map(|k| self.phys_held(*k)).collect();
        for (k, h) in keys.iter().zip(&held) { if !h { self.logical_down(*k, Mods::default(), false, now); } }
        for (k, h) in keys.iter().zip(&held).rev() { if !h { self.logical_up(*k); } }
    }

    /// The command menu's keys.
    fn menu_key(&mut self, b: Button, now: f64) {
        self.last_key_at = now;
        let levels = self.pad.menu_levels();
        let (items, cur) = *levels.last().unwrap();
        let n = items.len();
        let last = self.pad.menu.len() - 1;
        match b {
            Button::Up => { self.pad.menu[last] = (cur + n - 1) % n; if self.pad.rep.is_none() { self.pad.rep = Some((b, now + REPEAT_AFTER)); } }
            Button::Down => { self.pad.menu[last] = (cur + 1) % n; if self.pad.rep.is_none() { self.pad.rep = Some((b, now + REPEAT_AFTER)); } }
            Button::Left | Button::B => { self.pad.menu.pop(); }
            Button::Menu | Button::View => self.pad.menu.clear(),
            Button::Right | Button::A => match items[cur] {
                Item::Sub(..) => self.pad.menu.push(0),
                Item::Do { cmd, stay, .. } => {
                    if !stay { self.pad.menu.clear(); }
                    self.pad_do(PadAct::Menu(cmd), now);
                }
            },
            _ => {}
        }
    }
}

fn dir_index(d: Key) -> usize { match d { Key::Left => 0, Key::Down => 1, Key::Up => 2, _ => 3 } }
