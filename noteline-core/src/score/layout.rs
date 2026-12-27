//! Where the score goes across: each bar's times spaced by how long they last (a 16th ~2 staff spaces, each doubling
//! ~1.34 times wider, as engravers space), room for accidentals and dots, the bars broken into systems that fill the
//! width (greedy, as a page of a score), each system stretched to the edge. Everything in staff spaces.

use super::Score;
use crate::model::{Tk, TK};

/// A bar placed in its system: its left and right edge and the x of each of its times (the note heads' left edge), and
/// `time`: where its time signature goes when its meter is another than the bar before's (2026-12-18).
#[derive(Clone, Debug, PartialEq)]
pub struct BarPlace { pub bar: usize, pub x0: f32, pub x1: f32, pub cols: Vec<(Tk, f32)>, pub time: Option<f32> }

impl BarPlace {
    /// The x of time `t` in the bar (between its times: in proportion).
    pub fn x_at(&self, t: Tk) -> f32 {
        let mut prev = (0, self.cols.first().map_or(self.x0, |c| c.1));
        for &(ct, cx) in &self.cols {
            if ct >= t { return if ct == prev.0 { cx } else { prev.1 + (cx - prev.1) * (t - prev.0) as f32 / (ct - prev.0) as f32 }; }
            prev = (ct, cx);
        }
        prev.1
    }
    /// Where the playhead is at time `t` of a bar `bar` long: through the bar's times as `x_at`, then on past the last
    /// one to `end` (the next bar's first note, so it crosses the barline without a jump; the last bar of a system: its
    /// barline), not stopping on the last note.
    pub fn play_x(&self, t: Tk, bar: Tk, end: Option<f32>) -> f32 {
        let Some(&(lt, lx)) = self.cols.last() else { return self.x0 };
        if t <= lt || bar <= lt { return self.x_at(t); }
        lx + (end.unwrap_or(self.x1) - lx) * ((t - lt) as f32 / (bar - lt) as f32).min(1.0)
    }
}

/// A system: its bars, how wide its start is (brace, clef, key, time signature), whether it shows the time signature.
#[derive(Clone, Debug, PartialEq)]
pub struct System { pub bars: Vec<BarPlace>, pub head: f32, pub time: bool }

const PAD_L: f32 = 1.3;
const ACC: f32 = 1.1;
const DOT: f32 = 0.6;
/// Room at a bar's end for the next bar's clef (drawn smaller), in staff spaces.
pub const CLEF_CHANGE: f32 = 2.4;
/// Room at a bar's start for a new time signature, in staff spaces.
pub const TIME_CHANGE: f32 = 2.6;

/// Does bar `i` change the meter (a time signature drawn at its start)?
pub fn time_change(score: &Score, i: usize) -> bool {
    i > 0 && score.bars.get(i).zip(score.bars.get(i - 1)).is_some_and(|(b, a)| (b.meter.num, b.meter.den) != (a.meter.num, a.meter.den))
}

/// How much room a time lasting `d` (written Tk) takes.
pub fn room(d: Tk) -> f32 { 2.0 * (d.max(TK / 8) as f32 / TK as f32).powf(0.42) }

/// A bar's times and the room each takes up to the next (and the bar's end), with accidentals and dots; a clef
/// change for the next bar is drawn at this one's end.
fn natural(score: &Score, i: usize) -> Vec<(Tk, f32, f32)> {
    let b = &score.bars[i];
    let change = score.bars.get(i + 1).is_some_and(|n| n.staves.iter().zip(&b.staves).any(|(x, y)| x.clef != y.clef));
    let mut times: Vec<Tk> = b.staves.iter().flat_map(|s| s.layers.iter().flat_map(|l| l.evs.iter().filter(|e| !e.whole_bar).map(|e| e.at))).collect();
    times.sort(); times.dedup();
    if times.is_empty() { times.push(0); }
    let n = times.len();
    times.iter().enumerate().map(|(i, &t)| {
        let next = times.get(i + 1).copied().unwrap_or(b.meter.bar);
        let evs = b.staves.iter().flat_map(|s| s.layers.iter().flat_map(|l| l.evs.iter().filter(move |e| e.at == t && !e.whole_bar)));
        let (mut acc, mut dot) = (0.0f32, 0.0f32);
        for e in evs {
            let k = e.heads.iter().filter(|h| h.acc.is_some()).count();
            if k > 0 { acc = acc.max(ACC + 0.7 * (k.min(3) - 1) as f32); }
            if e.dots > 0 { dot = dot.max(DOT * e.dots as f32); }
        }
        let gap = room(next - t) + dot + if i + 1 == n { 0.4 + if change { CLEF_CHANGE } else { 0.0 } } else { 0.0 };
        (t, acc, gap)
    }).collect()
}

/// A bar's natural width.
pub fn width(score: &Score, i: usize) -> f32 { PAD_L + if time_change(score, i) { TIME_CHANGE } else { 0.0 } + natural(score, i).iter().map(|c| c.1 + c.2).sum::<f32>() }

/// The start of a system: brace, clef, key signature, time signature (the first).
pub fn head(score: &Score, time: bool) -> f32 { 0.8 + 3.4 + score.key.fifths.unsigned_abs() as f32 * 1.0 + 0.6 + if time { 2.6 } else { 0.0 } }

/// The bars as systems `width` staff spaces wide (each at least one bar).
pub fn systems(score: &Score, width_sp: f32) -> Vec<Vec<usize>> {
    let mut out: Vec<Vec<usize>> = vec![];
    let mut cur: Vec<usize> = vec![]; let mut used = 0.0;
    for i in 0..score.bars.len() {
        let w = width(score, i);
        let avail = width_sp - head(score, out.is_empty());
        if !cur.is_empty() && used + w > avail { out.push(std::mem::take(&mut cur)); used = 0.0; }
        cur.push(i); used += w;
    }
    if !cur.is_empty() { out.push(cur); }
    out
}

/// A system of `bars`, stretched to `width_sp` (unless it is the last and short: then at its natural width).
pub fn place(score: &Score, bars: &[usize], width_sp: f32, first: bool, last: bool) -> System {
    let h = head(score, first);
    let nat: Vec<Vec<(Tk, f32, f32)>> = bars.iter().map(|&i| natural(score, i)).collect();
    let total: f32 = bars.iter().map(|&i| width(score, i)).sum();
    let mut k = ((width_sp - h) / total.max(1.0)).max(0.5);
    if last && k > 1.25 { k = 1.0; }
    let mut x = h;
    let mut out = vec![];
    for (bi, &i) in bars.iter().enumerate() {
        let x0 = x;
        let time = time_change(score, i).then(|| { let t = x + 0.6; x += TIME_CHANGE * k; t });
        x += PAD_L * k;
        let mut cols = vec![];
        for &(t, acc, gap) in &nat[bi] { x += acc * k; cols.push((t, x)); x += gap * k; }
        out.push(BarPlace { bar: i, x0, x1: x, cols, time });
    }
    System { bars: out, head: h, time: first }
}
