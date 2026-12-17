//! The marks map (2026-12-12): repeats, endings and jumps put on the sequence's slots. B (pad: RT) tapped on the SEQ list
//! opens it beside the slot; the arrows walk it, edit (pad: A) puts the mark under its cursor on or off, BKSP clears the
//! slot's marks, velocity (pad: B) or ESC closes it. With slots selected, a `‖:` / Segno / Coda goes on the first, a `:‖` /
//! To Coda / Fine / D.C. / D.S. on the last, an ending on each.
use super::*;
use crate::model::{Jump, Marks};

/// One cell of the map.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MarkCell { Start, End(u8), Ending(u8), Segno, Coda, ToCoda, Fine, Jump(Jump) }

/// The map: (row name, its cells).
pub const MARK_ROWS: [(&str, &[MarkCell]); 5] = [
    ("REPEAT", &[MarkCell::Start, MarkCell::End(2), MarkCell::End(3), MarkCell::End(4)]),
    ("ENDING", &[MarkCell::Ending(0), MarkCell::Ending(1), MarkCell::Ending(2), MarkCell::Ending(3)]),
    ("SIGN", &[MarkCell::Segno, MarkCell::Coda, MarkCell::ToCoda, MarkCell::Fine]),
    ("D.C.", &[MarkCell::Jump(Jump::Dc), MarkCell::Jump(Jump::DcFine), MarkCell::Jump(Jump::DcCoda)]),
    ("D.S.", &[MarkCell::Jump(Jump::Ds), MarkCell::Jump(Jump::DsFine), MarkCell::Jump(Jump::DsCoda)]),
];

impl MarkCell {
    /// Whether these marks have it.
    pub fn is_on(self, m: &Marks) -> bool {
        match self {
            MarkCell::Start => m.start,
            MarkCell::End(n) => m.end == n,
            MarkCell::Ending(i) => m.ending & (1 << i) != 0,
            MarkCell::Segno => m.segno,
            MarkCell::Coda => m.coda,
            MarkCell::ToCoda => m.to_coda,
            MarkCell::Fine => m.fine,
            MarkCell::Jump(j) => m.jump == j,
        }
    }
    /// It on (`on`) or off.
    fn set(self, m: &mut Marks, on: bool) {
        match self {
            MarkCell::Start => m.start = on,
            MarkCell::End(n) => m.end = if on { n } else { 0 },
            MarkCell::Ending(i) => if on { m.ending |= 1 << i } else { m.ending &= !(1 << i) },
            MarkCell::Segno => m.segno = on,
            MarkCell::Coda => m.coda = on,
            MarkCell::ToCoda => m.to_coda = on,
            MarkCell::Fine => m.fine = on,
            MarkCell::Jump(j) => m.jump = if on { j } else { Jump::None },
        }
    }
    /// The marks it shows as (for drawing it in its cell).
    pub fn sample(self) -> Marks { let mut m = Marks::NONE; self.set(&mut m, true); m }
    /// Its name in the map.
    pub fn name(self) -> String {
        match self {
            MarkCell::Start => "start".into(),
            MarkCell::End(n) => if n == 2 { "end".into() } else { format!("end ×{n}") },
            MarkCell::Ending(i) => format!("{}. time", i + 1),
            MarkCell::Segno => "segno".into(),
            MarkCell::Coda => "coda".into(),
            MarkCell::ToCoda => "to coda".into(),
            MarkCell::Fine => "fine".into(),
            MarkCell::Jump(j) => match j { Jump::Dc | Jump::Ds => "back".into(), Jump::DcFine | Jump::DsFine => "al fine".into(), _ => "al coda".into() },
        }
    }
    /// Which of the selected slots it goes on: "first", "last" or "each".
    pub fn goes_on(self) -> &'static str { match self { MarkCell::Start | MarkCell::Segno | MarkCell::Coda => "the first", MarkCell::Ending(_) => "each", _ => "the last" } }
    /// Which of the selected slots `a..=b` it goes on.
    fn slots(self, a: usize, b: usize) -> std::ops::RangeInclusive<usize> {
        match self {
            MarkCell::Start | MarkCell::Segno | MarkCell::Coda => a..=a,
            MarkCell::Ending(_) => a..=b,
            _ => b..=b,
        }
    }
}

impl App {
    /// B tapped on a slot of the SEQ list: the marks map, on the slot's first mark (else its first cell).
    pub(super) fn open_marks_map(&mut self) {
        let m = self.song.mark(self.seq_sel().0);
        let at = MARK_ROWS.iter().enumerate().find_map(|(r, row)| row.1.iter().position(|c| c.is_on(&m)).map(|c| (r, c)));
        self.marks_map = Some(at.unwrap_or((0, 0)));
        self.marks_at = self.seq_sel(); self.marks_x = None;
    }
    /// The map closes when what it edits went away under it: another page or field, its slots no longer the selection
    /// (a fold, a section step, a song loaded, an undo), the "+" row. After every key (`scroll_cols`).
    pub(super) fn marks_map_settle(&mut self) {
        if self.marks_map.is_some() && (self.focus != Focus::Sequence || self.seq_field.is_some() || self.seq_cur >= self.song.seq.len() || self.seq_sel() != self.marks_at) {
            self.marks_map = None; self.marks_x = None;
        }
    }
    /// The cell is on for the selection: on every slot it goes on (what D turns off; else D puts it on).
    pub fn marks_cell_on(&self, cell: MarkCell) -> bool {
        let (a, b) = self.seq_sel();
        cell.slots(a, b).all(|s| cell.is_on(&self.song.mark(s)))
    }
    /// The velocity key let go: it closes the map unless it was held for velocity + edit (clear).
    pub(super) fn marks_map_up(&mut self) {
        if self.marks_x.take() == Some(false) { self.marks_map = None; }
    }
    /// Keys while the marks map is open. False: the key closed it and does its own job.
    pub(super) fn marks_map_key(&mut self, k: Act, repeat: bool) -> bool {
        let Some((r, c)) = self.marks_map else { return false };
        if self.focus != Focus::Sequence || self.seq_field.is_some() || self.seq_cur >= self.song.seq.len() { self.marks_map = None; return false; }
        if let Some(d) = dir(k) {
            self.marks_map = Some(grid_step(&MARK_ROWS.map(|r| r.1.len()), (r, c), d));
            return true;
        }
        if repeat { return true; }
        let (a, b) = self.seq_sel();
        // velocity + edit (pad B + A, keyboard X + D) = BKSP: clear
        let k = if k == Act::Edit && self.marks_x.is_some() { self.marks_x = Some(true); Act::Delete } else { k };
        match k {
            Act::Edit => {
                let cell = MARK_ROWS[r].1[c];
                let on = !self.marks_cell_on(cell);
                for s in cell.slots(a, b) { cell.set(self.song.mark_mut(s), on); }
                self.song.fix_marks();
                true
            }
            Act::Delete => {
                for s in a..=b { *self.song.mark_mut(s) = Marks::NONE; }
                self.song.fix_marks();
                true
            }
            Act::Velocity => { self.marks_x = Some(false); true }     // closes when let go (unless + edit)
            Act::Back | Act::Nudge => { self.marks_map = None; true }
            _ => { self.marks_map = None; false }
        }
    }
}

/// What a cell of the marks map is and how to use it (the panel beside the map): its name, then paragraphs, `{X}` markup
/// for keys (`App::hint` turns them into the keyboard's or the controller's).
pub fn mark_help(cell: MarkCell) -> (String, &'static [&'static str]) {
    match cell {
        MarkCell::Start => ("REPEAT START".into(), &[
            "Where a repeated passage starts: the :| at its end comes back here.",
            "Put it on the passage's first bar. Without one, a :| goes back to just after the :| before it (past its endings), else to the song's start, so a binary dance needs only its two :|.",
        ]),
        MarkCell::End(n) => (if n == 2 { "REPEAT END".into() } else { format!("REPEAT END ×{n}") }, match n {
            2 => &["The passage up to the end of this bar plays twice, then the song goes on.",
                   "With endings, put it on the 1st ending's last bar. Only one of ×2 ×3 ×4 at a time: picking another replaces it."],
            _ => &["The passage up to the end of this bar plays this many times in all, then the song goes on.",
                   "With endings, put it on the last bar of the endings that go back (1. 2. for ×3, then a 3. after it)."],
        }),
        MarkCell::Ending(i) => (format!("{}. ENDING", i + 1), &[
            "This bar plays only on that pass of the repeat around it; on the other passes it is skipped.",
            "A 1st ending is the bars just before the :| (the last of them carries the :|); the 2nd ending follows right after. A bar can be in several (1. and 2.).",
            "After a D.C. or D.S. the last ending of a run is taken.",
        ]),
        MarkCell::Segno => ("SEGNO".into(), &[
            "The sign a D.S. (dal segno) jumps back to.",
            "One in the song; a D.S. without a Segno does nothing.",
        ]),
        MarkCell::Coda => ("CODA".into(), &[
            "Where the coda starts: after a D.C. / D.S. al Coda, To Coda goes on here.",
            "Usually the bar right after the D.C. / D.S., so the first time through it is never reached: the jump comes first.",
        ]),
        MarkCell::ToCoda => ("TO CODA".into(), &[
            "After a jump al Coda, at the end of this bar the music goes on at the Coda.",
            "Before the jump it does nothing: the first time through, the bar plays on as usual.",
        ]),
        MarkCell::Fine => ("FINE".into(), &[
            "The end, after a jump al Fine: the song stops after this bar.",
            "Before the jump it does nothing (a menuet's da capo: Fine at the end of the menuet, D.C. al Fine after the trio).",
        ]),
        MarkCell::Jump(j) => (j.name().to_uppercase(), match j {
            Jump::Dc => &["Da capo: at the end of this bar, back to the first bar, once; then on to the end.",
                          "After the jump repeats play once and the last ending is taken."],
            Jump::DcFine => &["Da capo al Fine: at the end of this bar, back to the first bar, once, and the song ends at Fine.",
                              "Put a Fine where it should stop. Repeats play once after the jump."],
            Jump::DcCoda => &["Da capo al Coda: back to the first bar, once; at To Coda the music goes on at the Coda.",
                              "Put a To Coda and a Coda. Repeats play once after the jump."],
            Jump::Ds => &["Dal segno: at the end of this bar, back to the Segno, once; then on to the end.",
                          "Put a Segno where it should go back to. Repeats play once after the jump."],
            Jump::DsFine => &["Dal segno al Fine: back to the Segno, once, and the song ends at Fine.",
                              "Put a Segno and a Fine. Repeats play once after the jump."],
            _ => &["Dal segno al Coda: back to the Segno, once; at To Coda the music goes on at the Coda.",
                   "Put a Segno, a To Coda and a Coda. Repeats play once after the jump."],
        }),
    }
}

impl App {
    /// The song as it would be with the marks map's cell pressed (the panel shows how it would play).
    pub fn marks_would(&self) -> Option<Song> {
        let (r, c) = self.marks_map?;
        let cell = MARK_ROWS[r].1[c];
        let (a, b) = self.seq_sel();
        let mut s = self.song.clone();
        let on = !self.marks_cell_on(cell);
        for i in cell.slots(a, b) { cell.set(s.mark_mut(i), on); }
        s.fix_marks();
        Some(s)
    }
}
