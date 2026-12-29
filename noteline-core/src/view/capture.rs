//! The SAMPLE page (2026-11-28, `app/capture.rs`): the instruments on the left (picked ones switched on), the capture's
//! settings in groups on the right as on SOUNDS, the CAPTURE button with each capture under way, and under them the plan:
//! every take the settings make, on the C1–C8 keys by velocity layer, lit as it is recorded.

use super::*;
use crate::app::{cap_place, cap_slot, CAP_GO, CAP_LINES};
use crate::capture::{Spec, Stage, SETTINGS};

const X0: f32 = 250.0;
/// The plan's key range: the piano's.
const LO: f32 = 21.0;
const HI: f32 = 108.0;

pub(super) fn draw_capture(c: &mut Canvas, app: &App) {
    page_title(c, "SAMPLE", 24.0, 36.0);
    c.text(&app.hint("{TAB} or {ESC}: back to the pattern"), right(c), 36.0, Face::R12, col::DIM, Align::Right);
    let spec = app.cap_spec();
    draw_list(c, app);
    // the settings: two lines of three groups
    let cw = (right(c) - X0) / 3.0;
    let vw = cw - 30.0;
    let mut gy = crate::sound::SND_TOP;
    for line in CAP_LINES.iter() {
        let rows = line.iter().map(|g| cap_slot(g).len()).max().unwrap_or(1);
        for (k, g) in line.iter().enumerate() {
            let x = X0 + k as f32 * cw;
            if *g == "CAPTURE" { draw_go(c, app, &spec, x, gy, vw); continue; }
            let here = app.cap.param.is_some_and(|i| i < CAP_GO && cap_place(i).1 == k && CAP_LINES[cap_place(i).0][k] == *g);
            c.text(g, x, gy, Face::B12, if here { col::TEXT } else { col::CYAN }, Align::Left);
            group_note(c, &spec, g, x + vw, gy);
            for (r, &i) in cap_slot(g).iter().enumerate() { row(c, app, x, gy + 28.0 + r as f32 * 24.0, vw, i); }
        }
        gy += crate::sound::SND_LINE_GAP + rows as f32 * 24.0;
    }
    draw_plan(c, app, &spec, gy + 4.0);
    app.cap.over_drawn.set(app.cap.jobs.iter().filter(|j| j.over()).count());
}

/// What a group adds up to, by its name (right of it, dim): notes, layers, seconds, takes, size.
fn group_note(c: &mut Canvas, s: &Spec, g: &str, xr: f32, y: f32) {
    let t = match g {
        "NOTES" => format!("{} notes", s.notes.len()),
        "VELOCITY" => if s.vels.len() == 1 { "1 layer".into() } else { format!("{} layers", s.vels.len()) },
        "TIME" => format!("{:.1} s a take", s.take_secs()),
        "TAKES" => format!("{} takes", s.takes()),
        "OUTPUT" => mb(s.bytes()),
        _ => return,
    };
    c.text(&t, xr, y, Face::R12, col::DIM, Align::Right);
}

fn mb(b: u64) -> String { if b >= 1 << 30 { format!("{:.1} GB", b as f64 / (1u64 << 30) as f64) } else { format!("{:.0} MB", (b as f64 / (1u64 << 20) as f64).max(1.0)) } }

/// One setting as SOUNDS draws its own: label, value right, its place in the range with a tick at the default.
fn row(c: &mut Canvas, app: &App, x: f32, y: f32, vw: f32, i: usize) {
    let p = &SETTINGS[i];
    let v = app.cap.vals[i];
    let changed = (v - p.default).abs() > p.step * 0.01;
    c.text(p.label, x, y, Face::R12, col::DIM, Align::Left);
    let shown = p.show(v);
    let vc = if changed { col::TEXT } else { col::DIM };
    c.text(&shown, x + vw, y, Face::B13, vc, Align::Right);
    c.bar(x, y + 11.0, vw, 1.0, col::GUIDE);
    c.bar(x, y + 10.5, vw * p.place(v), 2.0, col::CYAN);
    c.bar(x + vw * p.place(p.default) - 0.5, y + 8.0, 1.0, 6.0, col::BOX_DIM);
    // how it was when D + arrows began
    if let Some((_, was)) = app.cap.before.filter(|b| b.0 == i && (b.1 - v).abs() > 1e-6) {
        c.bar(x + vw * p.place(was) - 0.5, y + 7.0, 1.0, 8.0, col::DIM);
    }
    if app.cap.param == Some(i) {
        c.pop_at = Some((x - 6.0, x + vw + 6.0, y));
        if app.is_held(Act::Edit) { c.bar_a(x - 6.0, y - 11.0, vw + 12.0, 25.0, col::CYAN, 0.15); }
        c.stroke_rect(x - 6.0, y - 11.0, vw + 12.0, 25.0, col::CYAN);
    }
}

/// The instruments: one a row, as on SOUNDS, a switch on the right for those picked; a capture under way: a bar under it.
fn draw_list(c: &mut Canvas, app: &App) {
    c.text("INSTRUMENT", 24.0, 80.0, Face::R12, col::DIM, Align::Left);
    let list = app.cap_list();
    if list.is_empty() {
        for (i, t) in ["No column plays a sound", "yet: pick one under SOUND", "on the tracks page ({F}+4)."].iter().enumerate() {
            c.text(&app.hint(t), 24.0, 200.0 + 20.0 * i as f32, Face::R12, col::DIM, Align::Left);
        }
        return;
    }
    let step = if list.len() > 1 { (30.0f32).min((566.0 - 112.0) / (list.len() - 1) as f32) } else { 30.0 };
    let on_list = app.cap.param.is_none();
    let picked = app.cap_chosen();
    for (i, (ch, name)) in list.iter().enumerate() {
        let y = 112.0 + i as f32 * step;
        let colour = col::TRACK[*ch as usize % 16];
        let here = i == app.cap.inst;
        c.bar(24.0, y - 8.0, 4.0, 16.0, colour);
        let shown = if *name == crate::sound::AU { inst_name(app, *ch) } else { name.to_uppercase() };
        let shown = super::status::clip_text(c, &shown, Face::B13, 120.0);
        c.text(&shown, 40.0, y, Face::B13, if here || picked.contains(ch) { col::TEXT } else { col::DIM }, Align::Left);
        // picked (D tapped): on; none picked, the cursor's alone goes, so it shows as taken
        let on = app.cap.on.contains(ch);
        switch(c, 196.0, y, on, colour);
        if !on && picked.contains(ch) { c.text("·", 182.0, y, Face::B13, col::DIM, Align::Right); }
        if let Some(j) = app.cap_running(*ch) {
            let f = j.done.load(std::sync::atomic::Ordering::Relaxed) as f32 / j.total.max(1) as f32;
            c.bar(40.0, y + 9.0, 150.0, 1.0, col::GUIDE);
            c.bar(40.0, y + 8.5, 150.0 * f, 2.0, colour);
        }
        if here { c.stroke_rect(34.0, y - 11.0, 172.0, 22.0, if on_list { col::CYAN } else { col::BOX_DIM }); }
    }
}

/// The CAPTURE button and, under it, each capture: its name, how far, what it does now, the take being recorded.
fn draw_go(c: &mut Canvas, app: &App, s: &Spec, x: f32, gy: f32, vw: f32) {
    let here = app.cap.param == Some(CAP_GO);
    let busy = app.cap_busy();
    c.text("CAPTURE", x, gy, Face::B12, if here { col::TEXT } else { col::CYAN }, Align::Left);
    let chosen = app.cap_chosen();
    // the button: what D does
    let (by, bh) = (gy + 16.0, 30.0);
    let label = if busy { "STOP".to_string() } else if chosen.len() > 1 { format!("CAPTURE {} TOGETHER", chosen.len()) } else { "CAPTURE".into() };
    let bc = if busy { col::MUTE } else { col::CYAN };
    if here { c.bar_a(x - 6.0, by, vw + 12.0, bh, bc, if app.is_held(Act::Edit) { 0.3 } else { 0.15 }); }
    c.stroke_rect(x - 6.0, by, vw + 12.0, bh, if here { bc } else { col::BOX_DIM });
    c.text(&label, x + vw / 2.0, by + bh / 2.0 + 1.0, Face::B13, if here { col::TEXT } else { bc }, Align::Center);
    let mut y = by + bh + 20.0;
    // nothing under way: what it would make, and where
    let shown: Vec<_> = app.cap.jobs.iter().rev().take(3).collect();
    if shown.is_empty() {
        let mins = (s.takes() as f32 * (s.take_secs() + s.gap)) / 60.0;
        let time = if mins < 1.0 { format!("{:.0} s", mins * 60.0) } else { format!("~{:.0} min", mins.ceil()) };
        let each = if chosen.len() > 1 { format!(" · {} layered", chosen.len()) } else { String::new() };
        c.text(&format!("{} takes · {time}{each}", s.takes()), x, y, Face::R12, col::DIM, Align::Left);
        let to = app.cap_names(&chosen);
        let to = super::status::clip_text(c, &format!("→ Multisamples/{}/{to}", crate::capture::DIR), Face::R12, vw);
        c.text(&to, x, y + 20.0, Face::R12, col::DIM, Align::Left);
        return;
    }
    for j in shown {
        let n = j.now();
        let done = j.done.load(std::sync::atomic::Ordering::Relaxed);
        let colour = col::TRACK[j.ch as usize % 16];
        let nm = super::status::clip_text(c, &j.name, Face::B12, vw - 70.0);
        c.text(&nm, x, y, Face::B12, colour, Align::Left);
        let (what, wc) = match &n.stage {
            Stage::Starting | Stage::Waiting => ("loading".to_string(), col::DIM),
            Stage::Recording => (format!("{done}/{}", j.total), col::TEXT),
            Stage::Writing => ("writing".to_string(), col::TEXT),
            Stage::Done => ("done".to_string(), col::CYAN),
            Stage::Stopped => ("stopped".to_string(), col::DIM),
            Stage::Failed(_) => ("failed".to_string(), col::MUTE),
        };
        c.text(&what, x + vw, y, Face::R12, wc, Align::Right);
        c.bar(x, y + 9.0, vw, 1.0, col::GUIDE);
        c.bar(x, y + 8.5, vw * done as f32 / j.total.max(1) as f32, 2.0, colour);
        y += 22.0;
        // the take being recorded: its note and velocity, its sound as it comes
        if let (Some((note, vel, robin)), Stage::Recording) = (n.take, &n.stage) {
            let rr = if s.robins > 1 { format!(" take {}", robin + 1) } else { String::new() };
            let tw = c.text(&format!("{} vel {vel}{rr}", note_name(note as i32)), x, y, Face::R12, col::DIM, Align::Left) + 12.0;
            let (wx, ww, wh) = (x + tw, (vw - tw).max(20.0), 14.0);
            let max = s.take_secs() * s.rate as f32 / crate::capture::PEAK_FRAMES as f32;
            let n_pk = n.peaks.len().max(1) as f32;
            let px = ww / max.max(n_pk);
            for (k, pk) in n.peaks.iter().enumerate() {
                let h = (pk.min(1.0).sqrt() * wh).max(0.5);
                c.rect(wx + k as f32 * px, y - h / 2.0, px.max(1.0), h, colour);
            }
            y += 20.0;
        }
        if let Stage::Failed(e) = &n.stage {
            let e = super::status::clip_text(c, e, Face::R12, vw);
            c.text(&e, x, y, Face::R12, col::MUTE, Align::Left);
            y += 20.0;
        }
        if let (Stage::Done, Some(out)) = (&n.stage, &n.out) {
            let f = out.parent().and_then(|p| p.file_name()).map_or(String::new(), |f| f.to_string_lossy().into_owned());
            let f = super::status::clip_text(c, &format!("→ multi · {f}"), Face::R12, vw);
            c.text(&f, x, y, Face::R12, col::DIM, Align::Left);
            y += 20.0;
        }
    }
}

/// The plan: a box per take on the keys (C1–C8 under it) and the velocity layers (soft at the bottom), as wide as the zone
/// its note plays; recorded ones lit, the one under way cyan.
fn draw_plan(c: &mut Canvas, app: &App, s: &Spec, top: f32) {
    let (x, w) = (X0, right(c) - X0);
    let bottom = crate::sound::SND_BOTTOM - 26.0;
    c.text("PLAN", x, top, Face::B12, col::CYAN, Align::Left);
    let layers = s.vels.len();
    let rr = if s.robins > 1 { format!(" × {} takes", s.robins) } else { String::new() };
    let lay = if layers > 1 { format!(" × {layers} layers") } else { String::new() };
    c.text(&format!("{} notes{lay}{rr}", s.notes.len()), x + w, top, Face::R12, col::DIM, Align::Right);
    let (py, ph) = (top + 16.0, bottom - top - 16.0);
    let kx = |n: f32| x + (n - LO + 0.0) / (HI - LO + 1.0) * w;
    // the octaves
    for o in 1..=8 {
        let n = 12.0 * (o as f32 + 1.0);
        c.bar(kx(n), py, 1.0, ph, col::GUIDE);
        c.text(&format!("C{o}"), kx(n) + 3.0, bottom + 14.0, Face::R12, col::DIM, Align::Left);
    }
    c.bar(x, py + ph, w, 1.0, col::GUIDE);
    // the takes: the capture of the list's channel (else the newest), what it has recorded
    let ch = app.cap_cur();
    let job = app.cap.jobs.iter().rev().find(|j| Some(j.ch) == ch).or(app.cap.jobs.last());
    let now = job.map(|j| j.now());
    let colour = job.map_or(ch.map_or(col::CYAN, |c| col::TRACK[c as usize % 16]), |j| col::TRACK[j.ch as usize % 16]);
    let zones = s.zones();
    let lh = ph / layers.max(1) as f32;
    let gap = if lh > 8.0 { 2.0 } else { 1.0 };
    for (zi, (&note, &(lo, hi))) in s.notes.iter().zip(&zones).enumerate() {
        let (xa, xb) = (kx(lo.max(21) as f32), kx(hi.min(108) as f32 + 1.0));
        for (li, &vel) in s.vels.iter().enumerate() {
            let y = py + ph - (li + 1) as f32 * lh;
            let got = now.as_ref().map_or(0, |n| n.got.iter().filter(|g| g.0 == note && g.1 == vel).count());
            let recording = now.as_ref().is_some_and(|n| n.take.is_some_and(|t| t.0 == note && t.1 == vel));
            let cell_w = (xb - xa - 1.0).max(1.0);
            if recording { c.bar_a(xa, y + gap / 2.0, cell_w, lh - gap, col::CYAN, 0.5); }
            else if got > 0 {
                // as loud as it came out (a quiet layer dim)
                let pk = now.as_ref().and_then(|n| n.got.iter().find(|g| g.0 == note && g.1 == vel)).map_or(1.0, |g| g.2);
                c.bar_a(xa, y + gap / 2.0, cell_w, lh - gap, colour, 0.35 + 0.5 * pk.clamp(0.0, 1.0).sqrt());
            } else { c.bar_a(xa, y + gap / 2.0, cell_w, lh - gap, colour, 0.2); }
            // round robins: a notch per take recorded
            if s.robins > 1 && lh > 10.0 {
                for r in 0..s.robins {
                    let dx = xa + 4.0 + r as f32 * 7.0;
                    if dx + 4.0 < xb { c.bar(dx, y + lh - gap - 7.0, 4.0, 4.0, if r < got { col::TEXT } else { col::BOX_DIM }); }
                }
            }
        }
        // the note played: a tick on the axis
        c.bar(kx(note as f32 + 0.5) - 0.5, py + ph, 1.0, 5.0, if zi == 0 || zi + 1 == s.notes.len() { col::TEXT } else { col::DIM });
    }
    // the velocity of each layer, left of it
    if lh >= 12.0 {
        for (li, &vel) in s.vels.iter().enumerate() {
            let y = py + ph - (li as f32 + 0.5) * lh;
            c.text(&vel.to_string(), x - 8.0, y, Face::R12, col::DIM, Align::Right);
        }
    }
}
