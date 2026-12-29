//! Repeats and jumps as on a score (2026-12-12): marks on the sequence's slots, read by everything that walks the song in
//! the order it is played (the player, the MIDI export, a host's bars, play mode). The usual rules:
//! - `‖:` … `:‖` ×n: the span plays n times (a `:‖` with no `‖:` goes back to just after the `:‖` before it, past its
//!   endings, else to the song's start);
//! - endings 1. 2. …: the slot plays only on those passes of the repeat around it;
//! - D.C. back to the first slot, D.S. back to the Segno, taken once; "al Fine": after it, the song ends at Fine; "al Coda":
//!   after it, To Coda goes on at the Coda. Fine and To Coda do nothing before a jump. After a jump, repeats play once and
//!   the last ending is taken.
//!
//! The song keeps one `Marks` a slot (`Song.marks`, as long as the sequence or shorter: the slots past it have none).
//! Text: `mark <slot> <token> …` (`|:` `:|2` `e1` `segno` `coda` `tocoda` `fine` `dc` `dc-fine` `ds-coda` …); older builds
//! skip the lines and play the sequence straight.
use super::Song;

/// A D.C. or D.S. and where it ends after the jump.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub enum Jump { #[default] None, Dc, DcFine, DcCoda, Ds, DsFine, DsCoda }

impl Jump {
    pub const ALL: [Jump; 6] = [Jump::Dc, Jump::DcFine, Jump::DcCoda, Jump::Ds, Jump::DsFine, Jump::DsCoda];
    /// Its token in song text.
    pub fn token(self) -> &'static str {
        match self { Jump::None => "", Jump::Dc => "dc", Jump::DcFine => "dc-fine", Jump::DcCoda => "dc-coda", Jump::Ds => "ds", Jump::DsFine => "ds-fine", Jump::DsCoda => "ds-coda" }
    }
    /// As a score writes it.
    pub fn name(self) -> &'static str {
        match self { Jump::None => "", Jump::Dc => "D.C.", Jump::DcFine => "D.C. al Fine", Jump::DcCoda => "D.C. al Coda", Jump::Ds => "D.S.", Jump::DsFine => "D.S. al Fine", Jump::DsCoda => "D.S. al Coda" }
    }
    fn to_segno(self) -> bool { matches!(self, Jump::Ds | Jump::DsFine | Jump::DsCoda) }
    fn al(self) -> After { match self { Jump::DcFine | Jump::DsFine => After::Fine, Jump::DcCoda | Jump::DsCoda => After::Coda, _ => After::End } }
}

/// The marks of one slot.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Marks {
    /// `‖:` at its start.
    pub start: bool,
    /// `:‖` at its end, played this many times in all (0: none; 2 to `MAX_TIMES`).
    pub end: u8,
    /// An ending: the passes it plays on, bit 0 = the 1st (0: not an ending, every pass).
    pub ending: u8,
    pub segno: bool,
    /// The Coda starts here.
    pub coda: bool,
    /// "To Coda" at its end.
    pub to_coda: bool,
    /// Fine at its end.
    pub fine: bool,
    /// A D.C. / D.S. at its end.
    pub jump: Jump,
}

/// The most times a repeat plays; the most endings.
pub const MAX_TIMES: u8 = 4;

impl Marks {
    pub const NONE: Marks = Marks { start: false, end: 0, ending: 0, segno: false, coda: false, to_coda: false, fine: false, jump: Jump::None };
    pub fn is_none(&self) -> bool { *self == Marks::NONE }
    /// The tokens of song text, in order.
    pub fn tokens(&self) -> Vec<String> {
        let mut t = vec![];
        if self.start { t.push("|:".to_string()); }
        if self.end > 0 { t.push(format!(":|{}", self.end)); }
        for i in 0..MAX_TIMES { if self.ending & (1 << i) != 0 { t.push(format!("e{}", i + 1)); } }
        if self.segno { t.push("segno".into()); }
        if self.coda { t.push("coda".into()); }
        if self.to_coda { t.push("tocoda".into()); }
        if self.fine { t.push("fine".into()); }
        if self.jump != Jump::None { t.push(self.jump.token().into()); }
        t
    }
    /// One token of song text onto these marks (false: not a mark's).
    pub fn read(&mut self, tok: &str) -> bool {
        match tok {
            "|:" => self.start = true,
            "segno" => self.segno = true,
            "coda" => self.coda = true,
            "tocoda" => self.to_coda = true,
            "fine" => self.fine = true,
            _ => {
                if let Some(n) = tok.strip_prefix(":|") { self.end = n.parse::<u8>().unwrap_or(2).clamp(2, MAX_TIMES); }
                else if let Some(n) = tok.strip_prefix('e').and_then(|n| n.parse::<u8>().ok()).filter(|n| (1..=MAX_TIMES).contains(n)) { self.ending |= 1 << (n - 1); }
                else if let Some(j) = Jump::ALL.into_iter().find(|j| j.token() == tok) { self.jump = j; }
                else { return false; }
            }
        }
        true
    }
    /// As the status line names them: "‖: · 1. · D.S. al Coda".
    pub fn describe(&self) -> String {
        let mut t: Vec<String> = vec![];
        if self.start { t.push("|: repeat".into()); }
        if self.ending != 0 { t.push((0..MAX_TIMES).filter(|i| self.ending & (1 << i) != 0).map(|i| format!("{}.", i + 1)).collect::<Vec<_>>().join(" ") + " ending"); }
        if self.segno { t.push("Segno".into()); }
        if self.coda { t.push("Coda".into()); }
        if self.end > 0 { t.push(if self.end == 2 { ":| repeat".into() } else { format!(":| ×{}", self.end) }); }
        if self.to_coda { t.push("To Coda".into()); }
        if self.fine { t.push("Fine".into()); }
        if self.jump != Jump::None { t.push(self.jump.name().into()); }
        t.join(" · ")
    }
}

/// What a jump taken asks of the rest of the song.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
enum After { #[default] End, Fine, Coda }

/// Where a run through the song is in its marks: the repeat being counted (the slot its `:‖` goes back to), its pass
/// (1 = the first time) and the jump taken, if any. Small and `Copy`: the player keeps one with the next bar (nothing
/// allocated on the audio thread).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Route { pub pass: u8, of: Option<u32>, jumped: Option<After> }

impl Default for Route { fn default() -> Route { Route { pass: 1, of: None, jumped: None } } }

impl Route {
    /// A D.C. / D.S. was taken (repeats play once now).
    pub fn jumped(&self) -> bool { self.jumped.is_some() }
    /// The sequence changed: the repeat being counted goes with its slot (gone: nothing is counted).
    pub(crate) fn remap(&mut self, map: impl Fn(usize) -> Option<usize>) {
        if let Some(s) = self.of { match map(s as usize) { Some(s) => self.of = Some(s as u32), None => (self.of, self.pass) = (None, 1) } }
    }
}

/// The longest route `Song::route` lists (each jump is taken once, each repeat at most `MAX_TIMES` times, so a song
/// ends; this only guards against a mistake).
pub const ROUTE_MAX: usize = 1 << 16;

impl Song {
    /// Slot `s`'s marks (none past the list).
    pub fn mark(&self, s: usize) -> Marks { self.marks.get(s).copied().unwrap_or_default() }
    /// Slot `s`'s marks to change (the list grows to it).
    pub fn mark_mut(&mut self, s: usize) -> &mut Marks {
        if self.marks.len() <= s { self.marks.resize(s + 1, Marks::NONE); }
        &mut self.marks[s]
    }
    /// The list as long as the sequence, none past it; trailing empty ones dropped (so a song without marks compares equal
    /// however its list came to be).
    pub fn fix_marks(&mut self) {
        self.marks.truncate(self.seq.len());
        while self.marks.last().is_some_and(|m| m.is_none()) { self.marks.pop(); }
    }
    /// Any marks at all (else the song plays its sequence straight).
    pub fn has_marks(&self) -> bool { self.marks.iter().any(|m| !m.is_none()) }

    /// The slot played after slot `s` with the run at `r` (which it moves on), or None: the song ends there (past the last
    /// slot, or at Fine after a jump "al Fine").
    pub fn next_slot(&self, s: usize, r: &mut Route) -> Option<usize> {
        let len = self.seq.len();
        let m = self.mark(s);
        match r.jumped {
            Some(After::Fine) if m.fine => return None,
            Some(After::Coda) if m.to_coda => {
                // on at the Coda (the first after here, else any)
                if let Some(c) = (s + 1..len).chain(0..=s).find(|c| self.mark(*c).coda) { r.jumped = Some(After::End); return Some(c); }
            }
            _ => {}
        }
        if r.jumped.is_none() && m.end > 0 {
            // the repeat this :‖ closes: counted afresh unless it is the one being counted (its other endings' :‖)
            let from = self.repeat_from(s);
            if r.of != Some(from as u32) { r.of = Some(from as u32); r.pass = 1; }
            if r.pass < m.end {
                r.pass += 1;
                return self.enter(from, r);                    // back, past endings not for the next pass
            }
        }
        if r.jumped.is_none() && m.jump != Jump::None {
            let to = if m.jump.to_segno() { (0..len).find(|a| self.mark(*a).segno) } else { Some(0) };
            if let Some(to) = to { r.jumped = Some(m.jump.al()); r.pass = 1; r.of = None; return self.enter(to, r); }
        }
        self.enter(s + 1, r)
    }
    /// The run goes on from slot `t` in the sequence's order, endings not for this pass passed over.
    pub(crate) fn enter(&self, mut t: usize, r: &mut Route) -> Option<usize> {
        let len = self.seq.len();
        while t < len && !self.plays_ending(t, r) { t += 1; }
        (t < len).then_some(t)
    }
    /// The first slot the song plays (slot 0 unless it is an ending not for the first time).
    pub fn first_slot(&self) -> usize { self.enter(0, &mut Route::default()).unwrap_or(0) }
    /// The run of endings slot `t` is in (t itself when it is none).
    fn ending_run(&self, t: usize) -> (usize, usize) {
        let (mut a, mut b) = (t, t);
        if self.mark(t).ending != 0 {
            while a > 0 && self.mark(a - 1).ending != 0 { a -= 1; }
            while b + 1 < self.seq.len() && self.mark(b + 1).ending != 0 { b += 1; }
        }
        (a, b)
    }
    /// Where the `:‖` of slot `s` goes back to: its own `‖:` (a one-bar repeat), else the nearest before it of: just
    /// after an earlier `:‖` (past that repeat's endings), a `‖:`; else the song's start. The endings in `s`'s own run
    /// belong to its repeat and are passed over.
    fn repeat_from(&self, s: usize) -> usize {
        let m = self.mark(s);
        if m.start && m.ending == 0 { return s; }
        let (ra, _) = self.ending_run(s);
        for a in (0..ra).rev() {
            let n = self.mark(a);
            if n.end > 0 {
                let mut t = a + 1;
                while t < ra && self.mark(t).ending != 0 { t += 1; }
                return t;
            }
            if n.start { return a; }
        }
        0
    }
    /// The repeat an ending at `t` belongs to (the slot its `:‖` goes back to) and how many times it plays: the first
    /// `:‖` from its run of endings on closes it. None: endings with no `:‖` after them (only the 1st plays).
    fn ending_of(&self, t: usize) -> Option<(usize, u8)> {
        let (ra, _) = self.ending_run(t);
        let c = (ra..self.seq.len()).find(|c| self.mark(*c).end > 0)?;
        Some((self.repeat_from(c), self.mark(c).end))
    }
    /// Slot `t` plays on this pass: not an ending, or one for its repeat's pass now (the first, while another repeat is
    /// counted); after a jump, only one for its repeat's last pass (repeats play once, the way out is taken).
    fn plays_ending(&self, t: usize, r: &Route) -> bool {
        let m = self.mark(t);
        if m.ending == 0 { return true; }
        let pass = match self.ending_of(t) {
            None => 1,
            Some((_, times)) if r.jumped.is_some() => times,
            Some((from, _)) if r.of == Some(from as u32) => r.pass,
            Some(_) => 1,
        };
        (1..=MAX_TIMES).contains(&pass) && m.ending & (1 << (pass - 1)) != 0
    }
    /// The slots in the order the song plays them, from the start to its end (with no marks: the sequence).
    pub fn route(&self) -> Vec<usize> { self.walk().map(|(s, _)| s).collect() }
    /// How many bars the song plays, start to end.
    pub fn route_len(&self) -> usize { if self.has_marks() { self.walk().count() } else { self.seq.len() } }
    /// The bars the song plays start to end, as slots (in order, the repeats played out).
    pub fn played(&self) -> Vec<usize> { if self.has_marks() { self.route() } else { (0..self.seq.len()).collect() } }
    /// How long the song is start to end (16ths in `Tk`), each bar in its own meter.
    pub fn route_tk(&self) -> crate::model::Tk { self.played().into_iter().map(|s| self.slot_end(s)).sum() }
    /// The slot and run state `bar` bars into the song, round again after its end (a host's bar number).
    pub fn route_at(&self, bar: u64) -> (usize, Route) {
        let len = self.route_len().max(1) as u64;
        self.walk().nth((bar % len) as usize).unwrap_or((0, Route::default()))
    }
    /// The song from its first slot to its end, each slot played with the run state on it (at most `ROUTE_MAX` bars).
    pub(crate) fn walk(&self) -> impl Iterator<Item = (usize, Route)> + '_ {
        let mut r = Route::default();
        let mut s = self.enter(0, &mut r);
        std::iter::from_fn(move || { let x = s?; let here = r; s = self.next_slot(x, &mut r); Some((x, here)) }).take(ROUTE_MAX)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// A song of `n` slots with these marks ("3 :|2 e1" …).
    fn song(n: usize, marks: &[&str]) -> Song {
        let seq: Vec<String> = (0..n).map(|_| "0".to_string()).collect();
        let mut t = format!("tracker 1\ntk 63000\nbpm 120\nloop -\nseq {}\n", seq.join(" "));
        for m in marks { t += &format!("mark {m}\n"); }
        t += "track 0 0 0\npattern\nvoice\nrows 0\n";
        Song::from_text(&t).expect("loads")
    }
    fn route(n: usize, marks: &[&str]) -> Vec<usize> { song(n, marks).route() }

    #[test]
    fn plain_and_repeats() {
        assert_eq!(route(3, &[]), vec![0, 1, 2]);
        assert_eq!(route(3, &["1 :|2"]), vec![0, 1, 0, 1, 2], "no ‖:: from the start");
        assert_eq!(route(4, &["1 |:", "2 :|3"]), vec![0, 1, 2, 1, 2, 1, 2, 3], "three times");
        // a binary dance: both halves twice, the second from just after the first's :‖
        assert_eq!(route(4, &["1 :|2", "3 :|2"]), vec![0, 1, 0, 1, 2, 3, 2, 3]);
    }

    #[test]
    fn endings() {
        // 0 1 [1. 2 :‖] [2. 3] 4 5 :‖ — the second half goes back past the endings, to 4
        let r = route(6, &["2 e1 :|2", "3 e2", "5 :|2"]);
        assert_eq!(r, vec![0, 1, 2, 0, 1, 3, 4, 5, 4, 5]);
        // three times with 1.2. and 3.
        assert_eq!(route(4, &["1 |:", "2 e1 e2 :|3", "3 e3"]), vec![0, 1, 2, 1, 2, 1, 3]);
        // a repeat that is only its endings: [1. 2 :‖] right after another :‖, [2. 3], then D.C. al Fine (Fine on 1)
        assert_eq!(route(4, &["0 |:", "1 :|2 fine", "2 e1 :|2", "3 e2 dc-fine"]), vec![0, 1, 0, 1, 2, 3, 0, 1]);
    }

    #[test]
    fn jumps() {
        assert_eq!(route(4, &["3 dc"]), vec![0, 1, 2, 3, 0, 1, 2, 3], "D.C.: once more, then the end");
        assert_eq!(route(4, &["1 fine", "3 dc-fine"]), vec![0, 1, 2, 3, 0, 1], "al Fine");
        assert_eq!(route(5, &["1 segno", "2 tocoda", "3 ds-coda", "4 coda"]), vec![0, 1, 2, 3, 1, 2, 4], "D.S. al Coda");
        // after the jump, repeats once and the last ending
        let r = route(5, &["0 |:", "1 e1 :|2", "2 e2", "4 dc"]);
        assert_eq!(r, vec![0, 1, 0, 2, 3, 4, 0, 2, 3, 4]);
        // a menuet and trio, Menuet da capo: 0 1 :‖ 2 3 :‖ D.C. al Fine, Fine after 1
        assert_eq!(route(4, &["1 :|2 fine", "3 :|2 dc-fine"]), vec![0, 1, 0, 1, 2, 3, 2, 3, 0, 1]);
        assert_eq!(route(3, &["2 ds"]), vec![0, 1, 2], "no Segno: nothing");
    }

    #[test]
    fn text_and_edits() {
        let mut s = song(5, &["1 |: segno", "2 e1 :|3", "3 e2 tocoda", "4 ds-coda coda fine"]);
        assert_eq!(Song::from_text(&s.to_text()).unwrap(), s);
        assert!(s.to_text().contains("mark 2 :|3 e1\n"));
        s.insert_slots(0, &[0], false);
        assert!(s.mark(2).start && s.mark(3).end == 3);
        s.remove_slots(0, 2);
        assert_eq!(s.mark(0).end, 3);
        assert_eq!(s.route_len(), s.route().len());
        assert_eq!(s.route_at(s.route_len() as u64).0, s.route()[0], "round again");
    }
}
