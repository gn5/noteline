//! The score view (2026-12-14, the PLAY line's SCORE field): the song as a pianist's score over the lower half of the
//! pattern screen, one system of the bars around the cursor (systems broken as on a page: they turn whole), the cursor
//! and the playhead on it. The music (`score::Score`) and the spacing (`score::layout`) are worked out in the core;
//! this draws them with Bravura (`music.rs`): staff lines, brace, clefs, key and time signature, note heads, stems,
//! flags, beams, dots, accidentals, ledger lines, ties, rests and tuplet numbers.

use super::*;
use crate::music::{self, *};
use crate::score::layout::{self, BarPlace};
use crate::score::{Bar, Clef, Ev, Layer, Score};

const X0: f32 = VX0 - 14.0;
/// The panel starts under the top half of the pattern room (the pattern shows half its page above it).
const Y0: f32 = TOP + ROOM / 2.0 + 2.0;
const Y1: f32 = PLAY_Y - 14.0;
/// Logical pixels a staff space.
pub const SP: f32 = 9.0;
/// The gap between the two staves (top staff's bottom line to the bottom staff's top line), in staff spaces.
const GAP: f32 = 7.0;
const INK: Color = 0xe8e4dc;
const LINES: Color = 0x8c8a86;

/// What a layer's event is drawn with: its notes' x, stem up or down, the stem's end (y), the stem's x.
#[derive(Clone, Copy, Default)]
struct Stem { x: f32, up: bool, end: f32, sx: f32 }

/// `ink`: what the bars drew, as (staff, x, top, bottom) an event (its heads and its stem, so its beam too), for the
/// octave lines and the green words to keep clear of.
struct Ctx<'a> { score: &'a Score, sx: f32, tops: Vec<f32>, ink: std::cell::RefCell<Vec<(usize, f32, f32, f32)>> }

impl Ctx<'_> {
    fn y(&self, st: usize, clef: Clef, step: i32) -> f32 { self.tops[st] + 2.0 * SP - (step - clef.mid()) as f32 * SP / 2.0 }
    fn x(&self, sp_x: f32) -> f32 { self.sx + sp_x * SP }
    /// The height for something drawn over (`up`) / under staff `st` between two x: `y`, or further out where the music
    /// there reaches it (`room` = how far from it), never off the panel.
    fn clear(&self, st: usize, up: bool, (xa, xb): (f32, f32), y: f32, room: f32) -> f32 {
        let ink = self.ink.borrow();
        let near = ink.iter().filter(|i| i.0 == st && i.1 >= xa - 2.5 * SP && i.1 <= xb + 2.5 * SP);
        if up { near.fold(y, |y, i| y.min(i.2 - room)).max((Y0 + SP).min(y)) } else { near.fold(y, |y, i| y.max(i.3 + room)).min((Y1 - 0.7 * SP).max(y)) }
    }
}

pub(super) fn draw_score(c: &mut Canvas, app: &App, now: f64, playing: Option<(usize, f64)>) {
    let score = app.score_now();
    c.rect(X0, Y0, RIGHT - X0 + 8.0, Y1 - Y0, col::BG);
    if score.bars.is_empty() { return; }
    let sx = X0 + 12.0;
    let width_sp = (RIGHT - 6.0 - sx) / SP;
    let systems = layout::systems(&score, width_sp);
    let at_bar = playing.map_or(app.view_slot(), |p| p.0);
    let si = systems.iter().position(|s| s.contains(&at_bar)).unwrap_or(0);
    let sys = layout::place(&score, &systems[si], width_sp, si == 0, si + 1 == systems.len());
    let n = score.staves;
    let h = n as f32 * 4.0 * SP + (n as f32 - 1.0) * GAP * SP;
    let top = (Y0 + Y1) / 2.0 - h / 2.0;
    let tops: Vec<f32> = (0..n).map(|i| top + i as f32 * (4.0 + GAP) * SP).collect();
    let k = Ctx { score: &score, sx, tops, ink: Default::default() };
    let x_end = k.x(sys.bars.last().map_or(sys.head, |b| b.x1));
    // the bar number over each system
    c.text(&format!("{}", sys.bars[0].bar + 1), sx, top - 2.6 * SP, Face::R12, col::DIM, Align::Left);
    // staff lines
    for &t in &k.tops { for l in 0..5 { c.rect(sx, t + l as f32 * SP - STAFF_LINE * SP / 2.0, x_end - sx, STAFF_LINE * SP, LINES); } }
    // brace and the system's left line
    let bottom = k.tops[n - 1] + 4.0 * SP;
    if n > 1 { c.music(BRACE, sx - 0.9 * SP, bottom, (bottom - top) / 4.0, INK); }
    c.rect(sx, top, THIN_BAR * SP, bottom - top, INK);
    // clefs, key signature, time signature
    for st in 0..n {
        let (t, clef) = (k.tops[st], score.bars[sys.bars[0].bar].staves[st].clef);
        clef_glyph(c, clef, score.oct[st], sx + 0.8 * SP, t, SP);
        let fifths = score.key.fifths;
        const SHARPS: [i32; 7] = [38, 35, 39, 36, 33, 37, 34];
        const FLATS: [i32; 7] = [34, 37, 33, 36, 32, 35, 31];
        let low = if clef == Clef::Bass { 14 } else { 0 };
        for i in 0..fifths.unsigned_abs().min(7) as usize {
            let (glyph, step) = if fifths > 0 { (SHARP, SHARPS[i]) } else { (FLAT, FLATS[i]) };
            c.music(glyph, sx + (4.2 + i as f32) * SP, k.y(st, clef, step - low), SP, INK);
        }
        if sys.time {
            let x = sx + (4.6 + fifths.unsigned_abs() as f32) * SP;
            let m = score.bars[sys.bars[0].bar].meter;            // (the system's first bar's: bars have their own)
            time_digits(c, m.num, x, t + SP);
            time_digits(c, m.den, x, t + 3.0 * SP);
        }
    }
    // bars
    for (i, bp) in sys.bars.iter().enumerate() {
        let x1 = k.x(bp.x1);
        let last = bp.bar + 1 == score.bars.len();
        if last {
            c.rect(x1 - (THICK_BAR + 0.5) * SP, top, THIN_BAR * SP, bottom - top, INK);
            c.rect(x1 - THICK_BAR * SP, top, THICK_BAR * SP, bottom - top, INK);
        } else { c.rect(x1 - THIN_BAR * SP, top, THIN_BAR * SP, bottom - top, INK); }
        // a new meter: its time signature after the barline (2026-12-18, a meter per bar)
        if let Some(tx) = bp.time {
            let m = score.bars[bp.bar].meter;
            for &t in &k.tops { time_digits(c, m.num, k.x(tx), t + SP); time_digits(c, m.den, k.x(tx), t + 3.0 * SP); }
        }
        let next = sys.bars.get(i + 1);
        // the next bar's clef where it changes, smaller, before the barline (at a system's end too)
        if let Some(nb) = score.bars.get(bp.bar + 1) {
            for (st, (a, b)) in score.bars[bp.bar].staves.iter().zip(&nb.staves).enumerate() {
                // (left of a repeat's dots)
                let dots = if app.song.mark(bp.bar).end > 0 { 1.3 } else { 0.0 };
                if a.clef != b.clef { clef_glyph(c, b.clef, score.oct[st], x1 - (layout::CLEF_CHANGE + 0.1 + dots) * SP, k.tops[st], SP * 0.72); }
            }
        }
        draw_bar(c, &k, app, &score.bars[bp.bar], bp, next.map(|b| (&score.bars[b.bar], b)), x_end);
    }
    ottavas(c, &k, &score, &sys);
    let m = score.meter;
    extras(c, &k, app, &sys, m, top, bottom);
    // the cursor and the playhead: a line through the system at their time
    // (the cursor's line only while stopped: playing, follow puts the cursor on the playhead's notes, where its
    // line covered the playhead's at every bar's first note)
    if let Some(bp) = sys.bars.iter().find(|b| b.bar == app.view_slot() && playing.is_none()) {
        let x = k.x(bp.x_at(m.w(app.cur_t)));
        c.bar_a(x - 0.5, top - 2.0 * SP, 1.0, h + 4.0 * SP, pattern::CURSOR, 0.7);
    }
    if let Some((s, t)) = playing {
        if let Some(i) = sys.bars.iter().position(|b| b.bar == s) {
            let (bp, next) = (&sys.bars[i], sys.bars.get(i + 1).map(|n| n.x_at(0)));
            let x = k.x(bp.play_x(m.w((t * TK as f64) as Tk), score.bars[s].meter.bar, next));
            c.bar_a(x - 1.0, top - 2.0 * SP, 2.0, h + 4.0 * SP, col::CYAN, 0.7);
        }
    }
    let _ = now;
}

/// In green (the app's loop colour), over the system without taking room from it: the play locks (brackets through the
/// staves, in their own pale ice), the sequence's loop range (a line over its bars), the marks (repeat barlines, endings, Segno, Coda, To Coda,
/// Fine, D.C. / D.S.), key changes (a key fx, where it happens), the tempo (the song's at bar 1, a tempo column's points).
fn extras(c: &mut Canvas, k: &Ctx, app: &App, sys: &layout::System, m: crate::score::Meter, top: f32, bottom: f32) {
    // (heights over the top staff: the loop 6 spaces up, the endings 4.9, the words (keys, Segno, tempo) 2.7)
    let g = col::LOOP;
    let song = &app.song;
    // the line of words over the top staff (the bar number's, past it), higher where beams or an 8va line are in its way
    let row = |xa: f32, xb: f32| k.clear(0, true, (xa, xb), top - 2.7 * SP, 0.9 * SP);
    let place = |s: usize| sys.bars.iter().position(|b| b.bar == s);
    let x_of = |i: usize, t: Tk| k.x(sys.bars[i].play_x(m.w(t), k.score.bars[sys.bars[i].bar].meter.bar, None));
    // what each bar's line of words already holds from its left (so a key change or tempo goes after it)
    let mut taken: Vec<f32> = sys.bars.iter().map(|b| k.x(b.x0) + 0.4 * SP).collect();
    for (i, bp) in sys.bars.iter().enumerate() {
        let mk = song.mark(bp.bar);
        let (x0, x1) = (k.x(bp.x0), k.x(bp.x1));
        let dots = |c: &mut Canvas, x: f32| for &t in &k.tops { for y in [1.5, 2.5] { c.disc(x, t + y * SP, 0.22 * SP, g); } };
        if mk.start {
            c.rect(x0, top, THICK_BAR * SP, bottom - top, g);
            c.rect(x0 + 0.55 * SP, top, THIN_BAR * SP, bottom - top, g);
            dots(c, x0 + 0.98 * SP);
        }
        if mk.end > 0 {
            c.rect(x1 - THICK_BAR * SP, top, THICK_BAR * SP, bottom - top, g);
            c.rect(x1 - 0.71 * SP, top, THIN_BAR * SP, bottom - top, g);
            dots(c, x1 - 1.1 * SP);
            if mk.end > 2 { c.text(&format!("×{}", mk.end), x1, top - 1.1 * SP, Face::B9, g, Align::Right); }
        }
        if mk.ending != 0 {
            // the volta bracket: a hook down at its start, its passes ("1. 2."), open at the end unless the next bar
            // starts another ending
            let y = top - 4.9 * SP;
            let close = song.mark(bp.bar + 1).ending != 0 && i + 1 < sys.bars.len();
            c.bar(x0 + 0.2 * SP, y, x1 - x0 - 0.6 * SP, 1.5, g);
            c.bar(x0 + 0.2 * SP, y, 1.5, 1.6 * SP, g);
            if close { c.bar(x1 - 0.4 * SP - 1.5, y, 1.5, 1.6 * SP, g); }
            let t: String = (0..crate::model::MAX_TIMES).filter(|n| mk.ending & (1 << n) != 0).map(|n| format!("{}. ", n + 1)).collect();
            c.text(t.trim_end(), x0 + 0.7 * SP, y + 0.75 * SP, Face::B9, g, Align::Left);
        }
        let mut lx = taken[i];
        if mk.segno { c.music(SEGNO, lx, row(lx, lx + 2.0 * SP) + 0.9 * SP, 0.85 * SP, g); lx += 2.8 * SP; }
        if mk.coda { c.music(CODA, lx, row(lx, lx + 2.0 * SP) + 1.0 * SP, 0.85 * SP, g); lx += 3.0 * SP; }
        taken[i] = lx;
        // under the system at the bar's end, right aligned (where a printed score has them): To Coda, Fine, D.C. / D.S.
        let mut words = vec![];
        if mk.to_coda { words.push("To Coda"); }
        if mk.fine { words.push("Fine"); }
        words.push(match mk.jump {
            Jump::None => "", Jump::Dc => "D.C.", Jump::DcFine => "D.C. al Fine", Jump::DcCoda => "D.C. al Coda",
            Jump::Ds => "D.S.", Jump::DsFine => "D.S. al Fine", Jump::DsCoda => "D.S. al Coda",
        });
        let text = words.into_iter().filter(|w| !w.is_empty()).collect::<Vec<_>>().join(" · ");
        let y = k.clear(k.tops.len() - 1, false, (x1 - 0.3 * SP - c.measure(&text, Face::B11), x1), bottom + 2.6 * SP, 0.9 * SP);
        if !text.is_empty() { c.text(&text, x1 - 0.3 * SP, y, Face::B11, g, Align::Right); }
    }
    // key changes (a key fx on a note): its key, where it happens, after what the bar already has there
    let heard = !app.score_written;
    for (i, bp) in sys.bars.iter().enumerate() {
        let mut seen: Vec<(Tk, String)> = vec![];
        for vi in (0..song.tracks.len()).filter(|&v| song.tuned(v)) {
            let Some(v) = song.patterns.get(song.seq[bp.bar]).and_then(|p| p.get(vi)) else { continue };
            for (&t, n) in &v.notes {
                if !n.changes_tonality() { continue; }
                let (root, s) = song.tonality_at(bp.bar, vi, t);
                let root = root + if heard { song.shift_of(vi) } else { 0 };
                let name = format!("{} {}", ROOTS[root.rem_euclid(12) as usize], SCALE_SHORT.get(s).copied().unwrap_or(""));
                if !seen.iter().any(|(st, sn)| *st == t && *sn == name) { seen.push((t, name)); }
            }
        }
        seen.sort();
        for (t, name) in seen {
            let x = x_of(i, t).max(taken[i]);
            let w = c.measure(&name, Face::B11);
            c.text(&name, x, row(x, x + w), Face::B11, g, Align::Left);
            taken[i] = x + w + 0.6 * SP;
        }
    }
    // the tempo: the song's at its first bar; a tempo column's points where they change
    let mut marks: Vec<(usize, Tk, f64)> = vec![];
    if let Some(tc) = song.tempo_col() {
        let mut last = None;
        for s in 0..song.seq.len() {
            let Some(v) = song.patterns.get(song.seq[s]).and_then(|p| p.get(tc)) else { continue };
            for (&t, p) in &v.points {
                if last != Some(p.val) { marks.push((s, t, p.val as f64)); last = Some(p.val); }
            }
        }
    }
    if !marks.iter().any(|&(s, t, _)| s == 0 && t == 0) { marks.insert(0, (0, 0, song.tempo_at(0, 0.0))); }
    for (s, t, bpm) in marks {
        let Some(i) = place(s) else { continue };
        let x = x_of(i, t).max(taken[i]);
        let text = format!("= {}", bpm.round() as i64);
        // the beat the bpm counts: a quarter, in compound time (6/8) a dotted one, in 3/8 an eighth
        let dot = song.ticks.is_multiple_of(3);
        let eighth = !dot && k.score.meter.den == 8;
        let dx = if dot || eighth { 2.1 } else { 1.5 } * SP;
        let w = dx + c.measure(&text, Face::B11);
        let y = row(x, x + w);
        // (smaller where it had to go up, clear of the loop's line)
        let size = if y < top - 3.2 * SP { 0.6 } else { 0.8 } * SP;
        c.music(if eighth { MET_EIGHTH } else { MET_QUARTER }, x, y + 0.55 * SP, size, g);
        if dot { c.music(MET_DOT, x + 1.35 * size, y + 0.55 * SP, size, g); }
        c.text(&text, x + dx, y, Face::B11, g, Align::Left);
        taken[i] = x + w + 0.6 * SP;
    }
    // the sequence's loop range: a line over its bars, hooks down at its ends
    if let Some((a, b)) = song.loop_range {
        let y = top - 6.0 * SP;
        let shown: Vec<usize> = (0..sys.bars.len()).filter(|&i| (a..=b).contains(&sys.bars[i].bar)).collect();
        if let (Some(&f), Some(&l)) = (shown.first(), shown.last()) {
            let (xa, xb) = (k.x(sys.bars[f].x0), k.x(sys.bars[l].x1));
            c.bar(xa, y, xb - xa, 2.0, g);
            if sys.bars[f].bar == a { c.bar(xa, y, 2.0, 0.8 * SP, g); }
            if sys.bars[l].bar == b { c.bar(xb - 2.0, y, 2.0, 0.8 * SP, g); }
        }
    }
    // the play locks: a bracket through the staves at their time, its hooks inward (start →, end ←)
    for (lock, start) in [(app.player.lock_start, true), (app.player.lock_end, false)] {
        let Some((s, t)) = lock else { continue };
        let Some(i) = place(s) else { continue };
        let x = x_of(i, t);
        let (y0, y1) = (top - 1.2 * SP, bottom + 1.2 * SP);
        c.bar(x - 1.0, y0, 2.0, y1 - y0, col::PLAY_LOCK);
        let hx = if start { x - 1.0 } else { x + 1.0 - 0.8 * SP };
        c.bar(hx, y0, 0.8 * SP, 2.0, col::PLAY_LOCK);
        c.bar(hx, y1 - 2.0, 0.8 * SP, 2.0, col::PLAY_LOCK);
    }
}

/// A clef on a staff whose top line is at `top` (`sp`: smaller for a change inside a system).
/// `oct`: the staff written that many octaves higher than it sounds (its clef marked 8vb, two: 15mb; lower: 8va, 15ma).
fn clef_glyph(c: &mut Canvas, clef: Clef, oct: i8, x: f32, top: f32, sp: f32) {
    let i = (oct.clamp(-2, 2) + 2) as usize;
    match clef { Clef::Treble => c.music(G_CLEFS[i], x, top + 3.0 * SP, sp, INK), Clef::Bass => c.music(F_CLEFS[i], x, top + SP, sp, INK) }
}

/// The 8va / 8vb lines of a system: over each run of bars a staff writes an octave (two) away, its word at the run's
/// start, a dashed line on to its end and a hook there (none where it goes on into the next system); over the staff for
/// 8va / 15ma, under it for 8vb / 15mb, clear of the notes.
fn ottavas(c: &mut Canvas, k: &Ctx, score: &Score, sys: &layout::System) {
    for st in 0..score.staves {
        let mut i = 0;
        while i < sys.bars.len() {
            let o = score.bars[sys.bars[i].bar].staves[st].ott;
            if o == 0 { i += 1; continue; }
            let mut j = i;
            while j + 1 < sys.bars.len() && score.bars[sys.bars[j + 1].bar].staves[st].ott == o { j += 1; }
            let above = o < 0;
            // clear of the run's notes, stems and beams (and of the staff by two spaces)
            let t = k.tops[st];
            let span = (k.x(sys.bars[i].x0) + 2.5 * SP, k.x(sys.bars[j].x1) - 2.5 * SP);
            let y = k.clear(st, above, span, if above { t - 1.8 * SP } else { t + 5.8 * SP }, SP);
            let glyph = match o { -1 => OTTAVA_ALTA, -2 => QUINDICESIMA_ALTA, 1 => OTTAVA_BASSA, _ => QUINDICESIMA_BASSA };
            let x0 = k.x(sys.bars[i].x0) + 0.3 * SP;
            c.music(glyph, x0, y + 0.5 * SP, SP * 0.85, INK);
            // (the system's bars follow on in the song: a run that stops at its end goes on into the next system)
            let ends = score.bars.get(sys.bars[j].bar + 1).is_none_or(|n| n.staves[st].ott != o);
            let x1 = k.x(sys.bars[j].x1) - 0.6 * SP;
            let mut x = x0 + music::advance(glyph) * SP * 0.85 + 0.4 * SP;
            let ly = y;
            k.ink.borrow_mut().extend((0..=((x1 - x0) / SP) as usize).map(|i| (st, x0 + i as f32 * SP, ly - 0.7 * SP, ly + 0.7 * SP)));
            while x < x1 { c.rect(x, ly - 0.5, (0.6 * SP).min(x1 - x), 1.0, INK); x += 1.1 * SP; }
            if ends {
                c.rect(x1 - 0.5, if above { ly } else { ly - 0.8 * SP }, 1.0, 0.8 * SP, INK);
            }
            i = j + 1;
        }
    }
}

fn time_digits(c: &mut Canvas, v: u32, x: f32, y: f32) {
    let s = v.to_string();
    let w: f32 = s.chars().map(|d| music::advance(TIME_0 + d.to_digit(10).unwrap_or(0))).sum();
    let mut px = x + (1.9 - w) / 2.0 * SP;
    for d in s.chars() { let g = TIME_0 + d.to_digit(10).unwrap_or(0); c.music(g, px, y, SP, INK); px += music::advance(g) * SP; }
}

fn draw_bar(c: &mut Canvas, k: &Ctx, app: &App, bar: &Bar, bp: &BarPlace, next: Option<(&Bar, &BarPlace)>, x_end: f32) {
    for (st, sb) in bar.staves.iter().enumerate() {
        // two layers: a lower note a second (or less) from an upper one at the same time moves right
        let ups: Vec<(Tk, i32)> = if sb.layers.len() == 2 { sb.layers[0].evs.iter().filter(|e| !e.rest).flat_map(|e| e.heads.iter().map(move |h| (e.at, h.step))).collect() } else { vec![] };
        for (li, l) in sb.layers.iter().enumerate() {
            let shift = |e: &Ev| li == 1 && !e.rest && e.heads.iter().any(|h| ups.iter().any(|&(t, s)| t == e.at && (s - h.step).abs() <= 1 && s != h.step));
            draw_layer(c, k, app, st, sb.clef, l, bp, &shift);
            // ties on into the next bar
            for (ei, e) in l.evs.iter().enumerate() {
                for h in e.heads.iter().filter(|h| h.tie) {
                    let x = k.x(bp.x_at(e.at)) + HEAD_W * SP;
                    let up = tie_up(l, e, h.step, k, sb.clef);
                    let y = k.y(st, sb.clef, h.step);
                    let to = l.evs[ei + 1..].iter().find(|f| f.heads.iter().any(|g| g.midi == h.midi)).map(|f| k.x(bp.x_at(f.at)));
                    let to = to.or_else(|| next.and_then(|(nb, np)| nb.staves.get(st).and_then(|s| s.layers.iter().flat_map(|l| l.evs.first()).find(|f| f.at == 0 && f.heads.iter().any(|g| g.midi == h.midi)).map(|_| k.x(np.x_at(0))))));
                    let to = to.unwrap_or(x_end);
                    tie(c, x + 0.1 * SP, to - 0.15 * SP, y, up);
                }
            }
        }
    }
    let _ = app;
}

/// Does a tie on this head curve up (over the heads)? Away from the stem; in a chord, the upper half up.
fn tie_up(l: &Layer, e: &Ev, step: i32, k: &Ctx, clef: Clef) -> bool {
    let _ = k;
    if e.heads.len() > 1 { let mid = (e.heads[0].step + e.heads[e.heads.len() - 1].step) as f32 / 2.0; if (step as f32 - mid).abs() > 0.1 { return step as f32 > mid; } }
    // (two voices: the upper's ties over it, the lower's under it, clear of each other)
    l.up.unwrap_or(!stem_up(l, e, clef))
}

fn stem_up(l: &Layer, e: &Ev, clef: Clef) -> bool {
    if let Some(u) = l.up { return u; }
    // the note farthest from the middle line decides (the whole beam group's)
    let heads: Vec<i32> = match e.beam {
        Some(g) => l.evs.iter().filter(|f| f.beam == Some(g)).flat_map(|f| f.heads.iter().map(|h| h.step)).collect(),
        None => e.heads.iter().map(|h| h.step).collect(),
    };
    let (hi, lo) = (heads.iter().max().copied().unwrap_or(0) - clef.mid(), heads.iter().min().copied().unwrap_or(0) - clef.mid());
    hi.abs() < lo.abs() || (hi.abs() == lo.abs() && hi + lo < 0)
}

fn tie(c: &mut Canvas, x0: f32, x1: f32, y: f32, up: bool) {
    if x1 <= x0 + 1.0 { return; }
    let dir = if up { -1.0 } else { 1.0 };
    let y = y + dir * 0.55 * SP;
    let h = (0.25 * SP + 0.06 * (x1 - x0)).min(1.0 * SP);
    let n = 14;
    let pt = |i: usize| { let t = i as f32 / n as f32; (x0 + (x1 - x0) * t, y + dir * h * 4.0 * t * (1.0 - t)) };
    for i in 0..n {
        let (a, b) = (pt(i), pt(i + 1));
        let t = (i as f32 + 0.5) / n as f32;
        let lw = (music::TIE_MID * 4.0 * t * (1.0 - t) + 0.08) * SP;
        c.line(a.0, a.1, b.0, b.1, lw, INK);
    }
}

#[allow(clippy::too_many_arguments)]
fn draw_layer(c: &mut Canvas, k: &Ctx, app: &App, st: usize, clef: Clef, l: &Layer, bp: &BarPlace, shift: &dyn Fn(&Ev) -> bool) {
    let mid = k.tops[st] + 2.0 * SP;
    let ys = |e: &Ev| -> Vec<f32> { e.heads.iter().map(|h| k.y(st, clef, h.step)).collect() };
    // x and stems
    let mut stems: Vec<Stem> = l.evs.iter().map(|e| {
        let x = k.x(bp.x_at(e.at)) + if shift(e) { HEAD_W * SP } else { 0.0 };
        let up = stem_up(l, e, clef);
        let sx = if up { x + (HEAD_W - STEM / 2.0) * SP } else { x + STEM / 2.0 * SP };
        let y = ys(e);
        let (hi, lo) = (y.iter().copied().fold(f32::MAX, f32::min), y.iter().copied().fold(f32::MIN, f32::max));
        let len = 3.5 * SP + (e.value as f32 - 4.0).max(0.0) * 0.75 * SP;
        let end = if up { (hi - len).min(mid) } else { (lo + len).max(mid) };
        Stem { x, up, end, sx }
    }).collect();
    // beams: a line over (under) the group's stems, sloped with its ends a little, every stem at least 3¼ spaces
    let mut groups: Vec<(usize, usize)> = vec![];
    let mut i = 0;
    while i < l.evs.len() {
        if let Some(g) = l.evs[i].beam { let mut j = i; while j + 1 < l.evs.len() && l.evs[j + 1].beam == Some(g) { j += 1; } groups.push((i, j)); i = j + 1; } else { i += 1; }
    }
    let mut beam_lines: Vec<(usize, usize, f32, f32, bool)> = vec![];
    for &(a, z) in &groups {
        let up = stems[a].up;
        for s in &mut stems[a..=z] { s.up = up; s.sx = if up { s.x + (HEAD_W - STEM / 2.0) * SP } else { s.x + STEM / 2.0 * SP }; }
        let refy: Vec<f32> = (a..=z).map(|i| { let y = ys(&l.evs[i]); if up { y.iter().copied().fold(f32::MAX, f32::min) } else { y.iter().copied().fold(f32::MIN, f32::max) } }).collect();
        let (xa, xz) = (stems[a].sx, stems[z].sx);
        let ends = refy[refy.len() - 1] - refy[0];
        let inner_extreme = refy[1..refy.len() - 1].iter().any(|&y| if up { y < refy[0].min(refy[refy.len() - 1]) } else { y > refy[0].max(refy[refy.len() - 1]) });
        let slope = if inner_extreme || xz - xa < 1.0 { 0.0 } else { (ends * 0.5).clamp(-SP, SP) / (xz - xa) };
        let nb = l.evs[a..=z].iter().map(|e| e.value as i32 - 2).max().unwrap_or(1).max(1);
        let len = 3.25 * SP + (nb - 2).max(0) as f32 * 0.75 * SP;
        let mut c0 = if up { f32::MAX } else { f32::MIN };
        for (j, i) in (a..=z).enumerate() {
            let dx = stems[i].sx - xa;
            if up { c0 = c0.min(refy[j] - len - slope * dx).min(mid - slope * dx); } else { c0 = c0.max(refy[j] + len - slope * dx).max(mid - slope * dx); }
        }
        for s in &mut stems[a..=z] { s.end = c0 + slope * (s.sx - xa); }
        beam_lines.push((a, z, c0, slope, up));
    }
    let cur = app.view_slot() == bp.bar;
    let wt = k.score.meter.w(app.cur_t);
    for (i, e) in l.evs.iter().enumerate() {
        let s = stems[i];
        if e.rest { if !l.sparse { rest(c, k, st, l, e, bp, s.x); } continue; }
        {
            let y = ys(e);
            let (hi, lo) = (y.iter().copied().fold(f32::MAX, f32::min) - 0.5 * SP, y.iter().copied().fold(f32::MIN, f32::max) + 0.5 * SP);
            let (a, b) = if e.value == 0 { (hi, lo) } else { (hi.min(s.end), lo.max(s.end)) };
            k.ink.borrow_mut().push((st, s.sx, a, b));
        }
        let on = |vi: usize| cur && vi == app.cur_v && e.at <= wt && wt < e.at + e.span;
        let y = ys(e);
        // ledger lines
        let pos: Vec<i32> = e.heads.iter().map(|h| h.step - clef.mid()).collect();
        let w = if e.value == 0 { WHOLE_W } else { HEAD_W };
        let (pmax, pmin) = (pos.iter().copied().max().unwrap_or(0), pos.iter().copied().min().unwrap_or(0));
        let mut p = 6; while p <= pmax { leger(c, s.x, w, mid - p as f32 * SP / 2.0); p += 2; }
        let mut p = -6; while p >= pmin { leger(c, s.x, w, mid - p as f32 * SP / 2.0); p -= 2; }
        // heads (a second in a chord: the upper on the stem's right when up, the lower on its left when down)
        let mut prev: Option<i32> = None;
        let mut acc_x = s.x;
        for (hi, h) in e.heads.iter().enumerate() {
            let second = prev.is_some_and(|p| h.step - p == 1);
            let hx = if second && s.up { s.x + (HEAD_W - STEM) * SP } else { s.x };
            let hx = if hi + 1 < e.heads.len() && e.heads[hi + 1].step - h.step == 1 && !s.up && !second { s.x - (HEAD_W - STEM) * SP } else { hx };
            prev = if second { None } else { Some(h.step) };
            let glyph = match e.value { 0 => HEAD_WHOLE, 1 => HEAD_HALF, _ => HEAD_BLACK };
            c.music(glyph, hx, y[hi], SP, if on(h.vi) { pattern::CURSOR } else { INK });
            if let Some(a) = h.acc {
                let g = match a { -2 => DOUBLE_FLAT, -1 => FLAT, 1 => SHARP, 2 => DOUBLE_SHARP, _ => music::NATURAL };
                let ax = acc_x.min(hx) - (music::advance(g) + 0.25) * SP;
                c.music(g, ax, y[hi], SP, INK);
                acc_x = ax + 0.2 * SP;
            }
            // dots: in the space (a note on a line: the space above; a lower voice: below)
            for d in 0..e.dots {
                let on_line = (h.step - clef.mid()).rem_euclid(2) == 0;
                let dy = if on_line { if l.up == Some(false) { 0.5 } else { -0.5 } } else { 0.0 } * SP;
                // (past a flag that hangs down to it)
                let flag = if on_line && s.up && e.value >= 3 && e.beam.is_none() { 0.75 } else { 0.0 };
                c.music(DOT, hx + (w + 0.35 + flag + d as f32 * 0.6) * SP, y[hi] + dy, SP, INK);
            }
        }
        if e.value == 0 { continue; }
        // stem
        let (ya, yb) = if s.up { (y.iter().copied().fold(f32::MIN, f32::max) - STEM_UP_Y * SP, s.end) } else { (y.iter().copied().fold(f32::MAX, f32::min) + STEM_UP_Y * SP, s.end) };
        let sw = (STEM * SP).max(1.3);
        c.rect(s.sx - sw / 2.0, ya.min(yb), sw, (ya - yb).abs(), INK);
        // a flag when not beamed
        if e.value >= 3 && e.beam.is_none() {
            let f = (e.value - 3).min(3) as usize;
            c.music(if s.up { FLAG_UP[f] } else { FLAG_DOWN[f] }, s.sx - STEM * SP / 2.0, s.end, SP, INK);
        }
    }
    // the beams themselves
    for &(a, z, c0, slope, up) in &beam_lines {
        let xa = stems[a].sx;
        let yat = |x: f32| c0 + slope * (x - xa);
        let dir = if up { 1.0 } else { -1.0 };
        let level_y = |x: f32, lv: i32| yat(x) + dir * lv as f32 * (BEAM + BEAM_SPACING) * SP;
        let half = STEM * SP / 2.0;
        beam(c, stems[a].sx - half, stems[z].sx + half, level_y(stems[a].sx, 0), level_y(stems[z].sx, 0), up);
        let nbs: Vec<i32> = l.evs[a..=z].iter().map(|e| e.value as i32 - 2).collect();
        for lv in 1..nbs.iter().copied().max().unwrap_or(1) {
            for j in 0..nbs.len() {
                if nbs[j] <= lv { continue; }
                let i = a + j;
                if j + 1 < nbs.len() && nbs[j + 1] > lv {
                    beam(c, stems[i].sx - half, stems[i + 1].sx + half, level_y(stems[i].sx, lv), level_y(stems[i + 1].sx, lv), up);
                } else if j == 0 || nbs[j - 1] <= lv {
                    // a stub: to the right on the group's first note (or after a rest-like gap), else to the left
                    let (x0, x1) = if j == 0 { (stems[i].sx - half, stems[i].sx + 1.1 * SP) } else { (stems[i].sx - 1.1 * SP, stems[i].sx + half) };
                    beam(c, x0, x1, level_y(x0, lv), level_y(x1, lv), up);
                }
            }
        }
    }
    // tuplet numbers, over (under) the group on its stems' side
    for t in &l.tuplets {
        let (a, z) = (t.from, t.to.min(l.evs.len() - 1));
        let up = stems[a].up;
        let xm = (stems[a].x + stems[z].x + HEAD_W * SP) / 2.0;
        let ends: Vec<f32> = (a..=z).filter(|&i| !l.evs[i].rest).map(|i| stems[i].end).collect();
        let y = if up { ends.iter().copied().fold(mid - 2.5 * SP, f32::min) - 0.9 * SP } else { ends.iter().copied().fold(mid + 2.5 * SP, f32::max) + 1.9 * SP };
        let g = TUPLET_0 + t.num.min(9);
        c.music(g, xm - music::advance(g) * SP * 0.45, y, SP * 0.9, INK);
    }
}

fn beam(c: &mut Canvas, x0: f32, x1: f32, y0: f32, y1: f32, up: bool) {
    let t = BEAM * SP * if up { 1.0 } else { -1.0 };
    c.quad([(x0, y0), (x1, y1), (x1, y1 + t), (x0, y0 + t)], INK);
}

fn leger(c: &mut Canvas, x: f32, w: f32, y: f32) {
    c.rect(x - LEGER_EXT * SP, y - LEGER * SP / 2.0, (w + 2.0 * LEGER_EXT) * SP, LEGER * SP, INK);
}

fn rest(c: &mut Canvas, k: &Ctx, st: usize, l: &Layer, e: &Ev, bp: &BarPlace, x: f32) {
    let mid = k.tops[st] + 2.0 * SP;
    // a second voice's rests go up (stems up) or down out of the other's way
    let dy = match l.up { Some(true) => -2.0, Some(false) => 2.0, None => 0.0 } * SP;
    if e.whole_bar {
        let xm = (k.x(bp.x0) + k.x(bp.x1)) / 2.0 - music::advance(REST_WHOLE) * SP / 2.0;
        c.music(REST_WHOLE, xm, mid - SP + dy, SP, INK);
        return;
    }
    let (g, y) = match e.value { 0 => (REST_WHOLE, mid - SP), 1 => (REST_HALF, mid), 2 => (REST_QUARTER, mid), v => (REST_8TH + (v as u32 - 3).min(4), mid) };
    c.music(g, x, y + dy, SP, INK);
    for d in 0..e.dots { c.music(DOT, x + (music::advance(g) + 0.3 + d as f32 * 0.6) * SP, y + dy - 0.5 * SP, SP, INK); }
}
