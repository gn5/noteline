//! Remapped keys: which letter key on the keyboard does which letter's job. Set from the help page
//! (ENTER on a key, then the new one; a key that already has a job swaps with it), saved as a small
//! text file beside the songs (`.keys`), so both the app and the plugin keep it. Only letters move:
//! arrows, digits, Space, Enter, Tab and the Cmd shortcuts stay where they are.

use crate::app::Key;

/// The letter keys, A to Z.
pub const LETTERS: [Key; 26] = [
    Key::A, Key::B, Key::C, Key::D, Key::E, Key::F, Key::G, Key::H, Key::I, Key::J, Key::K, Key::L, Key::M,
    Key::N, Key::O, Key::P, Key::Q, Key::R, Key::S, Key::T, Key::U, Key::V, Key::W, Key::X, Key::Y, Key::Z,
];

/// A letter key's place in A..Z.
pub fn letter(k: Key) -> Option<usize> { LETTERS.iter().position(|l| *l == k) }
/// The key of an uppercase letter.
pub fn of_char(c: char) -> Option<Key> { c.is_ascii_uppercase().then(|| LETTERS[(c as u8 - b'A') as usize]) }
/// A letter key's uppercase letter.
pub fn char_of(k: Key) -> Option<char> { letter(k).map(|i| (b'A' + i as u8) as char) }

/// For each letter key on the keyboard, the letter whose job it does (a permutation).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct KeyMap { map: [u8; 26] }

impl Default for KeyMap { fn default() -> KeyMap { KeyMap { map: std::array::from_fn(|i| i as u8) } } }

impl KeyMap {
    /// What a key pressed on the keyboard means.
    pub fn logical(&self, k: Key) -> Key { letter(k).map_or(k, |i| LETTERS[self.map[i] as usize]) }
    /// The key on the keyboard that does `l`'s job.
    pub fn physical(&self, l: Key) -> Key {
        match letter(l) { Some(li) => LETTERS[self.map.iter().position(|m| *m as usize == li).unwrap_or(li)], None => l }
    }
    pub fn is_default(&self) -> bool { *self == KeyMap::default() }
    /// Put `l`'s job on keyboard key `p`; whatever `p` did moves to the key `l` was on (a swap).
    pub fn put(&mut self, l: Key, p: Key) {
        let (Some(li), Some(pi), Some(ai)) = (letter(l), letter(p), letter(self.physical(l))) else { return };
        let was = self.map[pi];
        self.map[pi] = li as u8;
        self.map[ai] = was;
    }
    /// `l` back on its own key (swapping with whatever is there now).
    pub fn reset(&mut self, l: Key) { self.put(l, l); }
    /// Saved as "keyboard-letter job-letter" lines, only the moved ones.
    pub fn to_text(&self) -> String {
        let mut s = String::from("tracker-keys 1\n");
        for (p, l) in self.map.iter().enumerate() {
            if p != *l as usize { s += &format!("{} {}\n", (b'A' + p as u8) as char, (b'A' + l) as char); }
        }
        s
    }
    /// Read a saved map; anything that isn't a whole permutation gives the default.
    pub fn from_text(t: &str) -> KeyMap {
        let mut lines = t.lines();
        if lines.next() != Some("tracker-keys 1") { return KeyMap::default(); }
        let mut k = KeyMap::default();
        for line in lines {
            let mut w = line.split_whitespace().filter_map(|w| w.chars().next().filter(|_| w.len() == 1).and_then(of_char));
            if let (Some(p), Some(l)) = (w.next(), w.next()) { k.map[letter(p).unwrap()] = letter(l).unwrap() as u8; }
        }
        let mut seen = [false; 26];
        for m in k.map { if seen[m as usize] { return KeyMap::default(); } seen[m as usize] = true; }
        k
    }
}
