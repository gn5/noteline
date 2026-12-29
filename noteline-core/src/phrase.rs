//! A phrase going round on a rig (2026-12-23), so hands and mouth are free while sounds are tried on it: the last one its
//! instrument played (`Rec`, kept as it is played), or one of a few built in (`demo`). `RigIn::take_block` plays it on the
//! audio thread's own clock; a note from the instrument itself stops it.

/// One message of it: when (seconds from its start), and what, as the instrument would send it (fingered).
pub type Ev = (f32, [u8; 3]);
/// The most messages of one (breath comes by the hundred a second: about half a minute).
pub const MOST: usize = 6000;
/// Silence this long ends a phrase: the next note begins another.
const APART: f32 = 1.5;
/// Fewer notes than this aren't a phrase (a key tried, a noise).
const FEWEST: u32 = 3;

/// What the instrument played last, kept while it plays (its MIDI thread: nothing allocated after `new`).
#[derive(Default)]
pub struct Rec { ev: Vec<Ev>, notes: u32, kept: Vec<Ev>, at: [u8; 2], down: u32, last: Option<std::time::Instant>, from: Option<std::time::Instant> }
impl Rec {
    pub fn room(&mut self) { self.ev.reserve(MOST); self.kept.reserve(MOST); }
    /// A message at `now`.
    pub fn hear(&mut self, m: [u8; 3], now: std::time::Instant) {
        // where the breath and the plate stand: a phrase begins on them
        if m[0] & 0xF0 == 0xB0 { match m[1] { 2 => self.at[0] = m[2], 11 => self.at[1] = m[2], _ => {} } }
        let on = m[0] & 0xF0 == 0x90 && m[2] > 0;
        let off = m[0] & 0xF0 == 0x80 || m[0] & 0xF0 == 0x90 && m[2] == 0;
        if on && self.down == 0 && self.last.is_none_or(|t| (now - t).as_secs_f32() > APART) {
            // (a good one stays until there is another good one)
            if self.notes >= FEWEST { std::mem::swap(&mut self.ev, &mut self.kept); }
            self.ev.clear();
            self.notes = 0;
            self.from = Some(now);
            for (c, v) in [(2, self.at[0]), (11, self.at[1])] { self.ev.push((0.0, [0xB0, c, v])); }
        }
        if on { self.down += 1; self.notes += 1; }
        if off { self.down = self.down.saturating_sub(1); }
        if on || off { self.last = Some(now); }
        // (what the breath does after the last note belongs to it for a moment)
        let Some(from) = self.from.filter(|_| self.down > 0 || self.last.is_some_and(|t| (now - t).as_secs_f32() < 0.3)) else { return };
        if self.ev.len() < MOST - 8 || off && self.ev.len() < MOST { self.ev.push(((now - from).as_secs_f32(), m)); }
    }
    /// The instrument went, or everything was let go: no key is down.
    pub fn up(&mut self) { self.down = 0; }
    /// The last phrase played, if there was one.
    pub fn phrase(&self) -> Option<Vec<Ev>> {
        let mut ev = if self.notes >= FEWEST { self.ev.clone() } else { Some(self.kept.clone()).filter(|k| !k.is_empty())? };
        // taken with a key still down: it comes up at the end of the round
        let (mut down, end) = (0u128, ev.last()?.0);
        for (_, m) in &ev { match m[0] & 0xF0 { 0x90 if m[2] > 0 => down |= 1 << (m[1] & 127), 0x80 | 0x90 => down &= !(1 << (m[1] & 127)), _ => {} } }
        ev.truncate(MOST - down.count_ones() as usize);
        ev.extend((0..128u8).filter(|n| down >> n & 1 == 1).map(|n| (end, [0x80, n, 0])));
        Some(ev)
    }
}

/// The phrase going round: its messages, how long a round is, and where it is.
#[derive(Default)]
pub struct Loop { pub ev: Vec<Ev>, pub len: f32, pub t: f32, pub i: usize }
impl Loop {
    /// `ev` from its start (within the room it has: the audio thread shares it).
    pub fn set(&mut self, ev: &[Ev]) {
        self.ev.clear();
        self.ev.extend(ev.iter().take(MOST));
        // a breath's pause, then round again
        self.len = ev.last().map_or(1.0, |e| e.0) + 0.7;
        (self.t, self.i) = (0.0, 0);
    }
}

/// The phrases to choose from: the player's own, then those built in.
pub const PHRASES: [&str; 4] = ["your last phrase", "cello suite 1", "slow line", "one long note"];

/// A built-in phrase (`PHRASES`, from 1), to sound as written once the rig has shifted it by `transpose`: (note, beats,
/// breath at its start and end, the plate's vibrato at its end), slurred, the breath running on through the notes.
pub fn demo(which: usize, transpose: i32) -> Vec<Ev> {
    type N = (i32, f32, f32, f32, f32);
    let mut notes: Vec<N> = vec![];
    let beat;
    match which {
        1 => {
            // Bach, cello suite 1 (BWV 1007), the prelude's first four bars
            beat = 60.0 / 64.0;
            let bars = [[43, 50, 59, 57, 59, 50, 59, 50], [43, 52, 60, 59, 60, 52, 60, 52], [43, 54, 60, 59, 60, 54, 60, 54], [43, 55, 59, 57, 59, 55, 59, 55]];
            for (b, bar) in bars.iter().enumerate() { for half in 0..2 { for (i, n) in bar.iter().enumerate() {
                // each half bar swells to its top note; the four bars grow, then ease
                let top = [0.62, 0.7, 0.78, 0.64][b];
                let at = |i: usize| top - 0.16 * (i as f32 - 3.0).abs() / 4.0;
                let n = if (b, half, i) == (3, 1, 7) { 54 } else { *n };
                notes.push((n, 0.25, at(i), at(i + 1), 0.0));
            } } }
            notes.push((43, 2.5, 0.6, 0.12, 0.6));
        }
        2 => {
            // a slow line over D minor, a step outside on the way
            beat = 60.0 / 72.0;
            notes.extend([(57, 0.5, 0.35, 0.5, 0.0), (60, 0.25, 0.5, 0.55, 0.0), (64, 0.25, 0.55, 0.62, 0.0), (67, 2.0, 0.62, 0.85, 1.0),
                (65, 0.25, 0.75, 0.7, 0.0), (64, 0.25, 0.7, 0.66, 0.0), (60, 0.25, 0.66, 0.6, 0.0), (57, 0.25, 0.6, 0.55, 0.0), (59, 1.5, 0.55, 0.7, 0.8),
                (55, 0.25, 0.55, 0.55, 0.0), (57, 0.25, 0.55, 0.6, 0.0), (60, 0.25, 0.6, 0.65, 0.0), (62, 0.25, 0.65, 0.7, 0.0), (66, 0.25, 0.7, 0.8, 0.0), (68, 0.25, 0.8, 0.88, 0.0),
                (69, 1.5, 0.88, 1.0, 1.0), (67, 0.25, 0.85, 0.7, 0.0), (64, 0.25, 0.7, 0.6, 0.0), (62, 3.0, 0.6, 0.08, 0.7)]);
        }
        _ => {
            // one note, from nothing to all the breath and back: what a sound does with it
            beat = 1.0;
            notes.extend([(62, 2.5, 0.05, 1.0, 0.5), (62, 2.5, 1.0, 0.03, 1.0)]);
        }
    }
    let mut ev: Vec<Ev> = vec![(0.0, [0xB0, 2, (notes[0].2 * 127.0) as u8]), (0.0, [0xB0, 11, 0])];
    let (mut t, mut last) = (0.02f32, None::<u8>);
    for (n, beats, a, b, vib) in notes {
        let key = (n - transpose).clamp(0, 127) as u8;
        let d = beats * beat;
        if last != Some(key) {
            // slurred: the new key goes down before the old one comes up, as on the instrument
            ev.push((t, [0x90, key, 127]));
            if let Some(l) = last { ev.push((t + 0.004, [0x80, l, 0])); }
            last = Some(key);
        }
        let steps = (d / 0.012) as usize;
        let mut plate = 0u8;
        for k in 1..steps {
            let u = k as f32 / steps as f32;
            ev.push((t + u * d, [0xB0, 2, ((a + (b - a) * u) * 127.0) as u8]));
            // the thumb starts once the note stands
            let p = if vib > 0.0 && u * d > 0.35 { (vib * ((u * d - 0.35) / 0.6).min(1.0) * (0.5 - 0.5 * (std::f32::consts::TAU * 5.0 * (u * d - 0.35)).cos()) * 127.0) as u8 } else { 0 };
            if p != plate { ev.push((t + u * d, [0xB0, 11, p])); plate = p; }
        }
        if plate != 0 { ev.push((t + d - 0.001, [0xB0, 11, 0])); }
        t += d;
    }
    ev.push((t, [0xB0, 2, 0]));
    if let Some(l) = last { ev.push((t + 0.03, [0x80, l, 0])); }
    ev.sort_by(|a, b| a.0.total_cmp(&b.0));
    ev
}
