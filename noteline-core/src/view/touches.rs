//! The drawn touches of the pattern screen (2026-12-28, Guillaume: more beautiful, barely changing anything): the beats as
//! green triangles, the playhead as a thin round-ended line, the cursor as four corners,
//! the piano's felt in a night blue, colour smearing from each struck note.
use super::*;
use crate::player::{SMEAR, SMEAR_MIN};

/// A beat on a timeline (`d`: how big, from `beat_size`): a solid triangle pointing at its row, in the cursor's green, bigger for
/// beat 1 and the middle one. Its corners a little round; left of the timeline's middle, clear of the notes.
pub(super) fn beat(c: &mut Canvas, x: f32, y: f32, d: f32) {
    // 12 px long and 14 tall on beat 1, 9.8 and 11.4 on the middle one, 7.5 and 8.8 on the others
    let (w, h) = ((1.125 * d - 2.6).max(0.65 * d), (0.65 * d - 1.45).max(0.38 * d));
    let (x, r) = (x - 8.0, (w * 0.12).min(1.0));
    let p = [(x + r, y - h + 1.4 * r), (x + w - 1.6 * r, y), (x + r, y + h - 1.4 * r)];
    c.triangle(p, col::LOOP);
    for i in 0..3 { let (a, b) = (p[i], p[(i + 1) % 3]); c.line(a.0, a.1, b.0, b.1, 2.0 * r, col::LOOP); }
}

/// The playhead: a thin line with round ends, `w` px wide from `x`.
pub(super) fn ray(c: &mut Canvas, x: f32, y: f32, w: f32) { c.bar(x, y - 1.0, w, 2.0, col::CYAN); }

/// The cursor: the four corners of its box, round and thinning out along its sides, the inside left open. A box too small for
/// that is drawn whole.
pub(super) fn corners(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, cl: Color) {
    if w < 20.0 || h < 12.0 { return c.stroke_rect(x, y, w, h, cl); }
    c.outline(x, y, w, h, crate::canvas::ROUND, 1.25, ((w * 0.26).min(12.0), (h * 0.42).min(10.0)), cl, 1.0);
}

/// The strip of felt along the top of the piano's keys: a night blue, a little violet at its ends.
pub(super) fn felt(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32) {
    let n = 48;
    for i in 0..n {
        let u = ((i as f32 + 0.5) / n as f32 * 2.0 - 1.0).abs();        // 0 in the middle, 1 at the ends
        // (each piece on to the end, the next over it: no seams)
        let ch = |a: f32, b: f32| (a + (b - a) * u * u) as u32;
        let at = w * i as f32 / n as f32;
        c.rect(x + at, y, w - at, h, ch(58.0, 62.0) << 16 | ch(92.0, 40.0) << 8 | ch(224.0, 138.0));
    }
}

/// A colour `k` of the way to white: a pastel of it.
fn soft(cl: Color, k: f32) -> Color {
    let f = |s: u32| { let v = (cl >> s & 255) as f32; ((v + (255.0 - v) * k) as u32) << s };
    f(16) | f(8) | f(0)
}

/// The colour a struck note leaves behind it: a pastel smear of light that spreads from it to the right, turning towards violet on
/// its way, bright as it is struck, breathing faintly while it sounds, melting away after.
pub(super) fn smear(c: &mut Canvas, x: f32, y: f32, s: &crate::player::Sounding, cl: Color, now: f64) {
    let age = (now - s.t0) as f32;
    let left = 1.0 - ((now - s.t1.max(s.t0 + SMEAR_MIN)) / SMEAR).clamp(0.0, 1.0) as f32;
    let a = (age / 0.09).min(1.0) * (0.42 + 0.58 * (-age / 0.9).exp()) * left * left * (0.45 + 0.55 * s.vel as f32 / 100.0);
    if a <= 0.01 { return; }
    let grown = 1.0 - (-age / 0.45).exp();
    c.smear(x, y, 44.0 + 62.0 * grown, 20.0 + 11.0 * grown, soft(cl, 0.25), blend(soft(cl, 0.3), 0x8f7cff, 0.7), 0.72 * a, (now * 0.9 % (20.0 * std::f64::consts::PI)) as f32);     // (whole turns of what it moves by, or it jumps)
}
fn blend(a: Color, b: Color, k: f32) -> Color {
    let f = |s: u32| (((a >> s & 255) as f32 * (1.0 - k) + (b >> s & 255) as f32 * k) as u32) << s;
    f(16) | f(8) | f(0)
}

/// What a column shows (`shown`): its voice on screen, and each row's real slot and row.
pub(super) type Shown = (Voice, Vec<(usize, usize)>);

/// How long a constellation takes to fade, while its chord still sounds.
const CONSTELLATION: f64 = 2.5;
/// A chord group struck together: a small star above each of its notes, higher for a higher note, a thread from one to the
/// next (`cols`: the columns on screen as `shown`, left to right).
pub(super) fn constellations(c: &mut Canvas, app: &App, cols: &[(usize, Shown)], now: f64) {
    if app.player.sounding.is_empty() { return; }
    let room = Geo::screen(app).room;
    for first in 0..cols.len() {
        let (vi, (v, org)) = &cols[first];
        for (r, (slot, _)) in org.iter().enumerate() {
            let t = v.rows[r];
            // the group starts here: this column doesn't follow the one on its left, the next does
            if v.linked_at(t) && first > 0 && cols[first - 1].0 + 1 == *vi { continue; }
            let mut stars: Vec<(f32, i32, i32, f32)> = vec![];      // x, pitch, velocity, how bright
            let mut y = 0.0;
            for (j, (vj, (w, worg))) in cols[first..].iter().enumerate() {
                if *vj != vi + j || (j > 0 && !w.linked_at(t)) { break; }
                let Some(q) = w.rows.iter().position(|x| *x == t).filter(|q| worg[*q].0 == *slot) else { break };
                let k = app.song.patterns[app.song.seq[*slot]][*vj].rows[worg[q].1];
                let Some(s) = struck(app, *vj, *slot, k, now) else { continue };
                y = layout(w, room).0[q];
                let out = if now > s.t1 { 1.0 - (now - s.t1) / 0.25 } else { 1.0 };
                stars.push((col_x(app, *vj) + RX + NOTE_X + 14.0, s.midi, s.vel, ((1.0 - (now - s.t0) / CONSTELLATION) * out).clamp(0.0, 1.0) as f32));
            }
            if stars.len() < 2 { continue; }
            let (lo, hi) = (stars.iter().map(|s| s.1).min().unwrap_or(0), stars.iter().map(|s| s.1).max().unwrap_or(0));
            let up = |p: i32| y - 17.0 - 17.0 * (p - lo) as f32 / (hi - lo).max(1) as f32;
            for w in stars.windows(2) {
                let ((x0, y0), (x1, y1), a) = ((w[0].0, up(w[0].1)), (w[1].0, up(w[1].1)), w[0].3.min(w[1].3));
                let d = ((x1 - x0).powi(2) + (y1 - y0).powi(2)).sqrt().max(1.0);
                let (ux, uy) = ((x1 - x0) / d * 7.0, (y1 - y0) / d * 7.0);
                if a > 0.02 { c.line(x0 + ux, y0 + uy, x1 - ux, y1 - uy, 1.0, dim(0xb8c4ff, 0.75 * a)); }
            }
            for (x, p, vel, a) in stars {
                if a <= 0.02 { continue; }
                let (y, l) = (up(p), 2.0 + 3.0 * vel as f32 / 100.0);
                c.glow(x, y, 9.0, 0xb8c4ff, 0.45 * a);
                c.disc(x, y, 1.9, dim(0xf4f4ff, a));
                c.line(x - l, y, x + l, y, 0.7, dim(0xc8d0ff, 0.8 * a)); c.line(x, y - l, x, y + l, 0.7, dim(0xc8d0ff, 0.8 * a));
            }
        }
    }
}

/// The aurora: a pastel light rising from the felt over each key that sounds, in its track's colour, fading as the note does.
pub(super) fn aurora(c: &mut Canvas, app: &App, y: f32, now: f64) {
    let mut lit: Vec<(i32, Color, f32)> = vec![];
    let mut add = |m: i32, cl: Color, a: f32| match lit.iter_mut().find(|l| (l.0, l.1) == (m, cl)) { Some(l) => l.2 = l.2.max(a), None => lit.push((m, cl, a)) };
    for s in app.player.sounding.iter().filter(|s| now >= s.t0 && now < s.t1 + 0.3) {
        let out = if now > s.t1 { 1.0 - (now - s.t1) / 0.3 } else { 1.0 };
        let a = ((0.45 + 0.55 * (-(now - s.t0) / 0.6).exp()) * out) as f32 * (0.4 + 0.6 * s.vel as f32 / 100.0);
        add(s.rel, col::TRACK[s.ch as usize % 16], a);
    }
    if let Some((k, e)) = app.rig_here().and_then(|k| Some((k, app.shell.rigs.get(k)?))) {
        for n in e.down() { add(n as i32 + app.rigs[k].transpose, col::RIG[k], 0.6); }
    }
    for (m, cl, a) in lit {
        if !(P_LO..=P_HI).contains(&m) { continue; }
        let (x, w) = piano_key(m);
        c.beam(if is_black(m) { x } else { x + w / 2.0 }, y, 34.0, soft(cl, 0.35), 0.6 * a, (now * 0.8 % std::f64::consts::TAU) as f32);
    }
}
