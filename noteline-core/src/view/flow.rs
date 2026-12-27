//! The SOUNDS page's flow page (2026-11-27, `crate::flow`): the sound's blocks in the engine's order, wired up. A block
//! that does something is lit (its colour, its drawing moving as the sound plays), one that's off is a grey outline the
//! wire runs straight through, and where a ROUTE could put a block but doesn't, a dotted place. The wires brighten with
//! the sound going through them (the channel's level, the master's). Each LFO / envelope sent into a block is tagged on it.

use super::*;
use crate::flow::{Item, Lane, Placed, Tap, BH, GAP, ROW_GAP, SOURCES, STEPS, X0};
use crate::sound::{LiveNow, SoundParam};

/// `c` darkened to `k` of its brightness.
fn dark(c: Color, k: f32) -> Color {
    let ch = |s: u32| (((c >> s) & 255) as f32 * k.clamp(0.0, 1.0)) as u32;
    ch(16) << 16 | ch(8) << 8 | ch(0)
}

/// A wire's colour at level `peak` (linear): dim when nothing goes through, the colour itself at 0 dB.
fn wire_ink(gc: Color, peak: f32) -> Color {
    let db = if peak > 1e-6 { 20.0 * peak.log10() } else { -120.0 };
    dark(gc, 0.3 + 0.7 * ((db + 60.0) / 60.0).clamp(0.0, 1.0))
}

/// A dotted outline: a place a block could go.
fn dotted(c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, colour: Color) {
    let mut t = 0.0;
    while t < w { c.rect(x + t, y, 3.0f32.min(w - t), 1.0, colour); c.rect(x + t, y + h - 1.0, 3.0f32.min(w - t), 1.0, colour); t += 7.0; }
    let mut t = 0.0;
    while t < h { c.rect(x, y + t, 1.0, 3.0f32.min(h - t), colour); c.rect(x + w - 1.0, y + t, 1.0, 3.0f32.min(h - t), colour); t += 7.0; }
}

/// A wire through these points, an arrowhead at its end.
fn wire(c: &mut Canvas, pts: &[(f32, f32)], ink: Color, arrow: bool) {
    for w in pts.windows(2) { c.line(w[0].0, w[0].1, w[1].0, w[1].1, 1.4, ink); }
    if let (true, [.., a, b]) = (arrow, pts) {
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let l = (dx * dx + dy * dy).sqrt().max(1e-3);
        let (ux, uy) = (dx / l, dy / l);
        for s in [-1.0f32, 1.0] { c.line(b.0, b.1, b.0 - 6.0 * ux + s * 3.5 * uy, b.1 - 6.0 * uy - s * 3.5 * ux, 1.4, ink); }
    }
}

/// A junction where sounds add (Σ, +).
fn junction(c: &mut Canvas, x: f32, y: f32, t: &str, ink: Color) {
    c.disc(x, y, 8.0, col::BG);
    c.ring(x, y, 8.0, 1.2, ink);
    c.text(t, x, y, Face::B11, ink, Align::Center);
}

/// The flow page, drawn where the settings would be (`draw_sounds` hands over after the TEST line).
pub(super) fn draw_flow(c: &mut Canvas, app: &App, ch: u8, params: &[SoundParam], live: &LiveNow) {
    debug_assert!((crate::flow::RIGHT - right(c)).abs() < 0.5, "flow::RIGHT is the pages' right edge");
    let places = app.flow_places();
    let master = ch == MASTER_CH;
    let gc = if master { col::TEXT } else { col::TRACK[ch as usize % 16] };
    let mc = col::TEXT;
    let ink_ch = wire_ink(gc, crate::sound::meter(&app.shell.meters, ch));
    let ink_m = wire_ink(mc, crate::sound::meter(&app.shell.meters, MASTER_CH));
    let at = app.snd.flow.unwrap_or(0).min(places.len().saturating_sub(1));
    let lane_of = |p: &Placed| match p.item { Item::Source(_) | Item::Drum(_) => Lane::Source, Item::Step(i) => STEPS[i].lane };
    let in_lane = |l: Lane| places.iter().filter(move |p| lane_of(p) == l && !matches!(p.item, Item::Step(i) if STEPS[i].label == "SEND"));
    let mid = BH / 2.0;

    // ----- the wires, under the blocks -----
    let srcs: Vec<&Placed> = in_lane(Lane::Source).collect();
    let voice: Vec<&Placed> = in_lane(Lane::Voice).collect();
    let chan: Vec<&Placed> = in_lane(Lane::Channel).collect();
    let mlane: Vec<&Placed> = in_lane(Lane::Master).filter(|p| !matches!(p.item, Item::Step(i) if STEPS[i].label == "REVERB")).collect();
    // where the channel's sound leaves (the voices summed, or the kit)
    let mut out: Option<(f32, f32)> = None;
    if !master {
        // the sources into a bus, the bus into each note's way
        let bus_x = srcs.iter().map(|p| p.x + p.w).fold(X0, f32::max) + 8.0;
        let vy = voice.first().map_or(srcs.first().map_or(crate::flow::TOP, |p| p.cy()), |p| p.cy());
        for p in &srcs { wire(c, &[(p.x + p.w, p.cy()), (bus_x, p.cy())], ink_ch, false); }
        if let (Some(a), Some(b)) = (srcs.first(), srcs.last()) { c.line(bus_x, a.cy(), bus_x, b.cy(), 1.4, ink_ch); }
        let mut x = bus_x;
        for p in &voice {
            wire(c, &[(x, vy), (p.x, vy)], ink_ch, true);
            x = p.x + p.w;
        }
        // the voices summed (each note's sound added up: the kit's drums too)
        let sx = x + 26.0;
        wire(c, &[(x, vy), (sx - 9.0, vy)], ink_ch, true);
        junction(c, sx, vy, "+", ink_ch);
        let poly = |k: &str| app.flow_get(Item::Source(0))(k);
        let unison = poly("unison");
        let what = if crate::sound::by_note(params) { "the kit's hits added".to_string() }
            else if poly("mono_on") >= 0.5 { "one voice (MONO)".to_string() }
            else if unison > 1.0 { format!("the notes added · {} copies each", unison as i32) } else { "the notes added".to_string() };
        // beside the sum where it fits, else under the blocks before it
        if sx + 14.0 + c.measure(&what, Face::R12) <= right(c) { c.text(&what, sx + 14.0, vy - 14.0, Face::R12, col::DIM, Align::Left); }
        else { c.text(&what, sx - 14.0, vy + BH / 2.0 + 14.0, Face::R12, col::DIM, Align::Right); }
        // down into the channel's first row, row by row
        if let Some(first) = chan.first() {
            let gap_y = first.y - crate::flow::LANE_GAP + 10.0;
            wire(c, &[(sx, vy + 8.0), (sx, gap_y), (X0 - 12.0, gap_y), (X0 - 12.0, first.y + mid), (first.x, first.y + mid)], ink_ch, true);
            for w in chan.windows(2) {
                let (a, b) = (w[0], w[1]);
                if (a.y - b.y).abs() < 1.0 { wire(c, &[(a.x + a.w, a.y + mid), (b.x, b.y + mid)], ink_ch, true); }
                else {
                    let ry = a.y + BH + ROW_GAP / 2.0;
                    wire(c, &[(a.x + a.w, a.y + mid), (a.x + a.w + GAP / 2.0, a.y + mid), (a.x + a.w + GAP / 2.0, ry), (X0 - 12.0, ry), (X0 - 12.0, b.y + mid), (b.x, b.y + mid)], ink_ch, true);
                }
            }
            let last = chan[chan.len() - 1];
            out = Some((last.x + last.w, last.y + mid));
        }
    }
    // the master: the sum of every channel, the reverb's return added, EQ … the ceiling, out
    let my = mlane.first().map_or(crate::flow::TOP, |p| p.y) + mid;
    let sum_x = X0 + 20.0;
    let rev = places.iter().find(|p| matches!(p.item, Item::Step(i) if STEPS[i].label == "REVERB")).copied();
    let send = places.iter().find(|p| matches!(p.item, Item::Step(i) if STEPS[i].label == "SEND")).copied();
    let plus_x = rev.map_or(sum_x + 60.0, |r| r.cx());
    if let Some((ox, oy)) = out {
        // the channel's sound down into the master's sum, its send branching off to the reverb
        let gap_y = my - mid - crate::flow::LANE_GAP + 10.0;
        wire(c, &[(ox, oy), (ox + GAP / 2.0, oy), (ox + GAP / 2.0, gap_y), (X0 - 12.0, gap_y), (X0 - 12.0, my), (sum_x - 9.0, my)], ink_ch, true);
        if let Some(s) = send {
            wire(c, &[(X0 - 12.0, my), (X0 - 12.0, s.y + mid), (s.x, s.y + mid)], ink_ch, true);
        }
    }
    if master {
        // the master's own page: every channel coming in, its level and what it sends to the reverb
        let list = crate::sound::instruments(&app.song);
        let rows: Vec<(u8, &str)> = list.iter().copied().filter(|(c2, _)| *c2 != MASTER_CH).collect();
        let bus = X0 - 12.0;
        for (i, (c2, n2)) in rows.iter().enumerate() {
            let y = crate::flow::TOP + i as f32 * crate::flow::SRC_H + 6.0;
            let colour = col::TRACK[*c2 as usize % 16];
            let pk = crate::sound::meter(&app.shell.meters, *c2);
            wire(c, &[(X0 - 2.0, y), (bus, y)], wire_ink(colour, pk), false);
            c.rect(X0, y - 5.0, 3.0, 10.0, colour);
            let label = if *n2 == crate::sound::AU { inst_name(app, *c2) } else { n2.to_uppercase() };
            c.text(&label, X0 + 10.0, y, Face::B11, col::DIM, Align::Left);
            let db = if pk > 1e-6 { 20.0 * pk.log10() } else { -120.0 };
            c.rect(X0 + 110.0, y - 1.5, 60.0, 3.0, col::GUIDE);
            c.rect(X0 + 110.0, y - 1.5, 60.0 * ((db + 48.0) / 48.0).clamp(0.0, 1.0), 3.0, colour);
            let ps2 = app.params_of(*c2, n2);
            if let Some(q) = ps2.iter().find(|q| q.key == "reverb") {
                c.text(&format!("send {}", q.show(crate::sound::value(&app.song, *c2, n2, q))), X0 + 186.0, y, Face::R12, col::DIM, Align::Left);
            }
        }
        if !rows.is_empty() { wire(c, &[(bus, crate::flow::TOP + 6.0), (bus, my), (sum_x - 9.0, my)], ink_m, true); }
    }
    junction(c, sum_x, my, "+", ink_m);
    if !master { c.text("with every channel", sum_x - 10.0, my - 20.0, Face::R12, col::DIM, Align::Left); }
    wire(c, &[(sum_x + 8.0, my), (plus_x - 9.0, my)], ink_m, true);
    junction(c, plus_x, my, "+", ink_m);
    if let Some(r) = rev {
        if let Some(s) = send { wire(c, &[(s.x + s.w, s.y + mid), (r.x, r.y + mid)], ink_ch, true); }
        else { wire(c, &[(sum_x, my + 8.0), (sum_x, r.y + mid), (r.x, r.y + mid)], ink_m, true); }   // the master's page: every channel's send
        wire(c, &[(r.cx(), r.y), (plus_x, my + 9.0)], ink_m, true);
    }
    let mut x = plus_x + 8.0;
    for p in &mlane { wire(c, &[(x, my), (p.x, my)], ink_m, true); x = p.x + p.w; }
    wire(c, &[(x, my), (x + 22.0, my)], ink_m, true);
    // out: the master's level
    let peak = crate::sound::meter(&app.shell.meters, MASTER_CH);
    let db = if peak > 1e-6 { 20.0 * peak.log10() } else { -120.0 };
    c.text("OUT", x + 28.0, my - 8.0, Face::B11, col::DIM, Align::Left);
    c.rect(x + 28.0, my + 2.0, 40.0, 3.0, col::GUIDE);
    c.rect(x + 28.0, my + 2.0, 40.0 * ((db + 48.0) / 48.0).clamp(0.0, 1.0), 3.0, if db > 0.0 { col::MUTE } else { mc });

    // ----- the lanes' names -----
    let lane_name = |c: &mut Canvas, y: f32, t: &str, sub: &str| {
        let w = c.text(t, X0, y, Face::B12, col::DIM, Align::Left);
        c.text(sub, X0 + w + 12.0, y, Face::R12, col::FAINT, Align::Left);
    };
    if !master {
        let top = places.iter().filter(|p| matches!(lane_of(p), Lane::Source | Lane::Voice)).map(|p| p.y).fold(f32::MAX, f32::min);
        if crate::sound::by_note(params) { lane_name(c, top - 16.0, "EACH HIT", "each drum by itself, its echo fed by its DELAY"); }
        else { lane_name(c, top - 16.0, "EACH NOTE", "its own copy of these, per voice"); }
        if let Some(first) = chan.first() { lane_name(c, first.y - 14.0, "THE CHANNEL", "once, on all its notes together"); }
    }
    if master { lane_name(c, crate::flow::TOP - 16.0, "EVERY CHANNEL", "its level, and what it sends to the reverb"); }
    lane_name(c, my - mid - 14.0, "THE MASTER", "once, on every channel together");

    // which LFO / envelope moves what: its tag on the block holding the setting (pitch: on the sources)
    let mut tags: Vec<(usize, &'static str)> = vec![];
    if !master {
        let gs = crate::sound::groups(params);
        for (src, (g, _)) in gs.iter().enumerate().filter(|(_, (g, _))| crate::sound::SOURCES.contains(g)) {
            let Some(t) = app.snd_target(src) else { continue };
            let tag = match *g { "LFO 1" => "L1", "LFO 2" => "L2", "LFO 3" => "L3", "ENV 1" => "E1", "ENV 2" => "E2", _ => "E3" };
            let key = t.param.map(|i| params[i].key);
            let holder = places.iter().position(|p| match (p.item, key) {
                (Item::Step(i), Some(k)) => STEPS[i].lane != Lane::Master && STEPS[i].keys.contains(&k) && (STEPS[i].here)(&app.flow_get(p.item)),
                (Item::Source(i), Some(k)) => SOURCES[i].1.contains(&k),
                (Item::Source(_), None) => true,
                _ => false,
            });
            if let Some(h) = holder { tags.push((h, tag)); }
        }
    }

    // ----- the blocks -----
    for (pi, p) in places.iter().enumerate() {
        let here = pi == at;
        let (bch, bname, bparams) = app.flow_owner(p.item);
        let g = app.flow_get(p.item);
        let bc = if bch == MASTER_CH { mc } else { gc };
        match p.item {
            Item::Source(_) | Item::Drum(_) => {
                let (label, on) = match p.item {
                    Item::Source(i) => (SOURCES[i].0.to_string(), (SOURCES[i].2)(&g)),
                    Item::Drum(k) => (crate::sound::DRUM_KINDS[k].to_uppercase(), g(&format!("{}_level", crate::sound::DRUM_KINDS[k])) > -60.0),
                    _ => unreachable!(),
                };
                let colour = match p.item { Item::Drum(k) => DRUM_COLORS[k], _ => bc };
                c.rect(p.x, p.y, p.w, p.h, col::BG);
                if on { c.disc(p.x + 5.0, p.cy(), 3.0, colour); } else { c.ring(p.x + 5.0, p.cy(), 2.8, 1.0, col::BOX_DIM); }
                c.text(&label, p.x + 13.0, p.cy(), Face::B11, if on { col::TEXT } else { col::DIM }, Align::Left);
                // what the main oscillator plays
                if let (Item::Source(0), Some((_, _, ps, i))) = (p.item, app.flow_main(p.item)) {
                    let v = crate::sound::value(&app.song, bch, bname, &ps[i]);
                    c.text(&ps[i].show(v), p.x + p.w, p.cy(), Face::B9, col::DIM, Align::Right);
                }
            }
            Item::Step(i) => {
                let s = &STEPS[i];
                let (on, there) = ((s.on)(&g), (s.here)(&g));
                if !there {
                    dotted(c, p.x, p.y, p.w, p.h, col::BOX_DIM);
                    c.text(s.label, p.x + 7.0, p.y + 11.0, Face::B11, col::FAINT, Align::Left);
                    let why = if s.label == "PARA" { "PARA off" } else if s.lane == Lane::Voice { "now after" } else { "now before" };
                    c.text(why, p.x + 7.0, p.y + p.h - 9.0, Face::R12, col::BOX_DIM, Align::Left);
                } else {
                    if on {
                        c.rect(p.x, p.y, p.w, p.h, dark(bc, 0.14));
                        c.stroke_rect(p.x, p.y, p.w, p.h, dark(bc, 0.8));
                    } else {
                        c.stroke_rect(p.x, p.y, p.w, p.h, col::BOX_DIM);
                    }
                    let lw = c.text(s.label, p.x + 7.0, p.y + 11.0, Face::B11, if on { col::TEXT } else { col::DIM }, Align::Left);
                    if let Tap::Switch(k) = s.tap { super::pages::switch(c, p.x + p.w - 4.0, p.y + 11.0, g(k).is_nan() || g(k) >= 0.5, bc); }
                    let _ = lw;
                    // its drawing (off: grey, as on the settings' pages)
                    if let (Some(kind), true) = (s.viz, on) {
                        let lv = if (bch == MASTER_CH) == master { *live } else { LiveNow::default() };
                        let r = viz::Rect { x: p.x + 7.0, y: p.y + 20.0, w: p.w - 14.0, h: 13.0 };
                        let patch = crate::delays::patch(g("d_mode").max(0.0) as usize).is_some();      // (SPREAD and DRIVE do nothing there)
                        let bbd = g("bbd_tone") < 100.0 || g("bbd_wow") > 0.0 || (!patch && (g("bbd_spread") > 0.0 || g("bbd_drive") > 0.0));
                        let kind = if kind == crate::sound::LIVE_DELAY && bbd { crate::sound::LIVE_BBD } else { kind };
                        viz::draw(c, &viz::Viz { app, ch: bch, name: bname, params: bparams, gc: bc, live: &lv, big: false, edit: None, over: None }, kind, r);
                    }
                    // its values
                    let vals: Vec<String> = s.show.iter().filter_map(|k| bparams.iter().find(|q| q.key == *k)).map(|q| q.show(crate::sound::value(&app.song, bch, bname, q))).collect();
                    let t = super::status::clip_text(c, &vals.join(" "), Face::R12, p.w - 12.0);
                    c.text(&t, p.x + 7.0, p.y + p.h - 9.0, Face::R12, if on { col::DIM } else { col::FAINT }, Align::Left);
                }
            }
        }
        // the LFOs / envelopes moving it
        let t: Vec<&str> = tags.iter().filter(|(h, _)| *h == pi).map(|(_, t)| *t).collect();
        if !t.is_empty() {
            let right_x = if matches!(p.item, Item::Step(i) if matches!(STEPS[i].tap, Tap::Switch(_))) { p.x + p.w - 14.0 } else { p.x + p.w - 4.0 };
            c.text(&t.join(" "), right_x, p.y + 11.0, Face::B9, col::FX, Align::Right);
        }
        if here {
            if app.is_held(Act::Edit) { c.rect_a(p.x - 3.0, p.y - 3.0, p.w + 6.0, p.h + 6.0, col::CYAN, 0.12); }
            c.stroke_rect(p.x - 3.0, p.y - 3.0, p.w + 6.0, p.h + 6.0, col::CYAN);
        }
    }

    // ----- Audio Unit effects (2026-11-27): the channel's after PAN, the master's after the reverb comes back; each
    // its own page from the list (not stops for the cursor here) -----
    use crate::flow::BW;
    if let Some(rv) = places.iter().find(|p| matches!(p.item, Item::Step(i) if STEPS[i].label == "REVERB")) {
        let mut x = rv.x + rv.w + 56.0;
        let y = rv.y;
        for (cch, words, bc) in [(ch, "after PAN", gc), (MASTER_CH, "after the reverb", mc)] {
            if cch == MASTER_CH && master && x > rv.x + rv.w + 56.0 { continue; }
            let slots = app.au_fx_slots(cch);
            if slots.is_empty() || x + BW > right(c) { continue; }
            let head = if cch == MASTER_CH && !master { format!("MASTER · {words}") } else { format!("AU · {words}") };
            c.text(&head, x, y - 10.0, Face::R12, col::DIM, Align::Left);
            for s in slots {
                if x + BW > right(c) { break; }
                let Some(pl) = app.chain(cch).and_then(|c| c.get(s)) else { continue };
                let out = crate::sound::AuLive::get(&app.shell.meters.au, cch, s)[1];
                c.rect(x, y + 6.0, BW, BH, col::BG);
                c.stroke_rect(x, y + 6.0, BW, BH, if pl.bypass { col::BOX_DIM } else { bc });
                let name = clip_text(c, &pl.name.strip_prefix("Valhalla").unwrap_or(&pl.name).to_uppercase(), Face::B11, BW - 12.0);
                c.text(&name, x + 6.0, y + 18.0, Face::B11, if pl.bypass { col::DIM } else { col::TEXT }, Align::Left);
                c.text(if pl.bypass { "off" } else { "on" }, x + 6.0, y + 38.0, Face::R12, col::DIM, Align::Left);
                let lv = if out <= 1e-6 { 0.0 } else { ((20.0 * out.log10() + 60.0) / 60.0).clamp(0.0, 1.0) };
                c.rect(x + 4.0, y + 6.0 + BH - 5.0, (BW - 8.0) * lv, 2.0, bc);
                x += BW + GAP;
            }
            x += 20.0;
        }
    }

    // ----- the cursor's block: what it is and what the keys do; D held: its drawing big and its setting -----
    let Some(p) = places.get(at).copied() else { return };
    let Some((bch, bname, bparams, mi)) = app.flow_main(p.item) else { return };
    let g = app.flow_get(p.item);
    let q = &bparams[mi];
    let v = crate::sound::value(&app.song, bch, bname, q);
    let (label, extra) = match p.item {
        Item::Step(i) => {
            let s = &STEPS[i];
            let extra = match s.tap {
                Tap::Switch(_) => "  ·  {D} tapped: on / off",
                Tap::Route(_) if !(s.here)(&g) => "  ·  {D} tapped: move it here",
                _ => "",
            };
            (s.label.to_string(), extra)
        }
        Item::Source(i) => (SOURCES[i].0.to_string(), ""),
        Item::Drum(k) => (crate::sound::DRUM_KINDS[k].to_uppercase(), ""),
    };
    let hint = format!("{label}: {} {}  ·  {{D}}+arrows change it{extra}  ·  {{U}} its settings", q.label, q.show(v));
    c.text(&app.hint(&hint), X0, crate::sound::SND_BOTTOM + 2.0, Face::R12, col::DIM, Align::Left);
    if !app.is_held(Act::Edit) { return; }
    let kind = match p.item { Item::Step(i) => STEPS[i].viz, Item::Drum(k) => Some(crate::sound::LIVE_DRUM + k), _ => None };
    let bc = if bch == MASTER_CH { mc } else { gc };
    let (pw, ph) = (2.0 * crate::flow::BW + GAP + 120.0, if kind.is_some() { 150.0 } else { 56.0 });
    let px = (p.x + p.w / 2.0 - pw / 2.0).clamp(X0 - 6.0, right(c) - pw);
    let py = if p.y + p.h + 8.0 + ph <= crate::sound::SND_BOTTOM { p.y + p.h + 8.0 } else { p.y - 8.0 - ph };
    c.rect(px, py, pw, ph, col::BG);
    c.stroke_rect(px, py, pw, ph, col::BOX_DIM);
    c.text(&label, px + 12.0, py + 14.0, Face::B12, bc, Align::Left);
    if let Some(kind) = kind {
        let lv = if (bch == MASTER_CH) == master { *live } else { LiveNow::default() };
        let r = viz::Rect { x: px + 16.0, y: py + 38.0, w: pw - 32.0, h: ph - 38.0 - 52.0 };
        viz::draw_edit(c, &viz::Viz { app, ch: bch, name: bname, params: bparams, gc: bc, live: &lv, big: true, edit: Some(q.key), over: None }, kind, r, app.snd_before(bch, q.key));
    }
    // the setting being changed: its name, value and where it sits in its range
    let (sx, sy, sw) = (px + 12.0, py + ph - 22.0, pw - 24.0);
    c.text(q.label, sx, sy, Face::R12, col::DIM, Align::Left);
    c.text(&q.show(v), sx + sw, sy, Face::B13, col::TEXT, Align::Right);
    if let Some(was) = app.snd_before(bch, q.key).filter(|w| (w - v).abs() > 1e-6) {
        let vw = c.measure(&q.show(v), Face::B13);
        c.text(&format!("was {}  →", q.show(was)), sx + sw - vw - 10.0, sy, Face::R12, viz::GHOST, Align::Right);
    }
    c.rect(sx, sy + 11.0, sw, 1.0, col::GUIDE);
    c.rect(sx, sy + 10.5, sw * q.place(v), 2.0, bc);
    c.rect(sx + sw * q.place(q.default) - 0.5, sy + 8.0, 1.0, 6.0, col::BOX_DIM);
}
