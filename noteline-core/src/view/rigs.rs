//! The EWI and SL88 pages (`App::rig_key`): on the left its instrument, the effects and the rig's settings; on the right, on the
//! list, the way its sound goes and what the instrument does now (its notes, breath, pedals and the other controls it has
//! used, its level), else the plugin the cursor is in, as on SOUNDS.

use super::*;
use super::pages::{draw_au, fx_row, switch};
use crate::app::RigRow;
use crate::rig::{control_name, is_switch, rig_ch, BEND, KINDS, RIG_PARAMS};

const X0: f32 = 250.0;

pub(super) fn draw_rig(c: &mut Canvas, app: &App, k: usize) {
    let (ch, colour, rig) = (rig_ch(k), col::RIG[k], &app.rigs[k]);
    page_title(c, KINDS[k].name, 24.0, 36.0);
    c.text(&app.hint("{TAB} or {ESC}: back to the pattern"), right(c), 36.0, Face::R12, col::DIM, Align::Right);
    let names = app.shell.rigs.get(k).map_or(vec![], |e| e.names());
    c.disc(104.0, 36.0, 4.0, if names.is_empty() { 0x3a3a3a } else { col::LOOP });
    let st = if names.is_empty() { "not plugged in".to_string() } else { clip_text(c, &names.join(", "), Face::R12, 120.0) };
    c.text(&st, 116.0, 36.0, Face::R12, if names.is_empty() { col::DIM } else { col::TEXT }, Align::Left);
    // the list
    let row = app.rig_row();
    let inside = app.snd.param.is_some();
    let box_col = if inside { col::BOX_DIM } else { col::CYAN };
    c.text("INSTRUMENT", 24.0, 80.0, Face::R12, col::DIM, Align::Left);
    let mut y = 108.0;
    let rows = app.rig_rows();
    let step = (464.0 / rows.len() as f32).min(27.0);              // (many effects: closer, above the piano)
    for r in rows {
        let here = r == row;
        match r {
            RigRow::Inst => {
                c.rect(24.0, y - 8.0, 4.0, 16.0, colour);
                let name = if rig.own.on { Some(crate::rig::OWN_NAME.to_uppercase()) } else { rig.chain.first().filter(|p| p.is_instrument()).map(|p| p.name.to_uppercase()) };
                let name = match rig.patch { Some(k) if !rig.own.on => Some(rig.patch_name(k).to_uppercase()), _ => name };
                let shown = clip_text(c, name.as_deref().unwrap_or("none yet"), Face::B13, 158.0);
                c.text(&shown, 40.0, y, Face::B13, if here { col::TEXT } else { col::DIM }, Align::Left);
                if here { c.stroke_rect(34.0, y - 11.0, 172.0, 22.0, box_col); if !inside { c.pop_at = Some((34.0, 206.0, y)); } }
            }
            RigRow::Fx(s) => fx_row(c, app, ch, s, y, here, box_col),
            RigRow::Add => fx_row(c, app, ch, crate::app::ADD_FX, y, here, box_col),
            RigRow::Set(i) => {
                if i == 0 { y += 10.0; }
                let p = &RIG_PARAMS[i];
                let v = rig.get(p.key);
                c.text(p.label, 40.0, y, Face::R12, col::DIM, Align::Left);
                if is_switch(p.key) { switch(c, 200.0, y, v >= 0.5, if p.key == "mute" { col::MUTE } else { colour }); }
                else {
                    c.text(&p.show(v), 200.0, y, Face::B13, if v == p.default || p.key == "reverb" && !rig.main || p.key == "duck" && !rig.can_duck() { col::DIM } else { col::TEXT }, Align::Right);
                    c.rect(40.0, y + 10.0, 160.0, 1.0, col::GUIDE);
                    let (a, b) = (p.place(p.default), p.place(v));
                    c.rect(40.0 + 160.0 * a.min(b), y + 9.5, (160.0 * (b - a).abs()).max(1.0), 2.0, colour);
                }
                if here {
                    if app.is_held(Act::Edit) { c.rect_a(34.0, y - 11.0, 172.0, 25.0, col::CYAN, 0.15); }
                    c.stroke_rect(34.0, y - 11.0, 172.0, 25.0, col::CYAN);
                }
            }
        }
        y += step;
    }
    match row {
        RigRow::Fx(s) => super::aufx::draw_plug(c, app, ch, s),
        RigRow::Add => super::aufx::draw_plug(c, app, ch, crate::app::ADD_FX),
        RigRow::Inst if inside && rig.own.on => super::own::draw_own(c, app, colour),
        RigRow::Inst if inside => draw_au(c, app, ch),
        _ => draw_now(c, app, k, &names),
    }
}

/// The way the sound goes, and what the instrument does now.
fn draw_now(c: &mut Canvas, app: &App, k: usize, names: &[String]) {
    let (ch, colour, rig) = (rig_ch(k), col::RIG[k], &app.rigs[k]);
    // the instrument in the hands → its sound → effects → its strip
    let mut boxes: Vec<(String, String, bool)> = vec![(names.first().cloned().unwrap_or(KINDS[k].name.into()), if rig.transpose == 0 { String::new() } else { format!("{:+} st", rig.transpose) }, !names.is_empty())];
    if rig.own.on { boxes.push((crate::rig::OWN_NAME.to_uppercase(), app.own_name(), rig.on)); }
    for (i, p) in rig.chain.iter().enumerate().filter(|(_, p)| !(rig.own.on && p.is_instrument())) {
        boxes.push((p.name.strip_prefix("Valhalla").unwrap_or(&p.name).to_uppercase(), if p.bypass { "off".into() } else { app.au_preset_name(ch, i) }, !p.bypass && rig.on));
    }
    if !rig.own.on && rig.chain.is_empty() { boxes.push(("no instrument yet".into(), String::new(), false)); }
    boxes.push(("MIXER".into(), if rig.mute { "muted".into() } else { format!("{:+.1} dB{}", rig.volume, if rig.main { " · main reverb" } else { "" }) }, !rig.mute && rig.on));
    let gap = 26.0;
    let w = (((right(c) - X0) - gap * (boxes.len() - 1) as f32) / boxes.len() as f32).min(190.0);
    let y = 92.0;
    for (i, (name, what, on)) in boxes.iter().enumerate() {
        let x = X0 + i as f32 * (w + gap);
        c.stroke_rect(x, y, w, 46.0, if *on { colour } else { col::BOX_DIM });
        let name = clip_text(c, name, Face::B12, w - 16.0);
        c.text(&name, x + 8.0, y + 15.0, Face::B12, if *on { col::TEXT } else { col::DIM }, Align::Left);
        let what = clip_text(c, what, Face::R12, w - 16.0);
        c.text(&what, x + 8.0, y + 33.0, Face::R12, col::DIM, Align::Left);
        if i + 1 < boxes.len() {
            c.text("→", x + w + gap / 2.0, y + 23.0, Face::R12, if *on { colour } else { col::BOX_DIM }, Align::Center);
            // the level into the effects, where it applies
            if i == 1 && boxes.len() > 3 && rig.drive != 0.0 { c.text(&format!("{:+.1}", rig.drive), x + w + gap / 2.0, y - 10.0, Face::R12, col::DIM, Align::Center); }
        }
    }
    let mut say = |t: &str, y: f32| { c.text(t, X0, y, Face::R12, col::DIM, Align::Left); };
    if !rig.on { say(&app.hint("Off: its plugins are not loaded and it plays nothing ({D} on ON, here or on the MIXER)."), 172.0); }
    else if names.is_empty() { say(&format!("Plug the {} in: it plays this by itself, whatever page you are on (SETUP, INSTRUMENTS, can send it elsewhere).", KINDS[k].name), 172.0); }
    if !rig.sounds() {
        if let Some((_, p)) = app.rig_page.drop.filter(|(r, p)| *r == k && *p < rig.patches.len()) { return say(&app.hint(&format!("{} is still in the list. {{BKSP}} again takes it off the list too.", rig.patch_name(p))), 194.0); }
        say(&app.hint(if KINDS[k].wind { "{D} + arrows on INSTRUMENT pick what it plays: Noteline's own sounds or an Audio Unit; then + effect." } else { "{D} + arrows on INSTRUMENT pick what it plays (an Audio Unit); then + effect." }), 194.0);
        return;
    }
    let Some(e) = app.shell.rigs.get(k) else { return };
    // the notes held (else the last one), as they sound
    let (top, bx, bw) = (222.0, X0 + 150.0, 380.0);
    c.text("NOTE", X0, top, Face::R12, col::DIM, Align::Left);
    let down = e.down();
    if let Some((n, v)) = e.note() {
        let heard = |n: u8| note_name(n as i32 + rig.transpose);
        let t = if down.is_empty() { heard(n) } else { down.iter().map(|n| heard(*n)).collect::<Vec<_>>().join(" ") };
        let t = clip_text(c, &t, Face::B16, bw - 170.0);
        let nw = c.text(&t, bx, top, Face::B16, if down.is_empty() { col::DIM } else { colour }, Align::Left);
        let t = if rig.transpose == 0 { format!("velocity {v}") } else { format!("fingered {} · velocity {v}", note_name(n as i32)) };
        c.text(&t, bx + nw.max(44.0) + 14.0, top, Face::R12, col::DIM, Align::Left);
    } else { c.text("—", bx, top, Face::R12, col::DIM, Align::Left); }
    // the controls it has used: breath, bite, plates
    let mut y = top + 34.0;
    let ctls = e.controls();
    if ctls.is_empty() { c.text(if KINDS[k].wind { "breath, bend and the other controls show here as you use them" } else { "pedals, bend and the other controls show here as you use them" }, X0, y, Face::R12, col::DIM, Align::Left); y += 26.0; }
    for (n, v) in ctls.iter().take(9) {
        c.text(&control_name(*n), X0, y, Face::R12, col::DIM, Align::Left);
        c.rect(bx, y - 5.0, bw, 10.0, col::GUIDE);
        let f = *v as f32 / 127.0;
        if *n == BEND {
            // from the middle
            let m = 64.0 / 127.0;
            c.rect(bx + bw * f.min(m), y - 5.0, (bw * (f - m).abs()).max(2.0), 10.0, colour);
        } else { c.rect(bx, y - 5.0, bw * f, 10.0, colour); }
        let t = if *n == BEND { format!("{:+}", *v as i32 - 64) } else { v.to_string() };
        c.text(&t, bx + bw + 46.0, y, Face::B13, col::TEXT, Align::Right);
        y += 26.0;
    }
    // its level, after its strip
    y += 8.0;
    let peak = crate::sound::meter(&app.shell.meters, ch);
    let db = if peak > 0.0 { 20.0 * peak.log10() } else { -120.0 };
    c.text("LEVEL", X0, y, Face::R12, col::DIM, Align::Left);
    c.rect(bx, y - 5.0, bw, 10.0, col::GUIDE);
    let at = |db: f32| bw * ((db.clamp(-48.0, 6.0) + 48.0) / 54.0);
    c.rect(bx, y - 5.0, at(db), 10.0, if rig.mute { col::BOX_DIM } else { col::LOOP });
    if db > 0.0 { c.rect(bx + at(0.0), y - 5.0, at(db) - at(0.0), 10.0, col::MUTE); }
    c.rect(bx + at(0.0), y - 8.0, 1.0, 16.0, col::BOX_DIM);
    c.text(&if db > -48.0 { format!("{db:.0} dB") } else { "–".into() }, bx + bw + 46.0, y, Face::R12, col::DIM, Align::Right);
}
