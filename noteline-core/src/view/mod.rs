//! Draws the whole screen into a `Canvas`. Layout and colours match the browser prototype.

use crate::app::*;
use crate::canvas::{Align, Canvas, Color, Face};
use crate::model::*;
use crate::player::PlayMode;
use crate::library::{self, EntryKind, Sort};

mod aufx;       // an Audio Unit effect's own SOUNDS page: its face drawn, its settings
mod flow;       // the SOUNDS page's flow page: the sound's blocks in the engine's order
mod helppage;   // the help pages: keys, the drawn controller, its combos
mod pages;      // the tracks, files, SOUNDS (Audio Units), SETUP and MIXER pages
mod pattern;    // the pattern: columns, bars, overview, drum grid, CC curves, the cursor
mod play;       // the PLAY line, its icons and the tempo
mod popup;      // popups, the fx map, the controller menu and crosses
mod touches;    // the pattern's drawn touches: the beats' triangles, the ray, the cursor's corners, the felt
mod status;     // the status line, text helpers, the piano
mod strip;      // the left strip: SEQ, views list, layout / settings / page maps
mod viz;        // the SOUNDS page's drawings: envelopes, filters, waves, LFOs, effects
mod multi;      // the multi sound: its MULTI row, its drawings, the multisample browser
mod capture;    // the SAMPLE page: an instrument captured as a multisample
mod own;        // the EWI page's browser of the app's own sounds
mod rigs;       // the EWI and SL88 pages: the rig each plays, what it does now
mod rhythm;     // the RHY page: one-bar drum programs and their chain
mod score;      // the score view: the song as a pianist's score over the lower half (SCORE)
mod sessions;   // the sessions page: a panel over the page that is up
mod marks;      // the sequence's marks: repeat signs, endings, Segno, Coda, D.C. / D.S., the marks map
use marks::*;
use helppage::*;
pub use pages::*;
pub use pattern::*;
use play::*;
pub use popup::*;
pub use status::*;
pub use strip::*;

pub const W: usize = 1280;   // 16:9
pub const H: usize = 720;
const TOP: f32 = 75.0;
/// A row's height at its default size (16 rows fill the room for a bar).
const ROW: f32 = 30.0;
/// The room a bar has: 16 rows.
const ROOM: f32 = 16.0 * ROW;
/// The bar being drawn, from the song (or a voice): its length in 16ths (4 a beat: 16 in 4/4, 12 in 3/4) and its
/// ticks a beat, and from them where every time sits on screen.
/// `bar` is what the screen spans: one bar, or several one under the other (the columns layout's BARS field, `one` each),
/// or half of that with the score on (`half_page`); `room` the height it has (16 rows, or 8 over the score).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Geo { bar: f64, ticks: u32, one: f64, room: f32 }
impl Geo {
    pub fn of(song: &Song) -> Geo { let bar = time_of(song.bar_end()); Geo { bar, ticks: song.ticks.clamp(1, 9), one: bar, room: ROOM } }
    /// The bar of slot `s` (its own meter).
    pub fn slot(song: &Song, s: usize) -> Geo { let bar = time_of(song.slot_end(s)); Geo { bar, ticks: song.ticks.clamp(1, 9), one: bar, room: ROOM } }
    /// The pattern screen: as many bars as it shows (`bars_on_screen`).
    pub fn screen(app: &App) -> Geo {
        let g = Geo::slot(&app.song, app.view_slot());
        match half_page(app) {
            Some((a, b)) => Geo { bar: time_of(b - a), room: ROOM / 2.0, ..g },
            // the bars shown, each in its own meter (the seam view: the halves of two)
            None => Geo { bar: time_of(screen_pieces(app).iter().map(|p| p.3 + p.2 - p.1).max().unwrap_or(app.song.bar_end())), ..g },
        }
    }
    /// What `pieces` span (a cell of the bars view or the overview: its own bars, each in its own meter).
    pub(super) fn span(app: &App, pieces: &[Piece]) -> Geo {
        let bar = time_of(pieces.iter().map(|p| p.3 + p.2 - p.1).max().unwrap_or(app.song.bar_end()));
        Geo { bar, ..Geo::slot(&app.song, pieces.first().and_then(|p| p.0).unwrap_or(app.view_slot())) }
    }
    /// A voice carries its bar too (its end and tick are the song's; a shown voice of several bars: their span).
    /// A voice in a room of `room` px (16 rows; 8 over the score).
    fn of_voice_in(v: &Voice, room: f32) -> Geo { Geo { room, ..Geo::of_voice(v) } }
    pub fn of_voice(v: &Voice) -> Geo { let bar = time_of(v.end); Geo { bar, ticks: ((4 * TK) / v.grid.max(1)).clamp(1, 9) as u32, one: bar, room: ROOM } }
    fn bar_len(self) -> f64 { self.bar }
    fn ticks(self) -> u32 { self.ticks }
    /// One tick, in 16ths.
    fn grid(self) -> f64 { 4.0 / self.ticks as f64 }
    /// How many ticks the bar has.
    fn n_ticks(self) -> usize { (self.bar / self.grid()).round() as usize }
    /// Pixels a 16th: a tick keeps its default height (fewer than 16 ticks: the bar sits in the middle of the room);
    /// more than 16 ticks squeeze into the room 16 take.
    fn sp(self) -> f32 { if self.n_ticks() as f32 * ROW <= self.room + 0.5 { ROW / self.grid() as f32 } else { self.room / self.bar as f32 } }
    /// The bar's top: a shorter bar sits in the middle of the room.
    fn top(self) -> f32 { TOP + (self.room - self.bar_px()) / 2.0 }
    fn bar_px(self) -> f32 { self.bar as f32 * self.sp() }
    /// A tick's height on screen.
    fn row_h(self) -> f32 { self.sp() * self.grid() as f32 }
    fn bottom(self) -> f32 { self.top() + self.bar_px() }
    /// The seam view's cut in a bar: on a tick (an odd count: the shorter part first), and where it shows on screen
    /// (the top part is the bar from `half` on, the bottom one the next bar up to `half`).
    /// One tick a bar: no cut on a tick, the cursor's bar whole.
    fn half(self) -> f64 { (self.n_ticks() / 2) as f64 * self.grid() }
    fn split(self) -> f64 { self.bar - self.half() }
    /// The y of a time on the dot line.
    pub fn time_y(self, t: impl AsTk) -> f32 { self.top() + t.f16() as f32 * self.sp() }
}
/// x of the first column on screen, and the distance between columns.
const VX0: f32 = 150.0;
const VX_SP: f32 = 160.0;
const RX: f32 = 22.0;
/// The sequence sits left of the columns, the views list, the layout map and (on the pattern screen) the page map under it.
const SEQ_X: f32 = STRIP_L - 19.0;
const RIGHT: f32 = W as f32 - 24.0;
/// The pages (tracks, files, sounds, mixer, setup) draw right of the left strip: their x is shifted by this.
const PAGE_OX: f32 = 112.0;
/// The right edge in the canvas's own x (a page's is nearer).
fn right(c: &Canvas) -> f32 { RIGHT - c.ox }
/// The PLAY fields: one line between the columns and the piano.
pub const PLAY_Y: f32 = 582.0;
/// Where the PLAY line starts: under the first column's dots (the controller's edit step, when shown, there and PLAY right of it).
pub const PLAY_X: f32 = VX0 - 4.0;
const STEP_W: f32 = 64.0;
const SEQ_SP: f32 = 22.0;
/// The left strip: its left edge (the page margin), a map row's height, and under the sequence four blocks, each with a
/// small dim label over it and one gap between them, from the bottom up: PAGES (the page map, its last row on the PLAY
/// line), SETTINGS (HELP FILE SET), LAYOUT, VIEWS. The three maps share one grid of columns (`MAP_CW` wide, from `MAP_X`).
const STRIP_L: f32 = 24.0;
const MAP_CH: f32 = 14.0;
const MAP_CW: f32 = 38.0;
const MAP_X: f32 = STRIP_L - 7.0;
/// A block's label sits this far over its top row; blocks are this far apart (label to the row over it).
const LABEL_UP: f32 = 12.0;
const BLOCK_GAP: f32 = 14.0;
/// From a block's top row up to the last row of the block over it.
const BLOCK_STEP: f32 = LABEL_UP + BLOCK_GAP + 12.0;
const MAP_Y: f32 = PLAY_Y - 2.0 * MAP_CH;
/// HELP FILE SET: a block over the page map's top row (SND).
const UTIL_Y: f32 = MAP_Y - BLOCK_STEP;
const LAYOUT_Y: f32 = UTIL_Y - BLOCK_STEP - 2.0 * MAP_CH;
const VIEWS_BOTTOM: f32 = LAYOUT_Y - BLOCK_STEP;
/// Without the sounds the page map has no SND row: the blocks over it come down a row.
fn strip_dy(app: &App) -> f32 { app.map_cells().iter().map(|c| c.2).min().unwrap_or(0) as f32 * MAP_CH }

/// Slots the SEQ list shows (a longer song scrolls, with a bar beside it): as many as fit over the VIEWS label.
const SEQ_ROWS: usize = 11;
const MIN_GAP: f32 = 18.0;
/// Where a note's degree starts, right of its column's rows line (room for a +/- in front of it).
const NOTE_X: f32 = 42.0;
/// Where a note's fx start, right of the note.
const FX_X: f32 = 83.0;
const FX_GAP: f32 = 4.0;
/// Width of a column right of its rows line (the next column's tuplet bracket and dots follow).
const COL_W: f32 = 116.0;
/// A CC column's value axis: 0 at CC_X0, 127 at CC_X1 (from the column's rows line).
const CC_X0: f32 = 12.0;
const CC_X1: f32 = 112.0;

pub mod col {
    use super::Color;
    pub const BG: Color = 0x000000;
    pub const TEXT: Color = 0xededed;
    pub const DIM: Color = 0x9a9a9a;
    pub const FAINT: Color = 0x3d3d3d;
    pub const CYAN: Color = 0x35d0d0;
    pub const LOOP: Color = 0x5fbf7a;
    /// The play locks' brackets: apart from the beats' green under them (they were `LOOP` too).
    pub const PLAY_LOCK: Color = 0xcfe8ff;
    pub const MARK: Color = 0xe6d3a3;   // the sequence's marks: score ink
    pub const LEN: Color = 0xd98a3a;
    pub const VEL_ON: Color = 0xe6e6e6;
    pub const OCT: Color = 0x8f7fc4;   // a step under the degree: read the degree first
    pub const NAME: Color = 0xd9cfb8;  // a note's name as heard (NOTES): a warm white, apart from the degrees' colours
    /// The ring at the true time of a note off the grid.
    pub const LINK: Color = 0xcfcfcf;
    pub const BOX_DIM: Color = 0x4a4a4a;
    /// The dot of the tick closest to such a note, when no beat is there.
    pub const TICK: Color = 0x686868;
    pub const QUARTER: Color = 0xe8c547;
    /// Unlit velocity cells, and the rows of an empty step (faint; brighter near the cursor).
    pub const VEL_OFF: Color = 0x2a2a2a;
    pub const ROW: Color = 0x1a1a1a;
    /// Piano keys: calm, so the notes on them are what you see.
    pub const KEY_WHITE: Color = 0xb4b2ac;
    pub const KEY_BLACK: Color = 0x101010;
    /// The ground of a light key whose note comes next.
    pub const KEY_NEXT: Color = 0x141414;
    /// The rigs (the EWI brass, the SL88 a cool grey blue): none of the song's channels.
    pub const RIG: [Color; crate::rig::RIGS] = [0xd8b26e, 0x9fb4d6];
    /// One colour per MIDI channel (a column keeps its colour when it moves).
    pub const TRACK: [Color; 16] = [0x5aa9ff, 0xff6fae, 0xa6e05a, 0xffa94d, 0xb08cff, 0x58c27d, 0xf2d64b, 0xff6b5b,
        0x9cc8ff, 0xe08cff, 0x8fe0b0, 0xd9b38c, 0x8c9dff, 0xffc2d9, 0xc4e86b, 0xbdbdbd];
    pub const SEL: Color = 0x4a7fb5;
    pub const FX: Color = 0x7fcfa8;
    pub const GUIDE: Color = 0x262626;
    pub const LINKED: Color = 0xa57cff;
    pub const MUTE: Color = 0xe0483e;
    pub const SOLO: Color = 0xe8c547;
    /// a plugin's setting locked against presets (`aufx::lock_icon`)
    pub const LOCK: Color = 0xe8c547;
}

/// For tests: a column's row y positions and heights, and the y of a time on the dot line.
pub fn row_ys(v: &Voice) -> (Vec<f32>, Vec<f32>) { layout(v, ROOM) }
pub fn step_y(song: &Song, t: f64) -> f32 { Geo::of(song).time_y(t) }
fn col_x(app: &App, vi: usize) -> f32 { VX0 + app.view_cols().iter().position(|c| *c == vi).unwrap_or(0) as f32 * VX_SP }
pub fn track_color(app: &App, vi: usize) -> Color { col::TRACK[app.song.tracks.get(vi).map_or(0, |t| t.ch as usize) % 16] }
fn visible(app: &App) -> Vec<usize> { app.view_cols() }

/// Rows sit at their true time; rows closer than MIN_GAP get pushed apart (scaled back if the bar overflows).
/// A tuplet too dense for MIN_GAP keeps its true spacing, so it never runs past its own span (the notes
/// are drawn smaller then, see `note_size`).
/// `room`: the height the screen gives the rows (`Geo.room`).
fn layout(v: &Voice, room: f32) -> (Vec<f32>, Vec<f32>) { let geo = Geo::of_voice_in(v, room);
    let px = |d: Tk| time_of(d) as f32 * geo.sp();
    // where ticks are already squeezed under MIN_GAP (several bars stacked, many ticks) nothing is pushed apart past a
    // plain tick's height: a tuplet's rows would otherwise squeeze while the plain rows grew, and drift off their times
    let min = MIN_GAP.min(geo.row_h());
    let floor = |t: Tk| v.splits.iter().find(|s| t >= s.t0 && t < s.t1)
        .map_or(min, |s| min.min(px(s.t1 - s.t0) / s.n as f32));
    let mut gaps: Vec<f32> = (0..v.rows.len()).map(|r| px(v.row_end(r) - v.rows[r]).max(floor(v.rows[r]))).collect();
    let total: f32 = gaps.iter().sum();
    let k = if total > geo.bar_px() { geo.bar_px() / total } else { 1.0 };
    let mut ys = vec![]; let mut y = geo.top() + px(v.rows[0]);
    for g in gaps.iter_mut() { ys.push(y); *g *= k; y += *g; }
    (ys, gaps)
}
/// The height row `r` has to write in: down to the next one, but where the rows over it are close together (many ticks, several
/// bars) no more than they have, or a long row's note (merged rows, the last one before an empty bar) covered the one above it.
fn row_room(v: &Voice, gaps: &[f32], r: usize, room: f32) -> f32 {
    let above = r.checked_sub(1).map_or(f32::MAX, |r| gaps[r]);
    gaps[r].min(above.max(Geo::of_voice_in(v, room).row_h()))
}
fn disp_y(v: &Voice, l: &(Vec<f32>, Vec<f32>), room: f32, t: impl AsTk) -> f32 { let geo = Geo::of_voice_in(v, room);
    let t = t.f16();
    if t >= geo.bar_len() { return geo.bottom(); }
    let mut i = 0; while i + 1 < v.rows.len() && time_of(v.rows[i + 1]) <= t + 1e-9 { i += 1; }
    l.0[i] + (((t - time_of(v.rows[i])) / time_of(v.row_end(i) - v.rows[i])) as f32).clamp(0.0, 1.0) * l.1[i]
}
/// How big beat `b` of the bar is marked: beat 1 the most, then the middle beat (an even bar of 4 or more), the others. Smaller
/// where ticks are squeezed, never less than two thirds (beats are far enough apart).
fn beat_size(geo: Geo, b: usize) -> f32 {
    let beats = (geo.one / 4.0).round() as usize;
    let d = if b == 0 { 13.0f32 } else if beats >= 4 && beats.is_multiple_of(2) && b == beats / 2 { 11.0 } else { 9.0 };
    let row = geo.sp() * geo.grid() as f32;
    d * (row / ROW).clamp(0.65, 1.0)
}
/// The beats of the bar: their times and sizes (`shift`: the dot of the tick that far on, for the seam view).
fn tick_dots(geo: Geo, shift: f64) -> Vec<(f64, f32)> {
    let (n, g) = (geo.n_ticks(), geo.grid());
    // the beats only (2026-11-22: the 8ths' and 16ths' small dots are gone; the rows show the ticks)
    let t = geo.ticks() as usize;
    let per = ((geo.one / g).round() as usize).max(1);                      // ticks in one bar: the dots start again each bar
    (0..n).map(|i| { let tt = i as f64 * g; let j = (((tt + shift) % geo.one) / g).round() as usize % per; (tt, j) })
        .filter(|(_, j)| j % t.max(1) == 0).map(|(tt, j)| (tt, beat_size(geo, j / t.max(1)))).collect()
}
/// The beats' dots for what `pieces` show (on a screen of `geo`): each bar's own, in its own meter (2026-12-18), so a 5/4 bar
/// under a 3/4 one starts its beats afresh where it starts.
fn piece_dots(app: &App, geo: Geo, pieces: &[Piece]) -> Vec<(f64, f32)> {
    let mut out = vec![];
    for &(s, lo, hi, at) in pieces {
        let Some(s) = s else { continue };                     // past the end of the sequence: nothing there to count
        let one = Geo::slot(&app.song, s);
        let g = Geo { one: one.one, ..geo };
        let (t, step) = (g.ticks() as usize, g.grid());
        for i in (0..one.n_ticks()).step_by(t.max(1)) {
            let k = key(i as f64 * step);
            if k < lo || k >= hi { continue; }
            out.push((time_of(k - lo + at), beat_size(g, i / t.max(1))));
        }
    }
    out
}
/// `c` at strength `a` over the black background (a dimmer version of the same colour).
fn dim(c: Color, a: f32) -> Color {
    let ch = |s: u32| ((((c >> s) & 255) as f32 * a + 0.5) as u32).min(255);
    (ch(16) << 16) | (ch(8) << 8) | ch(0)
}
/// A slot of the sequence, or a pattern, as the screen numbers it: counted from 01 (2026-12-14: slot 01 is
/// bar 1, as on the score; the patterns too); song text, the session and the code keep counting from 0.
pub fn slot_no(s: usize) -> String { format!("{:02}", s + 1) }
pub fn pat_no(p: usize) -> String { format!("{:02}", p + 1) }
/// A time as the tick it is on, counted from 1 (a tuplet row between ticks: with two decimals).
fn fmt_t(geo: Geo, t: impl AsTk) -> String { let i = t.f16() / geo.grid(); if (i - i.round()).abs() < 1e-4 { format!("{}", i.round() as i64 + 1) } else { format!("{:.2}", i + 1.0) } }

// ----- the seam view (G): half a bar + half of the next one -----

/// With the seam view on: the slots shown in the top half (their second half) and the bottom half
/// (their first half), chosen by where the cursor is — in the second half of its pattern, that one and
/// the next; in the first half, the one before and this one. None: the normal one-bar view.
pub fn seam(app: &App) -> Option<(Option<usize>, Option<usize>)> { let geo = Geo::slot(&app.song, app.view_slot());
    if !app.seam || app.layout != Layout::Columns || app.score { return None; }
    let (s, n) = (app.view_slot(), app.song.seq.len());
    Some(if app.row_time() >= key(geo.half()) { (Some(s), (s + 1 < n).then_some(s + 1)) } else { (s.checked_sub(1), Some(s)) })
}
/// How many bars the pattern screen stacks, one under the other (`App::stacked`): the columns layout, and in the bars
/// view and the overview each of their six cells.
pub fn bars_on_screen(app: &App) -> usize { app.stacked() }
/// A piece of what a screen column shows: (slot, from, to, where `from` is on screen), times in `Tk`; a slot past the end
/// of the sequence: None (that part stays empty).
pub type Piece = (Option<usize>, Tk, Tk, Tk);
/// `n` consecutive slots from `first`, whole, one under the other.
pub fn stack_pieces(app: &App, first: usize, n: usize) -> Vec<Piece> {
    let len = app.song.seq.len();
    let mut at = 0;
    (0..n).map(|k| { let s = first + k; let bar = app.song.slot_end(s); at += bar; ((s < len).then_some(s), 0, bar, at - bar) }).collect()
}
/// With the score on (it covers the screen's lower half), the columns layout shows half its page at the usual size: the
/// half holding the cursor, (from, to) in `Tk` from the page's top, cut on a tick (an odd count: the shorter half first).
/// Its other half comes as the cursor walks into it, as the next page does. One tick on the whole page: None (all of it).
pub fn half_page(app: &App) -> Option<(Tk, Tk)> {
    let (span, h) = app.half_cut()?;
    Some(if app.page_pos(app.view_slot(), app.cur_t) >= h { (h, span) } else { (0, h) })
}
/// The slot the screen starts with when it shows several bars: the cursor's, back to a multiple of how many it shows
/// (two bars: 1–2, 3–4, …), so a page turns by whole pages.
pub fn first_shown(app: &App) -> usize { let n = bars_on_screen(app); app.view_slot() - app.view_slot() % n }
/// What the pattern screen shows, piece by piece: (slot, from, to, where `from` is on screen), times in `Tk`. One bar:
/// the cursor's pattern whole; several: consecutive patterns one under the other; the seam view: the second half of one
/// pattern, then the first half of the next. A slot past the end of the sequence: None (that part is empty).
fn screen_pieces(app: &App) -> Vec<Piece> {
    if let Some((top, bottom)) = seam(app) {
        // each bar cut at its own middle (bars in their own meters: 2026-12-18)
        let cut = |s: Option<usize>| { let s = s.unwrap_or(app.view_slot()); (app.song.slot_end(s), key(Geo::slot(&app.song, s).half())) };
        let ((bt, ht), (_, hb)) = (cut(top), cut(bottom));
        return vec![(top, ht, bt, 0), (bottom, 0, hb, bt - ht)];
    }
    let pieces = stack_pieces(app, first_shown(app), bars_on_screen(app));
    match half_page(app) {
        // the pieces cut to the half shown, moved up to the screen's top
        Some((p0, p1)) => pieces.into_iter().filter_map(|(s, lo, hi, at)| {
            let (a, b) = (at.max(p0), (at + hi - lo).min(p1));
            (b > a).then_some((s, lo + a - at, lo + b - at, a - p0))
        }).collect(),
        None => pieces,
    }
}
/// What column `vi` shows: its rows, notes, points, splits and links in screen time (0..16, several bars: 0..16 × n),
/// and for each shown row the slot and row it really is. The normal view: the cursor's pattern as it is.
pub fn shown(app: &App, vi: usize) -> (Voice, Vec<(usize, usize)>) {
    if seam(app).is_none() && bars_on_screen(app) == 1 && half_page(app).is_none() {
        let v = app.voice(vi).clone();
        let org = (0..v.rows.len()).map(|r| (app.view_slot(), r)).collect();
        return (v, org);
    }
    pieces_voice(app, vi, &screen_pieces(app), bars_on_screen(app))
}
/// Column `vi` as `pieces` show it, over `n` bars: its rows, notes, points, splits and links in screen time, and for each
/// row the slot and row it really is.
pub fn pieces_voice(app: &App, vi: usize, pieces: &[Piece], n: usize) -> (Voice, Vec<(usize, usize)>) {
    let mut out = Voice::empty();
    out.rows.clear();
    // the screen's span and the song's tick (an empty voice is a 4/4 bar of 16ths: a 3/4 seam drew off its dots)
    out.end = pieces.iter().map(|p| p.3 + p.2 - p.1).max().unwrap_or(app.song.bar_end() * n as Tk);
    out.grid = app.voice(vi).grid;
    let mut org = vec![];
    for &(slot, lo, hi, at) in pieces {
        let Some(s) = slot else { continue };
        let shift = at - lo;
        let pv = &app.song.patterns[app.song.seq[s]][vi];
        let inside = |t: Tk| t >= lo && t < hi;
        for (r, t) in pv.rows.iter().enumerate() { if inside(*t) { out.rows.push(t + shift); org.push((s, r)); } }
        for (k, n) in &pv.notes { if inside(*k) { out.notes.insert(k + shift, n.clone()); } }
        for (k, p) in &pv.points { if inside(*k) { out.points.insert(k + shift, *p); } }
        for sp in &pv.splits {
            let (a, b) = (sp.t0.max(lo), sp.t1.min(hi));
            if b > a { out.splits.push(Split { t0: a + shift, t1: b + shift, n: sp.n }); }
        }
        for (a, b) in &pv.links {
            let (a, b) = (a.max(&lo), b.min(&hi));
            if b > a { out.links.push((a + shift, b + shift)); }
        }
    }
    if out.rows.is_empty() { out.rows.push(0); org.push((app.view_slot(), 0)); }
    (out, org)
}
/// Where time `t` of slot `slot` is on screen (in 16ths), if it is shown.
fn shown_t(app: &App, slot: usize, t: f64) -> Option<f64> { time_in(app, &screen_pieces(app), slot, t) }
/// Where time `t` of slot `slot` is among `pieces` (16ths from their top), if one of them shows it.
fn time_in(app: &App, pieces: &[Piece], slot: usize, t: f64) -> Option<f64> {
    let bar = app.song.slot_end(slot);
    // a piece shows [from, to); the one reaching the bar's end takes its end too (a playhead on the last moment)
    pieces.iter().find(|&&(s, lo, hi, _)| s == Some(slot) && t >= time_of(lo) - EPS && (t < time_of(hi) - EPS || hi == bar))
        .map(|&(_, lo, _, at)| t - time_of(lo) + time_of(at))
}
/// The other way: time `t` (16ths from the pieces' top) as (slot, time in its pattern), if a pattern is shown there.
fn at_in(pieces: &[Piece], t: f64) -> Option<(usize, f64)> {
    pieces.iter().find(|&&(_, lo, hi, at)| t >= time_of(at) - EPS && t < time_of(at + hi - lo) - EPS)
        .and_then(|&(s, lo, _, at)| Some((s?, t - time_of(at) + time_of(lo))))
}

/// A cell of the bars view or the overview stacking several bars: under the first, a faint line `w` wide where each next
/// bar starts, its slot at the line's left end, clear of the beats (minimal: the line alone).
/// `w`: the line's width (the cell's notes); `clear`: from where on the cell's rows leave room (the fx labels' place in
/// MONO, past the last column in HARM): the bar's marks go at the cell's right end when they fit there, never over a note.
fn stack_marks(c: &mut Canvas, app: &App, x: f32, w: f32, clear: f32, pieces: &[Piece]) {
    if pieces.len() < 2 { return; }
    let geo = Geo::span(app, pieces);
    let right = x + BAR_SP - 30.0;
    for &(s, _, _, at) in pieces.iter().skip(1) {
        let Some(s) = s else { break };
        let y = geo.time_y(at) - geo.row_h() / 2.0;
        c.bar(x - 8.0, y, w + 8.0, 1.0, col::GUIDE);
        if bare(app) { continue; }
        c.text(&slot_no(s), x - 10.0, y, Face::B9, if s == app.view_slot() { col::TEXT } else { col::DIM }, Align::Right);
        let m = app.song.mark(s);
        let mw = mark_width(c, &m, true, f32::MAX);
        if mw > 0.0 && right - mw >= x + clear {
            c.rect(right - mw - 3.0, y - 8.0, mw + 3.0, 16.0, col::BG);
            mark_signs(c, &m, right - mw, y, true, right + 1.0, col::MARK);
        }
    }
}

/// Slot `s`'s pattern number left of the dot line at `y` (the seam's halves, bars stacked), bright for the cursor's: between the
/// left strip (its views and maps end at `VX0 - 24`) and the locks' brackets. Not in minimal, nor where the SEQ list writes
/// marks on a row there (they sit in the same place: the marks first).
fn pattern_label(c: &mut Canvas, app: &App, s: usize, y: f32, bright: bool) {
    if bare(app) || strip::seq_marks_near(app, y) { return; }
    c.text(&pat_no(app.song.seq[s]), VX0 - 10.0, y, Face::B9, if bright { col::TEXT } else { col::DIM }, Align::Right);
}
/// How much of its colour a column that doesn't play (muted, or another one is soloed) keeps.
const SILENT: f32 = 0.4;

/// A channel's colour on the sound pages: the song's channels, the master white, a rig its own.
fn ch_colour(ch: u8) -> Color { if ch == MASTER_CH { col::TEXT } else { crate::rig::rig_of(ch).map_or(col::TRACK[ch as usize % 16], |k| col::RIG[k]) } }
/// A page drawn right of the left strip (not the pattern screen, not help).
fn is_page(app: &App) -> bool { !app.help.open && matches!(app.focus, Focus::Tracks | Focus::Files | Focus::Sounds | Focus::Mixer | Focus::Setup | Focus::Capture | Focus::Rig(_)) }

/// Minimal is on and this is the pattern screen: only the sequence and the pattern (not while the first
/// launch's tour talks on the status line).
fn bare(app: &App) -> bool { app.minimal && app.tour.is_none() && app.inner.is_none() && app.rhythm_shown().is_none() && !app.help.open && !is_page(app) }
/// What is under the pattern: the PLAY line, the status line, the piano. Minimal: nothing, but the two lines while the cursor is in
/// the PLAY fields.
fn draw_foot(c: &mut Canvas, app: &App, now: f64) {
    let bare = bare(app);
    if bare && !(app.focus == Focus::Sequence && app.seq_field.is_some()) { return; }
    draw_play_block(c, app);
    status_line(c, app, app.player.now_playing(now).filter(|e| e.pre).map(|e| e.pre_left), Some(now));
    if !bare { draw_piano(c, app, now); }
}

pub fn draw(c: &mut Canvas, app: &App, now: f64) {
    c.pop_at = None;
    draw_page(c, app, now);
    let rhy = app.rhythm_shown();
    if !app.help.open {
        if rhy.is_none() && !bare(app) { draw_views_list(c, app); draw_layout_map(c, app); }
        if !bare(app) { draw_util_map(c, app); draw_map(c, app); }
    }
    let outer = app;
    let app = rhy.unwrap_or(app);                            // (the page's own app has the cursor, the keys, the pad)
    if let (Some(p), Some(at)) = (popup(app), c.pop_at) {
        c.ox = if is_page(app) { PAGE_OX } else { 0.0 };   // the page's own coordinates
        draw_popup(c, &p, at);
        c.ox = 0.0;
    }
    if let (Some(cur), Some(at)) = (fx_map_shown(app), c.pop_at) { draw_fx_map(c, app, cur, at); }
    if let (Some(cur), Some(at), Focus::Sequence) = (app.marks_map, c.pop_at, app.focus) { draw_marks_map(c, app, cur, at.2); }
    if app.focus == Focus::Sequence && app.seq_field == Some(crate::app::Field::Signs) && !app.help.open { draw_signs_legend(c); }
    if outer.sess.open { sessions::draw_sessions(c, outer); }
    if app.pad.menu_open() { draw_pad_menu(c, app); }
    if app.pad.cross_open() { draw_pad_cross(c, app); }
}

fn draw_page(c: &mut Canvas, app: &App, now: f64) { let geo = Geo::screen(app);
    c.paper = app.paper;
    c.clear(col::BG);
    if app.help.open { draw_help(c, app); return; }
    let np = app.player.now_playing(now);
    if let Some(r) = app.rhythm_shown() { return rhythm::draw_rhythm(c, r, app, now); }
    if is_page(app) {
        // the same frame as the pattern screen: the left strip, the page right of it, the piano under it
        c.ox = PAGE_OX;
        match app.focus {
            Focus::Tracks => draw_tracks(c, app), Focus::Files => draw_files(c, app), Focus::Sounds => draw_sounds(c, app),
            Focus::Mixer => draw_mixer(c, app), Focus::Capture => capture::draw_capture(c, app), Focus::Rig(k) => rigs::draw_rig(c, app, k as usize), _ => draw_setup(c, app),
        }
        c.ox = 0.0;
        draw_sequence(c, app, np.map(|e| e.slot));
        draw_piano(c, app, now);
        status_line(c, app, None, None);
        return;
    }
    draw_sequence(c, app, np.map(|e| e.slot));
    // the playhead in slot `s`, gliding between 16ths, if it is playing there
    let glide = |s: usize| np.filter(|e| e.slot == s).map(|e| e.x);
    match app.layout {
        Layout::Columns => {}
        Layout::Bars => {
            // the cursor's column across six bars of the sequence
            // (each of the six cells stacks the song's BARS of them, one under the other)
            let (vi, m) = (app.cur_v, app.stacked());
            for k in 0..BARS_SHOWN {
                let s = app.bar_first() + k * m;
                if s >= app.song.seq.len() { break; }
                let pieces = stack_pieces(app, s, m);
                let sv = pieces_voice(app, vi, &pieces, m);
                let geo = Geo::span(app, &pieces);
                let ys = layout(&sv.0, geo.room).0;
                // the playhead, if it is in one of the cell's bars
                let ps = np.and_then(|e| time_in(app, &pieces, e.slot, e.step as f64)).map(|t| t.round() as usize);
                let pf = pieces.iter().filter_map(|p| p.0).find_map(|q| glide(q).and_then(|t| time_in(app, &pieces, q, t)));
                stack_marks(c, app, bar_x(k), BAR_SP - 30.0, FX_X, &pieces);
                draw_voice(c, app, vi, bar_x(k), sv.clone(), Some(s), ps, pf, now);
                // scale / key changes, written on the bar's timeline where they happen
                for q in pieces.iter().filter_map(|p| p.0) {
                    for (r, text) in tonality_changes(app, vi, q) {
                        if let Some(i) = sv.1.iter().position(|o| *o == (q, r)) { change_tag(c, bar_x(k), ys[i], &text); }
                    }
                }
                if pieces.iter().any(|p| p.0 == Some(app.view_slot())) { draw_cursor(c, app, bar_x(k), sv, now); }
            }
        }
        Layout::Overview => draw_overview(c, app, &glide, now),
        Layout::Drums => draw_drums(c, app, &glide, now),
    }
    let score_at = np.and_then(|e| glide(e.slot).map(|t| (e.slot, t)));
    if app.layout != Layout::Columns {
        if app.score { score::draw_score(c, app, now, score_at); }
        draw_foot(c, app, now);
        return;
    }
    // seam view: a faint line where one pattern ends and the next starts, the pattern numbers by each half
    if let Some((top, bottom)) = seam(app) {
        c.bar(VX0 - 24.0, geo.time_y(geo.split()) - geo.row_h() / 2.0, RIGHT - VX0 + 24.0, 1.0, col::GUIDE);
        for (slot, t) in [(top, 0.0), (bottom, geo.split())] {
            if t >= geo.bar_len() - EPS { continue; }                // one tick a bar: no bottom part
            if let Some(s) = slot { pattern_label(c, app, s, geo.time_y(t), false); }
        }
    }
    // several bars one under the other: each bar's pattern number by its top (no line across the page, it read
    // as a stray line, the more so on the score's half page; the big dot of each bar's first beat shows where it starts)
    let n = bars_on_screen(app);
    if n > 1 {
        let p0 = half_page(app).map_or(0.0, |h| time_of(h.0));
        for k in 0..n {
            let s = first_shown(app) + k;
            let t = time_of((first_shown(app)..s).map(|i| app.song.slot_end(i)).sum::<Tk>()) - p0;   // (the bars above, each its own length)
            if s >= app.song.seq.len() { break; }
            if t < -EPS || t >= geo.bar_len() - EPS { continue; }      // over the score: only the half shown
            pattern_label(c, app, s, geo.time_y(t), s == app.view_slot());
        }
    }
    // the playhead's step on screen (in the seam view it may be in either half, or not shown)
    let ps = np.and_then(|e| shown_t(app, e.slot, e.step as f64)).map(|t| t.round() as usize);
    // the playhead glides: where it is between this 16th and the next
    let pf = np.and_then(|e| shown_t(app, e.slot, e.x));
    let cols: Vec<_> = visible(app).into_iter().map(|vi| (vi, shown(app, vi))).collect();
    touches::constellations(c, app, &cols, now);
    for (vi, sv) in cols {
        draw_voice(c, app, vi, col_x(app, vi), sv, None, ps, pf, now);
    }
    draw_cursor(c, app, col_x(app, app.cur_v), shown(app, app.cur_v), now);
    if app.score { score::draw_score(c, app, now, score_at); }
    draw_foot(c, app, now);
}
