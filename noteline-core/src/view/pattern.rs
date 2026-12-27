use super::*;


/// The pattern cursor, over the column drawn at `x` showing `sv`.
/// The cursor's halo after a view change: the playing notes' soft glow, in the cursor's cyan, fading
/// over about a second (gone at the next key).
pub(super) fn halo(c: &mut Canvas, app: &App, x: f32, y: f32, now: f64) {
    let Some(t) = app.halo_at else { return };
    let a = (0.5 * (-(now - t).max(0.0) / 0.45).exp()) as f32;
    if a > 0.01 { c.glow(x, y, 44.0, col::CYAN, if app.paper { 0.8 } else { 1.0 } * a); }
}

pub(super) fn draw_cursor(c: &mut Canvas, app: &App, x: f32, sv: (Voice, Vec<(usize, usize)>), now: f64) {
    let (vd, org) = sv;
    let cr = org.iter().position(|o| *o == (app.view_slot(), app.cur_s())).unwrap_or(0);   // the cursor's row on screen
    let (ys, gaps) = layout(&vd, Geo::screen(app).room);
    let rx = x + RX;
    let bh = (gaps[cr] + 2.0).min(22.0);            // shorter on the rows of a dense tuplet
    let (cx, cy) = (rx + NOTE_X - 14.0, ys[cr] - bh / 2.0 - 1.0);
    let pat = app.focus == Focus::Pattern;
    let edit = app.is_held(Act::Edit);
    let ring = if pat { col::CYAN } else { col::BOX_DIM };
    let note = app.note_at().cloned();
    if pat { halo(c, app, cx + 25.0, cy + bh / 2.0, now); }
    if let (Some(p), true) = (app.point_at(), app.is_cc(app.cur_v)) {
        // on a CC point: a box around the point
        let x = rx + CC_X0 + p.val as f32 / 127.0 * (CC_X1 - CC_X0);
        let by = ys[cr] - 9.0;                          // centred on the point's row (dense rows too)
        if pat && edit { c.rect_a(x - 9.0, by, 18.0, 18.0, col::CYAN, 0.2); }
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
        if pat && edit && i < n.fx.len() { c.rect_a(x - 3.0, fy + 1.0, w + 6.0, 20.0, col::CYAN, 0.15); }
        c.stroke_rect(x - 3.0, fy, w + 7.0, 22.0, ring);
    } else if let (Some(_), None, false) = (app.fx_col, note.as_ref(), app.is_cc(app.cur_v)) {
        // passing an empty row in the fx column: the cursor stays in that column (an empty box)
        c.stroke_rect(rx + FX_X - 3.0, cy, 14.0, 22.0, ring);
    } else {
        if pat && (edit || app.is_held(Act::Nudge)) && note.is_some() { c.rect_a(cx, cy, 50.0, bh, col::CYAN, 0.15); }
        c.stroke_rect(cx, cy, 50.0, bh, ring);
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
    let at = |s: usize| if app.inner.is_some() { app.song.seq.get(s).copied().unwrap_or(s) } else { s };   // (RHY: a step's program)
    app.player.sounding.iter().filter(|s| s.track == vi && s.at.is_some_and(|(q, t)| (at(q), t) == (slot, k)) && now >= s.t0 && now < s.t1 + 0.25)
        .map(|s| { let fade = if now > s.t1 { 1.0 - (now - s.t1) / 0.25 } else { 1.0 }; (0.22 + 0.78 * (-(now - s.t0) / 0.22).exp()) * fade })
        .fold(0.0f64, f64::max) as f32
}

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
        for (t, (d, cl)) in piece_dots(app, geo, &pieces) { c.disc(x, geo.time_y(t), d / 2.0, if mine { cl } else { dim(cl, 0.75) }); }
        // the start / end locks (I / O), as on the other views' dot lines
        for (l, start) in [(app.player.lock_start, true), (app.player.lock_end, false)] {
            let Some((ls, lt)) = l else { continue };
            let Some(t) = time_in(app, &pieces, ls, time_of(lt)) else { continue };
            let y = geo.time_y(t);
            c.rect(x - 12.0, y - 1.0, 24.0, 2.0, col::LOOP);
            c.rect(x - 12.0, if start { y } else { y - 7.0 }, 2.0, 8.0, col::LOOP);
        }
        if let Some(t) = pieces.iter().filter_map(|p| p.0).find_map(|q| glide(q).and_then(|t| time_in(app, &pieces, q, t))) { c.rect(x - 12.0, geo.time_y(t) - 1.0, 24.0, 2.0, col::CYAN); }
        for (j, &vi) in voices.iter().enumerate() {
            let vx = x + OV_X + j as f32 * OV_SP;
            let colr = track_color(app, vi);
            let here = mine && vi == app.cur_v;
            // the column's number, its name under it (four letters at most: the columns are narrow), its colour
            ms_num(c, app, vi, vx + 9.0, 23.0, Face::R12, if here && pat { col::TEXT } else { col::DIM }, Align::Center);
            let name: String = app.song.track_name(vi).chars().take(4).collect();
            c.text(&name, vx + 9.0, 37.0, Face::B9, if here && pat { colr } else { dim(colr, 0.85) }, Align::Center);
            c.rect(vx, 47.0, 18.0, 2.0, colr);
            let (sv, org) = pieces_voice(app, vi, &pieces, m);
            let v = &sv;
            let l = layout(v, geo.room);
            // a row's real place: (slot, its time there); the cursor's row in this stack
            let real = |r: usize| { let (q, i) = org[r]; (q, slot_v(app, vi, q).rows[i]) };
            let cr_at = org.iter().position(|o| *o == (app.view_slot(), app.cur_s()));
            if pat && mine && app.pat_anchor.is_some() && app.sel_cols().contains(&vi) {   // the selection, across its columns
                let (t0, t1) = app.sel_span();
                let sel: Vec<usize> = (0..v.rows.len()).filter(|r| { let (q, t) = real(*r); q == app.view_slot() && t >= t0 && t < t1 }).collect();
                if let (Some(&a), Some(&b)) = (sel.first(), sel.last()) { c.rect_a(vx - 4.0, l.0[a] - 12.0, OV_SP, l.0[b] - l.0[a] + 24.0, col::SEL, 0.38); }
            }
            // a chord group: a thin purple line between it and the column on its left, down the linked span
            for (a, b) in &v.links {
                let (y0, y1) = (disp_y(v, &l, geo.room, *a) - 9.0, disp_y(v, &l, geo.room, *b) - 11.0);
                c.rect(vx - 1.25, y0, 1.0, y1.max(y0 + 8.0) - y0, if mine { col::LINKED } else { dim(col::LINKED, 0.8) });
            }
            // a column that doesn't play (muted, or another one soloed) is dimmed
            let audible = app.song.audible(vi);
            for (r, rt) in v.rows.iter().enumerate() {
                let y = l.0[r];
                let Some(n) = v.notes.get(&key(*rt)) else {
                    // an empty row: nothing, but a faint dash in the cursor's column close to it (as in the other layouts)
                    let shade = match cr_at.filter(|_| here).map(|cr| (cr as i32 - r as i32).abs()) { Some(0..=1) if pat => col::FAINT, Some(2..=3) if pat => 0x2a2a2a, _ => continue };
                    c.rect(vx + 3.0, y - 1.0, 10.0, 2.0, shade);
                    continue;
                };
                let (q, qt) = real(r);
                let g = note_glow(app, vi, q, qt, now);
                if g > 0.01 { c.glow(vx + 9.0, y, 22.0, colr, if app.paper { 0.9 } else { 0.55 } * g); }
                let face = ov_face(l.1[r]);
                if n.is_blank() { c.text("0", vx, y, face, col::DIM, Align::Left); continue; }
                // the degree in its colour, the octave grey
                let dc = DEGREE_COLORS[n.midi.rem_euclid(12) as usize];
                let (tc, oc) = if audible { (dc, 0x8a8a8a) } else { (dim(dc, 0.4), 0x4a4a4a) };
                let w = c.text(deg_char(n.midi), vx, y, face, tc, Align::Left);
                // the octave tucked in against its degree: each note reads as one pair, the gap is between notes
                c.text(&oct_of(n.midi).to_string(), vx + w - if face == Face::B20 { 1.5 } else { 0.0 }, y, face, oc, Align::Left);
            }
            // scale / key changes, written just above the note that makes them
            let changes = tonality_changes(app, vi, s);
            for q in pieces.iter().filter_map(|p| p.0) {
                for (r, text) in tonality_changes(app, vi, q) {
                    if let Some(i) = org.iter().position(|o| *o == (q, r)) { change_tag(c, vx + 9.0, l.0[i] - 13.0, &text); }
                }
            }
            // what the leftmost bar starts in, under the column's number (changes carry across bars, so
            // later bars start in what the one before ended in: their own tags say where it changed).
            // Green when it is not the track's own; skipped when the first row changes it anyway.
            let start = app.song.tonality_entering(s, vi);
            let first_row_changes = changes.first().is_some_and(|(r, _)| slot_v(app, vi, s).rows[*r] == 0);
            // only where it differs from the column to its left (seven columns are packed tight: a run of the same shows once)
            let same_as_left = j > 0 && app.song.tonality_entering(s, voices[j - 1]) == start;
            if k == 0 && !first_row_changes && !same_as_left {
                let cl = if start != (app.song.tracks[vi].root, app.song.tracks[vi].scale) { col::FX } else { col::DIM };
                let mut text = format!("{}{}", ROOTS[start.0.rem_euclid(12) as usize], SCALE_SHORT[start.1]);    // "Cmaj"
                // the next column's tag starts a column on: this one stops short of it ("Ebmj" → "Ebm")
                let next_differs = voices.get(j + 1).is_some_and(|nv| app.song.tonality_entering(s, *nv) != start);
                while next_differs && text.chars().count() > 2 && c.measure(&text, Face::B9) > OV_SP - 3.0 { text.pop(); }
                c.text(&text, vx - 1.0, 59.0, Face::B9, cl, Align::Left);
            }
            if let Some(cr) = cr_at.filter(|_| here) {
                let bh = (l.1[cr] + 2.0).min(22.0);
                // round the note's two characters, clear of them (its ink runs from vx + 1 to about vx + 21.5)
                if pat { halo(c, app, vx + 11.0, l.0[cr], now); }
                c.stroke_rect(vx - 1.5, l.0[cr] - bh / 2.0 - 1.0, 25.0, bh, if pat { col::CYAN } else { col::BOX_DIM });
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
    let lc = if changed { if mine && pat { col::FX } else { dim(col::FX, 0.7) } } else if mine && pat { col::TEXT } else { col::DIM };
    // the scale line only where it says something: the cursor's column, a change, or a CC column's number
    if (mine || changed || t.points()) && app.inner.is_none() { c.text(&label, cx + 22.0, 36.0, Face::R12, lc, Align::Center); }
    // header: the column's number (its channel is its colour; the tracks page has it), bars view: the bar's
    // place in the sequence (its slot, from 01); then the mute and solo marks
    let hc = if mine && pat { col::TEXT } else { col::DIM };
    // RHY: the bar's number, in the hits' colour when the chain picked plays it
    let mx = match bar {
        Some(s) if app.inner.is_some() => { c.text(&super::rhythm::bar_no(s), cx + 22.0, 20.0, Face::B16, if app.rhythm_chain(app.rhythm_cursor().0).steps.contains(&s) { track_color(app, vi) } else { hc }, Align::Center); 0.0 }
        Some(s) => { let w = c.text(&slot_no(s), cx + 22.0, 18.0, Face::R12, hc, Align::Center); cx + 22.0 + w / 2.0 + 6.0 }
        None => { let w = c.text(&(vi + 1).to_string(), cx + 22.0, 18.0, Face::R12, hc, Align::Center); cx + 22.0 + w / 2.0 + 6.0 }
    };
    // the marks show only when on
    let mut fx = mx;
    if t.mute { flag(c, fx, 18.0, "M", col::MUTE); fx += 15.0; }
    if t.solo { flag(c, fx, 18.0, "S", col::SOLO); }
    // its name (its own, else DRM1 GTR2 …: the sound and which one), always, in its colour
    let nx = fx + if t.solo { 15.0 } else { 0.0 };
    let nw = if app.inner.is_some() { 0.0 } else { c.text(&app.song.track_name(vi), nx, 18.0, Face::R12, dim(track_color(app, vi), 0.85), Align::Left) };
    // the bars view: the bar's repeats and jumps after it
    if let Some(s) = bar { mark_signs(c, &app.song.mark(s), nx + nw + 8.0, 18.0, true, cx + BAR_SP - 32.0, col::MARK); }
    // no colour bar under the header: the column's colour is its length bars (the overview keeps one)
    // columns away from the cursor: dots, bars and velocity a little dimmer; numbers and fx stay bright
    let fade = if pat && !mine { 0.75 } else { 1.0 };
    for (t, (d, cl)) in piece_dots(app, geo, &pieces) { c.disc(x, geo.time_y(t), d / 2.0, dim(cl, fade)); }
    // the start / end locks (I / O) on the dot line: brackets opening down (start) and closing up (end)
    for (l, start) in [(app.player.lock_start, true), (app.player.lock_end, false)] {
        let Some((ls, lt)) = l else { continue };
        let on = time_in(app, &pieces, ls, time_of(lt));
        if let Some(t) = on {
            let y = geo.time_y(t);
            c.rect(x - 12.0, y - 1.0, 24.0, 2.0, col::LOOP);
            c.rect(x - 12.0, if start { y } else { y - 7.0 }, 2.0, 8.0, col::LOOP);
        }
    }
    let l = layout(v, geo.room);
    // on the rows as drawn (pushed apart or squeezed), so it crosses a row when that row is heard
    if let Some(t) = play_f { c.rect(x - 12.0, disp_y(v, &l, geo.room, t) - 1.0, 24.0, 2.0, col::CYAN); }
    let sel_cols = app.sel_cols();
    if pat && app.pat_anchor.is_some() && sel_cols.contains(&vi) {
        let (t0, t1) = app.sel_span();
        // the selected rows are in the cursor's pattern; on screen, those of its rows that are shown
        let sel: Vec<usize> = (0..v.rows.len()).filter(|r| { let (s, i) = org[*r]; s == app.view_slot() && { let t = app.voice(vi).rows[i]; t >= t0 && t < t1 } }).collect();
        if let (Some(&a), Some(&b)) = (sel.first(), sel.last()) {
            // reaches over to the next selected column, so the selection reads as one block
            let w = if sel_cols.last() != Some(&vi) { VX_SP } else { COL_W + 6.0 };
            c.rect_a(cx - 6.0, l.0[a] - 12.0, w, l.0[b] - l.0[a] + 24.0, col::SEL, 0.38);
        }
    }
    for sp in &v.splits {
        let idx: Vec<usize> = v.rows.iter().enumerate().filter(|(_, rt)| **rt >= sp.t0 && **rt < sp.t1).map(|(i, _)| i).collect();
        if idx.is_empty() { continue; }
        let (y0, y1) = (l.0[idx[0]] - 9.0, l.0[*idx.last().unwrap()] + 9.0);
        // the tuplet bracket hugs the column's dot line on its left, ticks pointing at it
        let bx = x - 11.0;
        c.rect(bx, y0, 1.0, y1 - y0, 0x5a5a5a); c.rect(bx, y0, 4.0, 1.0, 0x5a5a5a); c.rect(bx, y1 - 1.0, 4.0, 1.0, 0x5a5a5a);
        c.text(&sp.n.to_string(), bx - 3.0, (y0 + y1) / 2.0, Face::B11, col::DIM, Align::Right);
    }
    // a chord group (this column follows the one on its left over a span): a purple bracket right of the dot line,
    // down the whole span, empty rows too
    for (a, b) in &v.links {
        let (y0, y1) = (disp_y(v, &l, geo.room, *a) - 9.0, disp_y(v, &l, geo.room, *b) - 11.0);
        let (y1, lk, bx) = (y1.max(y0 + 8.0), dim(col::LINKED, 0.85 * fade), x + 14.0);
        c.rect(bx, y0, 2.0, y1 - y0, lk); c.rect(bx, y0, 5.0, 2.0, lk); c.rect(bx, y1 - 2.0, 5.0, 2.0, lk);
    }
    if t.points() { return draw_cc(c, app, vi, v, &l, cx, slot, &pieces, play_step, cur_r); }
    let mut prev_oct: Option<i32> = None;
    let colr = track_color(app, vi);
    // NOTES: names on tuned columns (not the built-in kit, not a MIDI drum channel 10)
    let names = app.names && app.song.tuned(vi);
    // the bars view: a note from an earlier bar that is still sounding goes on from this bar's top
    if let Some(s) = bar {
        let mut since = 0;                                     // from the earlier bar's start to this one's (each its own length)
        for back in 1..=if app.inner.is_some() { 0 } else { s } {      // (RHY's programs don't follow each other)
            since += app.song.slot_end(s - back);
            if since > MAX_LEN + app.song.slot_end(s - back) { break; }
            let pv = &app.song.patterns[app.song.seq[s - back]][vi];
            for (k, n) in &pv.notes {
                if n.is_blank() { continue; }
                let carry = time_of(*k + n.off + n.len - since);
                if carry <= 0.0 { continue; }
                let y_end = disp_y(v, &l, geo.room, carry).min(geo.bottom());
                let lc = if pv.linked_at(*k) { dim(col::LINKED, 0.8 * fade) } else { dim(colr, 0.62 * fade) };
                c.rect(cx + 5.5, geo.top() - 6.0, 3.0, y_end - geo.top() + 6.0, lc);
                if carry < geo.bar_len() { c.rect(cx + 3.5, y_end - 2.0, 7.0, 3.0, lc); }
            }
        }
    }
    for (r, rt) in v.rows.iter().enumerate() {
        let y = l.0[r];
        let Some(n) = v.notes.get(&key(*rt)) else {
            // an empty row: a faint dash, brighter close to the cursor (emptiness reads as rest)
            let near_cur = cur_r.map(|cr| (cr as i32 - r as i32).abs());
            // only near the cursor: elsewhere an empty row is just space (the dots give the grid)
            let shade = match near_cur { Some(0..=1) if pat => col::FAINT, Some(2..=3) if pat => 0x2a2a2a, _ => continue };
            c.rect(cx + NOTE_X, y - 1.0, 10.0, 2.0, shade);
            continue
        };
        // a note that is playing glows in its column's colour, brightest as it starts
        let (slot, ri) = org[r];
        let k = key(app.song.patterns[app.song.seq[slot]][vi].rows[ri]);
        let glow = note_glow(app, vi, slot, k, now);
        if glow > 0.01 { c.glow(cx + NOTE_X + 10.0, y, 30.0, colr, if app.paper { 0.9 } else { 0.55 } * glow); }
        let tt = rt + n.off; let ty = geo.time_y(tt);
        let off_grid = n.off != 0 || *rt % key(geo.grid()) != 0;   // nudged, or a tuplet row
        if off_grid { c.ring(x, ty, 3.0, 1.0, col::LINK); }      // just a small ring at its true time on the dots
        let here = pat && cur_r == Some(r);
        let y_end = disp_y(v, &l, geo.room, tt + n.len).min(geo.bottom());
        let h = (y_end - y).max(2.0);
        // the column's own colour, dimmed; purple where it follows the column on its left (a chord group)
        let lc = if here && app.is_held(Act::Length) { col::CYAN } else if v.linked_at(*rt) { dim(col::LINKED, 0.8 * fade) } else { dim(colr, 0.62 * fade) };
        c.rect(cx + 5.5, y, 3.0, h, lc); c.rect(cx + 3.5, y + h - 2.0, 7.0, 3.0, lc);
        let px = cx + 19.5;
        let (face, cell) = note_size(l.1[r]);
        vel_square_sized(c, px, y, n.vel, cell, dim(colr, fade));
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
        if !sign.is_empty() { c.text(sign, cx + NOTE_X - 1.0, y, face, col::TEXT, Align::Right); }
        // the degree in its colour (as in the harmonic view), the octave lavender
        let w = c.text(NAMES[pc_of(n.midi) as usize], cx + NOTE_X, y, face, DEGREE_COLORS[n.midi.rem_euclid(12) as usize], Align::Left);
        c.text(&o.to_string(), cx + NOTE_X + w + 3.0, y, face, col::OCT, Align::Left);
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
        for (t, (d, cl)) in tick_dots(geo, 0.0) { c.disc(x - 4.0, geo.time_y(t), d / 2.0, if mine { cl } else { dim(cl, 0.75) }); }
        for (l, start) in [(app.player.lock_start, true), (app.player.lock_end, false)] {
            let Some((ls, lt)) = l else { continue };
            if ls != s { continue; }
            let y = geo.time_y(lt);
            c.rect(x - 12.0, y - 1.0, 16.0, 2.0, col::LOOP);
            c.rect(x - 12.0, if start { y } else { y - 7.0 }, 2.0, 8.0, col::LOOP);
        }
        // the beats: a faint line across the lanes where each starts
        let right = lane_x(bx, lanes.len().max(1) - 1) + LANE_W;
        for b in 1..(geo.bar_len() as usize / 4) { c.rect(bx, geo.time_y(b as f64 * 4.0) - geo.row_h() / 2.0, right - bx, 1.0, col::GUIDE); }
        if let Some((cols, (t0, t1))) = &sel {
            if mine {
                let js: Vec<usize> = (0..lanes.len()).filter(|j| cols.contains(&lanes[*j])).collect();
                if let (Some(&a), Some(&b)) = (js.first(), js.last()) {
                    let (xa, xb) = (lane_x(bx, a), lane_x(bx, b) + LANE_W);
                    c.rect_a(xa, geo.time_y(*t0) - geo.row_h() / 2.0, xb - xa, (t1 - t0) as f32 * geo.sp(), col::SEL, 0.38);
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
            ms_num(c, app, vi, cx, ny, Face::B9, if here && pat { col::TEXT } else { col::DIM }, Align::Center);
            let audible = app.song.audible(vi);
            c.rect(lx + 2.0, 47.0, LANE_W - 4.0, 2.0, if audible { colr } else { dim(colr, 0.3) });
            let v = slot_v(app, vi, s);
            // a chord group with the lane on its left: a purple line on the boundary, down the linked span
            if j > 0 && lanes[j - 1] + 1 == vi {
                for (a, b) in &v.links {
                    let (y0, y1) = (geo.time_y(*a) - geo.row_h() / 2.0 + 1.0, geo.time_y(*b) - geo.row_h() / 2.0 - 1.0);
                    c.rect(lx - 0.5, y0, 1.0, y1.max(y0 + 4.0) - y0, col::LINKED);
                }
            }
            for (r, rt) in v.rows.iter().enumerate() {
                let next = v.rows.get(r + 1).copied().unwrap_or(v.end);
                let gap = ((next - rt) as f32 * geo.sp()).min(geo.row_h());
                let cell: f32 = if gap >= 18.0 { 2.5 } else if gap >= 12.0 { 2.0 } else { 1.5 };
                let side = 4.0 * cell + 1.5;
                match v.notes.get(&key(*rt)) {
                    None => {                           // an empty step: the square's outline
                        let (y, e) = (geo.time_y(*rt), side.min(gap - 2.5));   // dense rows: smaller, so they don't touch
                        c.stroke_rect(cx - e / 2.0, y - e / 2.0, e, e, if mine { 0x343434 } else { 0x282828 });
                    }
                    Some(n) if n.is_blank() => c.rect(cx - 2.0, geo.time_y(*rt) - 0.5, 4.0, 1.0, col::DIM),
                    Some(n) => {
                        let y = geo.time_y(rt + n.off);
                        let g = note_glow(app, vi, s, key(*rt), now);
                        if g > 0.01 { c.glow(cx, y, 18.0, colr, if app.paper { 0.9 } else { 0.55 } * g); }
                        // louder: more cells lit (always full colour)
                        vel_square_sized(c, cx, y, n.vel, cell, if audible { colr } else { dim(colr, 0.4) });
                        let (_, var) = crate::sound::drum_of(n.midi.clamp(0, 127) as u8);
                        let mark = if audible { 0xd8d8d8 } else { col::DIM };
                        let (x0, half) = (cx - side / 2.0, side / 2.0);
                        match var {
                            0 => c.rect(x0, y + half + 1.5, side, 1.5, mark),
                            2 => c.rect(x0, y - half - 3.0, side, 1.5, mark),
                            3 => { c.rect(x0, y - half - 3.0, side, 1.5, mark); c.rect(x0, y - half - 6.0, side, 1.5, mark); }
                            _ => {}
                        }
                        if pc_of(n.midi) != own[j] { c.stroke_rect(x0 - 1.5, y - half - 1.5, side + 3.0, side + 3.0, col::DIM); }
                    }
                }
            }
            if here {
                let cr = app.cur_s().min(v.rows.len() - 1);
                let rt = v.rows[cr];
                let next = v.rows.get(cr + 1).copied().unwrap_or(v.end);
                let h = (time_of(next - rt) as f32 * geo.sp()).min(geo.row_h()).max(10.0);
                let y = geo.time_y(rt + v.notes.get(&rt).map_or(0, |n| n.off));
                if pat { halo(c, app, cx, y, now); }
                c.stroke_rect(lx - 0.5, y - h / 2.0, LANE_W + 1.0, h, if pat { col::CYAN } else { col::BOX_DIM });
            }
        }
        if let Some(t) = glide(s) { c.rect(x - 12.0, geo.time_y(t) - 1.0, right - x + 12.0, 1.5, col::CYAN); }
    }
}

pub(super) const DITHER: [[u8; 4]; 4] = [[0, 8, 2, 10], [12, 4, 14, 6], [3, 11, 1, 9], [15, 7, 13, 5]];

/// Cells of 16 lit for a velocity 0–100 (any non-zero velocity lights at least one).
pub fn vel_cells(vel: i32) -> usize { ((vel.clamp(0, 100) as f32) * 16.0 / 100.0).ceil() as usize }

/// Velocity as a 4x4 square centred on (cx, cy): lit cells whitish, the rest red, dithered.
/// How big a note is drawn on a row `gap` px tall: its face and velocity cell size (dense tuplets get smaller).
pub(super) fn note_size(gap: f32) -> (Face, f32) { if gap >= MIN_GAP - 0.5 { (Face::B20, 3.5) } else if gap >= 12.5 { (Face::B12, 2.5) } else { (Face::B9, 2.0) } }

pub(super) fn vel_square_sized(c: &mut Canvas, cx: f32, cy: f32, vel: i32, cell: f32, on_col: Color) {
    let gap = 0.5;
    let side = 4.0 * cell + 3.0 * gap;
    let snap = |v: f32| (v * c.scale).round() / c.scale;   // whole device pixels: crisp cells
    let (x0, y0) = (snap(cx - side / 2.0), snap(cy - side / 2.0));
    let lit = vel_cells(vel);
    for (r, row) in DITHER.iter().enumerate() {
        for (k, order) in row.iter().enumerate() {
            let on = (*order as usize) < lit;
            c.rect(x0 + k as f32 * (cell + gap), y0 + r as f32 * (cell + gap), cell, cell, if on { on_col } else { col::VEL_OFF });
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
    let fits = |xs: &[(f32, f32)]| xs.last().map_or(0.0, |(x, w)| x + w) <= cx + FX_ROOM;
    let big = lay(Face::B11, FX_GAP);
    if fits(&big) { return FxRow { xs: big, face: Face::B11, shown: n.fx.len() }; }
    let small = lay(Face::B9, 3.0);
    if fits(&small) { return FxRow { xs: small, face: Face::B9, shown: n.fx.len() }; }
    let mut shown = n.fx.len();
    loop {
        shown -= 1;
        let mark = format!("+{}", n.fx.len() - shown);
        let at = if shown == 0 { cx + FX_X } else { small[shown - 1].0 + small[shown - 1].1 + 3.0 };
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
/// How far right of a column's x its fx labels may reach (the next column's bracket starts after it).
pub(super) const FX_ROOM: f32 = VX_SP - RX - 10.0;

/// A CC column: the curve going down the bar (value across), its points, the rows as small ticks.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_cc(c: &mut Canvas, app: &App, vi: usize, v: &Voice, l: &(Vec<f32>, Vec<f32>), cx: f32, slot: usize, shown_pieces: &[Piece], play_step: Option<usize>, cur_r: Option<usize>) { let geo = Geo::screen(app);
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
        c.rect(x0, geo.top() - 6.0, 1.0, geo.bar_px() + 12.0, col::GUIDE);
        c.rect(x1, geo.top() - 6.0, 1.0, geo.bar_px() + 12.0, col::GUIDE);
        c.rect((x0 + x1) / 2.0, geo.top() - 6.0, 1.0, geo.bar_px() + 12.0, 0x1a1a1a);
    }
    // row ticks only near the cursor, like the note columns' dashes
    let pat = app.focus == Focus::Pattern;
    for (r, y) in l.0.iter().enumerate() {
        if let Some(d) = cur_r.map(|cr| (cr as i32 - r as i32).abs()).filter(|d| pat && *d <= 3) { c.rect(cx + 2.0, y - 1.0, 6.0, 2.0, if d <= 1 { col::FAINT } else { 0x2a2a2a }); }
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
        if pat && cur_r == Some(r) && app.is_held(Act::Length) { c.ring(x, y, 8.0, 1.0, col::LEN); }
    }
    if let Some(s) = play_step {
        if let Some(val) = val_at(s as f64) { c.disc(vx(val), disp_y(v, l, geo.room, s as f64), 3.5, col::CYAN); }
    }
}
