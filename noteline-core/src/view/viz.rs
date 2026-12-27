//! The SOUNDS page's drawings (2026-11-26): each group that shapes the sound drawn from its settings (the filter's
//! response, an envelope, a wave, FM bending it, the sync) and redrawn as they change, so turning a setting shows what it
//! does; while the sound plays, the engine's values move them (a dot riding an envelope, the filter's curve sliding with
//! its envelope and LFOs). Small, right of the group's name; big while a setting of the group is being changed (`zoom`).

use super::*;
use crate::sound::*;

/// What a drawing needs: the sound's settings and values, its colour, the engine's last word on it, and whether it is
/// the big one (`zoom`: scales, labels, the setting being changed lit).
#[derive(Clone, Copy)]
pub(super) struct Viz<'a> {
    pub app: &'a App, pub ch: u8, pub name: &'a str, pub params: &'a [SoundParam], pub gc: Color,
    pub live: &'a LiveNow, pub big: bool,
    /// the setting being changed (its key): its part of the drawing lit (big only)
    pub edit: Option<&'static str>,
    /// a setting drawn at another value than the song's (the ghost of how it was: `draw_edit`)
    pub over: Option<(&'static str, f32)>,
}

impl Viz<'_> {
    fn get(&self, key: &str) -> f32 {
        if let Some((_, v)) = self.over.filter(|o| o.0 == key) { return v; }
        self.params.iter().find(|p| p.key == key).map_or(0.0, |p| value(&self.app.song, self.ch, self.name, p)) }
    /// The drawing's colour: the group's when it does something, else grey.
    fn ink(&self, on: bool) -> Color { if on { self.gc } else { col::BOX_DIM } }
    /// A part of the drawing the setting `keys` being changed moves: bright.
    fn lit(&self, keys: &[&str]) -> bool { self.big && self.edit.is_some_and(|e| keys.contains(&e)) }
    fn line_w(&self) -> f32 { if self.big { 1.8 } else { 1.2 } }
    fn wave(&self, w: u8, p: f32, pw: f32) -> f32 { (self.app.shell.shapes.wave)(w, p.rem_euclid(1.0), pw) }
}

/// A small drawing's width (the shapes; curves and waves take more when there is room) and height.
pub const LIVE_W: f32 = 60.0;
pub const LIVE_H: f32 = 16.0;

/// A rectangle on the page: left, top, width, height.
#[derive(Clone, Copy)]
pub(super) struct Rect { pub x: f32, pub y: f32, pub w: f32, pub h: f32 }
impl Rect {
    fn mid(&self) -> f32 { self.y + self.h / 2.0 }
    fn bottom(&self) -> f32 { self.y + self.h }
    /// x at `u` (0..1 across).
    fn at(&self, u: f32) -> f32 { self.x + self.w * u }
    /// y of `v` -1..1 (up), centred.
    fn sy(&self, v: f32) -> f32 { self.mid() - self.h / 2.0 * v.clamp(-1.2, 1.2) }
    /// y of `v` 0..1 (up) from the bottom.
    fn ly(&self, v: f32) -> f32 { self.bottom() - self.h * v.clamp(0.0, 1.0) }
    /// The left / right part (`share` of the width), a gap between.
    fn split_x(&self, share: f32, gap: f32) -> (Rect, Rect) {
        let w1 = (self.w - gap) * share;
        (Rect { w: w1, ..*self }, Rect { x: self.x + w1 + gap, w: self.w - w1 - gap, ..*self })
    }
    /// The upper / lower part (`share` of the height), a gap between.
    fn split(&self, share: f32, gap: f32) -> (Rect, Rect) {
        let h1 = (self.h - gap) * share;
        (Rect { h: h1, ..*self }, Rect { y: self.y + h1 + gap, h: self.h - h1 - gap, ..*self })
    }
}

/// How wide a group's small drawing is, with `room` beside its name: the shapes 60 px, the curves over frequency and the
/// waves as wide as there is room for, up to 110.
pub(super) fn width(kind: usize, room: f32) -> f32 {
    let room = room.max(24.0);
    match kind {
        LIVE_FILTER | LIVE_FILTER2 | LIVE_WAH | LIVE_BREATH | LIVE_OSC | LIVE_OSC3 | LIVE_OSC4 | LIVE_FM | LIVE_FM2 | LIVE_PITCH
        | LIVE_TIMBRE | LIVE_FX | LIVE_DELAY | LIVE_BBD | LIVE_KIT | LIVE_FORMANT | LIVE_DRIFT | LIVE_STEPS | LIVE_AMP | LIVE_WIND
        | LIVE_REVERB | LIVE_EQ | LIVE_MASTER => room.clamp(LIVE_W.min(room), 110.0),
        _ => LIVE_W.min(room),
    }
}

/// The white dot where the sound is now.
fn dot(c: &mut Canvas, v: &Viz, x: f32, y: f32) {
    let r = if v.big { 3.5 } else { 2.3 };
    c.glow(x, y, r * 2.6, v.gc, 0.5);
    c.disc(x, y, r, col::TEXT);
}

/// How many pieces a small curve takes: one each `px` across (a wave's corners still sharp enough at this size).
fn pts(r: Rect, px: f32) -> usize { (r.w / px).ceil().max(8.0) as usize }

/// A curve through `n` + 1 points of `f` (u 0..1 → y on the page) across `r`.
fn curve(c: &mut Canvas, r: Rect, f: &dyn Fn(f32) -> f32, n: usize, lw: f32, colour: Color) {
    let mut p = (r.x, f(0.0));
    for i in 1..=n {
        let u = i as f32 / n as f32;
        let q = (r.at(u), f(u));
        c.line(p.0, p.1, q.0, q.1, lw, colour);
        p = q;
    }
}

/// The colour of a drawing as it was before the setting being changed moved (`draw_edit`).
pub const GHOST: Color = 0x6e6e6e;

/// A big drawing while its setting `v.edit` is being changed: as it is now, over its outline as it was when the change
/// began (`before`, that setting's value then) in grey, so the change shows by itself.
pub(super) fn draw_edit(c: &mut Canvas, v: &Viz, kind: usize, r: Rect, before: Option<f32>) {
    draw(c, v, kind, r);
    let Some((key, was)) = v.edit.zip(before) else { return };
    if (was - v.get(key)).abs() <= 1e-6 { return; }
    let still = LiveNow::default();
    c.lines_only = true;
    draw(c, &Viz { gc: GHOST, live: &still, edit: None, over: Some((key, was)), ..*v }, kind, r);
    draw(c, v, kind, r);
    c.lines_only = false;
}

/// Draw thing `kind` (`LIVE_GROUPS`) in `r`.
pub(super) fn draw(c: &mut Canvas, v: &Viz, kind: usize, r: Rect) {
    let live = v.live;
    let shown = live.shown(kind);
    let [a, b, cc] = live.of(kind);
    let lw = v.line_w();
    match kind {
        LIVE_LFO..=2 => {
            let n = kind - LIVE_LFO + 1;
            let shape = v.get(&format!("l{n}_shape")) as u8;
            let ink = v.ink(v.get(&format!("l{n}_dest")) >= 0.5);
            c.rect(r.x, r.mid(), r.w, 1.0, col::GUIDE);
            // straight shapes by their corners, curves by pieces
            let poly = |c: &mut Canvas, pts: &[(f32, f32)]| for w in pts.windows(2) {
                c.line(r.at(w[0].0), r.sy(w[0].1), r.at(w[1].0), r.sy(w[1].1), lw, ink);
            };
            match shape {
                1 => poly(c, &[(0.0, 0.0), (0.25, 1.0), (0.75, -1.0), (1.0, 0.0)]),
                2 => poly(c, &[(0.0, 1.0), (0.5, 1.0), (0.5, -1.0), (1.0, -1.0)]),
                3 => poly(c, &[(0.0, 1.0), (1.0, -1.0)]),
                4 => poly(c, &[(0.0, 0.0), (1.0, 1.0)]),
                6 => {
                    // random: a value held each cycle (four of them, fixed: the shape, not the sound)
                    const R: [f32; 4] = [0.6, -0.35, 0.95, -0.7];
                    for (i, y) in R.iter().enumerate() { c.rect(r.at(i as f32 / 4.0), r.sy(*y) - lw / 2.0, r.w / 4.0, lw, ink); }
                }
                _ => curve(c, r, &|u| r.sy(lfo_shape(shape, u)), if v.big { 48 } else { 16 }, lw, ink),
            }
            if shown { dot(c, v, r.at(a.clamp(0.0, 1.0)), r.sy(b.clamp(-1.0, 1.0))); }
        }
        LIVE_ENV..=5 => {
            let n = kind - LIVE_ENV + 1;
            let ms = |w: &str| v.get(&format!("e{n}_{w}")) / 1000.0;
            let keys = [format!("e{n}_attack"), format!("e{n}_decay"), format!("e{n}_sustain"), format!("e{n}_release")];
            let lit = [0, 1, 2, 3].map(|i| v.lit(&[keys[i].as_str()]));
            adsr(c, v, r, [ms("attack"), ms("decay"), v.get(&format!("e{n}_sustain")) / 100.0, ms("release")], v.ink(v.get(&format!("e{n}_dest")) >= 0.5),
                 shown.then_some((a, b, cc)), lit, 0.0);
        }
        LIVE_AMP_ENV => {
            let ms = |k: &str| v.get(k) / 1000.0;
            let lit = ["attack", "decay", "sustain", "release"].map(|k| v.lit(&[k]));
            adsr(c, v, r, [ms("attack"), ms("decay"), v.get("sustain") / 100.0, ms("release")], v.gc, shown.then_some((a, b, cc)), lit, v.get("tremolo") / 100.0);
        }
        LIVE_VIB | LIVE_PHASER | LIVE_FLANGER => {
            let on = match kind {
                LIVE_VIB => ["vibrato", "pwm", "lfo_cut", "tremolo"].iter().any(|k| v.get(k) > 0.0),
                LIVE_PHASER => v.get("ph_mix") > 0.0,
                _ => v.get("fl_mix") > 0.0,
            };
            // the phaser's and flanger's sweeps as deep as DEPTH
            let depth = match kind { LIVE_PHASER => v.get("ph_depth") / 100.0, LIVE_FLANGER => v.get("fl_depth") / 100.0, _ => 1.0 }.max(0.08);
            c.rect(r.x, r.mid(), r.w, 1.0, col::GUIDE);
            curve(c, r, &|u| r.sy(depth * (u * std::f32::consts::TAU).sin()), if v.big { 48 } else { 16 }, lw, v.ink(on));
            // the vibrato swells in after its onset: the dot rides the sine by that much
            let amt = if kind == LIVE_VIB { b.clamp(0.0, 1.0) } else { depth };
            if shown { dot(c, v, r.at(a.clamp(0.0, 1.0)), r.sy((a * std::f32::consts::TAU).sin() * amt)); }
            if v.big {
                let hz = match kind { LIVE_PHASER => v.get("ph_rate"), LIVE_FLANGER => v.get("fl_rate"), _ => v.get("vib_rate") };
                readout(c, v, r, &format!("{hz:.2} Hz"));
            }
        }
        LIVE_ROTARY => {
            let ink = v.ink(v.get("rot_mix") > 0.0);
            // the horn round the outside, the drum inside, seen from above
            let rad = r.h / 2.0 + 0.5;
            let (cx, cy) = (r.x + r.w - rad - 1.5, r.mid());
            c.ring(cx, cy, rad, lw * 0.8, ink);
            c.ring(cx, cy, rad * 0.45, lw * 0.8, ink);
            if shown {
                let at = |p: f32, rr: f32| (cx + rr * (p * std::f32::consts::TAU).sin(), cy - rr * (p * std::f32::consts::TAU).cos());
                let (hx, hy) = at(a, rad);
                dot(c, v, hx, hy);
                let (dx, dy) = at(b, rad * 0.45);
                c.disc(dx, dy, if v.big { 2.4 } else { 1.6 }, col::TEXT);
            }
        }
        LIVE_FILTER => {
            let ty = v.get("ftype") as u8;
            let (fc0, res0) = (v.get("cutoff"), v.get("reso") / 100.0);
            let (fc, res) = if shown && a > 0.0 { (a, b) } else { (fc0, res0) };
            // where the filter envelope opens it to (a note at full velocity): a mark on the scale
            let env = v.get("env");
            let reach = (env > 0.0).then_some(fc0 + env);
            response(c, v, r, &|hz| filter_db(ty, hz, fc, res), v.ink(true), reach, v.lit(&["cutoff", "reso", "ftype"]));
            // big, while it plays: the curve as set, faint, under where the envelope and LFOs have taken it
            if v.big && shown && a > 0.0 { response_line(c, r, &|hz| filter_db(ty, hz, fc0, res0), 120, col::FAINT); }
            if shown && v.big { readout(c, v, r, &format!("now {}  env {:.0} %", hz_text(fc), cc * 100.0)); }
        }
        LIVE_FILTER2 => {
            let (base0, wid0) = (v.get("base"), v.get("bw"));
            let (base, wid) = if shown { (a, b) } else { (base0, wid0) };
            let on = base > 20.5 || wid < 9.9;
            let lp = base * 2f32.powf(wid);
            let k = std::f32::consts::SQRT_2;
            let db = |hz: f32| (if base > 20.5 { svf_db(2, hz, base, k) } else { 0.0 }) + if wid < 9.9 { svf_db(0, hz, lp, k) } else { 0.0 };
            response(c, v, r, &db, v.ink(on), None, v.lit(&["base", "bw"]));
            if v.big && on { readout(c, v, r, &format!("{} to {}", hz_text(base), hz_text(lp))); }
        }
        LIVE_WAH => {
            let mode = v.get("wah_mode") as u8;
            let (base, range) = (v.get("wah_base"), v.get("wah_range"));
            let fc = if shown { a } else if mode >= 2 { base * 2f32.powf(range) } else { base };
            let k = 2.0 - 2.0 * v.get("wah_reso") / 100.0;
            let band = mode & 1 == 0;
            let db = |hz: f32| if band { svf_db(1, hz, fc, k) + 20.0 * (1.0 + 1.5 * (1.0 - k / 2.0)).log10() } else { svf_db(0, hz, fc, k) };
            response(c, v, r, &db, v.ink(v.get("wah_mix") > 0.0), None, v.lit(&["wah_base", "wah_reso", "wah_mode"]));
            // where the pedal sweeps: BASE to RANGE octaves above, under the curve
            let (x0, x1) = (freq_x(r, base), freq_x(r, base * 2f32.powf(range)));
            let lit = v.lit(&["wah_base", "wah_range"]);
            c.rect(x0, r.bottom() - 1.0, (x1 - x0).max(1.0), if lit { 2.0 } else { 1.0 }, if lit { col::TEXT } else { v.ink(v.get("wah_mix") > 0.0) });
        }
        LIVE_BREATH => {
            let tone = v.get("br_tone");
            let k = 2.0 - 1.9 * v.get("br_focus") / 100.0;
            let on = v.get("br_level") > 0.0;
            let adsr_vals = [v.get("br_attack") / 1000.0, v.get("br_decay") / 1000.0, v.get("br_sustain") / 100.0, 0.2];
            let lit = ["br_attack", "br_decay", "br_sustain", "-"].map(|k| v.lit(&[k]));
            if v.big {
                let (top, bot) = r.split(0.55, 10.0);
                response(c, v, top, &|hz| svf_db(1, hz, tone, k), v.ink(on), None, v.lit(&["br_tone", "br_focus"]));
                adsr(c, v, bot, adsr_vals, v.ink(on), shown.then_some((a, b, 0.0)), lit, 0.0);
            } else {
                // the air's band, as loud as its envelope is now (full while still)
                let lvl = if shown { a.clamp(0.0, 1.0) } else { 1.0 };
                c.rect(r.x, r.bottom(), r.w, 1.0, col::GUIDE);
                let shape = |u: f32| { let hz = 20.0 * 1000f32.powf(u); r.ly(lvl * ((svf_db(1, hz, tone, k) + 30.0) / 30.0).clamp(0.0, 1.0)) };
                curve(c, r, &shape, 24, lw, v.ink(on));
            }
        }
        LIVE_PITCH => {
            let (sync0, senv, penv0, pdec) = (v.get("sync"), v.get("sync_env"), v.get("p_env"), v.get("p_decay") / 1000.0);
            let sync = if shown { b } else { sync0 + senv };
            let w1 = v.get("wave") as u8;
            let sync_ink = v.ink(sync0 > 0.0 || senv > 0.0);
            let env_ink = v.ink(penv0 != 0.0);
            let synced = |c: &mut Canvas, r: Rect, lit: bool| {
                // two turns of the master; the copy restarts with it, running `sync` semitones faster
                let ratio = 2f32.powf(sync / 12.0);
                let f = |u: f32| { let m = u * 2.0; r.sy(0.85 * v.wave(w1, m.fract() * ratio, 0.5)) };
                c.rect(r.x, r.mid(), r.w, 1.0, col::GUIDE);
                curve(c, r, &f, if v.big { 160 } else { pts(r, 2.5) }, lw, if lit { col::TEXT } else { sync_ink });
            };
            let decay = |c: &mut Canvas, r: Rect, lit: bool| {
                // the pitch envelope: ENV semitones at the strike, gone over ENV TIME (four of them shown)
                let span = 4.0 * pdec.max(0.002);
                let scale = penv0.abs().max(1.0);
                let f = |u: f32| r.sy(penv0 / scale * (-u * 4.0).exp());
                c.rect(r.x, r.mid(), r.w, 1.0, col::GUIDE);
                curve(c, r, &f, if v.big { 48 } else { 16 }, lw, if lit { col::TEXT } else { env_ink });
                if shown && penv0 != 0.0 && a > 0.0 && a < span { dot(c, v, r.at(a / span), r.sy(cc / scale)); }
            };
            if v.big {
                let (top, bot) = r.split(0.5, 12.0);
                synced(c, top, v.lit(&["sync", "sync_env"]));
                decay(c, bot, v.lit(&["p_env", "p_decay"]));
                readout(c, v, r, &format!("sync {:+.1} st", sync));
            } else if penv0 != 0.0 && sync0 + senv <= 0.0 { decay(c, r, false); } else { synced(c, r, false); }
        }
        LIVE_FM | LIVE_FM2 => {
            let two = kind == LIVE_FM2;
            let k = |s: &str| if two { format!("fm2{s}") } else { format!("fm{s}") };
            let (amt0, ratio, envamt, dec) = (v.get(&k("")) / 100.0, v.get(&k("_ratio")), v.get(&k("_env")) / 100.0, v.get(&k("_decay")) / 1000.0);
            // the amount now (playing), else at the strike: AMOUNT and ENV together
            let amt = if shown { a } else { amt0 + envamt };
            let w1 = v.get("wave") as u8;
            let ink = v.ink(amt0 + envamt > 0.0);
            let bent = |c: &mut Canvas, r: Rect, amt: f32, colour: Color, lw: f32| {
                // the main wave, its phase bent by a sine at RATIO: two turns of the note
                let f = |u: f32| { let p = 2.0 * u; r.sy(0.85 * v.wave(w1, p + 0.8 * amt * (std::f32::consts::TAU * ratio * p).sin(), 0.5)) };
                curve(c, r, &f, if v.big { 200 } else { pts(r, 2.5) }, lw, colour);
            };
            let wave_r = if v.big { r.split(0.62, 12.0).0 } else { r };
            c.rect(wave_r.x, wave_r.mid(), wave_r.w, 1.0, col::GUIDE);
            // at the strike (faint) under where it is now, when the envelope has moved it
            if shown && envamt > 0.0 && v.big { bent(c, wave_r, amt0 + envamt, col::FAINT, lw); }
            bent(c, wave_r, amt, if v.lit(&[k("").as_str(), k("_ratio").as_str()]) { col::TEXT } else { ink }, lw);
            if v.big {
                let bot = r.split(0.62, 12.0).1;
                let span = 4.0 * dec.max(0.005);
                let top = (amt0 + envamt).max(1e-3);
                let f = |u: f32| bot.ly((amt0 + envamt * (-u * 4.0).exp()) / top);
                c.rect(bot.x, bot.bottom(), bot.w, 1.0, col::GUIDE);
                curve(c, bot, &f, 40, lw, if v.lit(&[k("_env").as_str(), k("_decay").as_str()]) { col::TEXT } else { ink });
                if shown && b > 0.0 && b < span { dot(c, v, bot.at(b / span), bot.ly(a / top)); }
                readout(c, v, r, &format!("amount {:.0} %", amt * 100.0));
            }
        }
        LIVE_OSC | LIVE_OSC3 | LIVE_OSC4 => {
            let pw = if kind == LIVE_OSC && shown { a } else { v.get("pw") / 100.0 };
            let (w, cycles, on, lit) = match kind {
                LIVE_OSC => (if shown { b as u8 } else { v.get("wave") as u8 }, 2.0, true, v.lit(&["wave", "pw"])),
                LIVE_OSC3 => (v.get("o3_wave") as u8, 2.0 * 2f32.powf(v.get("sq_oct")), v.get("square") > 0.0 || v.get("ring") > 0.0, v.lit(&["o3_wave", "sq_oct"])),
                // OSC 4's waves are the first five of the list
                _ => (v.get("o4_wave") as u8, 2.0 * 2f32.powf((v.get("o4_st") + v.get("o4_fine") / 100.0) / 12.0), v.get("o4_level") > 0.0, v.lit(&["o4_wave", "o4_st", "o4_fine"])),
            };
            let ink = if lit { col::TEXT } else { v.ink(on) };
            c.rect(r.x, r.mid(), r.w, 1.0, col::GUIDE);
            let n = if v.big { 240 } else { pts(r, 2.5) };
            // the copies (UNISON) a little apart by DETUNE, faint, under the main one
            if kind == LIVE_OSC {
                let (uni, det) = (v.get("unison").max(1.0) as usize, v.get("detune") / 50.0);
                for j in 1..uni {
                    let off = (j as f32 - (uni - 1) as f32 / 2.0) * 0.06 * det.max(0.05);
                    curve(c, r, &|u| r.sy(0.85 * v.wave(w, u * cycles + off, pw)), n, lw * 0.7, col::FAINT);
                }
            }
            curve(c, r, &|u| r.sy(0.85 * v.wave(w, u * cycles, pw)), n, lw, ink);
            if v.big && kind == LIVE_OSC3 && v.get("ring") > 0.0 {
                // RING: the main wave times this one, faint
                let w1 = v.get("wave") as u8;
                curve(c, r, &|u| r.sy(0.85 * v.wave(w1, u * 2.0, pw) * v.wave(w, u * cycles, pw)), n, lw * 0.7, col::DIM);
            }
        }
        LIVE_TIMBRE => {
            // the main wave through PD, FOLD, then SUB under it (the amounts now while playing)
            let (fold, pd, sub) = if shown { (a, b, cc) } else { (v.get("fold") / 100.0, v.get("pd") / 100.0, v.get("sub") / 100.0) };
            let (w1, pw) = (v.get("wave") as u8, v.get("pw") / 100.0);
            let oct = v.get("sub_oct");
            let sw = [1u8, 4, 3, 0][(v.get("sub_wave") as usize).min(3)];
            let ink = v.ink(fold + pd + sub > 0.0);
            let one = |p: f32| {
                let q = p.fract();
                let q = if pd > 0.0 { let d = 0.5 - 0.47 * pd; if q < d { q * 0.5 / d } else { 0.5 + (q - d) * 0.5 / (1.0 - d) } } else { q };
                let x = v.wave(w1, q, pw);
                if fold > 0.0 { (x * (1.0 + 6.0 * fold) * std::f32::consts::FRAC_PI_2).sin() } else { x }
            };
            let subw = |p: f32| v.wave(sw, p * 2f32.powf(oct), 0.5);
            c.rect(r.x, r.mid(), r.w, 1.0, col::GUIDE);
            let n = if v.big { 240 } else { pts(r, 2.5) };
            if v.big && sub > 0.0 { curve(c, r, &|u| r.sy(0.85 * sub * subw(2.0 * u)), n, lw * 0.8, if v.lit(&["sub", "sub_oct", "sub_wave"]) { col::TEXT } else { col::DIM }); }
            let lit = v.lit(&["fold", "pd"]);
            curve(c, r, &|u| { let p = 2.0 * u; r.sy(0.85 * (one(p) * (1.0 - 0.4 * sub) + 0.6 * sub * subw(p))) }, n, lw, if lit { col::TEXT } else { ink });
            if v.big { readout(c, v, r, &format!("fold {:.0}  pd {:.0}  sub {:.0}", fold * 100.0, pd * 100.0, sub * 100.0)); }
        }
        LIVE_FX => {
            // a sine through OVERDRIVE, BITS and RATE: two turns, each 48 samples long at 48 kHz (a 1 kHz note)
            let (bits, rate, od) = (v.get("bits") / 100.0, v.get("srr") / 100.0, v.get("od") / 100.0);
            let hold = (1.0 + rate * rate * 47.0).ceil();
            let q = 2f32.powf(15.0 - 14.0 * bits);
            let f = |u: f32| {
                let p = 2.0 * u;
                let p = if rate > 0.0 { ((p * 48.0) / hold).floor() * hold / 48.0 } else { p };
                let mut x = 0.9 * (p * std::f32::consts::TAU).sin();
                if od > 0.0 { let g = 1.0 + 24.0 * od * od; x = sat(x * g) / (1.0 + 0.15 * (g - 1.0)); }
                if bits > 0.0 { x = (x * q).round() / q; }
                r.sy(x)
            };
            c.rect(r.x, r.mid(), r.w, 1.0, col::GUIDE);
            let lit = v.lit(&["bits", "srr", "od"]);
            curve(c, r, &f, if v.big { 384 } else { pts(r, 1.5) }, lw, if lit { col::TEXT } else { v.ink(bits + rate + od > 0.0) });
            if v.big && rate > 0.0 { readout(c, v, r, &format!("{} Hz", (48000.0 / hold) as u32)); }
        }
        LIVE_AMP => {
            let drive = v.get("drive").max(1.0);
            let shape = |x: f32| sat(x + 0.12) - sat(0.12);
            let top = shape(drive).abs().max(shape(-drive).abs()).max(1e-3);
            let transfer = |c: &mut Canvas, r: Rect, lit: bool| {
                c.rect(r.x, r.mid(), r.w, 1.0, col::GUIDE);
                c.line(r.x, r.bottom(), r.x + r.w, r.y, 1.0, col::GUIDE);
                curve(c, r, &|u| r.sy(shape((2.0 * u - 1.0) * drive) / top), if v.big { 64 } else { 24 }, lw, if lit { col::TEXT } else { v.gc });
            };
            // the amp's tone: TIGHT's low cut, MIDS and PRESENCE, the cabinet's two low passes
            let (hp, mids, pres, cab) = (v.get("tight"), v.get("mids"), v.get("presence"), v.get("cabinet"));
            let bell = |hz: f32, f0: f32, q: f32, db: f32| {
                if db == 0.0 { return 0.0; }
                let a = 10f32.powf(db / 40.0);
                let w = hz / f0;
                let num = ((1.0 - w * w).powi(2) + (w * a / q).powi(2)).sqrt();
                let den = ((1.0 - w * w).powi(2) + (w / (a * q)).powi(2)).sqrt();
                20.0 * (num / den).log10()
            };
            let body = BODIES[(v.get("body") as usize).min(BODIES.len() - 1)];
            let eq = |hz: f32| svf_db(2, hz, hp, std::f32::consts::SQRT_2) + bell(hz, 700.0, 0.8, mids) + bell(hz, 3000.0, 1.0, pres)
                + svf_db(0, hz, cab, 1.0 / 0.7) + svf_db(0, hz, cab * 1.4, 1.0 / 0.6) + knee_db(hz, body);
            if v.big {
                let (left, right) = (Rect { w: r.h, ..r }, Rect { x: r.x + r.h + 20.0, w: r.w - r.h - 20.0, ..r });
                transfer(c, left, v.lit(&["drive"]));
                response(c, v, right, &eq, v.gc, None, v.lit(&["tight", "mids", "presence", "cabinet", "body"]));
            } else {
                let sq = Rect { w: r.h, ..r };
                transfer(c, sq, false);
                response(c, v, Rect { x: r.x + r.h + 6.0, w: r.w - r.h - 6.0, ..r }, &eq, v.gc, None, false);
            }
        }
        LIVE_MIX => {
            // the level in (dB, -60 .. 0) to the level out: VOLUME, the compressor (4:1 over its threshold, half its
            // gain there given back), the gate shutting under its threshold; the dot the level now
            let (amt, gate, vol) = (v.get("comp") / 100.0, v.get("gate") / 100.0, v.get("volume"));
            let thr = -30.0 * amt;
            let gthr = -70.0 + 50.0 * gate;
            let out = |x: f32| x + vol + if amt > 0.0 { -(x - thr).max(0.0) * 0.75 + 30.0 * amt * 0.375 } else { 0.0 };
            let sq = Rect { x: r.x + r.w - r.h.min(r.w), w: r.h.min(r.w), ..r };
            let (lo, hi) = (-60.0f32, 12.0f32);
            let px = |d: f32| sq.at(((d - lo) / 60.0).clamp(0.0, 1.0));
            let py = |d: f32| sq.bottom() - sq.h * ((d - lo) / (hi - lo)).clamp(0.0, 1.0);
            c.line(px(lo), py(lo), px(0.0), py(0.0), 1.0, col::GUIDE);
            let ink = if v.lit(&["comp", "gate", "volume"]) { col::TEXT } else { v.ink(amt > 0.0 || gate > 0.0 || vol != 0.0) };
            let n = if v.big { 60 } else { 20 };
            let mut prev: Option<(f32, f32)> = None;
            for i in 0..=n {
                let d = lo + 60.0 * i as f32 / n as f32;
                let y = if gate > 0.0 && d < gthr { sq.bottom() } else { py(out(d)) };
                if let Some((x0, y0)) = prev { c.line(x0, y0, px(d), y, lw, ink); }
                prev = Some((px(d), y));
            }
            if v.big && amt > 0.0 { c.rect(px(thr) - 0.5, sq.y, 1.0, sq.h, col::GUIDE); }
            if shown {
                let d = 20.0 * a.max(1e-6).log10();
                if d > lo {
                    let y = py(d + b + vol + 20.0 * cc.max(1e-4).log10());
                    dot(c, v, px(d), y);
                    if v.big { readout(c, v, r, &format!("in {d:.0} dB  gain {b:+.1} dB")); }
                }
            }
        }
        LIVE_REVERB => {
            // the tail in dB (0 .. -60) over time: PREDELAY's gap, the first reflections, then the fall to -60 dB in the
            // type's and size's RT60; the highs fall sooner by DAMPING (a fainter line); LEVEL lowers it all. The dot: how
            // far the last thing sent in has rung out.
            let on = v.get("rev_on") >= 0.5;
            let (kind, size, damp) = (v.get("rev_type") as u8, v.get("room") / 100.0, v.get("damp") / 100.0);
            let rt = (v.app.shell.shapes.reverb)(kind, size);
            let pre = v.get("predelay") / 1000.0;
            let lvl = v.get("wet").min(0.0);
            let span = if v.big { 8.0 } else { 5.0 };
            let tx = |t: f32| r.at((t / span).clamp(0.0, 1.0));
            let dy = |d: f32| r.y + r.h * (-d / 60.0).clamp(0.0, 1.0);
            let ink = if v.lit(&["rev_type", "room"]) { col::TEXT } else { v.ink(on) };
            c.rect(r.x, r.bottom(), r.w, 1.0, col::GUIDE);
            if v.big { for t in 1..8 { c.rect(tx(t as f32) - 0.5, r.bottom() - 3.0, 1.0, 3.0, col::BOX_DIM); } }
            // the fall, filled under faintly
            let (x0, y0) = (tx(pre), dy(lvl));
            let end = pre + rt * (1.0 + lvl / 60.0).max(0.0);
            let shade = dark(v.ink(on), if v.big { 0.2 } else { 0.28 });
            let n = if v.big { 80 } else { 24 };
            for i in 0..n {
                let (ua, ub) = (i as f32 / n as f32, (i + 1) as f32 / n as f32);
                let (ta, tb) = (pre + (end - pre) * ua, pre + (end - pre) * ub);
                if ta > span { break; }
                let ya = y0 + (r.bottom() - y0) * ua;
                c.rect(tx(ta), ya, tx(tb) - tx(ta) + 0.5, r.bottom() - ya, shade);
            }
            // MOVEMENT: the tail's line wavers a little
            let mv = v.get("rev_mod") / 100.0;
            let wob = |t: f32| if v.big { mv * 2.0 * (t * 9.0).sin() } else { 0.0 };
            let line = |c: &mut Canvas, rt: f32, colour: Color, w: f32| {
                let e = pre + rt * (1.0 + lvl / 60.0).max(0.0);
                let m = 24;
                let mut p = (x0, y0);
                for i in 1..=m {
                    let t = pre + (e - pre) * i as f32 / m as f32;
                    let q = (tx(t), (y0 + (r.bottom() - y0) * i as f32 / m as f32 + wob(t)).min(r.bottom()));
                    c.line(p.0, p.1, q.0, q.1, w, colour);
                    p = q;
                    if t > span { break; }
                }
            };
            let hi_rt = rt * (1.0 - 0.8 * damp);
            line(c, hi_rt, if v.lit(&["damp"]) { col::TEXT } else { col::FAINT }, lw * 0.8);
            line(c, rt, ink, lw);
            // the first reflections: a few strokes after the predelay, by type (the plate dense, the cathedral spread)
            let (count, gap) = [(6, 0.011), (12, 0.004), (8, 0.017), (5, 0.008), (9, 0.03)][kind.min(4) as usize];
            for i in 0..count {
                let t = pre + 0.004 + i as f32 * gap * (0.6 + 0.8 * size);
                let h = (1.0 - i as f32 / count as f32) * (r.bottom() - y0) * 0.5;
                c.rect(tx(t), y0 + (r.bottom() - y0) * 0.5 - h * 0.2, 1.0, h, ink);
            }
            if pre > 0.0 { c.rect(r.x, y0 - 0.5, (x0 - r.x).max(0.0), 1.0, if v.lit(&["predelay"]) { col::TEXT } else { col::GUIDE }); }
            if shown && on {
                let t = pre + a;
                if t < end.min(span) { dot(c, v, tx(t), y0 + (r.bottom() - y0) * ((t - pre) / (end - pre).max(1e-3)).clamp(0.0, 1.0)); }
            }
            if v.big { readout(c, v, r, &format!("RT60 {rt:.1} s · highs {hi_rt:.1} s")); }
        }
        LIVE_EQ => {
            // the master EQ's two shelves, ±15 dB around the 0 dB line
            let (lo, lf, hi, hf) = (v.get("eq_low"), v.get("eq_low_f"), v.get("eq_high"), v.get("eq_high_f"));
            let db = |hz: f32| shelf_db(false, hz, lf, lo) + shelf_db(true, hz, hf, hi);
            let on = lo != 0.0 || hi != 0.0;
            let y = |d: f32| r.mid() - r.h / 2.0 * (d / 15.0).clamp(-1.0, 1.0);
            c.rect(r.x, r.mid(), r.w, 1.0, col::GUIDE);
            let n = if v.big { 100 } else { pts(r, 3.5) };
            let ink = v.ink(on);
            if on {
                let step = r.w / n as f32;
                let shade = dark(ink, if v.big { 0.2 } else { 0.28 });
                for i in 0..n {
                    let yy = y(db(20.0 * 1000f32.powf((i as f32 + 0.5) / n as f32)));
                    c.rect(r.x + i as f32 * step, yy.min(r.mid()), step + 0.5, (yy - r.mid()).abs().max(0.5), shade);
                }
            }
            curve(c, r, &|u| y(db(20.0 * 1000f32.powf(u))), n, lw, if v.lit(&["eq_low", "eq_low_f", "eq_high", "eq_high_f"]) { col::TEXT } else { ink });
            for (hz, keys) in [(lf, ["eq_low", "eq_low_f"]), (hf, ["eq_high", "eq_high_f"])] {
                let x = freq_x(r, hz);
                c.rect(x - 0.5, r.mid() - 3.0, 1.0, 6.0, if v.lit(&keys) { col::TEXT } else { col::BOX_DIM });
            }
            if v.big {
                for (hz, t) in [(100.0, "100"), (1000.0, "1k"), (10000.0, "10k")] { c.text(t, freq_x(r, hz), r.bottom() + 14.0, Face::R12, col::DIM, Align::Center); }
                readout(c, v, r, &format!("low {lo:+.1} dB under {}  ·  high {hi:+.1} dB over {}", hz_text(lf), hz_text(hf)));
            }
        }
        LIVE_GLUE => {
            // the level in (dB, -60 .. 0) to the level out: AMOUNT's threshold, RATIO over it, half its gain given back; big:
            // beside it a loud burst and the gain falling in ATTACK, coming back in RELEASE
            let (amt, ratio) = (v.get("comp") / 100.0, v.get("g_ratio").max(1.0));
            let (att, rel) = (v.get("g_attack") / 1000.0, v.get("g_release") / 1000.0);
            let slope = 1.0 - 1.0 / ratio;
            let thr = -30.0 * amt;
            let gain = |x: f32| if amt > 0.0 { -(x - thr).max(0.0) * slope + 30.0 * amt * slope * 0.5 } else { 0.0 };
            let (sq, side) = if v.big { r.split_x(0.42, 16.0) } else { (Rect { x: r.x + r.w - r.h.min(r.w), w: r.h.min(r.w), ..r }, r) };
            let (lo, hi) = (-60.0f32, 12.0f32);
            let px = |d: f32| sq.at(((d - lo) / 60.0).clamp(0.0, 1.0));
            let py = |d: f32| sq.bottom() - sq.h * ((d - lo) / (hi - lo)).clamp(0.0, 1.0);
            c.line(px(lo), py(lo), px(0.0), py(0.0), 1.0, col::GUIDE);
            let ink = if v.lit(&["comp", "g_ratio"]) { col::TEXT } else { v.ink(amt > 0.0) };
            let n = if v.big { 60 } else { 20 };
            curve(c, sq, &|u| py(lo + 60.0 * u + gain(lo + 60.0 * u)), n, lw, ink);
            if v.big && amt > 0.0 { c.rect(px(thr) - 0.5, sq.y, 1.0, sq.h, col::GUIDE); }
            if shown {
                let d = 20.0 * a.max(1e-6).log10();
                if d > lo { dot(c, v, px(d), py(d + gain(d))); if v.big { readout(c, v, r, &format!("in {d:.0} dB  gain {:+.1} dB", gain(d))); } }
            }
            if v.big {
                // a burst of 0.3 s at 0 dB from silence: the gain over 0.6 s (the follower as the engine's)
                let t_all = 0.6f32;
                let tx = |t: f32| side.at(t / t_all);
                let burst = (tx(0.05), tx(0.35));
                c.rect(burst.0, side.y, burst.1 - burst.0, side.h, dark(col::GUIDE, 1.0));
                let gy = |g: f32| side.y + side.h * (-g / 18.0).clamp(0.0, 1.0);
                c.rect(side.x, gy(0.0), side.w, 1.0, col::GUIDE);
                let mut env = 1e-6f32;
                let steps = 120;
                let mut prev = (side.x, gy(0.0));
                for i in 1..=steps {
                    let t = t_all * i as f32 / steps as f32;
                    let dt = t_all / steps as f32;
                    let x = if (0.05..0.35).contains(&t) { 1.0 } else { 0.0 };
                    let k = 1.0 - (-dt / if x > env { att.max(1e-4) } else { rel.max(1e-3) }).exp();
                    env += (x - env) * k;
                    let g = if amt > 0.0 { -(20.0 * env.max(1e-6).log10() - thr).max(0.0) * slope } else { 0.0 };
                    let q = (tx(t), gy(g));
                    c.line(prev.0, prev.1, q.0, q.1, lw, if v.lit(&["g_attack", "g_release"]) { col::TEXT } else { v.ink(amt > 0.0) });
                    prev = q;
                }
                c.text("gain reduction", side.x, side.bottom() + 14.0, Face::R12, col::DIM, Align::Left);
            }
        }
        LIVE_MASTER => {
            // the ceiling's curve (in → out, the peak's level now a dot on it) and, beside it, WIDTH as the two sides'
            // spread: a line (mono) to a wide fan
            let ce = 10f32.powf(v.get("ceiling") / 20.0);
            let width = v.get("m_width") / 100.0;
            let (sq, fan) = r.split_x(0.5, if v.big { 24.0 } else { 6.0 });
            let sq = Rect { w: sq.w.min(sq.h * if v.big { 1.6 } else { 2.2 }), ..sq };
            let limit = |x: f32| if x.abs() < 0.5 { x } else { x.signum() * (0.5 + 0.5 * sat((x.abs() - 0.5) * 2.0)) };
            let top = 1.6f32;
            let px = |x: f32| sq.at((x / top).clamp(0.0, 1.0));
            let py = |y: f32| sq.bottom() - sq.h * (y / top * 1.25).clamp(0.0, 1.0);
            c.line(px(0.0), py(0.0), px(top * 0.8), py(top * 0.8), 1.0, col::GUIDE);
            c.rect(sq.x, py(ce), sq.w, 1.0, if v.lit(&["ceiling"]) { col::TEXT } else { col::GUIDE });
            let ink = if v.lit(&["ceiling", "volume"]) { col::TEXT } else { v.gc };
            curve(c, sq, &|u| py(limit(u * top / ce) * ce), if v.big { 60 } else { 20 }, lw, ink);
            if shown && a > 1e-4 { dot(c, v, px(a), py(limit(a / ce) * ce)); }
            // WIDTH: the sides' spread (0 a line, 100 % a quarter turn, 200 % wider still)
            let (cx, cy) = (fan.x + fan.w / 2.0, fan.bottom());
            let len = fan.h.min(fan.w * 0.5);
            let ang = (std::f32::consts::FRAC_PI_4 * width.min(2.0)).min(1.4);
            let wk = if v.lit(&["m_width"]) { col::TEXT } else { v.ink(width != 1.0) };
            for s in [-1.0f32, 1.0] { c.line(cx, cy, cx + s * len * ang.sin(), cy - len * ang.cos(), lw, wk); }
            c.line(cx, cy, cx, cy - len, 1.0, col::GUIDE);
            if v.big {
                let db = |x: f32| if x > 1e-5 { format!("{:.1}", 20.0 * x.log10()) } else { "–".into() };
                readout(c, v, r, &format!("peak in {} dB → out {} dB  ·  width {:.0} %", db(a), db(b), width * 100.0));
            }
        }
        LIVE_CHORUS => {
            let depth = (v.get("ch_depth") / 100.0).max(0.08);
            let on = v.get("ch_on") >= 0.5 && v.get("ch_mix") > 0.0;
            c.rect(r.x, r.mid(), r.w, 1.0, col::GUIDE);
            // the two sides a quarter turn apart
            curve(c, r, &|u| r.sy(depth * ((u + 0.25) * std::f32::consts::TAU).sin()), if v.big { 48 } else { 16 }, lw * 0.7, col::FAINT);
            curve(c, r, &|u| r.sy(depth * (u * std::f32::consts::TAU).sin()), if v.big { 48 } else { 16 }, lw, if v.lit(&["ch_rate", "ch_depth"]) { col::TEXT } else { v.ink(on) });
            if shown { dot(c, v, r.at(a.clamp(0.0, 1.0)), r.sy(depth * (a * std::f32::consts::TAU).sin())); }
            if v.big { readout(c, v, r, &format!("{:.2} Hz", v.get("ch_rate"))); }
        }
        LIVE_DELAY | LIVE_BBD | LIVE_KIT => echoes(c, v, kind, r),
        LIVE_FORMANT => {
            let (vw, sh, rs) = if shown { (a, b, cc) } else { (v.get("fo_vowel"), v.get("fo_shift"), v.get("fo_reso") / 100.0) };
            let bands = (v.app.shell.shapes.formant)(vw, sh, rs);
            let db = |hz: f32| {
                let s: f32 = bands.iter().map(|(fc, g, k)| { let w = hz / fc.max(1.0); g * (k * w) / ((1.0 - w * w).powi(2) + (k * w).powi(2)).sqrt() }).sum();
                20.0 * (1.5 * s).max(1e-3).log10()
            };
            response(c, v, r, &db, v.ink(v.get("fo_mix") > 0.0), None, v.lit(&["fo_vowel", "fo_shift", "fo_reso"]));
            if v.big {
                const VOWELS: [&str; 5] = ["a", "o", "u", "e", "i"];
                let i = (vw.round() as usize).min(4);
                readout(c, v, r, &format!("vowel {}  {:+.0} st", VOWELS[i], sh));
            }
        }
        LIVE_DRIFT => {
            // the pitch's and the filter's wander: a slow line each, as far as their amounts, as quick as SPEED; the dots
            // where the newest note's are now
            let (p, f, speed) = (v.get("dr_pitch") / 100.0, v.get("dr_filter") / 100.0, v.get("dr_speed") / 100.0);
            let turns = 1.0 + 5.0 * speed;
            let wander = |u: f32, s: f32| 0.55 * (std::f32::consts::TAU * (u * turns + s)).sin() + 0.3 * (std::f32::consts::TAU * (u * turns * 2.3 + 0.37 + s)).sin()
                + 0.15 * (std::f32::consts::TAU * (u * turns * 4.1 + 0.71 + s)).sin();
            let (top, bot) = r.split(0.5, if v.big { 12.0 } else { 2.0 });
            let w = Rect { w: r.w - 6.0, ..top };
            let wb = Rect { w: r.w - 6.0, ..bot };
            for (rr, amt, seed, keys, now) in [(w, p, 0.0, "dr_pitch", a), (wb, f, 0.5, "dr_filter", b)] {
                c.rect(rr.x, rr.mid(), rr.w, 1.0, col::GUIDE);
                let ink = if v.lit(&[keys, "dr_speed"]) { col::TEXT } else { v.ink(amt > 0.0) };
                curve(c, rr, &|u| rr.sy(amt.max(0.05) * wander(u, seed)), if v.big { 64 } else { pts(rr, 4.0) }, lw, ink);
                if shown && amt > 0.0 { dot(c, v, r.x + r.w - 2.0, rr.sy(amt * now)); }
            }
        }
        LIVE_CROSS => {
            // one sound (or chord) out, the next in, equal power; the crossing as wide as it is long (the one being set, else the
            // longest), the dot how far the one under way has come
            let on = match v.get("xf_mode") as u8 { 1 => v.app.player.hold, 2 => true, _ => false };
            let t = |k: &str| v.get(k) / 1000.0;
            let key = v.edit.filter(|k| matches!(*k, "xf_sound" | "xf_set" | "xf_notes"));
            let secs = key.map_or_else(|| t("xf_sound").max(t("xf_notes")), t);
            let ink = if v.lit(&["xf_mode", "xf_sound", "xf_set", "xf_notes"]) { col::TEXT } else { v.ink(on) };
            let w = (secs / 10.0).sqrt().clamp(0.0, 1.0) * 0.9 + 0.02;
            let u0 = (1.0 - w) / 2.0;
            let q = std::f32::consts::FRAC_PI_2;
            let into = |u: f32| (((u - u0) / w).clamp(0.0, 1.0) * q).sin();
            let out = |u: f32| (((u - u0) / w).clamp(0.0, 1.0) * q).cos();
            c.rect(r.x, r.bottom(), r.w, 1.0, col::GUIDE);
            let n = if v.big { 64 } else { pts(r, 3.0) };
            curve(c, r, &|u| r.ly(0.95 * out(u)), n, lw, dark(ink, 0.5));
            curve(c, r, &|u| r.ly(0.95 * into(u)), n, lw, ink);
            if shown { let u = u0 + w * a.clamp(0.0, 1.0); dot(c, v, r.at(u), r.ly(0.95 * into(u))); }
            if v.big {
                let what = match key { Some("xf_set") => "a setting turned", Some("xf_notes") => "a chord", _ => "a sound" };
                readout(c, v, r, &if secs > 0.0 { format!("{what} over {secs:.2} s") } else { format!("{what}: no crossfade") });
            }
        }
        LIVE_STEPS => {
            let t = v.get("table") as u8;
            let n = if v.big { 32 } else { 16 };
            let at = |i: usize| (v.app.shell.shapes.step)(t, i);
            let on = t != 0;
            let ink = if v.lit(&["table"]) { col::TEXT } else { v.ink(on) };
            let cw = r.w / n as f32;
            let now = shown.then(|| (a as usize).min(n - 1));
            let (vr, nr) = if v.big { r.split(0.55, 10.0) } else { (r, r) };
            // the level, a bar a step; the note, a tick; the pulse's width (big), a faint line
            c.rect(r.x, vr.bottom(), r.w, 1.0, col::GUIDE);
            for i in 0..n {
                let s = at(i);
                let x = r.x + i as f32 * cw;
                let here = now == Some(i);
                if let Some(vol) = s.vol {
                    let h = (vr.h * vol).max(1.0);
                    c.rect(x + 0.5, vr.bottom() - h, (cw - 1.0).max(1.0), h, if here { col::TEXT } else { dark(ink, if on { 0.7 } else { 1.0 }) });
                } else if here { c.rect(x + 0.5, vr.bottom() - 2.0, (cw - 1.0).max(1.0), 2.0, col::TEXT); }
                if let Some(st) = s.note {
                    let y = nr.mid() - (st / 24.0).clamp(-1.0, 1.0) * nr.h / 2.0;
                    c.rect(x + 0.5, y - 0.75, (cw - 1.0).max(1.0), 1.5, if here { col::TEXT } else { ink });
                }
                if v.big { if let Some(d) = s.duty { c.rect(x + 0.5, nr.bottom() - nr.h * d, (cw - 1.0).max(1.0), 1.0, col::DIM); } }
            }
            if v.big { c.rect(r.x, nr.mid(), r.w, 1.0, col::GUIDE); }
        }
        LIVE_VOICE => {
            // the voices: one cell each (MONO: one), filled while held, dim while ringing out
            let mono = v.get("mono_on") >= 0.5;
            let n = if mono { 1 } else { 8 };
            let cw = (r.w / n as f32).min(if v.big { 40.0 } else { 7.5 });
            let (count, held) = if shown { (a as usize, b as usize) } else { (0, 0) };
            let uni = v.get("unison").max(1.0) as usize;
            for i in 0..n {
                let x = r.x + r.w - (n - i) as f32 * cw;
                let h = (cw - 2.0).min(r.h - 4.0);
                let y = r.mid() - h / 2.0;
                let fill = if i < held { v.gc } else if i < count { dark(v.gc, 0.45) } else { col::GUIDE };
                c.rect(x + 1.0, y, cw - 2.0, h, fill);
                // UNISON: the copies each voice plays, ticks along its bottom
                if v.big && uni > 1 { for j in 0..uni { c.rect(x + 3.0 + j as f32 * (cw - 6.0) / uni as f32, y + h + 3.0, ((cw - 6.0) / uni as f32 - 1.0).max(1.0), 2.0, if v.lit(&["unison"]) { col::TEXT } else { col::DIM }); } }
            }
            if v.big { readout(c, v, r, &format!("{count} sounding  {held} held")); }
        }
        LIVE_WIND => {
            // from no breath (left) to all of it: the level it gives (filled, -48 dB at the foot) and how far the filter opens
            // (the line, its octaves of six); the bar on the right is the plate's push on the pitch
            let (lv, dr, cut, vib) = (v.get("wi_level"), v.get("wi_drive"), v.get("wi_cut"), v.get("wi_vib"));
            let on = lv > 0.0 || dr > 0.0 || cut > 0.0 || vib > 0.0;
            let q = Rect { w: r.w - if v.big { 26.0 } else { 9.0 }, ..r };
            let range = lv + dr;
            let floor = |db: f32| if db <= 0.0 { f32::INFINITY } else { let k = 10f32.powf(-db / 60.0); k / (1.0 - k) };
            let db_at = |u: f32| [lv, dr].iter().map(|d| { let f = floor(*d); if f.is_finite() { 60.0 * ((f + u) / (f + 1.0)).log10() } else { 0.0 } }).sum::<f32>();
            let level = |u: f32| q.ly(0.95 * (1.0 + (db_at(u) + if lv > 0.0 { let x = (u * 10.0).clamp(0.01, 1.0); 20.0 * (x * (2.0 - x)).log10() } else { 0.0 }) / 48.0));
            let open = |u: f32| q.ly(0.95 * (1.0 - cut * (1.0 - u * (0.65 + 0.35 * u)) / 6.0));
            c.rect(q.x, q.bottom(), q.w, 1.0, col::GUIDE);
            let n = if v.big { 48 } else { 16 };
            let ink = v.ink(on);
            if range > 0.0 {
                let step = if v.big { 2.0 } else { 1.5 };
                let mut x = 0.0;
                while x < q.w { let y = level(x / q.w); c.rect(q.x + x, y, step, q.bottom() - y, dark(ink, 0.3)); x += step; }
            }
            curve(c, q, &level, n, lw, if v.lit(&["wi_level", "wi_drive"]) { col::TEXT } else { dark(ink, 0.7) });
            if cut > 0.0 || v.big { curve(c, q, &open, 2, lw, if v.lit(&["wi_cut"]) { col::TEXT } else { ink }); }
            let (bx, bw) = (r.x + r.w - if v.big { 10.0 } else { 4.0 }, if v.big { 10.0 } else { 4.0 });
            c.rect(bx, r.y, bw, r.h, col::GUIDE);
            let top = r.h * (vib / 100.0).sqrt();
            c.rect(bx, r.bottom() - top, bw, top, if v.lit(&["wi_vib"]) { col::TEXT } else { dark(ink, 0.5) });
            if shown {
                dot(c, v, q.at(a.clamp(0.0, 1.0)), if cut > 0.0 { open(a) } else { level(a) });
                if vib > 0.0 && b > 0.0 { dot(c, v, bx + bw / 2.0, r.bottom() - top * b.clamp(0.0, 1.0)); }
            }
            if v.big { readout(c, v, r, &format!("no breath {:.0} dB  filter +{cut:.1} oct  plate +{vib:.0} ct", -range)); }
        }
        LIVE_MOD | LIVE_MOD2 => {
            // each source: how it moves its DEST (a line, the depth its slope), the dot where the newest note's is
            let srcs: &[(&str, &str, bool, f32)] = if kind == LIVE_MOD { &[("vel_dest", "vel_depth", false, a), ("at_dest", "at_depth", false, b), ("wi_dest", "wi_depth", false, cc)] }
                else { &[("key_dest", "key_depth", true, a), ("rnd_dest", "rnd_depth", true, b), ("mw_dest", "mw_depth", false, cc)] };
            let k = srcs.len() as f32;
            let gap = if v.big { 16.0 } else { 4.0 };
            let cw = (r.w - gap * (k - 1.0)) / k;
            for (i, (dk, pk, bipolar, now)) in srcs.iter().enumerate() {
                let rr = Rect { x: r.x + i as f32 * (cw + gap), w: cw, ..r };
                let (dest, depth) = (v.get(dk), v.get(pk) / 100.0);
                let on = dest >= 0.5 && depth != 0.0;
                let ink = if v.lit(&[dk, pk]) { col::TEXT } else { v.ink(on) };
                c.rect(rr.x, rr.mid(), rr.w, 1.0, col::GUIDE);
                let x0 = if *bipolar { -1.0 } else { 0.0 };
                let ux = |s: f32| rr.at((s - x0) / (1.0 - x0));
                c.line(ux(x0), rr.sy(x0 * depth), ux(1.0), rr.sy(depth), lw, ink);
                if shown && on { dot(c, v, ux(now.clamp(x0, 1.0)), rr.sy(now.clamp(x0, 1.0) * depth)); }
                if v.big {
                    let label = ["VEL", "AT", "BREATH"].get(i).filter(|_| kind == LIVE_MOD).or_else(|| ["KEY", "RND", "WHEEL"].get(i).filter(|_| kind == LIVE_MOD2)).copied().unwrap_or("");
                    let to = v.params.iter().find(|p| p.key == *dk).and_then(|p| match p.fmt { Fmt::Pick(n) => n.get(dest as usize).copied(), _ => None }).unwrap_or("");
                    c.text(&format!("{label} → {to}"), rr.x + rr.w / 2.0, rr.bottom() + 14.0, Face::R12, if on { col::DIM } else { col::FAINT }, Align::Center);
                }
            }
        }
        k if (LIVE_DRUM..LIVE_DRUM + 12).contains(&k) => drum(c, v, k - LIVE_DRUM, r),
        _ => {}
    }
}

/// The delay's echoes (DELAY, BBD, the kit's): over four beats, each echo a line as loud as it is (MIX, then FEEDBACK
/// each time; ping-pong left up / right down in turn, stereo both, mono both at once), BBD's darker each time, its
/// right side later by SPREAD; while it plays, a ball bounces from echo to echo in time, each one flashing as it lands.
fn echoes(c: &mut Canvas, v: &Viz, kind: usize, r: Rect) {
    let lw = v.line_w();
    // a free time (out of time): its seconds in beats of the song's tempo
    let free = v.params.iter().find(|p| p.key == "d_time").is_some_and(|p| matches!(p.fmt, Fmt::Pick(n) if n.get(v.get("d_time") as usize) == Some(&"free")));
    let beats = if free { v.get("d_ms") / 1000.0 * v.app.song.bpm as f32 / 60.0 } else { (v.app.shell.shapes.delay_beats)(v.get("d_time") as usize) }.max(1e-3);
    let mode = v.get("d_mode") as u8;
    let kit = kind == LIVE_KIT;
    let mix = if kit { 1.0 } else { v.get("d_on").max(if v.params.iter().any(|p| p.key == "d_on") { 0.0 } else { 1.0 }) * v.get("d_mix") / 100.0 };
    let on = if kit { DRUM_KINDS.iter().any(|k| v.get(&format!("{k}_delay")) > 0.0) } else { mix > 0.0 };
    let (tone, spread, wow, drive) = (v.get("bbd_tone") / 100.0, v.get("bbd_spread") / 100.0, v.get("bbd_wow") / 100.0, v.get("bbd_drive") / 100.0);
    let bbd = !kit && v.params.iter().any(|p| p.key == "bbd_tone") && (tone < 1.0 || spread > 0.0 || wow > 0.0 || drive > 0.0);
    let patch = if kit { None } else { crate::delays::patch(mode as usize) };
    let bbd = if patch.is_some() { tone < 1.0 || wow > 0.0 } else { bbd };
    let fb = (v.get("d_fb") / 100.0).min(if bbd { 0.95 + 0.1 * drive } else { 1.05 });
    let (dl, dr) = (beats, beats * if bbd { 1.0 + 0.5 * spread } else { 1.0 });
    const SPAN: f32 = 4.0;
    // the echoes: (time in beats, level, side: 1 left, -1 right, 0 both)
    let mut taps = [(0.0f32, 1.0f32, 0i8); 48];
    let mut n = 1;
    // the first echo as loud as MIX (by its root: as heard); off, the shape still shows (grey)
    let first = if kit || !on { 0.8 } else { mix.sqrt().max(0.2) };
    match mode {
        0 => { let (mut t, mut l, mut left) = (0.0, first, true); while n < taps.len() && l > 0.03 {
            t += if left { dl } else { dr }; if t > SPAN { break; } taps[n] = (t, l, if left { 1 } else { -1 }); n += 1; l *= fb; left = !left; } }
        1 => { for (d, side) in [(dl, 1i8), (dr, -1)] { let (mut t, mut l) = (0.0, first); while n < taps.len() && l > 0.03 {
            t += d; if t > SPAN { break; } taps[n] = (t, l, side); n += 1; l *= fb; } } }
        // a published patch: each of its delays where it is, its repeats after it
        _ if patch.is_some() => if let Some(p) = patch {
            let per = v.app.song.bpm as f32 / 60000.0;
            let k = first * p.effect / p.effect.max(p.direct);
            for b in p.bands {
                let (mut t, mut l) = (b.ms * b.tap / 100.0 * per, k * b.level.abs() / 10.0);
                while n < taps.len() && l > 0.03 && t <= SPAN {
                    taps[n] = (t, l, if b.pan > 1.0 { 1 } else if b.pan < -1.0 { -1 } else { 0 });
                    n += 1; t += b.ms * per; l *= (b.back / 10.0).min(0.95);
                }
            }
        }
        // eight lines side by side: the short ones close to the note, then each long one's own repeats
        3 | 4 => {
            let per = v.app.song.bpm as f32 / 60.0;
            for (ms, side, l) in [(30.0, 1i8, 1.0), (40.0, -1, 1.0), (96.0, 1, 0.4), (110.0, -1, 0.4)] { taps[n] = (ms / 1000.0 * per, first * l, side); n += 1; }
            for (share, back, side) in [(0.65, 1.0, 1i8), (0.87, 0.89, -1), (0.77, 0.78, 1), (1.0, 0.67, -1)] { let (mut t, mut l) = (0.0, first * 0.5); while n < taps.len() && l > 0.03 {
                t += beats * share; if t > SPAN { break; } taps[n] = (t, l, side); n += 1; l *= (fb * back).min(0.95); } }
        }
        _ => { let (mut t, mut l) = (0.0, first); while n < taps.len() && l > 0.03 { t += dl; if t > SPAN { break; } taps[n] = (t, l, 0); n += 1; l *= fb; } }
    }
    let taps = &mut taps[..n];
    taps.sort_by(|a, b| a.0.total_cmp(&b.0));
    let x = |t: f32| r.at(t / SPAN);
    // big: left up, right down from the middle; small: all up from the bottom (the right side darker), for the height
    let (base, half) = if v.big { (r.mid(), r.h / 2.0) } else { (r.bottom(), r.h) };
    let side_of = |s: i8| if v.big { s } else { 1 };
    c.rect(r.x, base, r.w, 1.0, col::GUIDE);
    if v.big { for b in 1..4 { c.rect(x(b as f32), r.y, 1.0, r.h, col::GUIDE); } }
    // the ball's time (beats since the note) while it plays
    let [age, secs, _] = v.live.of(kind);
    let ball = (v.live.shown(kind) && secs > 0.0).then(|| age / (secs / beats)).filter(|t| *t <= SPAN);
    let ink = v.ink(on);
    let lit = v.lit(&["d_time", "d_fb", "d_mix", "d_mode", "bbd_tone", "bbd_spread", "bbd_wow", "bbd_drive", "d_duck"]);
    // STEP BACK: the part of each late echo that is left out while notes follow each other, darker
    let duck = if kit { 0.0 } else { v.get("d_duck") / 100.0 };
    let near = 0.15 * v.app.song.bpm as f32 / 60.0;
    for (i, (t, l, side)) in taps.iter().enumerate() {
        // (a patch's come close together from several delays: how late it is says how often it went round, about)
        let i = if patch.is_some() && i > 0 { 1 + (*t / v.app.song.bpm as f32 * 60.0 / 0.4) as usize } else { i };
        // wow: the BBD's echoes a little off their time, more each time
        let xx = x(*t) + if bbd && i > 0 { wow * (i as f32 * 1.7).sin() * 2.5 * i as f32 * 0.3 } else { 0.0 };
        let flash = ball.is_some_and(|b| b >= *t && b - t < 0.15);
        let k = if bbd { (0.4 + 0.6 * tone).powi(i as i32) } else { 1.0 };
        let k = if !v.big && *side < 0 { k * 0.6 } else { k };
        // being changed: brighter, each echo still as dark as the BBD makes it
        let colour = if flash { col::TEXT } else if i == 0 { col::DIM } else { dark(if lit { col::TEXT } else { ink }, k.max(0.25)) };
        let h = half * l.min(1.0);
        let w = if flash { lw + 1.0 } else { lw };
        let sd = side_of(*side);
        let gone = if duck > 0.0 && *t > near && !flash { h * duck } else { 0.0 };
        let left = h - gone;
        if sd >= 0 { c.rect(xx - w / 2.0, base - left, w, left, colour); if gone > 0.0 { c.rect(xx - w / 2.0, base - h, w, gone, dark(colour, 0.45)); } }
        if sd <= 0 { c.rect(xx - w / 2.0, base, w, left, colour); if gone > 0.0 { c.rect(xx - w / 2.0, base + left, w, gone, dark(colour, 0.45)); } }
    }
    // the ball: from the top of one echo to the next, an arc as high as the next is loud
    if let Some(b) = ball {
        let top = |(_, l, side): (f32, f32, i8)| base - half * l.min(1.0) * if side_of(side) < 0 { -1.0 } else { 1.0 };
        let i = taps.iter().rposition(|t| t.0 <= b).unwrap_or(0);
        if let Some(nx) = taps.get(i + 1) {
            let a = taps[i];
            let u = ((b - a.0) / (nx.0 - a.0).max(1e-4)).clamp(0.0, 1.0);
            let y = top(a) + (top(*nx) - top(a)) * u - (if v.big { half * 0.6 } else { 3.0 }) * nx.1.min(1.0) * 4.0 * u * (1.0 - u);
            dot(c, v, x(b), y.clamp(r.y, r.bottom()));
        } else if b - taps[i].0 < 0.3 { dot(c, v, x(taps[i].0), top(taps[i])); }
    }
    if v.big {
        let name = v.params.iter().find(|p| p.key == "d_time").and_then(|p| match p.fmt { Fmt::Pick(n) => n.get(v.get("d_time") as usize).copied(), _ => None }).unwrap_or("");
        let name = if free { format!("{:.0} ms", v.get("d_ms")) } else { name.to_string() };
        readout(c, v, r, &format!("{name}  fb {:.0} %", fb * 100.0));
    }
}

/// A drum: its level over two seconds (√ time: a click and a long ring both show), as loud as LEVEL, as long as DECAY,
/// with the pitch's fall (PUNCH on the kick) a faint line over it; the dot rides the newest hit.
fn drum(c: &mut Canvas, v: &Viz, k: usize, r: Rect) {
    let name = DRUM_KINDS[k];
    let (hz, tau, fall) = (v.app.shell.shapes.drum)(k);
    let g = |s: &str| v.get(&format!("{name}_{s}"));
    let dec = tau * g("decay").max(1.0) / 100.0;
    let level = 10f32.powf(g("level") / 20.0).min(1.4) / 1.4;
    let punch = if k == 0 { g("punch") / 100.0 } else { 1.0 };
    const T: f32 = 2.0;
    let tx = |u: f32| u * u * T;
    let lvl = |t: f32| level * (-t / dec.max(1e-3)).exp();
    let n = if v.big { 64 } else { 24 };
    let lit = v.lit(&[&format!("{name}_decay"), &format!("{name}_level")]);
    c.rect(r.x, r.bottom(), r.w, 1.0, col::GUIDE);
    let step = r.w / n as f32;
    let shade = dark(v.gc, 0.3);
    for i in 0..n { let yy = r.ly(lvl(tx((i as f32 + 0.5) / n as f32))); c.rect(r.x + i as f32 * step, yy, step + 0.5, r.bottom() - yy, shade); }
    curve(c, r, &|u| r.ly(lvl(tx(u))), n, v.line_w(), if lit { col::TEXT } else { v.gc });
    if hz > 0.0 && fall > 0.0 {
        // the pitch falls onto its note (`sweep`: × (1 + depth e^(-t / tau)))
        let depth = (2f32.powf(fall) - 1.0) * punch;
        let f = |u: f32| { let t = tx(u); r.ly(((1.0 + depth * (-t / 0.03).exp()).log2() / 3.0).clamp(0.0, 1.0)) };
        curve(c, r, &f, n, 1.0, if v.lit(&["kick_punch", &format!("{name}_tune")]) { col::TEXT } else { col::DIM });
    }
    if v.live.shown(LIVE_DRUM + k) {
        let [t, vel, _] = v.live.of(LIVE_DRUM + k);
        if t < T { dot(c, v, r.at((t / T).sqrt()), r.ly(lvl(t) * vel.min(1.0))); }
    }
    if v.big {
        let tune = g("tune");
        let pitch = if hz > 0.0 { format!("{}  ", hz_text(hz * 2f32.powf(tune / 12.0))) } else { String::new() };
        readout(c, v, r, &format!("{pitch}{:.0} ms", dec * 1000.0));
    }
}

/// An envelope: ATTACK DECAY SUSTAIN RELEASE (`t` = a, d in s, s 0..1, r in s), each stage as wide as the root of its
/// time (a 2 ms attack still shows), the sustain a fixed share; the dot at (level, stage) when playing; `lit` stages
/// bright (the one being changed); TREMOLO as ripples on the sustain.
#[allow(clippy::too_many_arguments)]
fn adsr(c: &mut Canvas, v: &Viz, r: Rect, [at, de, s, re]: [f32; 4], ink: Color, now: Option<(f32, f32, f32)>, lit: [bool; 4], trem: f32) {
    let lw = v.line_w();
    let (wa, wd, ws, wr) = (at.sqrt(), de.sqrt(), 0.35, re.sqrt());
    let sc = r.w / (wa + wd + ws + wr).max(1e-3);
    let (xa, xd, xs) = (r.x + wa * sc, r.x + (wa + wd) * sc, r.x + (wa + wd + ws) * sc);
    let col = |i: usize| if lit[i] { col::TEXT } else { ink };
    c.rect(r.x, r.ly(0.0), r.w, 1.0, col::GUIDE);
    c.line(r.x, r.ly(0.0), xa, r.ly(1.0), if lit[0] { lw + 0.8 } else { lw }, col(0));
    let n = if v.big { 16 } else { 6 };
    let fall = |c: &mut Canvas, from: f32, to: f32, xl: f32, w: f32, colour: Color, lw: f32| {
        let mut p = (xl, r.ly(from));
        for i in 1..=n { let u = i as f32 / n as f32; let q = (xl + w * u, r.ly(to + (from - to) * (-3.0 * u).exp())); c.line(p.0, p.1, q.0, q.1, lw, colour); p = q; }
    };
    fall(c, 1.0, s, xa, wd * sc, col(1), if lit[1] { lw + 0.8 } else { lw });
    if trem > 0.0 {
        let amp = trem * s * 0.5;
        let m = if v.big { 32 } else { 12 };
        let mut p = (xd, r.ly(s));
        for i in 1..=m { let u = i as f32 / m as f32; let q = (xd + (xs - xd) * u, r.ly(s * (1.0 - amp * (0.5 - 0.5 * (u * 4.0 * std::f32::consts::TAU).cos())))); c.line(p.0, p.1, q.0, q.1, lw, col(2)); p = q; }
    } else { c.line(xd, r.ly(s), xs, r.ly(s), if lit[2] { lw + 0.8 } else { lw }, col(2)); }
    fall(c, s, 0.0, xs, wr * sc, col(3), if lit[3] { lw + 0.8 } else { lw });
    if v.big {
        // each stage's time under it
        let ms = |t: f32| if t < 1.0 { format!("{:.0} ms", t * 1000.0) } else { format!("{t:.2} s") };
        let y = r.bottom() + 14.0;
        for (i, (x0, x1, t)) in [(r.x, xa, ms(at)), (xa, xd, ms(de)), (xd, xs, format!("{:.0} %", s * 100.0)), (xs, r.x + r.w, ms(re))].into_iter().enumerate() {
            if x1 - x0 >= c.measure(&t, Face::R12) + 4.0 { c.text(&t, (x0 + x1) / 2.0, y, Face::R12, if lit[i] { col::TEXT } else { col::DIM }, Align::Center); }
        }
    }
    if let Some((level, stage, from)) = now {
        let (level, stage) = (level.clamp(0.0, 1.0), stage.round() as u8);
        if stage == 0 { return; }
        // let go before its sustain: the release it is really on falls from where it was, drawn faintly from there
        let from = if stage == 3 && from > 0.0 { from.clamp(0.0, 1.0) } else { s };
        if stage == 3 && (from - s).abs() > 0.02 {
            let ghost = if v.big { col::DIM } else { col::BOX_DIM };
            c.line(xs, r.ly(s), xs, r.ly(from), 1.0, ghost);
            fall(c, from, 0.0, xs, wr * sc, ghost, 1.0);
        }
        // how far into its stage, by the level (the curve's own: exponential towards the target)
        let into = |q: f32| (-(q.clamp(0.0498, 1.0)).ln() / 3.0).clamp(0.0, 1.0);
        let x = match stage {
            1 => r.x + (xa - r.x) * level,
            2 => xa + (xd - xa) * if 1.0 - s < 1e-3 { 1.0 } else { into((level - s).max(0.0) / (1.0 - s)) },
            _ => xs + (r.x + r.w - xs) * into(level / from.max(level).max(1e-3)),
        };
        dot(c, v, x, r.ly(level));
    }
}

/// The engine's soft clipper (`dsp::sat`): the amp's and OVERDRIVE's curve.
fn sat(x: f32) -> f32 { let x = x.clamp(-3.0, 3.0); x * (27.0 + x * x) / (27.0 + 9.0 * x * x) }

/// x of frequency `hz` on a 20 Hz .. 20 kHz scale across `r`.
fn freq_x(r: Rect, hz: f32) -> f32 { r.at(((hz.max(20.0) / 20.0).log10() / 3.0).clamp(0.0, 1.0)) }
fn hz_text(hz: f32) -> String { if hz >= 1000.0 { format!("{:.1} kHz", hz / 1000.0) } else { format!("{hz:.0} Hz") } }

/// A gain curve over 20 Hz .. 20 kHz (`db` of a frequency, -36 .. +24 dB shown, 0 dB a guide), filled under faintly;
/// `reach` a mark where the filter's envelope opens it to; big: the octaves 100 Hz, 1 kHz, 10 kHz marked.
fn response(c: &mut Canvas, v: &Viz, r: Rect, db: &dyn Fn(f32) -> f32, ink: Color, reach: Option<f32>, lit: bool) {
    let fill = ink != col::BOX_DIM;
    const LO: f32 = -36.0;
    const HI: f32 = 24.0;
    let y = |d: f32| r.y + r.h * (1.0 - ((d - LO) / (HI - LO)).clamp(0.0, 1.0));
    if v.big {
        for (hz, t) in [(100.0, "100"), (1000.0, "1k"), (10000.0, "10k")] {
            let x = freq_x(r, hz);
            c.rect(x, r.y, 1.0, r.h, col::GUIDE);
            c.text(t, x, r.bottom() + 14.0, Face::R12, col::DIM, Align::Center);
        }
    }
    c.rect(r.x, y(0.0), r.w, 1.0, col::GUIDE);
    let n = if v.big { 120 } else { pts(r, 3.5) };
    let f = |u: f32| y(db(20.0 * 1000f32.powf(u)));
    // filled under (when it does something): a column a step, in the ink darkened (solid: no seams where they meet)
    if fill {
        let step = r.w / n as f32;
        let shade = dark(ink, if v.big { 0.2 } else { 0.28 });
        for i in 0..n {
            let yy = f((i as f32 + 0.5) / n as f32);
            c.rect(r.x + i as f32 * step, yy, step + 0.5, r.bottom() - yy, shade);
        }
    }
    curve(c, r, &f, n, v.line_w(), if lit { col::TEXT } else { ink });
    if let Some(hz) = reach {
        let x = freq_x(r, hz);
        c.rect(x - 0.5, r.y, 1.0, if v.big { 6.0 } else { 3.0 }, col::DIM);
    }
}

/// A gain curve's line alone (`response`'s scale).
fn response_line(c: &mut Canvas, r: Rect, db: &dyn Fn(f32) -> f32, n: usize, colour: Color) {
    let y = |d: f32| r.y + r.h * (1.0 - ((d + 36.0) / 60.0).clamp(0.0, 1.0));
    curve(c, r, &|u| y(db(20.0 * 1000f32.powf(u))), n, 1.0, colour);
}

/// BODY at `hz`, as the engine has it: two sharp shelves, half of `depth` (dB) each, over `top`.
fn knee_db(hz: f32, (depth, top): (f32, f32)) -> f32 {
    if depth <= 0.0 { return 0.0; }
    let (g, w) = (10f32.powf(-depth / 160.0), hz / top);   // the square root of a shelf's own `a`
    let a = g * g;
    let num = ((1.0 - a * w * w).powi(2) + (g * w / 2.0).powi(2)).sqrt();
    let den = ((a - w * w).powi(2) + (g * w / 2.0).powi(2)).sqrt();
    40.0 * (a * num / den).log10()
}

/// `c` darkened to `k` of its brightness (on paper it turns light: the canvas flips it).
fn dark(c: Color, k: f32) -> Color {
    let ch = |s: u32| (((c >> s) & 255) as f32 * k) as u32;
    ch(16) << 16 | ch(8) << 8 | ch(0)
}

/// A line of numbers under a big drawing, right.
fn readout(c: &mut Canvas, _v: &Viz, r: Rect, t: &str) {
    c.text(t, r.x + r.w, r.y - 14.0, Face::R12, col::DIM, Align::Right);
}
