use super::*;


#[derive(Clone, Debug, PartialEq)]
pub struct Split { pub t0: Tk, pub t1: Tk, pub n: u32 }

/// One column of one pattern: its rows (cursor stops) and what sits on them — notes in a note
/// column, points in a CC column. Every time is in `Tk` (exact: `TK` a 16th).
#[derive(Clone, Debug, PartialEq)]
pub struct Voice {
    pub rows: Vec<Tk>,
    pub splits: Vec<Split>,
    pub notes: BTreeMap<Tk, Note>,
    pub points: BTreeMap<Tk, Point>,
    /// Time spans [t0, t1) where this column is chained to the one on its left (a chord group): same
    /// rows, a trigger in one is a trigger in all, velocity / length / nudge / retrigger / chance shared.
    pub links: Vec<(Tk, Tk)>,
    /// Where the bar ends: 4 16ths a beat (16 in 4/4, 12 in 3/4: the song's meter).
    pub end: Tk,
    /// One tick of the song's grid (4 ticks a beat: a 16th; 3: 4/3 of one): new rows and "back to the grid" use it.
    pub grid: Tk,
    /// What a shorter bar hid (rows, notes, points, splits, links from `end` on, up to its own `end`): a longer bar
    /// brings it back.
    pub hidden: Option<Box<Voice>>,
}
pub(super) fn empty_voice(end: Tk, grid: Tk) -> Voice { Voice { rows: vec![], splits: vec![], notes: BTreeMap::new(), points: BTreeMap::new(), links: vec![], end, grid, hidden: None } }
/// Notes from `t0` to `t1` onto the ticks `times`, by where they are heard (time + nudge). `exact`: each keeps that
/// time, its nudge = how far it is from its tick (two on one tick: the later one takes the next nearest one, if free,
/// else a row of its own at its time, returned); else nudge 0 on the nearest tick (two on one: the earlier keeps it).
pub(super) fn place_notes(map: &mut BTreeMap<Tk, Note>, t0: Tk, t1: Tk, times: &[Tk], exact: bool) -> Vec<Tk> {
    let mut extra: Vec<Tk> = vec![];
    let mut moved: Vec<(Tk, Note)> = map.range(t0..t1.max(t0)).map(|(k, n)| (*k, n.clone())).collect();
    for (k, _) in &moved { map.remove(k); }
    // exact: the notes heard closest to a tick take theirs first (a note right on one never loses it to a nudged one)
    if exact {
        let off_tick = |k: Tk, n: &Note| { let h = k + n.off; times.iter().map(|t| (t - h).abs()).min().unwrap_or(Tk::MAX) };
        moved.sort_by_key(|(k, n)| (off_tick(*k, n), *k));
    }
    for (k, mut n) in moved {
        let heard = k + n.off;
        let mut by: Vec<Tk> = times.to_vec();
        by.sort_by_key(|t| ((t - heard).abs(), -t));           // halfway between two ticks: the later one
        let pick = if exact { by.iter().take(2).copied().find(|t| !map.contains_key(t) && (t - heard).abs() <= NUDGE_LIMIT) }
            else { by.first().copied() };
        let Some(t) = pick else {
            // exact, and no tick near it is free: a row of its own where it is heard (taken: the nearest free time,
            // nudged back), inside the bar (one on its end would never play) and on no other row
            let (lo, hi) = (t0.max(0), t1 - 1);
            let free = |r: Tk| r >= lo && r <= hi && !map.contains_key(&r) && !times.contains(&r) && !extra.contains(&r);
            let h0 = heard.clamp(lo, hi.max(lo));
            let Some(r) = (0..=(hi - lo).max(0) + 1).flat_map(|i| [h0 + i, h0 - i]).find(|r| free(*r)) else { map.entry(heard.clamp(t0.max(0), t1 - 1)).or_insert(n); continue };
            n.off = heard - r;
            map.insert(r, n); extra.push(r);
            continue
        };
        n.off = if exact { (heard - t).clamp(-NUDGE_LIMIT, NUDGE_LIMIT) } else { 0 };
        map.entry(t).or_insert(n);
    }
    extra
}
/// CC points onto the ticks `times`: on the nearest one, or (`exact`) a point between ticks keeps its time on a row of
/// its own (returned).
pub(super) fn place_points(map: &mut BTreeMap<Tk, Point>, t0: Tk, t1: Tk, times: &[Tk], exact: bool) -> Vec<Tk> {
    if !exact { snap_into(map, t0, t1, times); return vec![]; }
    map.range(t0..t1.max(t0)).map(|(k, _)| *k).filter(|t| !times.contains(t)).collect()
}
/// Spans in order, the touching / overlapping ones merged.
pub(super) fn merge_spans(mut s: Vec<(Tk, Tk)>) -> Vec<(Tk, Tk)> {
    s.sort();
    let mut merged: Vec<(Tk, Tk)> = vec![];
    for x in s { match merged.last_mut() { Some(l) if x.0 <= l.1 => l.1 = l.1.max(x.1), _ => merged.push(x) } }
    merged
}
impl Voice {
    /// Read from a damaged file: only what lies in [`from`, end), every note and point on a row (it would play and not be seen).
    pub(super) fn whole(&mut self, from: Tk) {
        let end = self.end;
        self.notes.retain(|k, _| *k >= from && *k < end);
        self.points.retain(|k, _| *k >= from && *k < end);
        if self.notes.keys().chain(self.points.keys()).any(|k| self.rows.binary_search(k).is_err()) {
            self.rows.extend(self.notes.keys().chain(self.points.keys()));
            self.rows.sort();
            self.rows.dedup();
        }
    }
    /// The links inside the bar, each once.
    pub(super) fn whole_links(&mut self) {
        for l in &mut self.links { *l = (l.0.max(0), l.1.min(self.end)); }
        self.links.retain(|l| l.1 > l.0);
        self.links = merge_spans(std::mem::take(&mut self.links));
    }
    /// The root in force at time `k`: `base` (the track's), changed by the last key fx up to `k`.
    pub fn root_at(&self, k: Tk, base: i32) -> i32 {
        self.notes.range(..=k).rev().find_map(|(_, n)| n.tonality_fx().0).unwrap_or(base)
    }
    /// The root and scale this column's key fx set up to and including `k` (None: to its end), over `acc` (each only where
    /// one sets it). Every tonality goes through here: `Song::tonality_entering` / `tonality_at`, the player's `Ton`.
    pub fn tonality_through(&self, k: Option<Tk>, acc: &mut (Option<i32>, Option<usize>)) {
        for n in self.notes.range(..=k.unwrap_or(Tk::MAX)).map(|(_, n)| n).filter(|n| !n.fx.is_empty()) {
            let (r, s) = n.tonality_fx();
            if r.is_some() { acc.0 = r; }
            if s.is_some() { acc.1 = s; }
        }
    }
    pub fn empty() -> Voice { Voice::bar(STEPS) }
    /// An empty voice of a bar `steps` 16ths long, one row per 16th.
    pub fn bar(steps: usize) -> Voice { Voice::grid_bar(steps as Tk * TK, TK) }
    /// An empty voice of a bar `end` long, a row every `grid`.
    pub fn grid_bar(end: Tk, grid: Tk) -> Voice { Voice { rows: grid_times(0, end, grid), ..empty_voice(end, grid) } }
    /// Make the bar `end` long. A shorter bar hides what is past it (`hidden`); a longer one brings back what
    /// was hidden there, and a row every tick where nothing was.
    pub fn set_end(&mut self, end: Tk) {
        let old = self.end;
        if end == old { return; }
        self.end = end;
        if end < old {
            // everything from `end` on goes into hidden (in front of what was hidden already)
            let mut h = self.hidden.take().map_or_else(|| empty_voice(old, self.grid), |b| *b);
            let past = |t: Tk| t >= end;
            h.rows.extend(self.rows.iter().copied().filter(|r| past(*r)));
            h.rows.sort();
            h.rows.dedup();
            for (k, n) in &self.notes { if past(*k) { h.notes.insert(*k, n.clone()); } }
            for (k, p) in &self.points { if past(*k) { h.points.insert(*k, *p); } }
            h.splits.extend(self.splits.iter().filter(|s| s.t0 >= end).cloned());
            h.links.extend(self.links.iter().filter(|l| l.1 > end).map(|l| (l.0.max(end), l.1)));
            self.rows.retain(|r| *r < end);
            if self.rows.is_empty() { self.rows.push(0); }
            self.notes.retain(|k, _| *k < end);
            self.points.retain(|k, _| *k < end);
            let cut: Vec<Split> = self.splits.iter().filter(|s| s.t1 > end).cloned().collect();
            self.splits.retain(|s| s.t1 <= end);
            // whole, for when the bar grows back (once: a part kept from an earlier cut is no new tuplet)
            for c in &cut { if !h.splits.iter().any(|x| x.t0 < c.t1 && x.t1 > c.t0) { h.splits.push(c.clone()); } }
            self.keep_parts(cut, end, Tk::MAX);                 // a tuplet the bar now cuts keeps the rows it still has
            self.links.retain(|(a, _)| *a < end);
            for l in &mut self.links { l.1 = l.1.min(end); }
            // only plain ticks hidden: nothing to keep (growing makes them again)
            let plain = h.notes.is_empty() && h.points.is_empty() && h.splits.is_empty() && h.links.is_empty();
            self.hidden = if plain { None } else { Some(Box::new(h)) };
        } else {
            // back from hidden what is now inside the bar; ticks where nothing was hidden
            let covered = self.hidden.as_ref().map_or(old, |h| h.end.min(end));
            if let Some(h) = self.hidden.as_mut() {
                let inside = |t: Tk| t < end;
                self.rows.extend(h.rows.iter().copied().filter(|r| inside(*r)));
                h.rows.retain(|r| !inside(*r));
                let ks: Vec<Tk> = h.notes.keys().copied().filter(|k| inside(*k)).collect();
                for k in ks { if let Some(n) = h.notes.remove(&k) { self.notes.insert(k, n); } }
                let ks: Vec<Tk> = h.points.keys().copied().filter(|k| inside(*k)).collect();
                for k in ks { if let Some(p) = h.points.remove(&k) { self.points.insert(k, p); } }
                for s in h.splits.iter().filter(|s| s.t1 <= end) {
                    // whole again: in place of the part the shorter bar kept
                    self.splits.retain(|x| !(x.t0 < s.t1 && x.t1 > s.t0));
                    self.splits.push(s.clone());
                }
                self.splits.sort_by_key(|s| s.t0);
                h.splits.retain(|s| s.t1 > end);
                for l in &h.links { if l.0 < end { self.links.push((l.0, l.1.min(end))); } }
                h.links = h.links.iter().filter(|l| l.1 > end).map(|l| (l.0.max(end), l.1)).collect();
                if h.notes.is_empty() && h.points.is_empty() && h.splits.is_empty() && h.links.is_empty() { self.hidden = None; }
            }
            for s in grid_times(covered.max(old), end, self.grid) { if !self.rows.contains(&s) { self.rows.push(s); } }
            self.rows.sort();
            self.rows.dedup();
            self.links = merge_spans(std::mem::take(&mut self.links));
        }
    }
    /// Onto a new tick grid (`grid` a tick): a row every tick, each note and point onto the nearest tick (two on
    /// one: the earlier stays), nudges as they were, tuplets gone, links onto ticks. What is hidden too.
    pub fn regrid(&mut self, grid: Tk, exact: bool) {
        self.grid = grid;
        let times = grid_times(0, self.end, grid);
        let mut rows = times.clone();
        rows.extend(place_notes(&mut self.notes, 0, self.end, &times, exact));
        rows.extend(place_points(&mut self.points, 0, self.end, &times, exact));
        rows.sort();
        rows.dedup();
        self.rows = rows;
        self.splits.clear();
        let end = self.end;
        let round = |l: &[(Tk, Tk)], end: Tk| merge_spans(l.iter().map(|(a, b)| (round_to(*a, grid).min(end), round_to(*b, grid).min(end))).filter(|(a, b)| b > a).collect());
        self.links = round(&self.links, end);
        if let Some(h) = self.hidden.as_mut() {
            let first = h.rows.first().copied().unwrap_or(self.end).min(self.end);
            let start = ceil_to(first, grid);
            let times = grid_times(start, h.end, grid);
            if !times.is_empty() {
                let mut rows = times.clone();
                rows.extend(place_notes(&mut h.notes, first, h.end, &times, exact));
                rows.extend(place_points(&mut h.points, first, h.end, &times, exact));
                rows.sort();
                rows.dedup();
                h.rows = rows;
            } else {
                h.rows = times;
            }
            h.splits.clear();
            h.grid = grid;
            let end = h.end;
            h.links = round(&h.links, end);
        }
    }
    pub fn from_steps(notes: &[(usize, Note)]) -> Voice {
        let mut v = Voice::empty();
        for (s, n) in notes { v.notes.insert(*s as Tk * TK, n.clone()); }
        v
    }
    /// Points at (16ths, value, smooth).
    pub fn from_points(points: &[(f64, i32, i32)]) -> Voice {
        let mut v = Voice::empty();
        for (t, val, smooth) in points { v.points.insert(key(*t), Point { val: *val, smooth: *smooth }); }
        v
    }
    /// Is time `t` inside one of the spans where this column is chained to its left neighbour?
    pub fn linked_at(&self, t: Tk) -> bool { self.links.iter().any(|(a, b)| t >= *a && t < *b) }
    /// A note just placed at key `k` plays legato: in a tuplet it lasts its row (it touches the next one); it never
    /// runs into the next note; and the note before it, if it reached past it, now ends right where it starts.
    /// (ALT+C+arrows makes overlapping holds on purpose.)
    pub fn place_len(&mut self, k: Tk) {
        let Some(r) = self.rows.iter().position(|x| *x == k) else { return };
        let in_split = self.splits.iter().any(|s| k >= s.t0 && k < s.t1);
        let row_len = self.row_end(r) - k;
        let next = self.notes.range(k + 1..).next().map(|(nk, nn)| nk + nn.off);
        let prev = self.notes.range(..k).next_back().map(|(pk, pn)| (*pk, pk + pn.off));
        if let Some(n) = self.notes.get_mut(&k) {
            if in_split { n.len = row_len; }
            if let Some(nt) = next { n.len = n.len.min((nt - k - n.off).max(0)); }
        }
        let start = k + self.notes.get(&k).map_or(0, |n| n.off);
        if let Some((pk, pt)) = prev {
            if let Some(p) = self.notes.get_mut(&pk) {
                if pt + p.len > start { p.len = (start - pt).max(0); }
            }
        }
    }
    /// Turn the link on or off over [t0, t1), keeping the rest of the spans (merged, in order).
    pub fn set_link(&mut self, t0: Tk, t1: Tk, on: bool) {
        let mut out: Vec<(Tk, Tk)> = vec![];
        for (a, b) in self.links.drain(..) {
            if b <= t0 || a >= t1 { out.push((a, b)); continue; }
            if a < t0 { out.push((a, t0)); }
            if b > t1 { out.push((t1, b)); }
        }
        if on { out.push((t0, t1)); }
        self.links = merge_spans(out);
    }
    pub fn row_end(&self, r: usize) -> Tk { if r + 1 < self.rows.len() { self.rows[r + 1] } else { self.end } }
    pub fn note_at_row(&self, r: usize) -> Option<&Note> { self.rows.get(r).and_then(|t| self.notes.get(t)) }
    pub fn note_at_row_mut(&mut self, r: usize) -> Option<&mut Note> {
        let t = *self.rows.get(r)?;
        self.notes.get_mut(&t)
    }
    pub fn point_at_row(&self, r: usize) -> Option<&Point> { self.rows.get(r).and_then(|t| self.points.get(t)) }
    pub fn point_at_row_mut(&mut self, r: usize) -> Option<&mut Point> {
        let t = *self.rows.get(r)?;
        self.points.get_mut(&t)
    }
    /// The row closest to `t` (a tie: the earlier).
    pub fn nearest_row(&self, t: Tk) -> usize {
        let mut best = 0;
        for (i, rt) in self.rows.iter().enumerate() { if (rt - t).abs() < (self.rows[best] - t).abs() { best = i; } }
        best
    }
    /// The row holding time `t` (the last one starting at or before it).
    pub fn row_of(&self, t: Tk) -> usize { self.rows.iter().rposition(|r| *r <= t).unwrap_or(0) }

    /// The CC curve at time `t` (16ths, any fraction: playback samples it), 0..=127, or None without points. Between
    /// two points the line goes from one to the next, shaped by the first one's `smooth`; it wraps around the bar
    /// (after the last point it heads for the first one, a bar later), so a pattern loops like an LFO.
    pub fn cc_at(&self, t: f64) -> Option<f64> {
        // (no list made: the player asks this on the audio thread)
        fn pt<'a>((k, p): (&Tk, &'a Point)) -> (f64, &'a Point) { (time_of(*k), p) }
        let (first, last) = (pt(self.points.iter().next()?), pt(self.points.iter().next_back()?));
        if self.points.len() == 1 { return Some(first.1.val as f64); }
        let end = time_of(self.end);
        // the last point at or before t, and the one after it (round the bar's end to the first)
        let lim = ((t + 1e-9) * TK as f64).floor() as Tk;
        let (a, b) = match self.points.range(..=lim).next_back().map(pt) {
            None => ((last.0 - end, last.1), first),
            Some(a) => match self.points.range(lim + 1..).next().map(pt) { Some(b) => (a, b), None => (last, (first.0 + end, first.1)) },
        };
        let u = ((t - a.0) / (b.0 - a.0).max(1e-9)).clamp(0.0, 1.0);
        let s = a.1.smooth.clamp(0, 100) as f64 / 100.0;
        let shaped = u + (u * u * (3.0 - 2.0 * u) - u) * s;      // straight → smoothstep
        Some(a.1.val as f64 + (b.1.val - a.1.val) as f64 * shaped)
    }

    /// Replace rows a..=b with n equal rows over the same time span (n = 0: back to the song's tick grid).
    /// Notes and points inside the span move to the nearest new row.
    pub fn resplit(&mut self, a: usize, b: usize, n: u32) {
        let t0 = self.rows[a];
        let t1 = self.row_end(b);
        let n = n.min(((t1 - t0) / MIN_ROW).max(1) as u32);    // no row shorter than MIN_ROW: fewer, then
        let mut times: Vec<Tk> = if n == 0 {
            let g = self.grid.max(1);
            let mut t = vec![];
            if t0 % g != 0 { t.push(t0); }
            t.extend(grid_times(t0, t1, g));
            t
        } else {
            (0..n).map(|i| split_at(t0, t1, n, i)).collect()
        };
        times.dedup();
        snap_into(&mut self.notes, t0, t1, &times);
        snap_into(&mut self.points, t0, t1, &times);
        let mut rows: Vec<Tk> = self.rows[..a].to_vec();
        rows.extend(times);
        rows.extend_from_slice(&self.rows[b + 1..]);
        self.rows = rows;
        let over: Vec<Split> = self.splits.iter().filter(|s| !(s.t1 <= t0 || s.t0 >= t1)).cloned().collect();
        self.splits.retain(|s| s.t1 <= t0 || s.t0 >= t1);
        self.keep_parts(over, t0, t1);                          // a tuplet split in part keeps its rows outside
        if n >= 2 { self.splits.push(Split { t0, t1, n }); }
        self.splits.sort_by_key(|s| s.t0);
    }

    /// Divide exactly [t0, t1) into n equal rows (0: back to the ticks): a row that runs into the span from before
    /// it, or on past its end, is cut there first, so every column gets the same division of the same time.
    pub fn divide(&mut self, t0: Tk, t1: Tk, n: u32) {
        let t1 = t1.min(self.end);
        if t1 <= t0 { return; }
        for t in [t0, t1] { self.cut_row_at(t); }
        let inside = |t: &Tk| *t >= t0 && *t < t1;
        let (Some(a), Some(b)) = (self.rows.iter().position(inside), self.rows.iter().rposition(inside)) else { return };
        self.resplit(a, b, n);
    }
    /// A row boundary at `t` (inside the bar): the row it falls in is cut in two, its note staying on the first part.
    pub(super) fn cut_row_at(&mut self, t: Tk) {
        if t <= 0 || t >= self.end || self.rows.contains(&t) { return; }
        let i = self.rows.iter().position(|r| *r > t).unwrap_or(self.rows.len());
        self.rows.insert(i, t);
        let over: Vec<Split> = self.splits.iter().filter(|s| s.t0 < t && s.t1 > t).cloned().collect();
        self.splits.retain(|s| !(s.t0 < t && s.t1 > t));
        self.keep_parts(over, t, t);
    }
    /// What is left of `old` tuplets outside [t0, t1): each side keeps its bracket where its rows are still
    /// equal (two or more of them).
    pub(super) fn keep_parts(&mut self, old: Vec<Split>, t0: Tk, t1: Tk) {
        for sp in old {
            for (a, b) in [(sp.t0, t0.min(sp.t1)), (t1.max(sp.t0), sp.t1)] {
                if b <= a { continue; }
                let rows: Vec<Tk> = self.rows.iter().copied().filter(|r| *r >= a && *r < b).collect();
                if rows.len() < 2 || rows[0] != a { continue; }
                let n = rows.len() as u32;
                if rows.iter().enumerate().all(|(i, r)| (r - split_at(a, b, n, i as u32)).abs() <= 1) {
                    self.splits.push(Split { t0: a, t1: b, n });
                }
            }
        }
    }
}


impl Voice {
    /// A pedal's value at `t` (16ths): the last point at or before it holds (no glide, no wrap round the bar);
    /// None before the bar's first point (the pedal stays as it was).
    pub fn step_at(&self, t: f64) -> Option<i32> {
        let lim = ((t + 1e-9) * TK as f64).floor() as Tk;
        self.points.range(..=lim).next_back().map(|(_, p)| p.val)
    }
}

/// The chord group column `vi` is in at time `t` among a pattern's `voices`: first..=last, each chained to its left
/// neighbour then (just `vi` when it is in none). The player, the edits and the song's rule all ask this.
pub fn group_at(voices: &[Voice], vi: usize, t: Tk) -> (usize, usize) {
    let (mut a, mut b) = (vi, vi);
    while a > 0 && voices[a].linked_at(t) { a -= 1; }
    while b + 1 < voices.len() && voices[b + 1].linked_at(t) { b += 1; }
    (a, b)
}
