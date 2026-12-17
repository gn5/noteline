use super::*;


/// A time inside a bar, exact: `TK` a 16th. 63000 = 2520 × 25: it divides by 1 to 10, so every tick setting (1–9 a
/// beat) and every tuplet of up to ten over whole 16ths lands on a whole number, and 1 % of a whole note (a length
/// step) is one too (10080): times compare exactly, no tolerance.
pub type Tk = i64;
pub const TK: Tk = 63000;
/// A time as `Tk`: one already is; 16ths (a float, e.g. the song text's) go to the nearest.
/// A time as `Tk`, or as 16ths (a float: for drawing and playing, where a playhead moves between rows).
pub trait AsTk: Copy { fn tk(self) -> Tk; fn f16(self) -> f64; }
impl AsTk for Tk { fn tk(self) -> Tk { self } fn f16(self) -> f64 { self as f64 / TK as f64 } }
impl AsTk for f64 { fn tk(self) -> Tk { (self * TK as f64).round() as Tk } fn f16(self) -> f64 { self } }
pub fn key(t: impl AsTk) -> Tk { t.tk() }
/// From `Tk` to 16ths (for drawing and playing: seconds are floats anyway).
pub fn time_of(k: Tk) -> f64 { k as f64 / TK as f64 }
/// A whole note (100 % of a length).
pub const WHOLE: Tk = 16 * TK;
/// The longest a note can be: eight whole notes (a note held over several bars, as scores tie them).
pub const MAX_LEN: Tk = 8 * WHOLE;
/// A length in % of a whole note → `Tk`, and back.
pub fn len_of_pct(p: f64) -> Tk { (p / 100.0 * WHOLE as f64).round() as Tk }
pub fn pct_of_len(t: Tk) -> f64 { t as f64 * 100.0 / WHOLE as f64 }

/// Times from `t0` (rounded up to a tick) up to `end`, a tick (`grid`) apart.
pub fn grid_times(t0: Tk, end: Tk, grid: Tk) -> Vec<Tk> {
    let grid = grid.max(1);
    let mut t = ceil_to(t0, grid);
    let mut out = vec![];
    while t < end { out.push(t); t += grid; }
    out
}
/// `t` rounded up / to the nearest multiple of `g`.
pub fn ceil_to(t: Tk, g: Tk) -> Tk { (t + g - 1).div_euclid(g) * g }
pub fn round_to(t: Tk, g: Tk) -> Tk { (2 * t + g).div_euclid(2 * g) * g }
/// The `i`th of `n` equal rows from `t0` to `t1` (exact when the span divides, else to the nearest Tk).
pub fn split_at(t0: Tk, t1: Tk, n: u32, i: u32) -> Tk { let n = n.max(1) as i64; t0 + (2 * i as i64 * (t1 - t0) + n).div_euclid(2 * n) }
/// The furthest a nudge can go: what `exact` re-ticking may need on the coarsest grid (a tick a beat).
pub const NUDGE_LIMIT: Tk = 6 * TK;
/// The shortest row a division makes (a 50th of a 16th): dividing a span into more gives as many as fit.
pub const MIN_ROW: Tk = TK / 50;

/// Move the entries with times in [t0, t1) onto the nearest of `times` (a tie: the earlier).
pub(crate) fn snap_into<T: Clone>(map: &mut BTreeMap<Tk, T>, t0: Tk, t1: Tk, times: &[Tk]) {
    if times.is_empty() { return; }
    let moved: Vec<(Tk, T)> = map.range(t0..t1.max(t0)).map(|(k, n)| (*k, n.clone())).collect();
    for (k, _) in &moved { map.remove(k); }
    for (t, v) in moved {
        let best = times.iter().copied().fold(times[0], |p, x| if (x - t).abs() < (p - t).abs() { x } else { p });
        map.entry(best).or_insert(v);
    }
}
