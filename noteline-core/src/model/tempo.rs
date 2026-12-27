//! The tempo column (`TrackKind::Tempo`): its points are tempos in bpm. A point's smoothing is its ramp into the
//! next point: 0 holds the tempo until the next point (a plain change), 100 glides from this point all the way to
//! the next (a ritardando / accelerando over that span), in between holds first and glides over the last part
//! (50: the second half). The next point may be in the next bar of the sequence. Before a bar's first point the
//! tempo is what it was at the end of the bar before; before the song's first point, `Song.bpm`.
//! The first tempo column that isn't muted plays (solo elsewhere doesn't silence it).

use super::*;

/// The tempos a tempo point can hold (the same as the song's bpm).
pub const TEMPO_MIN: i32 = 20;
pub const TEMPO_MAX: i32 = 300;

/// The tempo as a bar starts: `bpm`, and maybe a ramp still running into it from the bar before: held until `x0`,
/// then straight to `to` at `x1` (16ths from this bar's start; `x0` can be before it).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TempoIn { pub bpm: f64, pub ramp: Option<(f64, f64, f64)> }

impl TempoIn {
    pub fn hold(bpm: f64) -> TempoIn { TempoIn { bpm, ramp: None } }
    /// The tempo at `x` (16ths from the bar's start) if nothing else came first.
    pub fn at(&self, x: f64) -> f64 {
        match self.ramp {
            Some((_, x1, to)) if x >= x1 => to,
            Some((x0, x1, to)) if x > x0 => self.bpm + (to - self.bpm) * (x - x0) / (x1 - x0).max(1e-9),
            _ => self.bpm,
        }
    }
}

impl Song {
    /// The column whose tempo plays: the first tempo column not muted.
    pub fn tempo_col(&self) -> Option<usize> { self.tracks.iter().position(|t| t.is_tempo() && !t.mute) }

    /// The tempo column's voice in sequence slot `slot`.
    fn tempo_voice(&self, vi: usize, slot: usize) -> Option<&Voice> { self.patterns.get(*self.seq.get(slot)?)?.get(vi) }

    /// Walk the tempo through the bar of `slot` (16ths from its start to its end): `piece(x0, x1, bpm0, bpm1)` for each
    /// stretch, the tempo going straight from `bpm0` to `bpm1` (equal: held). `next`: the slot played after it (a ramp
    /// from its last point aims at that bar's first point). Returns the tempo entering `next`.
    pub fn tempo_bar(&self, slot: usize, next: Option<usize>, entering: TempoIn, mut piece: impl FnMut(f64, f64, f64, f64)) -> TempoIn {
        let full = time_of(self.slot_end(slot));
        let Some(vi) = self.tempo_col() else { piece(0.0, full, self.bpm, self.bpm); return TempoIn::hold(self.bpm) };
        let mut st = entering;
        let mut x = 0.0;
        // from `x` to `xe` as `st` says, then `st` is where it is at `xe`
        let mut run = |st: &mut TempoIn, x: &mut f64, xe: f64| {
            if xe <= *x { return; }
            match st.ramp {
                Some((x0, x1, to)) => {
                    if *x < x0 { let e = x0.min(xe); piece(*x, e, st.bpm, st.bpm); *x = e; }
                    if *x < xe && *x < x1 { let e = x1.min(xe); piece(*x, e, st.at(*x), st.at(e)); *x = e; }
                    if *x >= x1 { *st = TempoIn::hold(to); }
                    if *x < xe { piece(*x, xe, st.bpm, st.bpm); *x = xe; }
                }
                None => { piece(*x, xe, st.bpm, st.bpm); *x = xe; }
            }
        };
        let Some(v) = self.tempo_voice(vi, slot) else { run(&mut st, &mut x, full); return st };
        let first_next = || next.and_then(|n| self.tempo_voice(vi, n)).and_then(|v| v.points.iter().next()).map(|(k, p)| (time_of(*k) + full, p.val));
        let mut it = v.points.iter().filter(|(k, _)| **k < self.slot_end(slot)).peekable();
        while let Some((k, p)) = it.next() {
            let xi = time_of(*k);
            run(&mut st, &mut x, xi);
            let to = it.peek().map(|(k, q)| (time_of(**k), q.val)).or_else(first_next);
            let r = p.smooth.clamp(0, 100) as f64 / 100.0;
            st = TempoIn { bpm: p.val as f64, ramp: to.filter(|_| r > 0.0).map(|(xn, vn)| (xi + (xn - xi) * (1.0 - r), xn, vn as f64)) };
        }
        run(&mut st, &mut x, full);
        // what is still to come, counted from the next bar's start
        st.ramp = st.ramp.map(|(x0, x1, to)| (x0 - full, x1 - full, to));
        st
    }

    /// The tempo entering `slot` when the sequence is played in order from the start (a start, a jump, a loop back).
    pub fn tempo_entering(&self, slot: usize) -> TempoIn {
        let mut st = TempoIn::hold(self.bpm);
        if self.tempo_col().is_none() { return st; }
        for s in 0..slot.min(self.seq.len()) { st = self.tempo_bar(s, Some(s + 1), st, |_, _, _, _| {}); }
        st
    }

    /// The tempo at `t` (16ths) in the bar of `slot`, played in order from the start.
    pub fn tempo_at(&self, slot: usize, t: f64) -> f64 {
        let mut at = self.bpm;
        let next = (slot + 1 < self.seq.len()).then_some(slot + 1);
        self.tempo_bar(slot, next, self.tempo_entering(slot), |x0, x1, b0, b1| {
            if t >= x0 && t < x1 { at = b0 + (b1 - b0) * (t - x0) / (x1 - x0).max(1e-9); }
        });
        at
    }
}
