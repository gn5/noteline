//! The sequence's marks drawn (2026-12-12): repeat signs, endings, Segno, Coda, Fine, D.C. / D.S., as small vector signs (the
//! font has no 𝄋 or ⊕): beside each slot on the SEQ list, by each bar on the pattern screen, and in the marks map.
use super::*;
use crate::app::{MarkCell, MARK_ROWS};

/// The signs of `m` from `x` on, centred on `y`; `short`: jumps as DC / DS with a small F or Coda after them. Stops before
/// `right` (at the first that doesn't fit). The x where they end.
pub(super) fn mark_signs(c: &mut Canvas, m: &Marks, x: f32, y: f32, short: bool, right: f32, k: Color) -> f32 { signs(c, m, x, y, short, right, k, true) }
/// How wide `mark_signs` draws them (nothing drawn).
pub(super) fn mark_width(c: &mut Canvas, m: &Marks, short: bool, right: f32) -> f32 { signs(c, m, 0.0, 0.0, short, right, 0, false) }

#[allow(clippy::too_many_arguments)]
fn signs(c: &mut Canvas, m: &Marks, x0: f32, y: f32, short: bool, right: f32, k: Color, draw: bool) -> f32 {
    let mut x = x0;
    // in score order, up to the first that doesn't fit (a later, smaller one drawn past a missing :‖ would mislead)
    let full = std::cell::Cell::new(false);
    let fits = |x: f32, w: f32| { if x + w > right { full.set(true); } !full.get() };
    let text = |c: &mut Canvas, t: &str, x: f32, y: f32, f: Face| if draw { c.text(t, x, y, f, k, Align::Left) } else { c.measure(t, f) };
    if m.start && fits(x, 10.0) { if draw { repeat_sign(c, x, y, true, k); } x += 12.0; }
    if m.ending != 0 {
        let t: String = (0..MAX_TIMES).filter(|i| m.ending & (1 << i) != 0).map(|i| format!("{}.", i + 1)).collect();
        let w = c.measure(&t, Face::B11) + 3.0;
        if fits(x, w) {
            if draw { c.rect(x, y - 8.0, w, 1.0, k); c.rect(x, y - 8.0, 1.0, 5.0, k); }
            text(c, &t, x + 2.5, y + 1.5, Face::B11);
            x += w + 3.0;
        }
    }
    if m.segno && fits(x, 10.0) { if draw { segno(c, x + 5.0, y, k); } x += 12.0; }
    if m.coda && fits(x, 12.0) { if draw { coda(c, x + 6.0, y, 4.0, k); } x += 14.0; }
    if m.end > 0 && fits(x, 10.0) {
        if draw { repeat_sign(c, x, y, false, k); }
        x += 12.0;
        if m.end > 2 { x += text(c, &format!("×{}", m.end), x - 1.0, y + 1.0, Face::B9) + 3.0; }
    }
    if m.to_coda && fits(x, 18.0) { x += text(c, "→", x, y, Face::R12) + 1.0; if draw { coda(c, x + 5.0, y, 3.5, k); } x += 12.0; }
    if m.fine && fits(x, c.measure("Fine", Face::B9)) { x += text(c, "Fine", x, y + 1.0, Face::B9) + 3.0; }
    if m.jump != Jump::None {
        let (dc, al) = match m.jump { Jump::Dc => ("D.C.", 0), Jump::DcFine => ("D.C.", 1), Jump::DcCoda => ("D.C.", 2), Jump::Ds => ("D.S.", 0), Jump::DsFine => ("D.S.", 1), _ => ("D.S.", 2) };
        let dc = if short { dc.replace('.', "") } else { dc.to_string() };
        if fits(x, c.measure(&dc, Face::B9)) {
            x += text(c, &dc, x, y + 1.0, Face::B9) + 2.0;
            match al {
                1 => { let f = if short { "F" } else { "al Fine" }; if fits(x, c.measure(f, Face::B9)) { x += text(c, f, x, y + 1.0, Face::B9) + 2.0; } }
                2 if fits(x, 10.0) => { if draw { coda(c, x + 4.5, y, 3.5, k); } x += 11.0; }
                _ => {}
            }
        }
    }
    x - x0
}

/// `‖:` (`start`) or `:‖`, 10 px wide.
fn repeat_sign(c: &mut Canvas, x: f32, y: f32, start: bool, k: Color) {
    let (thick, thin, dots) = if start { (x, x + 4.0, x + 7.5) } else { (x + 7.0, x + 5.0, x + 1.5) };
    c.rect(thick, y - 7.0, 2.5, 14.0, k);
    c.rect(thin, y - 7.0, 1.0, 14.0, k);
    c.disc(dots + 0.5, y - 2.5, 1.3, k);
    c.disc(dots + 0.5, y + 2.5, 1.3, k);
}

/// The Segno: an S crossed by a slash, a dot either side.
fn segno(c: &mut Canvas, cx: f32, y: f32, k: Color) {
    c.text("S", cx, y, Face::B12, k, Align::Center);
    c.line(cx - 4.5, y + 6.0, cx + 4.5, y - 6.0, 1.2, k);
    c.disc(cx - 4.0, y - 1.0, 1.1, k);
    c.disc(cx + 4.0, y + 1.0, 1.1, k);
}

/// The Coda: a ring crossed.
fn coda(c: &mut Canvas, cx: f32, y: f32, r: f32, k: Color) {
    c.ring(cx, y, r, 1.2, k);
    c.rect(cx - r - 2.0, y - 0.5, 2.0 * r + 4.0, 1.0, k);
    c.rect(cx - 0.5, y - r - 2.0, 1.0, 2.0 * r + 4.0, k);
}

/// The marks map (B tapped on a slot): a row per family, each cell its sign over its name; the cursor's cell boxed in cyan,
/// the marks the slot has in white. Beside the SEQ list's row at `y`.
pub(super) fn draw_marks_map(c: &mut Canvas, app: &App, cur: (usize, usize), y: f32) {
    let cw = 76.0;
    let (a, b) = app.seq_sel();
    let hint = app.hint("{D} on · off · {BKSP} clear · {X} back");
    let title = if b > a { format!("MARKS · SLOTS {}–{}", slot_no(a), slot_no(b)) } else { format!("MARKS · SLOT {}", slot_no(a)) };
    let rows = MARK_ROWS.map(|r| (r.0, r.1.len()));
    let (x, top, w, h) = draw_grid_box(c, &title, &rows, (cw, 38.0, 66.0), &hint, cur, |_| VX0 - 4.0, y, |c, (r, ci), cx, ry, on| {
        let cell = MARK_ROWS[r].1[ci];
        let has = app.marks_cell_on(cell);       // as D sees it: on for every slot it goes on
        let k = if has { col::MARK } else if on { col::TEXT } else { col::DIM };
        mark_signs(c, &cell.sample(), cx + 8.0, ry + 13.0, false, cx + cw - 8.0, k);
        if has { c.disc(cx + cw - 14.0, ry + 11.0, 2.5, col::MARK); }
        c.text(&cell.name(), cx + 8.0, ry + 29.0, Face::R12, if on || has { col::TEXT } else { col::DIM }, Align::Left);
    });
    draw_marks_help(c, app, MARK_ROWS[cur.0].1[cur.1], x + w + 8.0, top, h);
}

/// Words of `t` in lines at most `w` wide.
fn wrap(c: &Canvas, t: &str, f: Face, w: f32) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    let mut line = String::new();
    for word in t.split(' ') {
        let next = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
        if c.measure(&next, f) > w && !line.is_empty() { out.push(std::mem::take(&mut line)); line = word.to_string(); } else { line = next; }
    }
    if !line.is_empty() { out.push(line); }
    out
}

/// The panel beside the marks map: what the cell under its cursor is, how to use it (the keyboard's keys or the
/// controller's, whichever was used last), and how the song plays now and would with it.
fn draw_marks_help(c: &mut Canvas, app: &App, cell: MarkCell, x: f32, top: f32, min_h: f32) {
    let w = (W as f32 - 12.0 - x).min(470.0);
    if w < 240.0 { return; }
    let tw = w - 28.0;
    let (title, paras) = mark_help(cell);
    let has = app.marks_cell_on(cell);
    // what to press
    let mut how = vec![app.hint(if has { "{D} takes it off the slot, {BKSP} clears every mark there." } else { "{D} puts it on the slot." })];
    how.push(app.hint(&format!("With slots selected ({{S}} + ↑↓ on the list), it goes on {} of them.", cell.goes_on())));
    how.push(app.hint("Arrows: another mark · {X}: close · any other key closes it and does its own job."));
    // how the song plays: now, and with this pressed
    let order = |s: &Song| -> String {
        let r = s.route();
        let mut t: Vec<String> = r.iter().take(40).map(|x| slot_no(*x)).collect();
        if r.len() > 40 { t.push(format!("… ({} bars)", r.len())); }
        t.join(" ")
    };
    let now = order(&app.song);
    let would = app.marks_would();
    let same = would.as_ref().is_none_or(|w| w.route() == app.song.route());   // the whole route, not the 40 bars shown
    let then = would.map(|s| order(&s)).unwrap_or_default();
    // lines: (text, face, colour, gap before)
    let mut lines: Vec<(String, Face, Color, f32)> = vec![(title, Face::B13, col::MARK, 0.0)];
    for (i, p) in paras.iter().enumerate() { for (j, l) in wrap(c, p, Face::R12, tw).into_iter().enumerate() { lines.push((l, Face::R12, col::TEXT, if j == 0 { if i == 0 { 8.0 } else { 6.0 } } else { 0.0 })); } }
    lines.push(("HOW".into(), Face::B9, col::DIM, 12.0));
    for p in &how { for (j, l) in wrap(c, p, Face::R12, tw).into_iter().enumerate() { lines.push((l, Face::R12, col::DIM, if j == 0 { 3.0 } else { 0.0 })); } }
    lines.push(("PLAYS NOW".into(), Face::B9, col::DIM, 12.0));
    for (j, l) in wrap(c, &now, Face::R12, tw).into_iter().enumerate() { lines.push((l, Face::R12, col::DIM, if j == 0 { 3.0 } else { 0.0 })); }
    let label = match (same, has) {
        (true, false) => "WITH IT: NO CHANGE YET (it works with another mark)",
        (true, true) => "WITHOUT IT: NO CHANGE",
        (false, true) => "WITHOUT IT",
        (false, false) => "WITH IT",
    };
    lines.push((label.into(), Face::B9, col::DIM, 8.0));
    if !same { for (j, l) in wrap(c, &then, Face::R12, tw).into_iter().enumerate() { lines.push((l, Face::R12, col::CYAN, if j == 0 { 3.0 } else { 0.0 })); } }
    let lh = 17.0;
    let h = (lines.iter().map(|l| lh + l.3).sum::<f32>() + 28.0).max(min_h);
    let top = top.min(H as f32 - 50.0 - h).max(12.0);
    c.rect(x, top, w, h, col::BG);
    c.stroke_rect(x, top, w, h, col::BOX_DIM);
    // the sign itself before the title
    let sign = !matches!(cell, MarkCell::Fine | MarkCell::Jump(_));        // those are words already in the title
    let sw = if sign { mark_signs(c, &cell.sample(), x + 14.0, top + 20.0, false, x + w - 14.0, col::MARK) } else { 0.0 };
    let mut y = top + 20.0;
    for (i, (t, f, k, gap)) in lines.into_iter().enumerate() {
        y += gap;
        c.text(&t, x + 14.0 + if i == 0 && sw > 0.0 { sw + 6.0 } else { 0.0 }, y, f, k, Align::Left);
        y += lh;
    }
}
