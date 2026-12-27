//! The app's own sounds on the EWI's page (`App::own_key`): all of them side by side by family, what the one playing is, and
//! the settings worth a turn.

use super::*;
use super::aufx::lock_icon;
use crate::app::{own_spot, OWN_ACROSS, OWN_ALL, OWN_MINE, OWN_ROWS, OWN_TALL};
use crate::phrase::PHRASES;
use crate::rig::{rig_ch, EWI};

const X0: f32 = 238.0;
const TOP: f32 = 66.0;
const STEP: f32 = 21.0;

pub(super) fn draw_own(c: &mut Canvas, app: &App, colour: Color) {
    let cols = app.own_page();
    if cols.is_empty() { return; }
    let (own, at) = (app.own(), app.rig_page.own_at);
    let e = app.shell.rigs.get(EWI);
    let round = e.is_some_and(|e| e.round());
    let w = (right(c) - X0) / cols.len() as f32;
    let names: &[&str] = match app.own_list().map(|p| p.fmt) { Some(crate::sound::Fmt::Pick(n)) => n, _ => &[] };
    let playing = crate::sound::meter(&app.shell.meters, rig_ch(EWI)) > 0.003;
    for (i, (family, top, list)) in cols.iter().enumerate().flat_map(|(i, c)| c.iter().map(move |f| (i, f))) {
        let x = X0 + i as f32 * w;
        let top = TOP + *top as f32 * STEP;
        let mine = list.contains(&own.preset);
        c.text(&family.to_uppercase(), x + 6.0, top - 3.0, Face::B11, if mine { colour } else { col::DIM }, Align::Left);
        c.rect(x + 6.0, top + 6.0, w - 14.0, 1.0, if mine { colour } else { col::GUIDE });
        for (j, p) in list.iter().enumerate() {
            let y = top + (j + 1) as f32 * STEP - 1.0;
            let here = *p == own.preset;
            if here {
                if playing { c.rect_a(x, y - 9.0, w - 4.0, 18.0, colour, 0.22); }
                c.stroke_rect(x, y - 9.0, w - 4.0, 18.0, if at.is_none() { col::CYAN } else { col::BOX_DIM });
            }
            let t = clip_text(c, names.get(*p).copied().unwrap_or(""), Face::R12, w - if own.mine.contains_key(p) { 26.0 } else { 12.0 });
            if own.mine.contains_key(p) { lock_icon(c, x + w - 17.0, y, colour); }
            c.text(&t, x + 6.0, y, Face::R12, if here { col::TEXT } else if own.stars.contains(p) { col::LOCK } else { col::DIM }, Align::Left);
            if own.stars.contains(p) { c.disc(x + 1.0, y, 2.0, col::LOCK); }
        }
    }
    // the one playing, in words
    let y = TOP + OWN_TALL as f32 * STEP + 10.0;
    let mut nw = c.text(&app.own_name(), X0 + 6.0, y, Face::B16, col::TEXT, Align::Left);
    if own.mine.contains_key(&own.preset) { lock_icon(c, X0 + 14.0 + nw, y, colour); nw += 18.0; }
    let about = app.own_list().and_then(|p| p.about.get(own.preset)).copied().unwrap_or("");
    let t = if round { format!("ENTER stops: {}", PHRASES[app.own_phrase()]) } else { "ENTER: a phrase goes round".into() };
    let t = app.hint(&t.replace("ENTER", "{ENTER}"));
    let tw = c.measure(&t, Face::R12);
    c.text(&t, right(c), y, Face::R12, if round { col::LOOP } else { col::DIM }, Align::Right);
    let about = clip_text(c, about, Face::R12, right(c) - tw - 24.0 - (X0 + 24.0 + nw));
    c.text(&about, X0 + 22.0 + nw, y, Face::R12, col::DIM, Align::Left);
    // the settings
    let cw = (right(c) - X0) / OWN_ACROSS as f32;
    for (i, (_, label)) in OWN_ROWS.iter().enumerate() {
        let (cx, down) = own_spot(i);
        let (x, y) = (X0 + cx as f32 * cw, y + 31.0 + down as f32 * 22.5);
        let here = at == Some(i);
        let bw = cw - 14.0;
        if here && app.is_held(Act::Edit) { c.rect_a(x, y - 10.0, bw, 21.0, col::CYAN, 0.15); }
        let lw = c.text(label, x + 6.0, y, Face::R12, col::DIM, Align::Left);
        if i == 0 { c.text(PHRASES[app.own_phrase()], x + bw - 8.0, y, Face::B13, if round { col::LOOP } else { col::TEXT }, Align::Right); }
        else if i == OWN_MINE { switch(c, x + bw - 8.0, y, own.mine.contains_key(&own.preset), colour); }
        else if i == OWN_ALL {
            let (locked, open) = app.own_locked();
            let sw = switch(c, x + bw - 8.0, y, locked > 0 && open == 0, col::LOCK);
            let t = match (locked, open) { (0, 0) => "nothing changed".into(), (n, 0) => format!("{n}"), (n, o) => format!("{n} of {}", n + o) };
            c.text(&t, x + bw - 16.0 - sw, y, if locked + open > 0 { Face::B13 } else { Face::R12 }, if locked > 0 { col::TEXT } else { col::DIM }, Align::Right);
        }
        else if let Some(p) = app.own_param(i) {
            let v = app.own_value(p);
            if own.locks.contains(p.key) { lock_icon(c, x + 12.0 + lw, y, col::LOCK); }
            let changed = app.own().set.contains_key(p.key);
            c.text(&p.show(v), x + bw - 8.0, y, Face::B13, if changed { col::TEXT } else { col::DIM }, Align::Right);
            c.rect(x + 6.0, y + 9.0, bw - 14.0, 1.0, col::GUIDE);
            let (a, b) = (p.place(p.default), p.place(v));
            c.rect(x + 6.0, y + 9.0, (bw - 14.0) * b, 1.0, if changed { colour } else { col::BOX_DIM });
            if changed { c.rect(x + 6.0 + (bw - 14.0) * a - 0.5, y + 7.0, 1.0, 4.0, col::DIM); }
        }
        if here { c.stroke_rect(x, y - 10.0, bw, 21.0, col::CYAN); c.pop_at = Some((x, x + bw, y)); }
    }
}
