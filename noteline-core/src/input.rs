//! The keyboard's state between keys, in one place: which action keys and modifier letters are down, the keys that
//! went down while the help waited for a remap, and which taps are armed. Keyboard and controller share it (a pad
//! button is a key by its job, `App::logical_down`); `App` reads and changes it only through what is here.

use crate::Key;


/// Taps waiting for their key to go up untouched: any other key in between disarms them (`Input::consume`).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Armed {
    /// edit went down with nothing else held: tapped, it does its tap job (files: what ENTER does; SOUNDS: a
    /// plugin's window, an ON switch)
    pub edit_alone: bool,
    /// edit went down on an fx that was there: tapped, the kinds map opens
    pub fx_map: bool,
    /// nudge went down while edit was held: tapped, flat / natural
    pub flat: bool,
}

#[derive(Default, Debug)]
pub struct Input {
    /// The action keys down (`App::act_down`: the keys by their old jobs).
    pub held: Vec<Act>,
    /// The modifier letters down (S A F V), each with whether another key came while it was (else it is a tap).
    mods: Vec<(Key, bool)>,
    /// Keys pressed while the help waited for a remap's new key: they go up as they went down (not remapped).
    raw: Vec<Key>,
    pub armed: Armed,
}

impl Input {
    pub fn is_held(&self, k: Act) -> bool { self.held.contains(&k) }
    pub fn press(&mut self, k: Act) { if !self.held.contains(&k) { self.held.push(k); } }
    pub fn release(&mut self, k: Act) { self.held.retain(|h| *h != k); }
    pub fn any_held(&self) -> bool { !self.held.is_empty() }

    /// A modifier letter down; false if it already was (a repeat).
    pub fn mod_down(&mut self, k: Key) -> bool {
        if self.mod_held(k) { return false; }
        self.mods.push((k, false));
        true
    }
    pub fn mod_held(&self, k: Key) -> bool { self.mods.iter().any(|p| p.0 == k) }
    /// Down with no other key since (a tap, if it comes up now).
    pub fn mod_alone(&self, k: Key) -> bool { self.mods.contains(&(k, false)) }
    /// A modifier letter up: Some(tapped) if it was down.
    pub fn mod_up(&mut self, k: Key) -> Option<bool> {
        let i = self.mods.iter().position(|p| p.0 == k)?;
        Some(!self.mods.remove(i).1)
    }
    /// Another key came: the modifier letters down are held, not tapped.
    pub fn mods_used(&mut self) { for p in &mut self.mods { p.1 = true; } }
    /// Nothing down is a tap any more (a controller combo used them, the window lost the keyboard).
    pub fn consume(&mut self) { self.mods_used(); self.armed = Armed::default(); }

    /// A key down while the help waits (kept so it goes up raw).
    pub fn raw_down(&mut self, k: Key) { if !self.raw.contains(&k) { self.raw.push(k); } }
    /// Was `k` down raw? (it is no longer)
    pub fn raw_up(&mut self, k: Key) -> bool {
        match self.raw.iter().position(|h| *h == k) { Some(i) => { self.raw.remove(i); true } None => false }
    }
}

/// What a key does, by its job: the one vocabulary every page's keys are handled in. The keyboard layout
/// (`App::logical_down`: your remapped letters, the rows of arrows, the hold letters) and the controller turn their keys
/// into these; Cmd shortcuts and the help's remap keep the raw keys. `of` / `key` translate the letters these jobs had
/// before the layout (X edit, Z velocity, …), which the tests and the controller's combos still name them by.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Act {
    Up, Down, Left, Right,
    /// add / pitch (held: + arrows), velocity, length, nudge, divide (held: + a number)
    Edit, Velocity, Length, Nudge, Divide,
    /// held: the column's scale (←→) and root (↑↓); tapped on the files page: sort; with the F layer: solo
    Scale,
    /// tapped: the next layout; with select: the next view
    Layout,
    /// flat / natural (while edit is held)
    Accidental,
    /// chain the selected columns (a chord group); on the sequence: the loop
    Link,
    Follow, Help, Advance, Listen, LockStart, LockEnd, Seam, Paper,
    /// held: the column moves with the arrows; with the F layer: mute
    MoveCol,
    /// held: the page map with the arrows
    PageMap,
    NextArea,
    /// the scale degrees 1–7 (the flats are `Num` 2 3 5 6 7)
    Degree(u8),
    OctDown, OctUp,
    /// the F layer: solo (cycles), mute, mute / unmute the other views, all on, a page
    Solo, Mute, MuteOthers, AllOn, Page(u8),
    Comma, Semicolon,
    Utility,
    Play, Hear, Back, Delete,
    /// 0 blank, the flats 2 3 5 6 7, a division's count (while divide is held), a page (with the F layer)
    Num(u8),
}

impl Act {
    /// The job a letter had before the layout (and still has in the tests and the controller's combos).
    pub fn of(k: Key) -> Act {
        match k {
            Key::Up => Act::Up, Key::Down => Act::Down, Key::Left => Act::Left, Key::Right => Act::Right,
            Key::X => Act::Edit, Key::Z => Act::Velocity, Key::C => Act::Length, Key::N => Act::Nudge, Key::D => Act::Divide,
            Key::S => Act::Scale, Key::V => Act::Layout, Key::B => Act::Accidental, Key::L => Act::Link, Key::F => Act::Follow,
            Key::H => Act::Help, Key::A => Act::Advance, Key::K => Act::Listen, Key::I => Act::LockStart, Key::O => Act::LockEnd,
            Key::G => Act::Seam, Key::P => Act::Paper, Key::M => Act::MoveCol, Key::J => Act::PageMap, Key::Tab => Act::NextArea,
            Key::Q => Act::Degree(1), Key::W => Act::Degree(2), Key::E => Act::Degree(3), Key::R => Act::Degree(4),
            Key::T => Act::Degree(5), Key::Y => Act::Degree(6), Key::U => Act::Degree(7),
            Key::Minus => Act::OctDown, Key::Plus => Act::OctUp, Key::Period => Act::MuteOthers, Key::Comma => Act::Comma,
            Key::Semicolon => Act::Semicolon, Key::Slash => Act::Utility, Key::Space => Act::Play, Key::Enter => Act::Hear,
            Key::Escape => Act::Back, Key::Backspace => Act::Delete, Key::Digit(d) => Act::Num(d),
        }
    }
    /// Back to that letter (`of` turned round).
    pub fn key(self) -> Key {
        match self {
            Act::Up => Key::Up, Act::Down => Key::Down, Act::Left => Key::Left, Act::Right => Key::Right,
            Act::Edit => Key::X, Act::Velocity => Key::Z, Act::Length => Key::C, Act::Nudge => Key::N, Act::Divide => Key::D,
            Act::Scale => Key::S, Act::Layout => Key::V, Act::Accidental => Key::B, Act::Link => Key::L, Act::Follow => Key::F,
            Act::Help => Key::H, Act::Advance => Key::A, Act::Listen => Key::K, Act::LockStart => Key::I, Act::LockEnd => Key::O,
            Act::Seam => Key::G, Act::Paper => Key::P, Act::MoveCol => Key::M, Act::PageMap => Key::J, Act::NextArea => Key::Tab,
            Act::Degree(d) => [Key::Q, Key::W, Key::E, Key::R, Key::T, Key::Y, Key::U][(d.clamp(1, 7) - 1) as usize],
            Act::OctDown => Key::Minus, Act::OctUp => Key::Plus, Act::MuteOthers => Key::Period, Act::Comma => Key::Comma,
            Act::Semicolon => Key::Semicolon, Act::Utility => Key::Slash, Act::Play => Key::Space, Act::Hear => Key::Enter,
            Act::Back => Key::Escape, Act::Delete => Key::Backspace, Act::Num(d) => Key::Digit(d),
            // (the F layer's: with Alt, these letters)
            Act::Solo => Key::S, Act::Mute => Key::M, Act::AllOn => Key::Digit(0), Act::Page(d) => Key::Digit(d),
        }
    }
}

/// A letter by its old job (`Act::of`): the tests and the controller's combos name actions so.
impl From<Key> for Act { fn from(k: Key) -> Act { Act::of(k) } }
