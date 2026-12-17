//! An Audio Unit effect's own SOUNDS page (2026-11-27): its face (`crate::aufx`), the plugin's window drawn in the
//! tracker's style (its plates, knobs, names where the plugin has them, our font and our cursor), its IN / OUT meters
//! moving with the sound; or its settings page, every setting in columns as a built-in sound's are.

use super::*;
use crate::aufx::{self, Kind, Look, Spot, Style, What};
use crate::canvas::Color;

/// The page's room for the face.
const X0: f32 = 250.0;
const Y0: f32 = 70.0;
const H: f32 = 500.0;

/// Face units → the page: a scale and an offset.
#[derive(Clone, Copy)]
struct Tf { s: f32, ox: f32, oy: f32 }
impl Tf {
    fn x(&self, x: f32) -> f32 { self.ox + x * self.s }
    fn y(&self, y: f32) -> f32 { self.oy + y * self.s }
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    let ch = |s: u32| { let (x, y) = (((a >> s) & 255) as f32, ((b >> s) & 255) as f32); ((x + (y - x) * t).round() as u32) << s };
    ch(16) | ch(8) | ch(0)
}

/// An arc round (cx, cy) from angle a0 to a1 (degrees, clockwise from 3 o'clock), in short lines.
#[allow(clippy::too_many_arguments)]
fn arc(c: &mut Canvas, cx: f32, cy: f32, r: f32, a0: f32, a1: f32, lw: f32, col: Color) {
    let n = (((a1 - a0).abs() / 12.0).ceil() as usize).max(2);
    let pt = |a: f32| { let t = a.to_radians(); (cx + t.cos() * r, cy + t.sin() * r) };
    let mut p = pt(a0);
    for k in 1..=n {
        let q = pt(a0 + (a1 - a0) * k as f32 / n as f32);
        c.line(p.0, p.1, q.0, q.1, lw, col);
        p = q;
    }
}
fn rrect(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, r: f32, col: Color) {
    let r = r.min(w / 2.0).min(h / 2.0);
    if r < 0.5 { return c.rect(x, y, w, h, col); }
    c.rect(x + r, y, w - 2.0 * r, h, col);
    c.rect(x, y + r, r, h - 2.0 * r, col);
    c.rect(x + w - r, y + r, r, h - 2.0 * r, col);
    for (cx, cy) in [(x + r, y + r), (x + w - r, y + r), (x + r, y + h - r), (x + w - r, y + h - r)] { c.disc(cx, cy, r, col); }
}
#[allow(clippy::too_many_arguments)]
fn rstroke(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, r: f32, lw: f32, col: Color) {
    let r = r.min(w / 2.0).min(h / 2.0);
    c.line(x + r, y, x + w - r, y, lw, col);
    c.line(x + r, y + h, x + w - r, y + h, lw, col);
    c.line(x, y + r, x, y + h - r, lw, col);
    c.line(x + w, y + r, x + w, y + h - r, lw, col);
    if r >= 1.0 {
        arc(c, x + r, y + r, r, 180.0, 270.0, lw, col);
        arc(c, x + w - r, y + r, r, 270.0, 360.0, lw, col);
        arc(c, x + w - r, y + h - r, r, 0.0, 90.0, lw, col);
        arc(c, x + r, y + h - r, r, 90.0, 180.0, lw, col);
    }
}
/// A small triangle pointing left (−1), right (1), up (−2) or down (2).
fn tri(c: &mut Canvas, x: f32, y: f32, s: f32, way: i32, col: Color) {
    let p = match way {
        -1 => [(x - s, y), (x + s * 0.8, y - s), (x + s * 0.8, y + s)],
        1 => [(x + s, y), (x - s * 0.8, y - s), (x - s * 0.8, y + s)],
        -2 => [(x, y - s * 0.8), (x - s, y + s * 0.6), (x + s, y + s * 0.6)],
        _ => [(x, y + s * 0.8), (x - s, y - s * 0.6), (x + s, y - s * 0.6)],
    };
    c.triangle(p, col);
}
/// A knob's angle at `f` (0..1): from 7:30 round to 4:30.
fn angle(f: f32) -> f32 { 135.0 + 270.0 * f.clamp(0.0, 1.0) }
fn at(cx: f32, cy: f32, r: f32, a: f32) -> (f32, f32) { let t = a.to_radians(); (cx + t.cos() * r, cy + t.sin() * r) }

/// A level as a share of a meter: -60 dB .. 0 dB.
fn level(peak: f32) -> f32 { if peak <= 1e-6 { 0.0 } else { ((20.0 * peak.log10() + 60.0) / 60.0).clamp(0.0, 1.0) } }

/// What the page needs of a control: its value (0..1 of its range) and what it reads.
struct Val { f: f32, text: String, set: bool, choices: (Vec<String>, usize) }

fn val(app: &App, ch: u8, slot: usize, what: What) -> Val {
    let plug = app.chain(ch).and_then(|c| c.get(slot));
    match what {
        What::On | What::Bypass => {
            let on = plug.is_some_and(|p| !p.bypass) == (what == What::On);
            Val { f: if on { 1.0 } else { 0.0 }, text: if on { "on".into() } else { "off".into() }, set: false, choices: (vec![], usize::from(on)) }
        }
        What::Preset => Val { f: 0.0, text: app.au_preset_name(ch, slot), set: plug.is_some_and(|p| p.preset.is_some() || !p.file.is_empty()), choices: (vec![], 0) },
        What::Param(pi) => {
            let Some((plug, p)) = plug.and_then(|pl| app.shell.au_info.get(&pl.id).and_then(|i| i.params.get(pi)).map(|p| (pl, p))) else { return Val { f: 0.0, text: String::new(), set: false, choices: (vec![], 0) } };
            let v = app.au_value(ch, slot, pi);
            Val { f: p.frac(v), text: app.au_display(ch, slot, pi), set: plug.params.iter().any(|(k, _)| *k == p.name),
                  choices: aufx::choices(aufx::face(&plug.id), p, v) }
        }
        What::Nothing => Val { f: 0.0, text: "—".into(), set: false, choices: (vec![], 0) },
    }
}

/// The page on an effect's row (`plug` its place in channel `ch`'s chain; `ADD_FX`: the row that adds one).
pub(super) fn draw_plug(c: &mut Canvas, app: &App, ch: u8, plug: usize) {
    if plug == crate::app::ADD_FX { return draw_add(c, app); }
    let Some(p) = app.chain(ch).and_then(|c| c.get(plug)) else { return };
    let colour = ch_colour(ch);
    let Some(info) = app.shell.au_info.get(&p.id) else {
        c.text(&p.name.to_uppercase(), X0, 80.0, Face::B12, colour, Align::Left);
        c.text("loading… (or not installed here)", X0, 108.0, Face::R12, col::DIM, Align::Left);
        return;
    };
    let face = aufx::face(&p.id);
    let spots = app.plug_spots(ch, plug);
    let inside = app.snd.param.is_some();
    if let (Some(gs), Some(face)) = (app.plug_panel(ch, plug), face) { return draw_panel(c, app, face, &gs, &spots, ch, plug, colour, inside); }
    let on_face = !spots.is_empty() && !app.snd.fx_list;
    // top right: the pages
    let pages = if spots.is_empty() { "page 1/1".to_string() } else if on_face { "page 1/2   ↓ ALL SETTINGS".into() } else { "page 2/2   ↑ ITS FACE".into() };
    let w = c.text(&pages, right(c), 56.0, Face::R12, col::DIM, Align::Right);
    if app.shell.au_open == Some((ch, plug)) { c.text("WINDOW", right(c) - w - 16.0, 56.0, Face::R12, col::CYAN, Align::Right); }
    if on_face {
        let face = face.unwrap();
        let cur = spots.get(app.snd.fx_at).filter(|_| inside).map(|s| s.what);
        let room = (X0, Y0, right(c) - X0, H);
        draw_face(c, app, face, &spots, ch, plug, cur, room, false);
        // the cursor's control, named in full with its value (the face may show neither)
        if let Some(s) = spots.get(app.snd.fx_at).filter(|_| inside) {
            let name = match s.what { What::Param(pi) => info.params[pi].name.clone(), What::Preset => "PRESET".into(), What::On | What::Bypass => "ON".into(), What::Nothing => String::new() };
            let v = val(app, ch, plug, s.what);
            let lw = c.text(&name, X0, 56.0, Face::R12, col::DIM, Align::Left);
            c.text(&v.text, X0 + lw + 10.0, 56.0, Face::B13, col::TEXT, Align::Left);
        } else {
            c.text(&app.hint("→ into its controls · {D} + arrows change one · {D} tapped: its own window"), X0, 56.0, Face::R12, col::DIM, Align::Left);
        }
        return;
    }
    draw_settings(c, app, ch, plug, colour, inside);
}

/// Where the one page's columns start, and the face's room under them.
const PANEL_Y: f32 = 80.0;
/// The face's room: from under the tallest column to the piano.
const PANEL_FACE_BOTTOM: f32 = 584.0;

/// A Valhalla's one page (2026-11-27): its settings in groups, columns of them as a built-in sound's (MAIN: ON, PRESET,
/// its lists; then a group a panel of its window; MORE: what the window doesn't show), and under them its face, small,
/// the cursor's control marked on it too, the meters moving.
#[allow(clippy::too_many_arguments)]
fn draw_panel(c: &mut Canvas, app: &App, face: &aufx::Face, gs: &[aufx::Group], spots: &[Spot], ch: u8, plug: usize, colour: Color, inside: bool) {
    let items: Vec<&aufx::Item> = gs.iter().flat_map(|g| &g.items).collect();
    let cur = app.snd.fx_at.min(items.len().saturating_sub(1));
    let (placed, n_cols) = aufx::panel_layout(gs);
    // columns as wide as a built-in sound's five, fewer if they fit, the cursor's in view when they don't
    let room = right(c) - X0;
    let cw = (room / n_cols as f32).clamp(140.0, 180.0);
    let shown = ((room / cw) as usize).max(1);
    let cur_col = placed.iter().find(|p| p.items.iter().any(|(i, _)| *i == cur)).map_or(0, |p| p.col);
    let first = cur_col.saturating_sub(shown - 1).min(n_cols.saturating_sub(shown));
    let vw = cw - 18.0;
    let w = c.text(&if n_cols > shown { format!("columns {}–{} of {}", first + 1, first + shown, n_cols) } else { "page 1/1".into() }, right(c), 56.0, Face::R12, col::DIM, Align::Right);
    if app.shell.au_open == Some((ch, plug)) { c.text("WINDOW", right(c) - w - 16.0, 56.0, Face::R12, col::CYAN, Align::Right); }
    if !inside { c.text(&app.hint("→ into its settings · {D} + arrows change one · {D} tapped: its own window"), X0, 56.0, Face::R12, col::DIM, Align::Left); }
    else if let (What::Param(pi), Some(info)) = (items[cur].what, app.chain(ch).and_then(|c| c.get(plug)).and_then(|p| app.shell.au_info.get(&p.id))) {
        // its name as the plugin says it (the column may cut it short)
        c.text(&info.params[pi].name, X0, 56.0, Face::R12, col::DIM, Align::Left);
    }
    let editing = app.is_held(Act::Edit);
    for p in &placed {
        if p.col < first || p.col >= first + shown { continue; }
        let x = X0 + (p.col - first) as f32 * cw;
        let gy = PANEL_Y + p.y;
        let here = inside && p.items.iter().any(|(i, _)| *i == cur);
        c.text(&p.title, x, gy, Face::B12, if here { col::TEXT } else { colour }, Align::Left);
        for &(i, y) in &p.items {
            let it = items[i];
            let y = PANEL_Y + y;
            let v = val(app, ch, plug, it.what);
            let list = !matches!(it.kind, Kind::Knob | Kind::Slider(_));
            let vt = clip_text(c, &v.text, Face::B13, vw * 0.62);
            let vwid = if matches!(it.what, What::On | What::Bypass) { switch(c, x + vw, y, v.f > 0.5, colour) }
                else { c.text(&vt, x + vw, y, Face::B13, if v.set { col::TEXT } else { col::DIM }, Align::Right) };
            let locked = matches!(it.what, What::Param(pi) if app.plug_locked(ch, plug, pi));
            let lw = c.text(&clip_text(c, &it.label, Face::R12, vw - vwid - 10.0 - if locked { LOCK_W } else { 0.0 }), x, y, Face::R12, col::DIM, Align::Left);
            if locked { lock_icon(c, x + lw + 5.0, y, col::LOCK); }
            if !list {
                c.rect(x, y + 11.0, vw, 1.0, col::GUIDE);
                c.rect(x, y + 10.5, vw * v.f, 2.0, colour);
            }
            if inside && i == cur {
                c.pop_at = Some((x - 6.0, x + vw + 6.0, y));
                if editing { c.rect_a(x - 6.0, y - 11.0, vw + 12.0, 25.0, col::CYAN, 0.15); }
                c.stroke_rect(x - 6.0, y - 11.0, vw + 12.0, 25.0, col::CYAN);
            }
        }
    }
    // the face, small, under the columns
    let cur_what = items.get(cur).filter(|_| inside).map(|i| i.what);
    let pop = c.pop_at;                                   // a popup stays by the column, not the small face
    let low = placed.iter().filter_map(|p| p.items.last()).map(|(_, y)| *y).fold(0.0, f32::max);
    let face_y = PANEL_Y + low + 34.0;
    draw_face(c, app, face, spots, ch, plug, cur_what, (X0, face_y, room, PANEL_FACE_BOTTOM - face_y), true);
    c.pop_at = pop;
}

/// A padlock, 8 px wide, its body's centre at (x + 4, y): a setting locked against presets.
pub(super) fn lock_icon(c: &mut Canvas, x: f32, y: f32, colour: Color) {
    c.rect(x, y - 2.0, 8.0, 6.0, colour);
    c.stroke_rect(x + 1.5, y - 6.5, 5.0, 5.0, colour);
    c.rect(x + 3.5, y, 1.0, 2.0, col::BG);
}
/// Room a locked setting's label leaves for the padlock.
pub(super) const LOCK_W: f32 = 13.0;

/// The add row: the installed effects, the one ←→ chose marked; D puts it in.
fn draw_add(c: &mut Canvas, app: &App) {
    c.text(&app.hint("←→ choose an effect · {D} puts it in (or {D} + arrows, then let go) · BKSP on one takes it out"), X0, 80.0, Face::R12, col::DIM, Align::Left);
    c.text("INSTALLED", X0, 112.0, Face::R12, col::DIM, Align::Left);
    let n = app.shell.au_effects.len();
    let pick = app.snd.fx_pick.min(n.saturating_sub(1));
    let first = pick.saturating_sub(17).min(n.saturating_sub(18));
    for (k, (id, name)) in app.shell.au_effects.iter().enumerate().skip(first).take(18) {
        let y = 140.0 + (k - first) as f32 * 22.0;
        let w = c.text(name, X0, y, Face::B12, if k == pick { col::TEXT } else { col::DIM }, Align::Left);
        if aufx::face(id).is_some() { c.text("its own face", X0 + w + 12.0, y, Face::R12, col::CYAN, Align::Left); }
        if k == pick { c.stroke_rect(X0 - 6.0, y - 10.0, w + 12.0, 20.0, col::CYAN); }
    }
}

/// The settings page: ON, PRESET, then every setting, 17 to a column, four columns at a time.
fn draw_settings(c: &mut Canvas, app: &App, ch: u8, plug: usize, colour: Color, inside: bool) {
    use crate::app::PLUG_ROWS;
    let Some(p) = app.chain(ch).and_then(|c| c.get(plug)) else { return };
    let rows = app.plug_rows(ch, plug);
    let n_cols = rows.len().div_ceil(PLUG_ROWS).max(1);
    let shown = n_cols.min(4);
    let cur = app.snd.fx_at.min(rows.len().saturating_sub(1));
    let first_col = (cur / PLUG_ROWS).saturating_sub(shown - 1).min(n_cols - shown);
    let cw = (right(c) - X0) / shown as f32;
    let vw = cw - 30.0;
    c.text(&p.name.to_uppercase(), X0, 80.0, Face::B12, colour, Align::Left);
    if n_cols > shown { c.text(&format!("{} settings, columns {}–{} of {}", rows.len() - 2, first_col + 1, first_col + shown, n_cols), X0 + 250.0, 80.0, Face::R12, col::DIM, Align::Left); }
    let info = app.shell.au_info.get(&p.id);
    for (k, what) in rows.iter().enumerate() {
        let colm = k / PLUG_ROWS;
        if colm < first_col || colm >= first_col + shown { continue; }
        let x = X0 + (colm - first_col) as f32 * cw;
        let y = 108.0 + (k % PLUG_ROWS) as f32 * 24.0;
        let v = val(app, ch, plug, *what);
        let (label, list) = match what {
            What::On => ("ON".to_string(), true), What::Preset => ("PRESET".to_string(), true),
            What::Param(pi) => info.and_then(|i| i.params.get(*pi)).map_or((String::new(), true), |p| (p.name.to_uppercase(), p.is_list() || aufx::face(&app.song.plugins[&ch][plug].id).and_then(|f| f.read(&p.name)).is_some_and(|r| matches!(r, aufx::Read::Names(_))))),
            _ => (String::new(), true),
        };
        let vt = clip_text(c, &v.text, Face::B13, vw * 0.6);
        let w = if *what == What::On { switch(c, x + vw, y, v.f > 0.5, colour) } else { c.text(&vt, x + vw, y, Face::B13, if v.set { col::TEXT } else { col::DIM }, Align::Right) };
        let locked = matches!(what, What::Param(pi) if app.plug_locked(ch, plug, *pi));
        let mut l = label;
        while l.len() > 1 && c.measure(&l, Face::R12) > vw - w - 12.0 - if locked { LOCK_W } else { 0.0 } { l.pop(); }
        let lw = c.text(&l, x, y, Face::R12, col::DIM, Align::Left);
        if locked { lock_icon(c, x + lw + 5.0, y, col::LOCK); }
        if !list {
            c.rect(x, y + 11.0, vw, 1.0, col::GUIDE);
            c.rect(x, y + 10.5, vw * v.f, 2.0, colour);
        }
        if inside && k == cur {
            c.pop_at = Some((x - 6.0, x + vw + 6.0, y));
            if app.is_held(Act::Edit) { c.rect_a(x - 6.0, y - 11.0, vw + 12.0, 25.0, col::CYAN, 0.15); }
            c.stroke_rect(x - 6.0, y - 11.0, vw + 12.0, 25.0, col::CYAN);
        }
    }
}

/// The face in `room` (x, y, w, h; `left`: against its left edge, else centred): plates, marks, its name, each control,
/// the meters, the cursor on the control that edits `cur`.
#[allow(clippy::too_many_arguments)]
fn draw_face(c: &mut Canvas, app: &App, face: &aufx::Face, spots: &[Spot], ch: u8, plug: usize, cur: Option<What>, room: (f32, f32, f32, f32), left: bool) {
    let (rx, ry, room_w, room_h) = room;
    let s = (room_w / face.w).min(room_h / face.h);
    let t = Tf { s, ox: rx + if left { 0.0 } else { (room_w - face.w * s) / 2.0 }, oy: ry + ((room_h - face.h * s) / 2.0).min(10.0) };
    let lk = &face.look;
    let big = s > 0.85;
    let (lab_f, val_f) = if big { (Face::B13, Face::R13) } else { (Face::B11, Face::R12) };
    rrect(c, t.x(0.0), t.y(0.0), face.w * s, face.h * s, 10.0 * s, lk.back);
    for p in face.plates {
        if let Some(f) = p.fill { rrect(c, t.x(p.x), t.y(p.y), p.w * s, p.h * s, p.r * s, f); }
        if let Some(e) = p.edge { rstroke(c, t.x(p.x), t.y(p.y), p.w * s, p.h * s, p.r * s, (2.0 * s).max(1.0), e); }
        if !p.title.is_empty() { c.text(p.title, t.x(p.x + p.w / 2.0), t.y(p.y + 26.0), lab_f, p.edge.filter(|_| p.fill.is_none()).unwrap_or(lk.text), Align::Center); }
    }
    for &(txt, x, y, colr, large, centre) in face.marks {
        let colr = if colr == 0 { lk.dim } else { colr };
        c.text(txt, t.x(x), t.y(y), if large { Face::B20 } else { lab_f }, colr, if centre { Align::Center } else { Align::Left });
    }
    let (t1, t2, tx, ty) = face.title;
    if !t1.is_empty() || !t2.is_empty() {
        let w = c.text(t1, t.x(tx), t.y(ty), Face::B20, lk.text, Align::Left);
        c.text(t2, t.x(tx) + w, t.y(ty), Face::B20, lk.accent, Align::Left);
    }
    // the meters: what goes in, what comes out (`AuLive`)
    let live = app.shell.meters.au.get(ch, plug);
    for (k, &(mx, my)) in face.meters.iter().enumerate() {
        let lv = level(live[k]);
        let (x, y) = (t.x(mx), t.y(my));
        match lk.style {
            Style::Disc => {
                c.text(if k == 0 { "IN" } else { "OUT" }, x, y, Face::R12, lk.dim, Align::Left);
                let (bx, bw) = (x + 32.0, (t.x(face.w - 12.0) - x - 32.0).min(100.0 * s));
                c.rect(bx, y - 2.0, bw, 4.0, mix(lk.back, 0x000000, 0.5));
                c.rect(bx, y - 2.0, bw * lv, 4.0, lk.accent);
            }
            Style::Ridged => {
                c.disc(x, y, 3.0 * s.max(1.0), mix(0x202020, lk.accent, lv));
                if lv > 0.0 { c.glow(x, y, 8.0, lk.accent, 0.6 * lv); }
            }
            Style::Ring => for seg in 0..8 {
                let on = lv * 8.0 > seg as f32;
                c.rect(x, y + (7 - seg) as f32 * 8.0 * s, 20.0 * s, 4.0 * s, if on { lk.accent } else { 0x202226 });
            },
        }
    }
    let edit = app.is_held(Act::Edit);
    for sp in spots {
        let v = val(app, ch, plug, sp.what);
        let dimmed = sp.what == What::Nothing;
        let here = cur.is_some_and(|w| w == sp.what && w != What::Nothing);
        let bounds = draw_ctl(c, face, lk, &t, sp, &v, dimmed, lab_f, val_f);
        if matches!(sp.what, What::Param(pi) if app.plug_locked(ch, plug, pi)) { lock_icon(c, bounds.2 - 4.0, bounds.1 + 2.0, col::LOCK); }
        if here {
            let (x0, y0, x1, y1) = bounds;
            if edit { c.rect_a(x0 - 5.0, y0 - 4.0, x1 - x0 + 10.0, y1 - y0 + 8.0, col::CYAN, 0.15); }
            c.stroke_rect(x0 - 5.0, y0 - 4.0, x1 - x0 + 10.0, y1 - y0 + 8.0, col::CYAN);
            c.pop_at = Some((x0 - 5.0, x1 + 5.0, (y0 + y1) / 2.0));
        }
    }
}

/// The plate a point is on (FutureVerb's knobs take its edge colour).
fn plate_edge(face: &aufx::Face, x: f32, y: f32) -> Option<Color> {
    face.plates.iter().rev().find(|p| x >= p.x && x <= p.x + p.w && y >= p.y && y <= p.y + p.h).and_then(|p| p.edge)
}

/// One control; what it covers on the page (x0, y0, x1, y1), for the cursor.
#[allow(clippy::too_many_arguments)]
fn draw_ctl(c: &mut Canvas, face: &aufx::Face, lk: &Look, t: &Tf, sp: &Spot, v: &Val, dimmed: bool, lab_f: Face, val_f: Face) -> (f32, f32, f32, f32) {
    let s = t.s;
    let (x, y, r) = (t.x(sp.x), t.y(sp.y), sp.r * s);
    let text_c = if dimmed { mix(lk.text, lk.back, 0.6) } else { lk.text };
    let val_c = if dimmed { mix(lk.value, lk.back, 0.6) } else if v.set { mix(lk.value, 0xffffff, 0.5) } else { lk.value };
    match sp.kind {
        Kind::Knob => {
            // a small one in a bar: its label beside it, no value
            if sp.r < 12.0 {
                c.disc(x, y, r, lk.knob);
                c.ring(x, y, r, 1.0, 0x505050);
                let (px, py) = at(x, y, r * 0.9, angle(v.f));
                c.line(x, y, px, py, 1.5, lk.pointer);
                let w = c.text(&sp.label, x + r + 8.0, y, Face::R12, text_c, Align::Left);
                return (x - r, y - r, x + r + 8.0 + w, y + r);
            }
            let a = angle(v.f);
            let edge = plate_edge(face, sp.x, sp.y);
            match lk.style {
                Style::Disc => {
                    let filled = lk.big_fill.is_some_and(|b| sp.r >= b);
                    let fill = if filled { edge.unwrap_or(lk.accent) } else { lk.knob };
                    c.disc(x, y, r, if dimmed { mix(fill, lk.back, 0.5) } else { fill });
                    if let (Some(rc), false) = (lk.ring, filled) { c.ring(x, y, r, (2.0 * s).max(1.0), if rc == 0 { edge.unwrap_or(lk.accent) } else { rc }); }
                    let (p0, p1) = (at(x, y, r * 0.3, a), at(x, y, r * 0.92, a));
                    let pc = if filled { 0x000000 } else if lk.ring == Some(0) { edge.unwrap_or(lk.pointer) } else { lk.pointer };
                    if !dimmed { c.line(p0.0, p0.1, p1.0, p1.1, (r * 0.16).clamp(2.0, 7.0), pc); }
                }
                Style::Ridged => {
                    c.disc(x, y, r, lk.knob);
                    c.ring(x, y, r, 2.0, lk.ring.unwrap_or(0x2c2c2c));
                    c.disc(x, y, r * 0.72, mix(lk.knob, 0xffffff, 0.08));
                    for k in 0..24 { let (gx, gy) = at(x, y, r * 0.86, k as f32 * 15.0); c.disc(gx, gy, 0.8, 0x050505); }
                    let p1 = at(x, y, r * 0.88, a);
                    if !dimmed { c.line(x, y, p1.0, p1.1, 2.0, lk.pointer); }
                }
                Style::Ring => {
                    let rr = r * 1.2;
                    arc(c, x, y, rr, 135.0, 405.0, (4.0 * s).max(1.5), lk.ring.unwrap_or(0x24252b));
                    c.disc(x, y, r, lk.knob);
                    c.ring(x, y, r, (3.0 * s).max(1.0), 0x2c2d33);
                    c.ring(x, y, r * 0.8, 1.0, 0x24252b);
                    if !dimmed {
                        let d = at(x, y, rr, a);
                        c.disc(d.0, d.1, (4.0 * s).max(2.0), 0xffffff);
                        let (p0, p1) = (at(x, y, r * 0.25, a), at(x, y, r * 0.85, a));
                        c.line(p0.0, p0.1, p1.0, p1.1, (3.0 * s).max(1.5), lk.pointer);
                    }
                }
            }
            // the words: Valhalla's label above and value under, the others the other way round
            let ring = if lk.style == Style::Ring { 1.2 } else { 1.0 };
            let (up, down) = match lk.style {
                Style::Disc => (if sp.r >= 60.0 { 18.0 } else { 15.0 }, if sp.r >= 60.0 { 22.0 } else { 14.0 }),
                Style::Ridged => (15.0, 14.0),
                Style::Ring => (12.0, 21.0),
            };
            let (ya, yb) = (y - r * ring - up * s, y + r * ring + down * s);
            let (top, bottom, tf, bf, tc, bc) = if lk.style == Style::Disc { (&sp.label, &v.text, lab_f, val_f, text_c, val_c) } else { (&v.text, &sp.label, val_f, lab_f, val_c, text_c) };
            // a small knob's label in a smaller face (FutureVerb's sit close together)
            let (tf, bf) = if sp.r <= 20.0 && tf == Face::B13 { (Face::B12, bf) } else if sp.r <= 20.0 && bf == Face::B13 { (tf, Face::B12) } else { (tf, bf) };
            let w1 = c.text(top, x, ya, tf, tc, Align::Center);
            let w2 = c.text(bottom, x, yb, bf, bc, Align::Center);
            let hw = (r * ring).max(w1 / 2.0).max(w2 / 2.0);
            (x - hw, ya - 9.0, x + hw, yb + 9.0)
        }
        Kind::Pick(ax, centre) => {
            let w = c.text(&v.text, x, y, lab_f, if dimmed { text_c } else { lk.accent }, if centre { Align::Center } else { Align::Left });
            if ax > 0.0 {
                let a = t.x(ax);
                tri(c, a, y, 5.0, -1, text_c);
                tri(c, a + 16.0, y, 5.0, 1, text_c);
            }
            let x0 = if centre { x - w / 2.0 } else { x };
            (x0, y - 9.0, x0 + w, y + 9.0)
        }
        Kind::Pill(pw) => {
            if pw <= 0.0 {
                let w = c.text(&v.text, x, y, lab_f, text_c, Align::Center);
                tri(c, x + w / 2.0 + 14.0, y - 4.0, 3.5, -2, text_c);
                tri(c, x + w / 2.0 + 14.0, y + 4.0, 3.5, 2, text_c);
                return (x - w / 2.0, y - 9.0, x + w / 2.0 + 20.0, y + 9.0);
            }
            let (w, h) = (pw * s, 22.0 * s);
            rstroke(c, x - w / 2.0, y - h / 2.0, w, h, h / 2.0, 1.5, plate_edge(face, sp.x, sp.y).unwrap_or(lk.value));
            c.text(if sp.label.is_empty() { &v.text } else { &sp.label }, x, y, val_f, text_c, Align::Center);
            (x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0)
        }
        Kind::Toggle(words) => {
            let on = v.f >= 0.5;
            let w = c.measure(words, Face::B11) + 16.0;
            let h = 18.0;
            if on { rrect(c, x - w / 2.0, y - h / 2.0, w, h, h / 2.0, lk.accent); } else { rstroke(c, x - w / 2.0, y - h / 2.0, w, h, h / 2.0, 1.0, mix(lk.dim, lk.back, 0.3)); }
            c.text(words, x, y, Face::B11, if on { lk.back } else { mix(lk.dim, lk.back, 0.2) }, Align::Center);
            if !sp.label.is_empty() { c.text(&sp.label, x, y - 24.0 * s, val_f, text_c, Align::Center); }
            (x - w / 2.0, y - h / 2.0 - if sp.label.is_empty() { 0.0 } else { 24.0 * s }, x + w / 2.0, y + h / 2.0)
        }
        Kind::Leds(words) => {
            let (names, cur) = &v.choices;
            let names: Vec<String> = if words.is_empty() { names.clone() } else { words.iter().map(|w| w.to_string()).collect() };
            let n = names.len().max(1);
            let mut wmax: f32 = 0.0;
            for (k, nm) in names.iter().enumerate() {
                let yy = y + ((n - 1 - k) as f32 - (n - 1) as f32 / 2.0) * 25.0 * s;
                let lit = k == *cur;
                c.disc(x, yy, 6.0 * s.max(0.8), if lit { lk.accent } else { 0x141518 });
                c.ring(x, yy, 6.0 * s.max(0.8), 1.0, 0x0a0a0a);
                if lit { c.glow(x, yy, 14.0, lk.accent, 0.5); }
                wmax = wmax.max(c.text(&nm.to_uppercase(), x - 14.0, yy, Face::B11, if lit { 0xffffff } else { text_c }, Align::Right));
            }
            let hh = n as f32 * 12.5 * s;
            (x - 14.0 - wmax, y - hh, x + 8.0, y + hh)
        }
        Kind::Slider(len) => {
            let (l, top) = (len * s, y - len * s / 2.0);
            c.rect(x - 2.0, top, 4.0, l, 0x16171b);
            let hy = top + l * (1.0 - v.f);
            rrect(c, x - 11.0 * s, hy - 7.0 * s, 22.0 * s, 14.0 * s, 3.0, 0xd8d8d8);
            c.rect(x - 8.0 * s, hy - 0.5, 16.0 * s, 1.0, 0x606060);
            c.text(&v.text, x, top - 27.0 * s, val_f, val_c, Align::Center);
            c.text(&sp.label, x, top + l + 23.0 * s, lab_f, text_c, Align::Center);
            (x - 22.0, top - 27.0 * s - 9.0, x + 22.0, top + l + 23.0 * s + 9.0)
        }
        Kind::Foot => {
            let on = v.f >= 0.5;
            if on { c.glow(x, y, r * 1.6, lk.accent, 0.5); }
            c.disc(x, y, r, 0x16171b);
            c.ring(x, y, r, 3.0, 0x0c0c0e);
            c.disc(x, y, r * 0.78, if on { mix(0x2a2c33, lk.accent, 0.35) } else { 0x2a2c33 });
            c.ring(x, y, r * 0.78, 1.0, 0x3a3c44);
            c.text(&sp.label, x, y - r - 16.0 * s, lab_f, text_c, Align::Center);
            (x - r, y - r - 16.0 * s - 9.0, x + r, y + r)
        }
        Kind::Ribbon(w) => {
            let (w, x0) = (w * s, x - w * s / 2.0);
            let h = 70.0 * s;
            c.rect(x0, y - h / 2.0, w, h, 0x060608);
            let gx = x0 + w * v.f;
            c.glow(gx, y, 24.0, lk.accent, 0.35);
            c.line(gx, y - h / 2.0 + 4.0, gx, y + h / 2.0 - 4.0, 3.0, mix(lk.accent, 0x4080ff, 0.4));
            c.line(gx, y - h / 2.0 + 4.0, gx, y + h / 2.0 - 4.0, 1.0, 0xffffff);
            (x0, y - h / 2.0, x0 + w, y + h / 2.0)
        }
        Kind::Dial => {
            // BigSky: a light per machine round the knob, the names outside them
            let (names, cur) = &v.choices;
            let n = names.len().max(1);
            let ang = |k: usize| -105.0 + 360.0 * k as f32 / n as f32;
            for (k, nm) in names.iter().enumerate() {
                let a = ang(k);
                let (lx, ly) = at(x, y, r + 17.0 * s, a);
                let lit = k == *cur;
                c.disc(lx, ly, 3.5 * s.max(0.8), if lit { lk.accent } else { mix(lk.back, 0x000000, 0.5) });
                if lit { c.glow(lx, ly, 10.0, lk.accent, 0.7); }
                let (tx, ty) = at(x, y, r + 32.0 * s, a);
                let cs = a.to_radians().cos();
                let al = if cs > 0.25 { Align::Left } else if cs < -0.25 { Align::Right } else { Align::Center };
                c.text(&nm.to_uppercase(), tx, ty, Face::R12, if lit { 0xffffff } else { lk.dim }, al);
            }
            c.disc(x, y, r, lk.knob);
            c.ring(x, y, r, 2.0, 0x2c2c2c);
            for k in 0..24 { let (gx, gy) = at(x, y, r * 0.9, k as f32 * 15.0); c.disc(gx, gy, 1.0, 0x050505); }
            let (px, py) = at(x, y, r * 0.55, ang(*cur));
            tri(c, px, py, 4.0, if ang(*cur).to_radians().cos() >= 0.0 { 1 } else { -1 }, 0xffffff);
            (x - r - 60.0 * s, y - r - 40.0 * s, x + r + 60.0 * s, y + r + 40.0 * s)
        }
        Kind::Lever(words) => {
            let (names, cur) = &v.choices;
            let names: Vec<String> = if words.is_empty() { names.clone() } else { words.iter().map(|w| w.to_string()).collect() };
            let n = names.len().max(2);
            let h = 14.0 * n as f32 * s.max(0.8);
            rrect(c, x - 6.0, y - h / 2.0, 12.0, h, 5.0, 0x0e0e10);
            let hy = y + h / 2.0 - 7.0 - (h - 14.0) * (*cur as f32 / (n - 1) as f32);
            rrect(c, x - 5.0, hy - 6.0, 10.0, 12.0, 4.0, 0xc8c8c8);
            let mut wmax: f32 = 0.0;
            for (k, nm) in names.iter().enumerate() {
                let yy = y + h / 2.0 - 7.0 - (h - 14.0) * (k as f32 / (n - 1) as f32);
                wmax = wmax.max(c.text(&nm.to_uppercase(), x + 14.0, yy, Face::B11, if k == *cur { lk.accent } else { lk.dim }, Align::Left));
            }
            if !sp.label.is_empty() { c.text(&sp.label, x, y + h / 2.0 + 14.0 * s, lab_f, text_c, Align::Center); }
            (x - 8.0, y - h / 2.0, x + 14.0 + wmax, y + h / 2.0 + if sp.label.is_empty() { 0.0 } else { 14.0 * s + 9.0 })
        }
        Kind::Button(bw) => {
            let (w, h) = (bw * s, 22.0 * s);
            rrect(c, x - w / 2.0, y - h / 2.0, w, h, h / 2.0, 0xf2f2f2);
            c.text(&sp.label, x, y, lab_f, lk.back, Align::Center);
            (x - w / 2.0, y - h / 2.0, x + w / 2.0, y + h / 2.0)
        }
    }
}
