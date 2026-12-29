//! The multi sound on the SOUNDS page (2026-11-28): its MULTI row (the instrument's name, loading / not found), the
//! drawings by its SAMPLE and PLAY groups (the struck zone's waveform with START and the loop; the key zones with their
//! velocity layers), and the browser (packs, their instruments, what the one under the cursor holds).

use super::*;
use crate::multis::{State, View};
use std::sync::Arc;
use super::viz::Rect;
use crate::sound::{SmpNow, Take};

/// The sample a zone draws (its loudest layer's first).
fn drawn(z: usize) -> Take { Take { zone: z, layer: None, slot: 0 } }

/// `n` peaks of a take over frames [from, to), asked of the engine once and kept (the last few: a moving frame asks again).
fn peaks(app: &App, path: &str, take: Take, from: f64, to: f64, n: usize) -> Arc<Vec<(f32, f32)>> {
    let (a, b) = (from.to_bits(), to.to_bits());
    let mut cache = app.snd.peaks.borrow_mut();
    if let Some(e) = cache.iter().find(|e| e.0 == path && e.1 == take && e.2 == a && e.3 == b && e.4 == n) { return e.5.clone(); }
    let v = Arc::new((app.shell.shapes.multi_peaks)(path, take, from, to, n));
    if !v.is_empty() { cache.push((path.to_string(), take, a, b, n, v.clone())); if cache.len() > 12 { cache.remove(0); } }
    v
}


/// What the engine has of channel `ch`'s multisample, and its name (the file's until loaded).
fn state_of(app: &App, ch: u8) -> (State, String) {
    match app.multi_of(ch) {
        None => (State::None, String::new()),
        Some(p) => ((app.shell.shapes.multi)(p), crate::multis::short_name(p).to_string()),
    }
}

/// The MULTI row: its label, the instrument's name (bright), a word for where it stands.
pub(super) fn multi_row(c: &mut Canvas, app: &App, ch: u8, x: f32, y: f32, vw: f32, colour: Color) {
    c.text("MULTI", x, y, Face::R12, col::DIM, Align::Left);
    let (st, name) = state_of(app, ch);
    let (shown, vc) = match &st {
        State::None if name.is_empty() => (app.hint("none: {D}"), col::DIM),
        State::Failed(_) => (format!("{name} ?"), col::MUTE),
        _ => (name.to_uppercase(), col::TEXT),
    };
    let room = vw - c.measure("MULTI", Face::R12) - 10.0;
    let shown = super::status::clip_text(c, &shown, Face::B13, room);
    c.text(&shown, x + vw, y, Face::B13, vc, Align::Right);
    c.bar(x, y + 11.0, vw, 1.0, colour);
}

/// The note the drawings show: the TEST line's (auto: the sound's own).
fn shown_note(app: &App, ch: u8, params: &[crate::sound::SoundParam]) -> u8 {
    app.test_note(ch, crate::app::snd_auto_note(params, app.snd.param)).map_or(60, |(n, _)| n)
}

/// SAMPLE / LOOP / PLAY's settings of channel `ch` as the engine reads them (`multis::part`).
fn part_set(app: &App, ch: u8, params: &[crate::sound::SoundParam]) -> crate::multis::PartSet {
    let v = |k: &str, d: f32| params.iter().find(|p| p.key == k).map_or(d, |p| crate::sound::value(&app.song, ch, "multi", p));
    crate::multis::PartSet { start: v("s_start", 0.0) / 100.0, end: v("s_end", 100.0) / 100.0, looping: v("s_loop", 0.0).round() as u8,
        mov: v("s_move", 0.0) / 100.0, len: v("s_len", 100.0) / 100.0, xfade: v("s_xfade", 100.0) / 100.0, reverse: v("s_dir", 0.0) >= 0.5 }
}

/// The test note's zone, its drawn sample and that sample's part and loop (not loaded: None).
fn shown_part(app: &App, ch: u8, params: &[crate::sound::SoundParam]) -> Option<(Arc<View>, usize, crate::multis::Part)> {
    let State::Ready(v) = state_of(app, ch).0 else { return None };
    let note = shown_note(app, ch, params);
    let z = v.zones.iter().position(|z| z.lo <= note && note <= z.hi)?;
    let wv = &v.waves[z];
    let file = wv.file_loop.map(|(a, b, x)| (a as f64, b as f64, x as f64));
    let pt = crate::multis::part(wv.frames as f64, wv.rate, file, &part_set(app, ch, params), &mut |at, _| at);
    Some((v, z, pt))
}

/// By a group's name (SAMPLE: the part that plays; LOOP: the loop and its crossfades): the test note's sample, small;
/// loading / not found by SAMPLE.
pub(super) fn group_drawing(c: &mut Canvas, app: &App, ch: u8, params: &[crate::sound::SoundParam], g: &str, r: Rect, colour: Color) {
    let Rect { x, y, w, h } = r;
    match state_of(app, ch).0 {
        State::Loading if g == "SAMPLE" => { c.text("loading …", x + w, y + h / 2.0, Face::R12, col::CYAN, Align::Right); return; }
        State::Failed(_) if g == "SAMPLE" => { c.text("not found", x + w, y + h / 2.0, Face::R12, col::MUTE, Align::Right); return; }
        _ => {}
    }
    let Some((v, z, pt)) = shown_part(app, ch, params) else { return };
    let wv = &v.waves[z];
    if g == "LOOP" && !pt.loops { c.text("no loop", x + w, y + h / 2.0, Face::R12, col::DIM, Align::Right); return; }
    wave(c, &wv.peaks, r, colour);
    marks(c, &pt, wv.frames as f64, r, g == "LOOP", None);
    playheads(c, &app.shell.meters.smp.read(ch), z, None, r);
}

/// Where the voices playing zone `z` are in their samples: a line each, as bright as the voice is loud (a voice on
/// another take than `take`: dimmer; its sample may be a little longer or shorter).
fn playheads(c: &mut Canvas, voices: &[SmpNow], z: usize, take: Option<(usize, usize)>, r: Rect) {
    for v in voices.iter().filter(|v| v.zone == z) {
        let same = take.is_none_or(|t| t == (v.layer, v.slot));
        let a = (0.35 + 0.65 * v.level.sqrt()).min(1.0) * if same { 1.0 } else { 0.45 };
        let x = r.x + v.at.clamp(0.0, 1.0) * r.w;
        c.bar_a(x - 1.0, r.y - 3.0, 2.0, r.h + 6.0, col::CYAN, a);
    }
}

/// By the PLAY group's name: the key zones across (the test note's lit), their layers stacked.
pub(super) fn play_drawing(c: &mut Canvas, app: &App, ch: u8, params: &[crate::sound::SoundParam], r: Rect, colour: Color) {
    let State::Ready(v) = state_of(app, ch).0 else { return };
    zones(c, &v, r, Some(shown_note(app, ch, params)), &app.shell.meters.smp.read(ch), colour);
}

/// Peaks across `r`, normalised (a quiet sample still shows its shape), a faint centre line.
fn wave(c: &mut Canvas, peaks: &[(f32, f32)], r: Rect, colour: Color) {
    let Rect { x, y, w, h } = r;
    if peaks.is_empty() { return; }
    let mid = y + h / 2.0;
    let top = peaks.iter().map(|(lo, hi)| hi.abs().max(lo.abs())).fold(1e-6, f32::max);
    let bw = w / peaks.len() as f32;
    c.bar(x, mid, w, 1.0, col::FAINT);
    for (i, (lo, hi)) in peaks.iter().enumerate() {
        let (a, b) = (mid - hi / top * h / 2.0, mid - lo / top * h / 2.0);
        c.rect_a(x + i as f32 * bw, a, bw.max(1.0), (b - a).max(1.0), colour, 0.6);
    }
}

/// Over a sample drawn in `r` (`frames` long): what doesn't play dimmed, the loop a band with its ends, the crossfades
/// as ramps (in before the loop's start, out before its end: reverse, past them), START / END as handles. `lit`: the
/// setting being changed (its mark brighter, wider). `loop_first`: the loop over the part (LOOP's drawing).
fn marks(c: &mut Canvas, pt: &crate::multis::Part, frames: f64, r: Rect, loop_first: bool, lit: Option<&str>) {
    let Rect { x, y, w, h } = r;
    let fx = |f: f64| x + (f / frames.max(1.0)) as f32 * w;
    let (b, e) = (fx(pt.begin), fx(pt.stop));
    c.rect_a(x, y, b - x, h, col::BG, 0.7);
    c.rect_a(e, y, x + w - e, h, col::BG, 0.7);
    let is = |k: &str| lit == Some(k);
    if pt.loops {
        let (a, z) = (fx(pt.ls), fx(pt.le));
        let band = if loop_first || is("s_move") || is("s_len") { 0.28 } else { 0.15 };
        c.rect_a(a, y, z - a, h, col::LOOP, band);
        let lw = if is("s_move") || is("s_len") { 2.0 } else { 1.0 };
        c.bar(a, y, lw, h, col::LOOP);
        c.bar(z - lw, y, lw, h, col::LOOP);
        if pt.xf > 0.0 {
            // the crossfades, equal power: the loop's end fading out, what comes in rising
            let lw = if is("s_xfade") { 2.0 } else { 1.0 };
            let xw = fx(pt.xf) - x;
            let curve = |c: &mut Canvas, x0: f32, up: bool| {
                let n = 12;
                for k in 0..n {
                    let (t0, t1) = (k as f32 / n as f32, (k + 1) as f32 / n as f32);
                    let g = |t: f32| if up { (t * std::f32::consts::FRAC_PI_2).sin() } else { (t * std::f32::consts::FRAC_PI_2).cos() };
                    c.line(x0 + t0 * xw, y + h - g(t0) * h, x0 + t1 * xw, y + h - g(t1) * h, lw, col::LOOP);
                }
            };
            curve(c, z - xw, false);
            curve(c, a - xw, true);
        }
    }
    let handle = |c: &mut Canvas, hx: f32, k: &str| {
        let (lw, cl) = if is(k) { (2.0, col::CYAN) } else { (1.0, col::TEXT) };
        c.bar(hx - lw / 2.0, y - 2.0, lw, h + 4.0, cl);
        c.triangle([(hx - 3.0, y - 4.0), (hx + 3.0, y - 4.0), (hx, y)], cl);
    };
    if pt.begin > 0.0 || is("s_start") { handle(c, b, "s_start"); }
    if pt.stop < frames || is("s_end") { handle(c, e, "s_end"); }
}

/// Seconds, as the editor writes them ("0.84 s", "42 ms").
fn secs(f: f64, rate: u32) -> String {
    let s = f / rate.max(1) as f64;
    if s < 1.0 { format!("{:.0} ms", s * 1000.0) } else { format!("{s:.2} s") }
}

/// The sample editor, big, while a SAMPLE or LOOP setting is changed (D held): the whole sample with its part, loop and
/// crossfades (the setting's mark lit), and under it a close-up: the loop's seam (its last moments, then from its start
/// again, the crossfade shaded) or, with no loop, the start (START) or the end (END) and its fade.
pub(super) fn sample_editor(c: &mut Canvas, app: &App, ch: u8, params: &[crate::sound::SoundParam], key: &str, r: Rect, colour: Color) {
    let Rect { x, y, w, h } = r;
    let Some((v, z, pt)) = shown_part(app, ch, params) else {
        c.text("no sample loaded", x + w / 2.0, y + h / 2.0, Face::R12, col::DIM, Align::Center);
        return;
    };
    let wv = &v.waves[z];
    let fr = wv.frames as f64;
    let path = app.multi_of(ch).unwrap_or("");
    // the whole sample
    let top = Rect { x, y: y + 6.0, w, h: h * 0.42 };
    let pk = peaks(app, path, drawn(z), 0.0, fr, (w / 2.0) as usize);
    wave(c, if pk.is_empty() { &wv.peaks } else { &pk }, top, colour);
    marks(c, &pt, fr, top, false, Some(key));
    // what it says: the part, the loop, the crossfade
    let ty = top.y + top.h + 18.0;
    let mut tx = x;
    let mut say = |c: &mut Canvas, label: &str, val: String, lit: bool| {
        tx += c.text(label, tx, ty, Face::R12, col::DIM, Align::Left) + 6.0;
        tx += c.text(&val, tx, ty, Face::B12, if lit { col::CYAN } else { col::TEXT }, Align::Left) + 16.0;
    };
    say(c, "PLAYS", format!("{} – {}", secs(pt.begin, wv.rate), secs(pt.stop, wv.rate)), key == "s_start" || key == "s_end");
    if pt.loops {
        say(c, "LOOP", format!("{} ({})", secs(pt.ls, wv.rate), secs(pt.le - pt.ls, wv.rate)), key == "s_move" || key == "s_len");
        say(c, "XFADE", secs(pt.xf, wv.rate), key == "s_xfade");
    } else {
        say(c, "LOOP", "none".into(), false);
    }
    // the close-up
    let low = Rect { x, y: ty + 30.0, w, h: y + h - ty - 32.0 };
    c.rect_a(low.x, low.y, low.w, low.h, col::FAINT, 0.25);
    let half = low.w / 2.0;
    let left = Rect { w: half - 1.0, ..low };
    let right_r = Rect { x: low.x + half + 1.0, w: half - 1.0, ..low };
    let n = (half / 2.0) as usize;
    if pt.loops && !matches!(key, "s_start" | "s_end") {
        // the seam: the loop's last moments (fading out over the crossfade), then its start again
        let span = (pt.xf * 1.6).max(wv.rate as f64 * 0.004).min((pt.le - pt.ls) / 2.0).max(4.0);
        let a = peaks(app, path, drawn(z), pt.le - span, pt.le, n);
        let b = peaks(app, path, drawn(z), pt.ls, pt.ls + span, n);
        wave(c, &a, left, colour);
        wave(c, &b, right_r, colour);
        if pt.xf > 0.0 {
            let xw = (pt.xf / span) as f32 * (half - 1.0);
            c.rect_a(left.x + left.w - xw, low.y, xw, low.h, col::LOOP, if key == "s_xfade" { 0.3 } else { 0.18 });
        }
        c.bar(low.x + half - 0.5, low.y - 3.0, 1.0, low.h + 6.0, col::LOOP);
        c.text("loop end", left.x, low.y - 8.0, Face::R12, col::DIM, Align::Left);
        c.text("back to its start", right_r.x + right_r.w, low.y - 8.0, Face::R12, col::DIM, Align::Right);
    } else {
        // the start or the end, closely: where it plays from / to, and the click guard's fade
        let at = if key == "s_end" { pt.stop } else { pt.begin };
        let span = wv.rate as f64 * 0.02;
        let p = peaks(app, path, drawn(z), at - span, at + span, 2 * n);
        wave(c, &p, low, colour);
        let mx = low.x + half;
        if key == "s_end" { c.rect_a(mx, low.y, half, low.h, col::BG, 0.7); } else { c.rect_a(low.x, low.y, half, low.h, col::BG, 0.7); }
        // the 2 ms fade (only where it starts inside the sound / stops before the file's end)
        let fw = (0.002 / 0.02) as f32 * half;
        let fades = if key == "s_end" { pt.stop < fr } else { pt.begin > 0.0 };
        if fades {
            let (x0, x1) = if key == "s_end" { (mx - fw, mx) } else { (mx, mx + fw) };
            let (y0, y1) = if key == "s_end" { (low.y, low.y + low.h) } else { (low.y + low.h, low.y) };
            c.line(x0, y0, x1, y1, 1.0, col::CYAN);
        }
        c.bar(mx - 1.0, low.y - 3.0, 2.0, low.h + 6.0, col::CYAN);
        c.text(if key == "s_end" { "end, close up" } else { "start, close up" }, low.x, low.y - 8.0, Face::R12, col::DIM, Align::Left);
        if fades { c.text("a 2 ms fade: no click", x + w, low.y - 8.0, Face::R12, col::DIM, Align::Right); }
    }
}

/// The key zones in `x, y, w, h`: keys from the lowest zone's recorded key to the highest's across, each zone a band
/// with its velocity layers stacked (soft at the bottom; a looping one marked), its recorded key a tick; `note` lit.
fn zones(c: &mut Canvas, v: &View, r: Rect, note: Option<u8>, playing: &[SmpNow], colour: Color) {
    let Rect { x, y, w, h } = r;
    if v.zones.is_empty() { return; }
    // always the piano's keys (A0 .. C8), so instruments compare at a glance; C1 .. C8 marked
    let (lo, hi) = (21, 108);
    let span = (hi - lo + 1).max(1) as f32;
    let kx = |k: i32| x + (k.clamp(lo, hi + 1) - lo) as f32 / span * w;
    for (i, z) in v.zones.iter().enumerate() {
        let (a, b) = (kx(z.lo as i32), kx(z.hi as i32 + 1));
        let lit = note.is_some_and(|n| z.lo <= n && n <= z.hi) || playing.iter().any(|p| p.zone == i);
        let nl = z.layers.len().max(1);
        let lh = h / nl as f32;
        // soft layers at the bottom
        let mut order: Vec<usize> = (0..z.layers.len()).collect();
        order.sort_by(|p, q| z.layers[*p].0.total_cmp(&z.layers[*q].0));
        for (r, li) in order.iter().enumerate() {
            let (_, rr, looped) = z.layers[*li];
            let ly = y + h - (r + 1) as f32 * lh;
            let a_ = if lit { 0.9 } else if i % 2 == 0 { 0.45 } else { 0.3 };
            let now = playing.iter().any(|p| p.zone == i && p.layer == *li);
            c.bar_a(a + 0.5, ly + 0.5, (b - a - 1.0).max(1.0), (lh - 1.0).max(1.0), if now { col::CYAN } else { colour }, a_);
            // round robin: a dot per sample that takes turns (as many as fit)
            if rr > 1 && b - a > 6.0 && lh > 5.0 { for k in 0..rr.min(((b - a - 2.0) / 3.0) as usize) { c.bar(a + 2.0 + k as f32 * 3.0, ly + 2.0, 1.5, 1.5, col::BG); } }
            if looped { c.bar(b - 3.0, ly + 1.0, 2.0, (lh - 2.0).max(1.0), col::LOOP); }
        }
        let cx = kx(z.center.round() as i32) + 0.5 * w / span;
        c.bar(cx - 0.5, y + h + 1.0, 1.0, 3.0, col::DIM);
    }
    if let Some(n) = note { let nx = kx(n as i32) + 0.5 * w / span; c.bar(nx - 1.0, y - 3.0, 2.0, h + 6.0, col::CYAN); }
    for o in 1..=8 {
        let cx = kx(12 * (o + 1));
        c.bar(cx, y - 2.0, 1.0, h + 4.0, col::GUIDE);
        if h >= 30.0 { c.text(&format!("C{o}"), cx + 3.0, y + h + 12.0, Face::R12, col::DIM, Align::Left); }
    }
}

/// The browser, over the settings: PACKS, the pack's INSTRUMENTS, and what the one under the cursor holds.
pub(super) fn draw_browse(c: &mut Canvas, app: &App, x0: f32, colour: Color) {
    browse_body(c, app, x0, colour);
    trash_dialog(c, app, x0);
}

fn browse_body(c: &mut Canvas, app: &App, x0: f32, colour: Color) {
    let Some((b, list, packs, pk)) = app.browse_view() else { return };
    let r = right(c);
    let top = crate::sound::SND_TOP;
    c.text("MULTISAMPLES", x0, top - 24.0, Face::B12, colour, Align::Left);
    if list.is_empty() {
        let dir = crate::multis::root(&app.files.root);
        c.text("No multisamples in the library yet. Put Elektron Tonverk packs (folders with .elmulti files and", x0, top + 20.0, Face::R12, col::DIM, Align::Left);
        c.text(&format!("their samples) in {} and open the browser again.", dir.display()), x0, top + 40.0, Face::R12, col::DIM, Align::Left);
        return;
    }
    c.text(&format!("{} instrument{} in {} pack{}", list.len(), if list.len() == 1 { "" } else { "s" }, packs.len(), if packs.len() == 1 { "" } else { "s" }), r, top - 24.0, Face::R12, col::DIM, Align::Right);
    let row = 22.0;
    // the lists take the top half: the bottom one shows what plays
    let mid = top + (crate::sound::SND_BOTTOM - top) / 2.0 - 4.0;
    let rows = ((mid - top - 30.0) / row) as usize;
    // a list of `n` rows around `cur`: the first shown
    let first = |cur: usize, n: usize| if n <= rows { 0 } else { cur.saturating_sub(rows / 2).min(n - rows) };
    // PACKS
    let (pw, iw) = (190.0, 250.0);
    c.text("PACK", x0, top, Face::R12, col::DIM, Align::Left);
    let pf = first(pk, packs.len());
    for (k, (name, start)) in packs.iter().enumerate().skip(pf).take(rows) {
        let y = top + 24.0 + (k - pf) as f32 * row;
        let count = packs.get(k + 1).map_or(list.len(), |n| n.1) - start;
        let here = k == pk;
        let nm = super::status::clip_text(c, name, Face::B12, pw - 40.0);
        c.text(&nm, x0, y, Face::B12, if here { col::TEXT } else { col::DIM }, Align::Left);
        c.text(&count.to_string(), x0 + pw - 6.0, y, Face::R12, col::DIM, Align::Right);
        if here { c.bar(x0 - 8.0, y - 8.0, 3.0, 16.0, colour); }
    }
    // INSTRUMENTS of the pack
    let ix = x0 + pw + 20.0;
    let (from, to) = (packs[pk].1, packs.get(pk + 1).map_or(list.len(), |n| n.1));
    c.text("INSTRUMENT", ix, top, Face::R12, col::DIM, Align::Left);
    let inst = &list[from..to];
    let at = b.at.clamp(from, to - 1) - from;
    let f0 = first(at, inst.len());
    for (k, e) in inst.iter().enumerate().skip(f0).take(rows) {
        let y = top + 24.0 + (k - f0) as f32 * row;
        let here = k == at;
        let nm = super::status::clip_text(c, &e.name, Face::B12, iw - 16.0);
        c.text(&nm, ix + 6.0, y, Face::B12, if here { col::TEXT } else { col::DIM }, Align::Left);
        if here { c.stroke_rect(ix, y - 11.0, iw, 22.0, col::CYAN); }
    }
    if inst.len() > rows {
        // where the list is: a thin bar
        let (bh, by) = (rows as f32 * row, top + 13.0);
        c.bar(ix + iw + 6.0, by, 2.0, bh, col::GUIDE);
        c.bar(ix + iw + 6.0, by + bh * f0 as f32 / inst.len() as f32, 2.0, bh * rows as f32 / inst.len() as f32, col::DIM);
    }
    // what it holds
    let dx = ix + iw + 30.0;
    let dw = r - dx;
    let e = &list[b.at.min(list.len() - 1)];
    let st = (app.shell.shapes.multi)(&e.rel);
    let mut y = top;
    c.text(&super::status::clip_text(c, &e.name.to_uppercase(), Face::B16, dw), dx, y + 4.0, Face::B16, col::TEXT, Align::Left);
    y += 28.0;
    match &st {
        State::Ready(v) => {
            detail(c, app, b.ch, v, (dx, y, dw), colour);
            now_panel(c, app, b.ch, &e.rel, v, Rect { x: x0, y: mid + 26.0, w: r - x0, h: crate::sound::SND_BOTTOM - mid - 40.0 }, colour);
        }
        State::Loading | State::None => { c.text("loading …", dx, y, Face::R12, col::CYAN, Align::Left); }
        State::Failed(err) => {
            c.text("can't be read:", dx, y, Face::R12, col::MUTE, Align::Left);
            c.text(&super::status::clip_text(c, err, Face::R12, dw), dx, y + 20.0, Face::R12, col::DIM, Align::Left);
        }
    }
}

/// The instrument under the browser's cursor, loaded: its numbers, its zones, the test note's waveform.
fn detail(c: &mut Canvas, app: &App, ch: u8, v: &Arc<View>, (x, mut y, w): (f32, f32, f32), colour: Color) {
    let layers: usize = v.zones.iter().map(|z| z.layers.len()).sum();
    let looped = v.zones.iter().flat_map(|z| &z.layers).filter(|l| l.2).count();
    let rr = v.zones.iter().flat_map(|z| &z.layers).map(|l| l.1).max().unwrap_or(1);
    let wv = v.waves.first();
    let fmt = wv.map_or(String::new(), |w| format!("{} kHz {}", w.rate as f32 / 1000.0, if w.stereo { "stereo" } else { "mono" }));
    let lines = [
        format!("{} zones · {} velocity layers · {} samples", v.zones.len(), layers, v.samples),
        format!("{} · {} · {:.0} MB", if rr > 1 { format!("{rr} take turns") } else { "one take".to_string() },
            if looped > 0 { format!("{looped} layers loop") } else { "no loops".to_string() }, v.bytes as f64 / 1e6),
        fmt,
    ];
    for l in lines { super::status::two_level(c, &l, x, y, 1.0, false); y += 18.0; }
    y += 14.0;
    c.text("KEY ZONES", x, y, Face::R12, col::DIM, Align::Left);
    let lo = v.zones.first().map_or(0, |z| z.center as i32);
    let hi = v.zones.last().map_or(127, |z| z.center as i32);
    c.text(&format!("{} – {}", note_name(lo), note_name(hi)), x + w, y, Face::R12, col::DIM, Align::Right);
    y += 14.0;
    let params = (app.shell.sound_params)("multi", 0);
    let note = shown_note(app, ch, params);
    zones(c, v, Rect { x, y, w, h: 56.0 }, Some(note), &app.shell.meters.smp.read(ch), colour);
}

/// A zone's velocity layers as ranges of 0..1, in the layers' order (packs count `velocity` up from 0 or down from 1,
/// as `Multi::layer_of` reads them).
fn layer_ranges(layers: &[(f32, usize, bool)]) -> Vec<(f32, f32)> {
    let mut vs: Vec<f32> = layers.iter().map(|l| l.0).collect();
    vs.sort_by(f32::total_cmp);
    let rising = vs.first().is_some_and(|v| *v <= 0.0);
    layers.iter().map(|l| {
        let i = vs.iter().position(|v| *v == l.0).unwrap_or(0);
        if rising { (l.0, vs.get(i + 1).copied().unwrap_or(1.0)) } else { (if i == 0 { 0.0 } else { vs[i - 1] }, l.0) }
    }).collect()
}

/// The browser's lower half: what plays now. The sounding voice's sample (else the TEST note's) big, the part and loop
/// marked, a playhead for each voice; beside it the zone's velocity layers across 0–127, the one playing lit with each
/// voice's velocity marked, and its takes (round robin), the one playing lit.
fn now_panel(c: &mut Canvas, app: &App, ch: u8, path: &str, v: &Arc<View>, r: Rect, colour: Color) {
    let params = (app.shell.sound_params)("multi", 0);
    let voices = app.shell.meters.smp.read(ch);
    // the voice it follows: the newest still held, else the loudest
    let lead = voices.iter().rev().find(|x| !x.released).or_else(|| voices.iter().max_by(|a, b| a.level.total_cmp(&b.level))).copied();
    let test = app.test_note(ch, crate::app::snd_auto_note(params, app.snd.param));
    let (note, vel) = lead.map_or(test.map_or((60, 1.0), |(n, v)| (n, v as f32 / 127.0)), |l| (l.note, l.vel));
    let Some(z) = lead.map(|l| l.zone).or_else(|| v.zones.iter().position(|z| z.lo <= note && note <= z.hi)) else { return };
    let zv = &v.zones[z];
    let ranges = layer_ranges(&zv.layers);
    let layer = lead.map(|l| l.layer).unwrap_or_else(|| ranges.iter().position(|(a, b)| vel >= *a && vel <= *b).unwrap_or(0));
    let slot = lead.map_or(0, |l| l.slot);
    // layers counted soft to loud
    let rank = |i: usize| ranges.iter().filter(|r| r.0 < ranges[i].0).count();
    let takes = zv.layers.get(layer).map_or(1, |l| l.1);
    // the line over it
    let (x, y, w, h) = (r.x, r.y, r.w, r.h);
    let mut tx = x;
    tx += c.text(if lead.is_some() { "NOW" } else { "PLAYS" }, tx, y - 14.0, Face::B12, if lead.is_some() { col::CYAN } else { colour }, Align::Left) + 14.0;
    let line = format!("{} → zone {} · layer {} of {} · take {} of {} · vel {}", note_name(note as i32), note_name(zv.center.round() as i32),
        rank(layer.min(ranges.len().saturating_sub(1))) + 1, zv.layers.len(), slot + 1, takes, (vel * 127.0).round());
    super::status::two_level(c, &line, tx, y - 14.0, 1.0, false);
    if lead.is_none() { c.text(&app.hint("{ENTER} plays it"), x + w, y - 14.0, Face::R12, col::DIM, Align::Right); }
    else if voices.len() > 1 { c.text(&format!("{} voices", voices.len()), x + w, y - 14.0, Face::R12, col::DIM, Align::Right); }
    // the sample, big
    let side = 300.0;
    let wr = Rect { x, y: y + 4.0, w: w - side - 24.0, h: h - 10.0 };
    c.bar_a(wr.x, wr.y, wr.w, wr.h, col::FAINT, 0.2);
    let take = Take { zone: z, layer: Some(layer), slot };
    let pk = peaks(app, path, take, 0.0, f64::MAX, (wr.w / 2.0) as usize);
    let wv = &v.waves[z];
    wave(c, if pk.is_empty() { &wv.peaks } else { &pk }, wr, colour);
    let file = wv.file_loop.map(|(a, b, x)| (a as f64, b as f64, x as f64));
    marks(c, &crate::multis::part(wv.frames as f64, wv.rate, file, &part_set(app, ch, params), &mut |at, _| at), wv.frames as f64, wr, false, None);
    playheads(c, &voices, z, Some((layer, slot)), wr);
    c.text(&format!("{:.1} s", wv.secs), wr.x + wr.w, wr.y + wr.h + 14.0, Face::R12, col::DIM, Align::Right);
    // VELOCITY: the layers across 0..127, soft on the left
    let vx = x + w - side;
    c.text("VELOCITY LAYERS", vx, y + 8.0, Face::R12, col::DIM, Align::Left);
    let lr = Rect { x: vx, y: y + 20.0, w: side, h: 30.0 };
    for (i, (a, b)) in ranges.iter().enumerate() {
        let lit = i == layer;
        let (x0, x1) = (lr.x + a * lr.w, lr.x + b * lr.w);
        c.bar_a(x0 + 0.5, lr.y, (x1 - x0 - 1.0).max(1.0), lr.h, if lit { col::CYAN } else { colour }, if lit { 0.85 } else if i % 2 == 0 { 0.35 } else { 0.22 });
        let label = (rank(i) + 1).to_string();
        if x1 - x0 > c.measure(&label, Face::R12) + 4.0 { c.text(&label, (x0 + x1) / 2.0, lr.y + lr.h / 2.0 + 4.0, Face::R12, if lit { col::BG } else { col::DIM }, Align::Center); }
    }
    for v in voices.iter().filter(|v| v.zone == z) {
        let vx = lr.x + v.vel.clamp(0.0, 1.0) * lr.w;
        c.triangle([(vx - 4.0, lr.y + lr.h + 8.0), (vx + 4.0, lr.y + lr.h + 8.0), (vx, lr.y + lr.h + 1.0)], col::TEXT);
    }
    if lead.is_none() { let vx = lr.x + vel * lr.w; c.bar(vx - 0.5, lr.y - 3.0, 1.0, lr.h + 6.0, col::DIM); }
    c.text("0", lr.x, lr.y + lr.h + 22.0, Face::R12, col::DIM, Align::Left);
    c.text("127", lr.x + lr.w, lr.y + lr.h + 22.0, Face::R12, col::DIM, Align::Right);
    // TAKES of the layer: the one playing lit
    let ty = lr.y + lr.h + 50.0;
    let robin = params.iter().find(|p| p.key == "s_robin").map_or(String::new(), |p| p.show(crate::sound::value(&app.song, ch, "multi", p)));
    c.text("TAKES", vx, ty, Face::R12, col::DIM, Align::Left);
    c.text(&robin, vx + side, ty, Face::R12, col::DIM, Align::Right);
    let n = takes.clamp(1, 24);
    let dw = (side / n as f32).min(28.0);
    for k in 0..n {
        let lit = lead.is_some() && k == slot;
        c.bar_a(vx + k as f32 * dw, ty + 10.0, dw - 4.0, 14.0, if lit { col::CYAN } else { colour }, if lit { 0.9 } else { 0.3 });
    }
}

/// The piano under SOUNDS (a multi sound, its browser): the multisample's key zones as bars over the keys (lit where a
/// voice plays), and on each zone's recorded key a mark for each of its velocity layers, stacked (soft at the bottom;
/// the one playing lit).
pub(super) fn piano_overlay(c: &mut Canvas, app: &App) {
    use super::status::{is_black, piano_key, PIANO_BH, PIANO_H, PIANO_Y};
    let Some(ch) = app.smp_shown() else { return };
    let path = match &app.snd.browse { Some(b) => app.shell.multis.get(b.at).map(|e| e.rel.as_str()), None => app.multi_of(ch) };
    let Some(path) = path else { return };
    let State::Ready(v) = (app.shell.shapes.multi)(path) else { return };
    let voices = app.shell.meters.smp.read(ch);
    let colour = col::TRACK[ch as usize % 16];
    let wk = piano_key(60).1;
    let bw = wk * 0.62;
    let left = |m: i32| if is_black(m) { piano_key(m).0 - bw / 2.0 } else { piano_key(m).0 };
    let right = |m: i32| if is_black(m) { piano_key(m).0 + bw / 2.0 } else { piano_key(m).0 + wk - 1.0 };
    for (i, z) in v.zones.iter().enumerate() {
        let (lo, hi) = ((z.lo as i32).max(21), (z.hi as i32).min(108));
        if lo > hi { continue; }
        let on = voices.iter().any(|x| x.zone == i);
        let (a, b) = (left(lo), right(hi));
        c.bar_a(a + 0.5, PIANO_Y - 8.0, (b - a - 1.0).max(1.0), 4.0, if on { col::CYAN } else { colour }, if on { 0.95 } else if i % 2 == 0 { 0.7 } else { 0.4 });
        // the recorded key: its layers stacked
        let k = z.center.round() as i32;
        if !(21..=108).contains(&k) { continue; }
        let (kx, bottom) = if is_black(k) { (piano_key(k).0, PIANO_Y + PIANO_BH - 4.0) } else { (piano_key(k).0 + wk / 2.0 - 0.5, PIANO_Y + PIANO_H - 14.0) };
        let mut order: Vec<usize> = (0..z.layers.len()).collect();
        order.sort_by(|p, q| z.layers[*p].0.total_cmp(&z.layers[*q].0));
        let n = order.len().max(1);
        let step = (22.0 / n as f32).clamp(1.5, 4.0);
        let sw = (wk * 0.5).max(4.0);
        if !app.paper { c.rect(kx - sw / 2.0 - 1.0, bottom - n as f32 * step - 1.0, sw + 2.0, n as f32 * step + 1.0, col::KEY_NEXT); }   // (the light keys are too near its colours)
        for (r, li) in order.iter().enumerate() {
            let lit = voices.iter().any(|x| x.zone == i && x.layer == *li);
            c.bar_a(kx - sw / 2.0, bottom - (r + 1) as f32 * step, sw, (step - 1.0).max(1.0), if lit { col::CYAN } else { colour }, if lit { 1.0 } else { 0.8 });
        }
    }
}

/// The browser's question before an instrument goes to the trash (X + D), over the lists: its name, where it goes (nothing
/// is deleted), NO and YES, NO chosen first; and, once done, what was moved, under the title.
fn trash_dialog(c: &mut Canvas, app: &App, x0: f32) {
    let Some((b, list, _, _)) = app.browse_view() else { return };
    let top = crate::sound::SND_TOP;
    if let (None, Some(m)) = (b.confirm, &b.msg) {
        let m = super::status::clip_text(c, m, Face::R12, right(c) - x0 - 260.0);
        c.text(&m, x0 + 130.0, top - 24.0, Face::R12, col::CYAN, Align::Left);
    }
    let (Some(yes), Some(e)) = (b.confirm, list.get(b.at)) else { return };
    let root = crate::multis::root(&app.files.root);
    let rel = |p: &std::path::Path| p.strip_prefix(&root).map_or(e.rel.clone(), |p| p.to_string_lossy().into_owned());
    // one in the trash: back into Captured; else into the trash
    let restoring = crate::multis::in_trash(&e.rel);
    let (title, from, to) = match crate::multis::restore_target(&root, &e.rel) {
        Some((from, to)) if restoring => ("RESTORE?", from, format!("goes back to Multisamples/{}", rel(&to))),
        _ => { let t = crate::multis::trash_target(&root, &e.rel); ("MOVE TO THE TRASH?", t, format!("goes to Multisamples/{}: nothing is deleted", crate::multis::TRASH)) }
    };
    let folder = from.is_dir();
    let (w, h) = (560.0, 170.0);
    let x = x0 + ((right(c) - x0 - w) / 2.0).max(0.0);
    let y = top + 40.0;
    c.rect(x - 2.0, y - 2.0, w + 4.0, h + 4.0, col::BG);
    c.bar_a(x, y, w, h, col::GUIDE, 1.0);
    c.stroke_rect(x, y, w, h, col::DIM);
    let tx = x + 20.0;
    c.text(title, tx, y + 26.0, Face::B13, col::TEXT, Align::Left);
    let nm = super::status::clip_text(c, &e.name, Face::B16, w - 40.0);
    c.text(&nm, tx, y + 56.0, Face::B16, col::TEXT, Align::Left);
    let what = super::status::clip_text(c, &format!("{} {}", if folder { "the folder" } else { "the file" }, rel(&from)), Face::R12, w - 40.0);
    c.text(&what, tx, y + 82.0, Face::R12, col::DIM, Align::Left);
    let to = super::status::clip_text(c, &to, Face::R12, w - 40.0);
    c.text(&to, tx, y + 100.0, Face::R12, col::DIM, Align::Left);
    // the answers: NO (first chosen) and YES
    let (bw, bh, by) = (110.0, 28.0, y + h - 44.0);
    for (i, (label, on)) in [("NO", !yes), ("YES", yes)].into_iter().enumerate() {
        let bx = x + w - 20.0 - (2 - i) as f32 * (bw + 12.0) + 12.0;
        let k = if i == 1 && !restoring { col::MUTE } else { col::CYAN };
        if on { c.bar_a(bx, by, bw, bh, k, 0.25); }
        c.stroke_rect(bx, by, bw, bh, if on { k } else { col::BOX_DIM });
        c.text(label, bx + bw / 2.0, by + bh / 2.0 + 1.0, Face::B13, if on { col::TEXT } else { col::DIM }, Align::Center);
    }
}
