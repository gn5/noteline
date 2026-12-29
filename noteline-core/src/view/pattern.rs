use super::*;
use crate::signs::{self, Sign};
use crate::canvas::ROUND;
use std::cmp::Ordering;
use crate::player::{smear_end, Sounding};

/// The cursor's colour on the pattern, editing or playing (2026-12-29; it was cyan while editing): the beats' green.
pub(super) const CURSOR: Color = col::LOOP;

/// The cursor's halo after a view change: the playing notes' soft glow, in the cursor's green, fading
/// over about a second (gone at the next key).
pub(super) fn halo(c: &mut Canvas, app: &App, x: f32, y: f32, now: f64) {
    let Some(t) = app.halo_at else { return };
    let a = (0.5 * (-(now - t).max(0.0) / 0.45).exp()) as f32;
    if a > 0.01 { c.glow(x, y, 44.0, CURSOR, if app.paper { 0.8 } else { 1.0 } * a); }
}

/// The pattern cursor, over the column drawn at `x` showing `sv`.
pub(super) fn draw_cursor(c: &mut Canvas, app: &App, x: f32, sv: (Voice, Vec<(usize, usize)>), now: f64) {
    let (vd, org) = sv;
    let cr = org.iter().position(|o| *o == (app.view_slot(), app.cur_s())).unwrap_or(0);   // the cursor's row on screen
    let (ys, gaps) = layout(&vd, Geo::screen(app).room);
    let rx = x + RX;
    let bh = (row_room(&vd, &gaps, cr, Geo::screen(app).room) + 2.0).min(22.0);     // shorter on the rows of a dense tuplet
    let (cx, cy) = (rx + NOTE_X - 14.0, ys[cr] - bh / 2.0 - 1.0);
    let pat = app.focus == Focus::Pattern;
    let edit = app.is_held(Act::Edit);
    let ring = if pat { CURSOR } else { col::BOX_DIM };
    let note = app.note_at().cloned();
    if pat { halo(c, app, cx + 25.0, cy + bh / 2.0, now); }
    if let (Some(p), true) = (app.point_at(), app.is_cc(app.cur_v)) {
        // on a CC point: a box around the point
        let x = rx + CC_X0 + p.val as f32 / 127.0 * (CC_X1 - CC_X0);
        let by = ys[cr] - 9.0;                          // centred on the point's row (dense rows too)
        if pat && edit { c.bar_a(x - 9.0, by, 18.0, 18.0, col::CYAN, 0.2); }
        c.stroke_rect(x - 9.0, by, 18.0, 18.0, ring);
    } else if let (Some(i), Some(n)) = (app.cur_fx, note.as_ref()) {
        // on an fx slot: a box around it ("+" on the empty one)
        let r = fx_xs(c, n, rx);
        let ff = r.face;
        let (x, mut w) = r.xs[i];
        let fy = ys[cr] - 12.0;                         // centred on the note's row (dense rows too)
        if i >= r.shown && i < n.fx.len() {             // a slot behind "+n": the one the cursor is on, over the marker
            let t = n.fx[i].label();
            w = c.measure(&t, ff);
            c.rect(x - 2.0, fy + 2.0, w + 5.0, 18.0, col::BG);
            c.text(&t, x, fy + 12.0, ff, col::FX, Align::Left);
        }
        c.pop_at = Some((x - 3.0, x + w + 4.0, fy + 11.0));
        if i == n.fx.len() { c.text("+", x, fy + 12.0, ff, col::DIM, Align::Left); }
        if pat && edit && i < n.fx.len() { c.bar_a(x - 3.0, fy + 1.0, w + 6.0, 20.0, col::CYAN, 0.15); }
        touches::corners(c, x - 3.0, fy, w + 7.0, 22.0, ring);
    } else if let (Some(_), None, false) = (app.fx_col, note.as_ref(), app.is_cc(app.cur_v)) {
        // passing an empty row in the fx column: the cursor stays in that column (an empty box)
        c.stroke_rect(rx + FX_X - 3.0, cy, 14.0, 22.0, ring);
    } else {
        // (a flat's number and its octave are wider than the others')
        let flat = note.as_ref().is_some_and(|n| !app.signs && !n.is_blank() && matches!(pc_of(n.midi), 1 | 3 | 6 | 8 | 10));
        let w = if flat { 54.0 } else { 50.0 };
        if pat && (edit || app.is_held(Act::Nudge)) && note.is_some() { c.bar_a(cx, cy, w, bh, col::CYAN, 0.15); }
        touches::corners(c, cx, cy, w, bh, ring);
    }
}

// ----- the bars view and the overview (V) -----

/// Six bars side by side: 186 px apart (the seven columns' width, shared by six).
pub(super) const BAR_SP: f32 = 186.0;
/// HARM's and DRUM's bar headings (slot + marks): above the column / lane numbers.
const HEAD_Y: f32 = 9.0;
/// A HARM / DRUM cell's heading at `x`: the bar's place in the sequence (its slot, not its pattern: a repeated pattern
/// still reads as a new bar), bright when it is the cursor's, and its marks after it.
fn bar_heading(c: &mut Canvas, app: &App, x: f32, s: usize, bright: bool) {
    if bare(app) { return; }
    let w = c.text(&slot_no(s), x - 8.0, HEAD_Y, Face::R12, if bright { col::TEXT } else { col::DIM }, Align::Left);
    mark_signs(c, &app.song.mark(s), x - 8.0 + w + 6.0, HEAD_Y, true, x + BAR_SP - 32.0, col::MARK);
}
/// The overview: where its first column of notes starts right of the bar's dots, and the room per column.
pub(super) const OV_X: f32 = 10.0;
pub(super) const OV_SP: f32 = 24.0;
pub(super) fn bar_x(k: usize) -> f32 { VX0 + k as f32 * BAR_SP }
/// A note's degree in one character: 1–7, and the five flats a (2b) b (3b) x (5b) y (6b) z (7b).
pub fn deg_char(midi: i32) -> &'static str { ["1", "a", "2", "b", "3", "4", "x", "5", "y", "6", "z", "7"][pc_of(midi) as usize] }
pub(super) fn ov_face(gap: f32) -> Face { if gap >= MIN_GAP - 0.5 { Face::B20 } else if gap >= 12.5 { Face::B12 } else { Face::B9 } }
/// How brightly the note at time key `k` of column `vi`, slot `slot` glows: bright as it starts, fading
/// while it is held, gone ¼ s after it ends.
pub(super) fn note_glow(app: &App, vi: usize, slot: usize, k: i64, now: f64) -> f32 {
    sounds_of(app, vi, slot, k, now).filter(|s| now < s.t1 + 0.25).map(|s| { let fade = if now > s.t1 { 1.0 - (now - s.t1) / 0.25 } else { 1.0 }; (0.22 + 0.78 * (-(now - s.t0) / 0.22).exp()) * fade })
        .fold(0.0f64, f64::max) as f32
}
/// What sounds of the note at time key `k` of column `vi`, slot `slot`, until the last of its colour is gone (`smear_end`).
fn sounds_of(app: &App, vi: usize, slot: usize, k: i64, now: f64) -> impl Iterator<Item = &Sounding> {
    let at = move |s: usize| if app.inner.is_some() { app.song.seq.get(s).copied().unwrap_or(s) } else { s };   // (RHY: a step's program)
    app.player.sounding.iter().filter(move |s| s.track == vi && s.at.is_some_and(|(q, t)| (at(q), t) == (slot, k)) && now >= s.t0 && now < smear_end(s))
}
/// The last time that note was struck, while it still sounds or fades.
pub(super) fn struck(app: &App, vi: usize, slot: usize, k: i64, now: f64) -> Option<&Sounding> { sounds_of(app, vi, slot, k, now).max_by(|a, b| a.t0.total_cmp(&b.t0)) }

/// Column `vi` of slot `s` as it is.
pub(super) fn slot_v(app: &App, vi: usize, s: usize) -> &Voice { &app.song.patterns[app.song.seq[s]][vi] }
/// The root and scale in force at time `t` of column `vi` in slot `slot` (`Song::tonality_at`).
pub fn tonality_at(app: &App, vi: usize, slot: usize, t: impl AsTk) -> (i32, usize) { app.song.tonality_at(slot, vi, key(t)) }
/// Where scale / key fx change column `vi` in slot `slot`: each such note's row, and what is in force
/// from there on ("Eb min").
pub fn tonality_changes(app: &App, vi: usize, slot: usize) -> Vec<(usize, String)> {
    let v = slot_v(app, vi, slot);
    v.rows.iter().enumerate().filter_map(|(r, rt)| {
        let n = v.notes.get(&key(*rt))?;
        if !n.changes_tonality() { return None; }
        let (root, s) = tonality_at(app, vi, slot, *rt);
        Some((r, format!("{} {}", ROOTS[root.rem_euclid(12) as usize], SCALE_SHORT[s])))
    }).collect()
}
/// The harmonic view, its rows close together (several bars in a cell): whether a change written above the row at `y` of column `j`
/// would cover a note there or beside it (then it isn't written: the notes first).
fn covers_a_note(app: &App, voices: &[usize], j: usize, pieces: &[Piece], m: usize, y: f32, room: f32) -> bool {
    voices.iter().enumerate().filter(|(i, _)| i.abs_diff(j) <= 1).any(|(_, &vi)| {
        let v = pieces_voice(app, vi, pieces, m).0;
        let l = layout(&v, room);
        v.rows.iter().zip(&l.0).any(|(t, ny)| *ny < y - 1.0 && *ny > y - 26.0 && v.notes.contains_key(t))
    })
}
/// The corners of column `vi`'s part of a selection: round only at the selection's own ends, so that it reads as one block.
fn sel_ends(cols: &[usize], vi: usize) -> [f32; 4] {
    let (l, r) = (if cols.first() == Some(&vi) { ROUND } else { 0.0 }, if cols.last() == Some(&vi) { ROUND } else { 0.0 });
    [l, r, r, l]
}
/// A change of scale / key written over a timeline, where it happens: small green text on a patch of
/// background (it covers what is under it rather than taking room of its own).
pub(super) fn change_tag(c: &mut Canvas, x: f32, y: f32, text: &str) {
    let w = c.measure(text, Face::B9);
    c.rect(x - w / 2.0 - 2.0, y - 6.0, w + 4.0, 12.0, col::BG);
    c.text(text, x, y, Face::B9, col::FX, Align::Center);
}

/// The overview: six bars side by side, each with up to seven note columns (the view's) reduced to two characters
/// per note: the degree in white (flats as a b x y z) and the octave in lavender. No signs, no velocity,
/// lengths or nudges: only what is played, to read a whole passage at once.
/// The harmonic view's degree colours, by the note's pitch class from the root (1 b2 2 b3 3 4 b5 5 b6 6 b7 7): hues
/// round the circle of fifths, so 1 and 5 are neighbours and the far flats (b2, b5) stand apart.
pub const DEGREE_COLORS: [Color; 12] = [
    0xf25a5a, 0x5aa6f2, 0xf2f25a, 0xa65af2, 0x5af25a, 0xf25aa6,
    0x5af2f2, 0xf2a65a, 0x5a5af2, 0xa6f25a, 0xf25af2, 0x5af2a6,
];

/// Whether a chord group's line shows, over the span `a`..`b` of column `vi` (linked to the one on its left): always, but in minimal
/// only while the cursor is in that chord. `cur`: the cursor's time where the span's are counted from, if it is there.
fn link_shown(app: &App, vi: usize, (a, b): (Tk, Tk), cur: Option<Tk>) -> bool {
    if !bare(app) { return true; }
    let (first, last) = app.group(app.cur_v, app.row_time());
    app.focus == Focus::Pattern && first < vi && vi <= last && cur.is_some_and(|t| (a..b).contains(&t))
}
/// The cursor's time among `pieces`, if they show it.
fn cur_in(app: &App, pieces: &[Piece]) -> Option<Tk> { time_in(app, pieces, app.view_slot(), time_of(app.row_time())).map(key) }

pub(super) fn draw_overview(c: &mut Canvas, app: &App, glide: &dyn Fn(usize) -> Option<f64>, now: f64) {
    let pat = app.focus == Focus::Pattern;
    let voices = app.ov_voices();
    // each of the six cells stacks the song's BARS of them, one under the other
    let m = app.stacked();
    for k in 0..BARS_SHOWN {
        let s = app.bar_first() + k * m;
        if s >= app.song.seq.len() { break; }
        let pieces = stack_pieces(app, s, m);
        let geo = Geo::span(app, &pieces);                    // this cell's bars, each in its own meter
        let (x, mine) = (bar_x(k), pieces.iter().any(|p| p.0 == Some(app.view_slot())));
        stack_marks(c, app, x, OV_X + voices.len() as f32 * OV_SP, OV_X + voices.len() as f32 * OV_SP + 6.0, &pieces);
        // the bar's place in the sequence (its slot), not its pattern: a repeated pattern still reads as a new bar; its marks
        bar_heading(c, app, x, s, mine && pat);
        for (t, d) in piece_dots(app, geo, &pieces) { touches::beat(c, x + 3.0, geo.time_y(t), 0.75 * d); }   // (small: between two bars' notes)
        // the start / end locks (I / O), as on the other views' dot lines
        for (l, start) in [(app.player.lock_start, true), (app.player.lock_end, false)] {
            let Some((ls, lt)) = l else { continue };
            let Some(t) = time_in(app, &pieces, ls, time_of(lt)) else { continue };
            let y = geo.time_y(t);
            // (between the notes of the bars left and right of the line: 20 px)
            c.bar(x - 8.0, y - 1.0, 16.0, 2.0, col::PLAY_LOCK);
            c.bar(x - 8.0, if start { y } else { y - 7.0 }, 2.0, 8.0, col::PLAY_LOCK);
        }
        if let Some(t) = pieces.iter().filter_map(|p| p.0).find_map(|q| glide(q).and_then(|t| time_in(app, &pieces, q, t))) { touches::ray(c, x - 8.0, geo.time_y(t), 16.0); }
        for (j, &vi) in voices.iter().enumerate() {
            let vx = x + OV_X + j as f32 * OV_SP;
            let colr = track_color(app, vi);
            let here = mine && vi == app.cur_v;
            // the column's number, its name under it (four letters at most: the columns are narrow), its colour
            if !bare(app) {
                ms_num(c, app, vi, vx + 9.0, 23.0, Face::R12, if here && pat { col::TEXT } else { col::DIM }, Align::Center);
                let name: String = app.song.track_name(vi).chars().take(4).collect();
                c.text(&name, vx + 9.0, 37.0, Face::B9, colr, Align::Center);
                c.bar(vx, 47.0, 18.0, 2.0, colr);
            }
            let (sv, org) = pieces_voice(app, vi, &pieces, m);
            let v = &sv;
            let l = layout(v, geo.room);
            // a row's real place: (slot, its time there); the cursor's row in this stack
            let real = |r: usize| { let (q, i) = org[r]; (q, slot_v(app, vi, q).rows[i]) };
            let cr_at = org.iter().position(|o| *o == (app.view_slot(), app.cur_s()));
            if pat && mine && app.pat_anchor.is_some() && app.sel_cols().contains(&vi) {   // the selection, across its columns
                let (t0, t1) = app.sel_span();
                let sel: Vec<usize> = (0..v.rows.len()).filter(|r| { let (q, t) = real(*r); q == app.view_slot() && t >= t0 && t < t1 }).collect();
                if let (Some(&a), Some(&b)) = (sel.first(), sel.last()) { let cols = app.sel_cols(); c.round(vx - 4.0, l.0[a] - 12.0, OV_SP, l.0[b] - l.0[a] + 24.0, sel_ends(&cols, vi), col::SEL, 0.38); }
            }
            // a column that doesn't play (muted, or another one soloed) is dimmed
            c.fade = if app.song.audible(vi) { 1.0 } else { SILENT };
            // a chord group: a thin purple line between it and the column on its left (when that one is here), down the linked span
            for (a, b) in v.links.iter().filter(|l| j > 0 && voices[j - 1] + 1 == vi && link_shown(app, vi, **l, cur_in(app, &pieces))) {
                let (y0, y1) = (disp_y(v, &l, geo.room, *a) - 9.0, disp_y(v, &l, geo.room, *b) - 11.0);
                c.bar(vx - 1.25, y0, 1.0, y1.max(y0 + 8.0) - y0, col::LINKED);
            }
            let mut above = Above::new(vi);
            for (r, rt) in v.rows.iter().enumerate() {
                let y = l.0[r];
                let Some(n) = v.notes.get(&key(*rt)) else {
                    // an empty row: nothing, but a faint dash in the cursor's column close to it (as in the other layouts)
                    let shade = match cr_at.filter(|_| here).map(|cr| (cr as i32 - r as i32).abs()) { Some(0..=1) if pat => col::FAINT, Some(2..=3) if pat => 0x2a2a2a, _ => continue };
                    c.bar(vx + 3.0, y - 1.0, 10.0, 2.0, shade);
                    continue;
                };
                let (q, qt) = real(r);
                let g = note_glow(app, vi, q, qt, now);
                if g > 0.01 { c.glow(vx + 9.0, y, 22.0, colr, if app.paper { 0.9 } else { 0.55 } * g); }
                let new = if app.signs { above.next(app, q, qt, n) } else { New::default() };
                let gap = row_room(v, &l.1, r, geo.room);
                let face = ov_face(gap);
                if n.is_blank() { c.text("0", vx, y, face, col::DIM, Align::Left); continue; }
                // the degree in its colour, the octave grey
                if app.signs {                                   // (smaller: seven columns are packed tight here)
                    let k = sign_size(gap) * 0.72;
                    // (the 4's ring reaches over the octaves left and right of it: a size less)
                    degree_sign(c, pc_of(n.midi) as u8, vx + 5.5, y, if pc_of(n.midi) == 5 { k * 0.85 } else { k });
                    if new.oct { octave_sign(c, oct_of(n.midi) as i8, vx + 17.8, y, k * 0.7); }
                    if new.up { c.sign(Sign::Pin, vx + 17.8, y, k * 0.7, sign_color(pc_of(n.midi) as u8)); }
                    continue;
                }
                let w = c.text(deg_char(n.midi), vx, y, face, DEGREE_COLORS[n.midi.rem_euclid(12) as usize], Align::Left);
                // the octave tucked in against its degree: each note reads as one pair, the gap is between notes
                c.text(&oct_of(n.midi).to_string(), vx + w - if face == Face::B20 { 1.5 } else { 0.0 }, y, face, 0x8a8a8a, Align::Left);
            }
            c.fade = 1.0;
            // scale / key changes, written just above the note that makes them
            let changes = tonality_changes(app, vi, s);
            for q in pieces.iter().filter_map(|p| p.0) {
                for (r, text) in tonality_changes(app, vi, q) {
                    if let Some(i) = org.iter().position(|o| *o == (q, r)).filter(|i| !covers_a_note(app, &voices, j, &pieces, m, l.0[*i], geo.room)) { change_tag(c, vx + 9.0, l.0[i] - 13.0, &text); }
                }
            }
            // what the leftmost bar starts in, under the column's number (changes carry across bars, so
            // later bars start in what the one before ended in: their own tags say where it changed).
            // Green when it is not the track's own; skipped when the first row changes it anyway.
            let start = app.song.tonality_entering(s, vi);
            let first_row_changes = changes.first().is_some_and(|(r, _)| slot_v(app, vi, s).rows[*r] == 0);
            // only where it differs from the column to its left (seven columns are packed tight: a run of the same shows once)
            let same_as_left = j > 0 && app.song.tonality_entering(s, voices[j - 1]) == start;
            if k == 0 && !first_row_changes && !same_as_left && !bare(app) {
                let cl = if start != (app.song.tracks[vi].root, app.song.tracks[vi].scale) { col::FX } else { col::DIM };
                let mut text = format!("{}{}", ROOTS[start.0.rem_euclid(12) as usize], SCALE_SHORT[start.1]);    // "Cmaj"
                // the next column's tag starts a column on: this one stops short of it ("Ebmj" → "Ebm")
                let next_differs = voices.get(j + 1).is_some_and(|nv| app.song.tonality_entering(s, *nv) != start);
                while next_differs && text.chars().count() > 2 && c.measure(&text, Face::B9) > OV_SP - 3.0 { text.pop(); }
                c.text(&text, vx - 1.0, 59.0, Face::B9, cl, Align::Left);
            }
            if let Some(cr) = cr_at.filter(|_| here) {
                let bh = (row_room(v, &l.1, cr, geo.room) + 2.0).min(22.0);
                // round the note's two characters, clear of them (its ink runs from vx + 1 to about vx + 21.5)
                if pat { halo(c, app, vx + 11.0, l.0[cr], now); }
                touches::corners(c, vx - 1.5, l.0[cr] - bh / 2.0 - 1.0, 25.0, bh, if pat { CURSOR } else { col::BOX_DIM });
            }
        }
    }
}

/// One column of notes at `x`: `sv` is what it shows (`shown`, or one slot's voice in the bars view,
/// where `bar` names the slot for the header and says whether it is the cursor's).
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_voice(c: &mut Canvas, app: &App, vi: usize, x: f32, sv: (Voice, Vec<(usize, usize)>), bar: Option<usize>, play_step: Option<usize>, play_f: Option<f64>, now: f64) {
    let cx = x + RX;
    let (vd, org) = sv; let v = &vd; let t = &app.song.tracks[vi];
    // what this column shows: the bars view's cell (`bar` = its first slot, then as many as it stacks), else the screen
    let pieces = match bar { Some(s) => stack_pieces(app, s, app.stacked()), None => screen_pieces(app) };
    let geo = match bar { Some(_) => Geo::span(app, &pieces), None => Geo::screen(app) };     // (a cell: its own bars' length)
    let has_cur = pieces.iter().any(|p| p.0 == Some(app.view_slot()));
    let cur_r = if vi == app.cur_v { org.iter().position(|o| *o == (app.view_slot(), app.cur_s())) } else { None };
    let pat = app.focus == Focus::Pattern;
    // this column is the cursor's (in the bars view: the cell holding the cursor's bar)
    let mine = vi == app.cur_v && (bar.is_none() || has_cur);
    // the scale and root in force where the cursor is (scale / key fx change them from a note on); in
    // the bars view, the other bars show theirs at the start of the bar. Green when an fx changed it.
    let slot = if has_cur { app.view_slot() } else { bar.unwrap_or(app.view_slot()) };
    let at = if slot == app.view_slot() { app.row_time() } else { -1 };       // other bars: as they start
    let (root, scale) = tonality_at(app, vi, slot, at);
    let changed = (root, scale) != (t.root, t.scale);
    let label = if t.is_tempo() { format!("{:.0} bpm", app.song.tempo_at(slot, if at >= 0 { time_of(at) } else { 0.0 })) }
        else if let Some(n) = t.cc().filter(|n| crate::model::is_pedal(*n)) { [(64, "PEDAL"), (66, "SOSTENUTO"), (67, "UNA CORDA")].iter().find(|p| p.0 == n).map_or("", |p| p.1).to_string() }
        else { match t.cc() { Some(n) => match app.cc_target(vi) { Some((_, p)) => format!("CC {n} {}", crate::sound::long_name(p)), None => format!("CC {n}") }, None => format!("{} {}", ROOTS[root.rem_euclid(12) as usize], SCALES[scale].0) } };
    let lc = if changed { col::FX } else if mine && pat { col::TEXT } else { col::DIM };
    // the scale line only where it says something: the cursor's column, a change, or a CC column's number
    let bare = bare(app);
    if (mine || changed || t.points()) && app.inner.is_none() && !bare { c.text(&label, cx + 22.0, 36.0, Face::R12, lc, Align::Center); }
    // header: the column's number (its channel is its colour; the tracks page has it), bars view: the bar's
    // place in the sequence (its slot, from 01); then the mute and solo marks
    let hc = if mine && pat { col::TEXT } else { col::DIM };
    // RHY: the bar's number, in the hits' colour when the chain picked plays it
    let mx = if bare { 0.0 } else { match bar {
        Some(s) if app.inner.is_some() => { c.text(&super::rhythm::bar_no(s), cx + 22.0, 20.0, Face::B16, if app.rhythm_chain(app.rhythm_cursor().0).steps.contains(&s) { track_color(app, vi) } else { hc }, Align::Center); 0.0 }
        Some(s) => { let w = c.text(&slot_no(s), cx + 22.0, 18.0, Face::R12, hc, Align::Center); cx + 22.0 + w / 2.0 + 6.0 }
        None => { let w = c.text(&(vi + 1).to_string(), cx + 22.0, 18.0, Face::R12, hc, Align::Center); cx + 22.0 + w / 2.0 + 6.0 }
    } };
    // the marks show only when on
    let mut fx = mx;
    if t.mute && !bare { flag(c, fx, 18.0, "M", col::MUTE); fx += 15.0; }
    if t.solo && !bare { flag(c, fx, 18.0, "S", col::SOLO); }
    // its name (its own, else DRM1 GTR2 …: the sound and which one), always, in its colour
    let nx = fx + if t.solo { 15.0 } else { 0.0 };
    let nw = if bare || app.inner.is_some() { 0.0 } else { c.text(&app.song.track_name(vi), nx, 18.0, Face::R12, dim(track_color(app, vi), 0.85), Align::Left) };
    // the bars view: the bar's repeats and jumps after it
    if let Some(s) = bar.filter(|_| !bare) { mark_signs(c, &app.song.mark(s), nx + nw + 8.0, 18.0, true, cx + BAR_SP - 32.0, col::MARK); }
    // no colour bar under the header: its name is in the column's colour
    // (every column in its full colours, wherever the cursor is)
    // the beats: on the leftmost column only (and on a bars-view cell in another meter than the first's); elsewhere just the tick
    // closest to a note that is off the grid (below)
    let beats = piece_dots(app, geo, &pieces);
    // (a bar missing past the song's end counts too: its room makes the cell's rows closer together or further apart)
    let first_cell = |s: usize| s == app.bar_first() || (0..app.stacked()).any(|i| app.song.slot_end(s + i) != app.song.slot_end(app.bar_first() + i));
    let all_beats = app.inner.is_some() || bar.map_or(app.view_cols().first() == Some(&vi), first_cell);
    if all_beats { for (t, d) in &beats { touches::beat(c, x, geo.time_y(*t), *d); } }
    // a column that doesn't play (muted, or another one is soloed) is dimmed: what is its own, so neither a selection nor (on the
    // leftmost column) the beats, the locks and the playhead, which are every column's
    let quiet = if app.song.audible(vi) { 1.0 } else { SILENT };
    c.fade = if all_beats { 1.0 } else { quiet };
    // the tick closest to `t`: its beat's triangle, else a small grey dot
    let near_tick = |c: &mut Canvas, t: Tk| {
        let g = key(geo.grid());
        let near = time_of((t + g / 2).div_euclid(g) * g);
        match beats.iter().find(|b| (b.0 - near).abs() < 1e-3) {
            Some((t, d)) => if !all_beats { touches::beat(c, x, geo.time_y(*t), *d) },
            None => if near >= 0.0 && near < geo.bar_len() { c.disc(x, geo.time_y(near), 2.5, col::TICK) },
        }
    };
    // by the cursor, the beat closest to it, above or below (half way: the one above)
    if let Some(r) = cur_r.filter(|_| pat && !all_beats) {
        let t = time_of(v.rows[r]);
        if let Some(b) = beats.iter().min_by(|a, b| (a.0 - t).abs().total_cmp(&(b.0 - t).abs())) { touches::beat(c, x, geo.time_y(b.0), b.1); }
    }
    // the start / end locks (I / O) on the dot line: brackets opening down (start) and closing up (end)
    for (l, start) in [(app.player.lock_start, true), (app.player.lock_end, false)] {
        let Some((ls, lt)) = l else { continue };
        let on = time_in(app, &pieces, ls, time_of(lt));
        if let Some(t) = on {
            near_tick(c, key(t));
            let y = geo.time_y(t);
            c.bar(x - 12.0, y - 1.0, 24.0, 2.0, col::PLAY_LOCK);
            c.bar(x - 12.0, if start { y } else { y - 7.0 }, 2.0, 8.0, col::PLAY_LOCK);
        }
    }
    let l = layout(v, geo.room);
    // on the rows as drawn (pushed apart or squeezed), so it crosses a row when that row is heard
    if let Some(t) = play_f { touches::ray(c, x - 12.0, disp_y(v, &l, geo.room, t), 24.0); }
    c.fade = 1.0;
    let sel_cols = app.sel_cols();
    if pat && app.pat_anchor.is_some() && sel_cols.contains(&vi) {
        let (t0, t1) = app.sel_span();
        // the selected rows are in the cursor's pattern; on screen, those of its rows that are shown
        let sel: Vec<usize> = (0..v.rows.len()).filter(|r| { let (s, i) = org[*r]; s == app.view_slot() && { let t = app.voice(vi).rows[i]; t >= t0 && t < t1 } }).collect();
        if let (Some(&a), Some(&b)) = (sel.first(), sel.last()) {
            // reaches over to the next selected column, so the selection reads as one block
            let w = if sel_cols.last() != Some(&vi) { VX_SP } else { COL_W + 6.0 };
            c.round(cx - 6.0, l.0[a] - 12.0, w, l.0[b] - l.0[a] + 24.0, sel_ends(&sel_cols, vi), col::SEL, 0.38);
        }
    }
    c.fade = quiet;
    for sp in &v.splits {
        let idx: Vec<usize> = v.rows.iter().enumerate().filter(|(_, rt)| **rt >= sp.t0 && **rt < sp.t1).map(|(i, _)| i).collect();
        if idx.is_empty() { continue; }
        // the tuplet bracket hugs the column's dot line on its left, ticks pointing at it, its number in the middle of it (left
        // of it, it covered the ends of the fx of the column before); short of the next tuplet's where rows are close together
        let (a, b) = (idx[0], *idx.last().unwrap());
        let reach = |gap: f32| (gap / 2.0 - 1.0).clamp(1.0, 9.0);
        let (y0, y1) = (l.0[a] - reach(a.checked_sub(1).map_or(18.0, |r| l.1[r]).min(20.0)), l.0[b] + reach(l.1[b]));
        let (bx, mid, k) = (x - 11.0, (y0 + y1) / 2.0, 0x5a5a5a);
        c.bar(bx, y0, 1.0, mid - 5.5 - y0, k); c.bar(bx, mid + 5.5, 1.0, y1 - mid - 5.5, k);
        c.bar(bx, y0, 4.0, 1.0, k); c.bar(bx, y1 - 1.0, 4.0, 1.0, k);
        c.text(&sp.n.to_string(), bx + 0.5, mid, Face::B9, col::DIM, Align::Center);
    }
    // a chord group (this column follows the one on its left over a span): a purple bracket right of the dot line,
    // down the whole span, empty rows too
    for (a, b) in v.links.iter().filter(|l| link_shown(app, vi, **l, cur_in(app, &pieces))) {
        let (y0, y1) = (disp_y(v, &l, geo.room, *a) - 9.0, disp_y(v, &l, geo.room, *b) - 11.0);
        let (y1, lk, bx) = (y1.max(y0 + 8.0), dim(col::LINKED, 0.85), x + 14.0);
        c.bar(bx, y0, 2.0, y1 - y0, lk); c.bar(bx, y0, 5.0, 2.0, lk); c.bar(bx, y1 - 2.0, 5.0, 2.0, lk);
    }
    if t.points() { draw_cc(c, app, vi, v, &l, cx, slot, &pieces, geo, play_step, cur_r); c.fade = 1.0; return; }
    let mut prev_oct: Option<i32> = None;
    let mut above = Above::new(vi);
    let colr = track_color(app, vi);
    // NOTES: names on tuned columns (not the built-in kit, not a MIDI drum channel 10)
    let names = app.names && app.song.tuned(vi);
    // a note struck before what is shown here (in an earlier bar, or higher up in the same one) and cut in it: its end's dot
    if let Some((Some(s), lo)) = pieces.first().map(|p| (p.0, p.1)) {
        let mut since = lo;                                    // from that bar's start to the top of this (each bar its own length)
        for back in 0..=if app.inner.is_some() { 0 } else { s } {      // (RHY's programs don't follow each other)
            if back > 0 { since += app.song.slot_end(s - back); }
            if since > MAX_LEN + app.song.slot_end(s - back) { break; }
            let pv = &app.song.patterns[app.song.seq[s - back]][vi];
            for (k, n) in &pv.notes {
                if n.is_blank() || (back == 0 && *k >= lo) { continue; }
                let carry = time_of(*k + n.off + n.len - since);
                if carry <= 0.0 { continue; }
                let y_end = disp_y(v, &l, geo.room, carry).min(geo.bottom());
                let cut = next_note(app, vi, s - back, *k).is_none_or(|(d, off)| n.off + n.len + TOUCH < d + off);
                // (the one whose length is being changed: its end in cyan, wherever it is)
                let growing = pat && vi == app.cur_v && app.is_held(Act::Length) && (s - back, *k) == (app.view_slot(), app.row_time());
                if (cut || growing) && carry <= geo.bar_len() { c.disc(cx + 7.0, y_end, GATE, if growing { col::CYAN } else { note_color(app, n.midi) }); }
            }
        }
    }
    // the notes that sound: the colour smearing from each, under every note's writing
    if !app.player.sounding.is_empty() {
        for (r, rt) in v.rows.iter().enumerate() {
            if !v.notes.contains_key(rt) { continue; }
            let (slot, ri) = org[r];
            let Some(s) = struck(app, vi, slot, app.song.patterns[app.song.seq[slot]][vi].rows[ri], now) else { continue };
            touches::smear(c, cx + NOTE_X + 10.0, l.0[r], s, colr, now);
        }
    }
    // by each note off the grid (nudged, or on a tuplet's row) the closest tick, once each, under every such note's ring
    let off_grid = |rt: Tk, n: &Note| n.off != 0 || rt % key(geo.grid()) != 0;
    let mut ticks: Vec<Tk> = vec![];
    for (rt, n) in v.notes.iter().filter(|(rt, n)| off_grid(**rt, n)) {
        let g = key(geo.grid());
        let k = (rt + n.off + g / 2).div_euclid(g) * g;
        if !ticks.contains(&k) { ticks.push(k); near_tick(c, k); }
    }
    for (r, rt) in v.rows.iter().enumerate() {
        let y = l.0[r];
        let Some(n) = v.notes.get(&key(*rt)) else {
            // an empty row: a faint dash, brighter close to the cursor (emptiness reads as rest)
            let near_cur = cur_r.map(|cr| (cr as i32 - r as i32).abs());
            // only near the cursor: elsewhere an empty row is just space (the dots give the grid)
            let shade = match near_cur { Some(0..=1) if pat => col::FAINT, Some(2..=3) if pat => 0x2a2a2a, _ => continue };
            c.bar(cx + NOTE_X, y - 1.0, 10.0, 2.0, shade);
            continue
        };
        let (slot, ri) = org[r];
        let k = key(app.song.patterns[app.song.seq[slot]][vi].rows[ri]);
        let tt = rt + n.off; let ty = geo.time_y(tt);
        if off_grid(*rt, n) { c.ring(x, ty, 3.0, 1.0, col::LINK); }      // a small ring at its true time
        let here = pat && cur_r == Some(r);
        let y_end = disp_y(v, &l, geo.room, tt + n.len).min(geo.bottom());
        let h = (y_end - y).max(2.0);
        // its length: nothing when it lasts until the next note; cut before it, a dot where it ends, in the note's
        // colour
        let next = next_note(app, vi, slot, k);
        let growing = here && app.is_held(Act::Length);
        if !n.is_blank() && (growing || next.is_none_or(|(d, off)| n.off + n.len + TOUCH < d + off)) {
            let cl = if growing { col::CYAN } else { note_color(app, n.midi) };
            // (its length being changed, and past what is shown: at the bottom)
            if growing || time_of(tt + n.len) <= geo.bar_len() { c.disc(cx + 7.0, (y + h).max(y + 3.0 * GATE), GATE, cl); }
        }
        let px = cx + 19.5;
        let gap = row_room(v, &l.1, r, geo.room);
        let ((face, cell), size) = (note_size(gap), sign_size(gap));
        // the symbols: a velocity and an octave only where they change (and on the first note shown)
        let new = if app.signs { above.next(app, slot, k, n) } else { New::default() };
        if !app.signs { vel_square_sized(c, px, y, n.vel, cell, VEL); }
        else if new.vel || (here && app.is_held(Act::Velocity)) {
            // (0 is silent: an empty ring, no spark)
            if n.vel <= 0 { c.ring(px, y, size * 0.3, 1.0, col::DIM); } else { c.sign(Sign::Vel(n.vel.min(100) as u8), px, y, size, VEL); }
        }
        if here && app.is_held(Act::Velocity) { c.stroke_rect(px - 9.5, y - 9.5, 19.0, 19.0, col::CYAN); }
        if n.is_blank() {                                        // a blank: a chord note left out
            c.text("0", cx + NOTE_X, y, face, col::DIM, Align::Left);
            draw_fx_labels(c, n, cx, y);
            continue;
        }
        let o = oct_of(n.midi);
        let sign = match prev_oct { Some(p) if o > p => "+", Some(p) if o < p => "-", _ => "" };
        prev_oct = Some(o);
        // the degree always starts at the same x (so the numbers line up); the +/- hangs to its left
        // (not with the symbols: the octave's says it)
        if !sign.is_empty() && !app.signs { c.text(sign, cx + NOTE_X - 1.0, y, face, col::TEXT, Align::Right); }
        // the degree in its colour (as in the harmonic view), the octave lavender
        let dc = DEGREE_COLORS[n.midi.rem_euclid(12) as usize];
        if app.signs {
            degree_sign(c, pc_of(n.midi) as u8, cx + NOTE_X + 6.0, y, size);
            if new.oct { octave_sign(c, o as i8, cx + NOTE_X + 27.5, y, size * 0.9); }
            if new.up { c.sign(Sign::Pin, cx + NOTE_X + 27.5, y, size * 0.9, sign_color(pc_of(n.midi) as u8)); }
        } else {
            let w = c.text(NAMES[pc_of(n.midi) as usize], cx + NOTE_X, y, face, dc, Align::Left);
            c.text(&o.to_string(), cx + NOTE_X + w + 3.0, y, face, col::OCT, Align::Left);
        }
        // NOTES on: the note's name as heard instead of its fx (a dot says it has some), but on drum columns and on the
        // cursor's column while the cursor is on its fx
        if names && !(pat && vi == app.cur_v && app.cur_fx.is_some()) {
            let (root, scale) = app.song.tonality_at(slot, vi, k);
            let shift = app.song.shift_of(vi);
            let pitch = n.midi + root + shift;
            let nf = match face { Face::B20 => Face::B13, Face::B12 => Face::B11, _ => Face::B9 };
            let name = if (0..=127).contains(&pitch) { spell(n.midi, pitch, root + shift, scale) } else { "–".into() };
            // the octave a step under the letter, as the degrees' are
            let split = name.find(|ch: char| ch.is_ascii_digit() || ch == '-').unwrap_or(name.len());
            let w = c.text(&name[..split], cx + FX_X, y, nf, col::NAME, Align::Left);
            let w2 = c.text(&name[split..], cx + FX_X + w + 1.0, y, nf, col::OCT, Align::Left);
            if !n.fx.is_empty() { c.disc(cx + FX_X + w + w2 + 5.0, y, 1.5, col::FX); }
        } else { draw_fx_labels(c, n, cx, y); }
    }
    c.fade = 1.0;
}

// ----- the drum grid (V, on drum views) -----

/// The drum grid: a lane is this wide (twelve lanes and a gap fit the room of a bar).
pub(super) const LANE_W: f32 = 13.0;

/// The drum grid: six bars side by side, each a grid of the paired drum views' columns (lanes, up to twelve)
/// by the bar's 16ths, read down a bar and on to the next. Each hit is a square at its true time (a nudge moves
/// the square off its cell, a tuplet's hits sit at their own times), its velocity as the notes' dithered 4x4
/// square, brighter as it gets louder. The variation (the octave: the kit plays each kind of drum differently in
/// each) as lines: one above the square an octave up (an open hat), two two octaves up, one under it an octave
/// down; none in the kit's own octave. A hit of another drum than the lane's own has a grey outline.
/// The drum grid's lane colours, one per drum kind (by pitch class: kick stick snare clap tom conga ride hat
/// shaker china bell crash), so each lane reads apart even when all share a channel.
pub const DRUM_COLORS: [Color; 12] = [
    0xff5a5a, 0xe8e8e8, 0xffe066, 0xff8fd8, 0xff9a3d, 0xc8e65a,
    0x5ad1ff, 0x5affc8, 0x9aff5a, 0x8a8aff, 0xd88aff, 0x4a9dff,
];

pub(super) fn draw_drums(c: &mut Canvas, app: &App, glide: &dyn Fn(usize) -> Option<f64>, now: f64) {
    let pat = app.focus == Focus::Pattern;
    let lanes = app.drum_lanes();
    let split = app.drum_split();
    let lane_x = |bx: f32, j: usize| bx + j as f32 * LANE_W + if j >= split && split > 0 && split < lanes.len() { 4.0 } else { 0.0 };
    let own: Vec<i32> = lanes.iter().map(|vi| app.lane_pc(*vi)).collect();
    let sel = (pat && app.pat_anchor.is_some()).then(|| (app.sel_cols(), app.sel_span()));
    for k in 0..BARS_SHOWN {
        let s = app.bar_first() + k;
        let geo = Geo::slot(&app.song, s);                     // (each bar in its own meter)
        if s >= app.song.seq.len() { break; }
        let (x, mine) = (bar_x(k), s == app.view_slot());
        let bx = x + 4.0;                                       // the first lane's left edge, right of the dots
        bar_heading(c, app, x, s, mine && pat);
        for (t, d) in tick_dots(geo, 0.0) { touches::beat(c, x - 4.0, geo.time_y(t), d); }
        for (l, start) in [(app.player.lock_start, true), (app.player.lock_end, false)] {
            let Some((ls, lt)) = l else { continue };
            if ls != s { continue; }
            let y = geo.time_y(lt);
            c.bar(x - 12.0, y - 1.0, 16.0, 2.0, col::PLAY_LOCK);
            c.bar(x - 12.0, if start { y } else { y - 7.0 }, 2.0, 8.0, col::PLAY_LOCK);
        }
        // the beats: a faint line across the lanes where each starts
        let right = lane_x(bx, lanes.len().max(1) - 1) + LANE_W;
        for b in 1..(geo.bar_len() as usize / 4) { c.bar(bx, geo.time_y(b as f64 * 4.0) - geo.row_h() / 2.0, right - bx, 1.0, col::GUIDE); }
        if let Some((cols, (t0, t1))) = &sel {
            if mine {
                let js: Vec<usize> = (0..lanes.len()).filter(|j| cols.contains(&lanes[*j])).collect();
                if let (Some(&a), Some(&b)) = (js.first(), js.last()) {
                    let (xa, xb) = (lane_x(bx, a), lane_x(bx, b) + LANE_W);
                    c.bar_a(xa, geo.time_y(*t0) - geo.row_h() / 2.0, xb - xa, (t1 - t0) as f32 * geo.sp(), col::SEL, 0.38);
                }
            }
        }
        for (j, &vi) in lanes.iter().enumerate() {
            let lx = lane_x(bx, j);
            let cx = lx + LANE_W / 2.0;
            let colr = DRUM_COLORS[own[j].rem_euclid(12) as usize];
            let here = mine && vi == app.cur_v;
            // two-digit numbers are wider than a lane: every other one a line up, so they never run together
            let ny = if lanes.iter().any(|l| *l >= 9) && j % 2 == 1 { 28.0 } else { 37.0 };
            let audible = app.song.audible(vi);
            if !bare(app) {
                ms_num(c, app, vi, cx, ny, Face::B9, if here && pat { col::TEXT } else { col::DIM }, Align::Center);
                c.bar(lx + 2.0, 47.0, LANE_W - 4.0, 2.0, if audible { colr } else { dim(colr, 0.3) });
            }
            let v = slot_v(app, vi, s);
            // a chord group with the lane on its left: a purple line on the boundary, down the linked span
            if j > 0 && lanes[j - 1] + 1 == vi {
                for (a, b) in v.links.iter().filter(|l| link_shown(app, vi, **l, mine.then(|| app.row_time()))) {
                    let (y0, y1) = (geo.time_y(*a) - geo.row_h() / 2.0 + 1.0, geo.time_y(*b) - geo.row_h() / 2.0 - 1.0);
                    c.bar(lx - 0.5, y0, 1.0, y1.max(y0 + 4.0) - y0, col::LINKED);
                }
            }
            for (r, rt) in v.rows.iter().enumerate() {
                let next = v.rows.get(r + 1).copied().unwrap_or(v.end);
                let gap = ((next - rt) as f32 * geo.sp()).min(geo.row_h());
                let cell: f32 = if gap >= 18.0 { 2.5 } else if gap >= 12.0 { 2.0 } else { 1.5 };
                let side = 4.0 * cell + 1.5;
                let n = v.notes.get(&key(*rt));
                if n.is_some() && !audible { c.fade = SILENT; }        // (its notes; the grid stays)
                match n {
                    None => {                           // an empty step: the square's outline
                        let (y, e) = (geo.time_y(*rt), side.min(gap - 2.5));   // dense rows: smaller, so they don't touch
                        c.stroke_rect(cx - e / 2.0, y - e / 2.0, e, e, if mine { 0x343434 } else { 0x282828 });
                    }
                    Some(n) if n.is_blank() => c.bar(cx - 2.0, geo.time_y(*rt) - 0.5, 4.0, 1.0, col::DIM),
                    Some(n) => {
                        let y = geo.time_y(rt + n.off);
                        let g = note_glow(app, vi, s, key(*rt), now);
                        if g > 0.01 { c.glow(cx, y, 18.0, colr, if app.paper { 0.9 } else { 0.55 } * g); }
                        // louder: more cells lit (always full colour)
                        vel_square_sized(c, cx, y, n.vel, cell, colr);
                        let (_, var) = crate::sound::drum_of(n.midi.clamp(0, 127) as u8);
                        let mark = 0xd8d8d8;
                        let (x0, half) = (cx - side / 2.0, side / 2.0);
                        match var {
                            0 => c.bar(x0, y + half + 1.5, side, 1.5, mark),
                            2 => c.bar(x0, y - half - 3.0, side, 1.5, mark),
                            3 => { c.bar(x0, y - half - 3.0, side, 1.5, mark); c.bar(x0, y - half - 6.0, side, 1.5, mark); }
                            _ => {}
                        }
                        if pc_of(n.midi) != own[j] { c.stroke_rect(x0 - 1.5, y - half - 1.5, side + 3.0, side + 3.0, col::DIM); }
                    }
                }
                c.fade = 1.0;
            }
            if here {
                let cr = app.cur_s().min(v.rows.len() - 1);
                let rt = v.rows[cr];
                let next = v.rows.get(cr + 1).copied().unwrap_or(v.end);
                let h = (time_of(next - rt) as f32 * geo.sp()).min(geo.row_h()).max(10.0);
                let y = geo.time_y(rt + v.notes.get(&rt).map_or(0, |n| n.off));
                if pat { halo(c, app, cx, y, now); }
                c.stroke_rect(lx - 0.5, y - h / 2.0, LANE_W + 1.0, h, if pat { CURSOR } else { col::BOX_DIM });
            }
        }
        if let Some(t) = glide(s) { touches::ray(c, x - 12.0, geo.time_y(t), right - x + 12.0); }
    }
}

pub(super) const DITHER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// Cells of 16 lit for a velocity 0–100 (any non-zero velocity lights at least one).
pub fn vel_cells(vel: i32) -> usize { ((vel.clamp(0, 100) as f32) * 16.0 / 100.0).ceil() as usize }

/// Velocity as a 4x4 square centred on (cx, cy): lit cells whitish, the rest red, dithered.
/// How big a note is drawn on a row `gap` px tall: its face and velocity cell size (dense tuplets get smaller).
pub(super) fn note_size(gap: f32) -> (Face, f32) { if gap >= MIN_GAP - 0.5 { (Face::B20, 3.5) } else if gap >= 12.5 { (Face::B12, 2.5) } else { (Face::B9, 2.0) } }

/// The symbols' seven colours, 1 to 7: champagne, turquoise, green, pink, orange, blue, violet (the numbers have their own, `DEGREE_COLORS`).
pub(super) const SIGN_COLORS: [Color; 7] = [0xffe08a, 0x35ddd0, DEGREE_COLORS[4], DEGREE_COLORS[5], 0xff8f4a, 0x4a7dff, 0xb066ff];
/// A degree's of them, by its pitch class: a flat has its degree's.
pub(super) fn sign_color(pc: u8) -> Color { SIGN_COLORS[[0, 1, 1, 2, 2, 3, 4, 4, 5, 5, 6, 6][pc as usize % 12]] }
/// An octave's dot (or ring): a pale lavender, brighter than an octave's number.
const RIPPLES: Color = 0xe4e0ff;
/// Its curve, one octave from the dot, two, three: bronze, silver, gold.
const RIPPLE_COLORS: [Color; 3] = [0xc87a42, 0xc6ced8, 0xffc93c];
/// An octave's symbol.
pub(super) fn octave_sign(c: &mut Canvas, oct: i8, x: f32, y: f32, size: f32) {
    c.sign(Sign::Octave(oct, 0), x, y, size, RIPPLES);
    if let Some(far) = (signs::curves(oct) as usize).checked_sub(1) { c.sign(Sign::Octave(oct, 1), x, y, size, RIPPLE_COLORS[far]); }
}
/// The curve under a flat's symbol: a colour none of the seven degrees has, the same for all five flats.
const CRADLE: Color = 0xffffff;
/// A degree's symbol. Seven colours: a flat has its degree's, only the curve under it is `CRADLE`.
pub(super) fn degree_sign(c: &mut Canvas, pc: u8, x: f32, y: f32, size: f32) {
    c.sign(Sign::Degree(pc), x, y, size, sign_color(pc));
    if matches!(pc, 1 | 3 | 6 | 8 | 10) { c.sign(Sign::Cradle, x, y, size, CRADLE); }
}

/// Velocities' one colour, whatever the track, never dimmed.
pub(super) const VEL: Color = 0xffffff;
/// A note's own colour: its degree's.
fn note_color(app: &App, midi: i32) -> Color {
    let pc = pc_of(midi) as usize % 12;
    if app.signs { sign_color(pc as u8) } else { DEGREE_COLORS[pc] }
}
/// The note after the one at `k` of `slot` in column `vi` (a blank counts, it stops the note too; in a later bar too): how much later
/// its row is, and how much later it is heard than that row.
fn next_note(app: &App, vi: usize, slot: usize, k: Tk) -> Option<(Tk, Tk)> {
    let song = &app.song;
    if let Some((t, n)) = song.patterns[song.seq[slot]][vi].notes.range(k + 1..).next() { return Some((t - k, n.off)); }
    if app.inner.is_some() { return None; }                      // (RHY's programs don't follow each other)
    let mut since = song.slot_end(slot) - k;
    // on through the song, and round to its start again
    for s in (slot + 1..song.seq.len()).chain(0..=slot) {
        if let Some((t, n)) = song.patterns[song.seq[s]][vi].notes.iter().next() { return Some((since + t, n.off)); }
        since += song.slot_end(s);
        if since > 2 * MAX_LEN { break; }
    }
    None
}

/// A gap before the next note smaller than this (a sixth of a 16th, less than a dot) reads as touching it.
const TOUCH: Tk = TK / 6;
/// How big the dots of a note's length are (radius).
const GATE: f32 = 2.4;
/// What the symbols write of a note besides its degree: its velocity and its octave where they aren't the note above's (and on the
/// first note shown), the pin (in its degree's colour) where its octave goes up and the last time it changed it went down.
#[derive(Default)]
struct New { vel: bool, oct: bool, up: bool }
/// Going down a column: the note above the next one (the last of an earlier bar too), its velocity and octave, and which way the
/// octave last went (None: not known yet).
struct Above { vi: usize, prev: Option<(i32, i32)>, went: Option<Ordering>, fresh: bool }
impl Above {
    fn new(vi: usize) -> Above { Above { vi, prev: None, went: None, fresh: true } }
    /// Note `n` at time `k` of `slot`, the next one down. A blank is passed over.
    fn next(&mut self, app: &App, slot: usize, k: Tk, n: &Note) -> New {
        if n.is_blank() { return New::default(); }
        let it = (n.vel, oct_of(n.midi));
        let first = std::mem::take(&mut self.fresh);
        if first { self.prev = self.before(app, slot, k).next(); }      // the first on screen: the one before it
        let p = self.prev.replace(it).unwrap_or(it);
        let way = it.1.cmp(&p.1);
        // (looked for only when it goes up: the one before may be far back)
        let up = way == Ordering::Greater && self.went.unwrap_or_else(|| self.before(app, slot, k).map(|b| p.1.cmp(&b.1)).find(|w| w.is_ne()).unwrap_or(Ordering::Equal)) != Ordering::Greater;
        if way.is_ne() { self.went = Some(way); }
        New { vel: first || it.0 != p.0, oct: first || way.is_ne(), up }
    }
    /// The notes before time `k` of `slot`, the last one first: velocity, octave.
    fn before<'a>(&self, app: &'a App, slot: usize, k: Tk) -> impl Iterator<Item = (i32, i32)> + 'a {
        let (song, vi) = (&app.song, self.vi);
        let from = if app.inner.is_some() { slot } else { 0 };       // (RHY's programs don't follow each other)
        (from..=slot).rev().filter_map(move |s| Some((s, song.patterns[song.seq[s]].get(vi)?)))
            .flat_map(move |(s, v)| v.notes.range(..if s == slot { k } else { Tk::MAX }).rev()).filter(|(_, p)| !p.is_blank()).map(|(_, p)| (p.vel, oct_of(p.midi)))
    }
}

/// A symbol's size on a row `gap` px tall, by the face a number would have there; on the closest rows no more than leaves a flat's
/// curve clear of the symbol under it (without it a flat reads as its degree).
fn sign_size(gap: f32) -> f32 { match note_size(gap).0 { Face::B20 => 7.6, Face::B12 => 5.2, _ => 3.8f32.min(0.47 * gap) } }

pub(super) fn vel_square_sized(c: &mut Canvas, cx: f32, cy: f32, vel: i32, cell: f32, on_col: Color) {
    let gap = 0.5;
    let side = 4.0 * cell + 3.0 * gap;
    let snap = |v: f32| (v * c.scale).round() / c.scale;   // whole device pixels: crisp cells
    let (x0, y0) = (snap(cx - side / 2.0), snap(cy - side / 2.0));
    let lit = vel_cells(vel);
    for (r, row) in DITHER.iter().enumerate() {
        for (k, order) in row.iter().enumerate() {
            let on = (*order as usize) < lit;
            c.round(x0 + k as f32 * (cell + gap), y0 + r as f32 * (cell + gap), cell, cell, [cell * 0.3; 4], if on { on_col } else { col::VEL_OFF }, 1.0);
        }
    }
}

/// x and width of each fx slot of a note in a column at `cx`: its fx, then the "+" slot.
/// Where a note's fx labels go (x, width each, "+" last while there is room) and in which face: B11, or B9 with
/// tighter gaps when B11 would run into the next column (its tuplet bracket and dots, `FX_ROOM` right of the column).
/// Still too long in B9: the first ones that fit, then "+n" for the rest (`FxRow.shown`), every hidden slot (and
/// the "+") on that marker, where the cursor shows the one it is on.
pub(super) struct FxRow { xs: Vec<(f32, f32)>, face: Face, shown: usize }
pub(super) fn fx_xs(c: &Canvas, n: &Note, cx: f32) -> FxRow {
    let lay = |face: Face, gap: f32| {
        let mut x = cx + FX_X;
        let mut out = vec![];
        for f in &n.fx { let w = c.measure(&f.label(), face); out.push((x, w)); x += w + gap; }
        if n.fx.len() < MAX_FX { out.push((x, c.measure("+", face))); }
        out
    };
    // (the "+" for one more shows only with the cursor there: it may end closer)
    let fits = |xs: &[(f32, f32)]| {
        let end = |i: usize| i.checked_sub(1).and_then(|i| xs.get(i)).map_or(0.0, |(x, w)| x + w);
        end(n.fx.len()) <= cx + FX_ROOM && end(xs.len()) <= cx + FX_ROOM + 2.0
    };
    let big = lay(Face::B11, FX_GAP);
    if fits(&big) { return FxRow { xs: big, face: Face::B11, shown: n.fx.len() }; }
    let small = lay(Face::B9, FX_TIGHT);
    if fits(&small) { return FxRow { xs: small, face: Face::B9, shown: n.fx.len() }; }
    let mut shown = n.fx.len();
    loop {
        shown -= 1;
        let mark = format!("+{}", n.fx.len() - shown);
        let at = if shown == 0 { cx + FX_X } else { small[shown - 1].0 + small[shown - 1].1 + FX_TIGHT };
        let w = c.measure(&mark, Face::B9);
        if at + w <= cx + FX_ROOM || shown == 0 {
            let mut xs = small[..shown].to_vec();
            while xs.len() < small.len() { xs.push((at, w)); }
            return FxRow { xs, face: Face::B9, shown };
        }
    }
}
/// A note's fx labels in its row (those that fit, then "+n").
pub(super) fn draw_fx_labels(c: &mut Canvas, n: &Note, cx: f32, y: f32) {
    let r = fx_xs(c, n, cx);
    for (fx, (x, _)) in n.fx.iter().zip(&r.xs).take(r.shown) { c.text(&fx.label(), *x, y, r.face, col::FX, Align::Left); }
    if r.shown < n.fx.len() { c.text(&format!("+{}", n.fx.len() - r.shown), r.xs[r.shown].0, y, r.face, col::DIM, Align::Left); }
}
/// How far right of a column's x its fx labels may reach (the next column's bracket and its number start after it).
pub(super) const FX_ROOM: f32 = VX_SP - RX - 14.0;
/// Between fx labels where they have to be close.
const FX_TIGHT: f32 = 2.0;

/// A CC column: the curve going down the bar (value across), its points, the rows as small ticks.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_cc(c: &mut Canvas, app: &App, vi: usize, v: &Voice, l: &(Vec<f32>, Vec<f32>), cx: f32, slot: usize, shown_pieces: &[Piece], geo: Geo, play_step: Option<usize>, cur_r: Option<usize>) {
    // more than one pattern in the column (the seam view, several bars stacked): each piece from its own pattern
    let pieced = shown_pieces.len() > 1;
    let (x0, x1) = (cx + CC_X0, cx + CC_X1);
    let t = &app.song.tracks[vi];
    let (tempo, pedal) = (t.is_tempo(), t.pedal());
    // a tempo column: across, the song's own tempos (its bpm and every point, with some room), at least 40 bpm wide
    let (lo, hi) = if tempo {
        let all = app.song.patterns.iter().flat_map(|p| p.get(vi).into_iter().flat_map(|v| v.points.values().map(|p| p.val as f64)));
        let (mut a, mut b) = all.fold((app.song.bpm, app.song.bpm), |(a, b), x| (a.min(x), b.max(x)));
        if b - a < 40.0 { let m = (a + b) / 2.0; a = m - 20.0; b = m + 20.0; }
        (a - 5.0, b + 5.0)
    } else { (0.0, 127.0) };
    let vx = |val: f64| x0 + (((val - lo) / (hi - lo)).clamp(0.0, 1.0) as f32) * (x1 - x0);
    // the tempo as each shown bar plays it (holds, ramps, what comes in from the bar before)
    type Pieces = Vec<(f64, f64, f64, f64)>;
    let pieces = |s: usize| -> Pieces {
        let mut out = vec![];
        let next = (s + 1 < app.song.seq.len()).then_some(s + 1);
        app.song.tempo_bar(s, next, app.song.tempo_entering(s), |a, b, p, q| out.push((a, b, p, q)));
        out
    };
    let shown: Vec<(usize, Pieces)> = if !tempo { vec![] } else {
        if !pieced { vec![(slot, pieces(slot))] } else { shown_pieces.iter().filter_map(|p| p.0).map(|s| (s, pieces(s))).collect() }
    };
    let curve = |s: usize, voice: &Voice, rt: f64| -> Option<f64> {
        if tempo {
            let p = &shown.iter().find(|(x, _)| *x == s)?.1;
            p.iter().find(|(a, b, _, _)| rt >= *a && rt < *b).map(|(a, b, p, q)| p + (q - p) * (rt - a) / (b - a).max(1e-9))
        } else if pedal { voice.step_at(rt).map(|x| x as f64) } else { voice.cc_at(rt) }
    };
    // the 0 / 64 / 127 guide lines only while the cursor is on the column
    if vi == app.cur_v {
        c.bar(x0, geo.top() - 6.0, 1.0, geo.bar_px() + 12.0, col::GUIDE);
        c.bar(x1, geo.top() - 6.0, 1.0, geo.bar_px() + 12.0, col::GUIDE);
        c.bar((x0 + x1) / 2.0, geo.top() - 6.0, 1.0, geo.bar_px() + 12.0, 0x1a1a1a);
    }
    // row ticks only near the cursor, like the note columns' dashes
    let pat = app.focus == Focus::Pattern;
    for (r, y) in l.0.iter().enumerate() {
        if let Some(d) = cur_r.map(|cr| (cr as i32 - r as i32).abs()).filter(|d| pat && *d <= 3) { c.bar(cx + 2.0, y - 1.0, 6.0, 2.0, if d <= 1 { col::FAINT } else { 0x2a2a2a }); }
    }
    // the curve as each shown pattern plays it (in the seam view, or several bars, each piece from its own pattern)
    let val_at = |t: f64| -> Option<f64> {
        if !pieced { return curve(slot, v, t); }
        let (s, rt) = at_in(shown_pieces, t)?;
        curve(s, &app.song.patterns[app.song.seq[s]][vi], rt)
    };
    // where one shown pattern hands over to the next: the curve breaks there
    let cuts: Vec<f64> = if pieced { shown_pieces.iter().map(|p| time_of(p.3)).filter(|t| *t > 0.0).collect() } else { vec![] };
    let colr = track_color(app, vi);
    // a pedal: down is a filled band, as wide as it is pressed (half-pedal: half), up is nothing
    if pedal {
        let steps = 320;
        for i in 0..steps {
            let (ta, tb) = (i as f64 * geo.bar_len() / steps as f64, (i + 1) as f64 * geo.bar_len() / steps as f64);
            let Some(val) = val_at(ta).filter(|x| *x > 0.0) else { continue };
            let (ya, yb) = (disp_y(v, l, geo.room, ta).min(geo.bottom()), disp_y(v, l, geo.room, tb).min(geo.bottom()));
            c.rect_a(x0, ya, vx(val) - x0, (yb - ya).max(0.5), colr, 0.3);
        }
    }
    if !v.points.is_empty() || pieced || tempo {
        let mut prev: Option<(f32, f32)> = None;
        let steps = 320;
        for i in 0..=steps {
            let t = i as f64 * geo.bar_len() / steps as f64;
            let Some(val) = val_at(t.min(geo.bar_len() - 1e-6)) else { prev = None; continue };
            let (x, y) = (vx(val), disp_y(v, l, geo.room, t).min(geo.bottom()));
            if let Some((px, py)) = prev { if !cuts.iter().any(|k| (t - k).abs() < geo.bar_len() / steps as f64 * 0.5) { c.line(px, py, x, y, 2.0, colr); } }
            prev = Some((x, y));
        }
    }
    let pat = app.focus == Focus::Pattern;
    for (r, rt) in v.rows.iter().enumerate() {
        let Some(p) = v.points.get(&key(*rt)) else { continue };
        let (x, y) = (vx(p.val as f64), l.0[r]);
        c.disc(x, y, 4.5, col::VEL_ON);
        c.disc(x, y, 2.0, colr);
        let right = x + 10.0 + c.measure(&p.val.to_string(), Face::B11) < x1 + 6.0;
        // the values, like the guide lines, only with the cursor on the column
        if vi == app.cur_v { c.text(&p.val.to_string(), if right { x + 9.0 } else { x - 9.0 }, y, Face::B11, col::DIM, if right { Align::Left } else { Align::Right }); }
        if pat && cur_r == Some(r) && app.is_held(Act::Length) { c.ring(x, y, 8.0, 1.0, col::CYAN); }
    }
    if let Some(s) = play_step {
        if let Some(val) = val_at(s as f64) { c.disc(vx(val), disp_y(v, l, geo.room, s as f64), 3.5, col::CYAN); }
    }
}
