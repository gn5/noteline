//! The RHY page (`app/rhythm.rs`): on the left its settings and one bar, large, as the pattern is drawn: the one the cursor is on
//! anywhere on the page; on the right the pages, a column of numbers, the chains of the one picked, a line each, and under them the browser: every bar of it
//! small, where its hits fall.
//! `app` is the page's own app.

use super::*;
use super::pages::switch;
use super::strip::strip_label;
use crate::app::{RhyZone, PAGES, PAGE_BARS, PAGE_CHAINS, PER_ROW, STEPS};

/// Left of the pages and the browser, and of the chains; the first line of both and how far apart; the same for the browser's rows and bars.
const X: f32 = 372.0;
const CHAINS_X: f32 = X + 62.0;
const CHAIN_Y: f32 = 72.0;
const CHAIN_SP: f32 = 28.0;
const STEP_SP: f32 = 47.0;
const BARS_Y: f32 = 333.0;
const BARS_SP: (f32, f32) = (148.0, 59.0);
const STRIP_W: f32 = 128.0;
const LABEL: Color = 0x5a5a5a;

/// A bar's number on its page.
pub(super) fn bar_no(p: usize) -> String { slot_no(p % PAGE_BARS) }

pub(super) fn draw_rhythm(c: &mut Canvas, app: &App, outer: &App, now: f64) {
    let Some(zone) = app.rhythm_zone() else { return };
    let place = app.player.place(now);
    let playing = place.map(|(s, t)| (app.song.seq.get(s).copied().unwrap_or(PROGRAMS), t));
    let shown = app.rhythm_bar();
    draw_settings(c, app);
    // the bar
    let sv = pieces_voice(app, 0, &stack_pieces(app, shown, 1), 1);
    let at = playing.filter(|p| p.0 == shown).map(|p| p.1);
    c.text("BAR", VX0 - 2.0, 20.0, Face::B9, LABEL, Align::Left);
    draw_voice(c, app, 0, bar_x(0), sv.clone(), Some(shown), at.map(|t| t as usize), at, now);
    if shown == app.view_slot() { draw_cursor(c, app, bar_x(0), sv, now); }     // (FOLLOW: the cursor can be on another one)
    draw_pages(c, app, zone, place.and_then(|p| App::rhythm_step(p.0)));
    draw_chains(c, app, zone, place.and_then(|p| App::rhythm_step(p.0)));
    draw_bars(c, app, zone, shown, playing);
    // what it does, and the song beside it
    let on = app.inner.as_ref().is_some_and(|i| i.on);
    let (cur, _) = app.rhythm_cursor();
    let song = match outer.player.now_playing(now) {
        Some(e) => format!("song ▶ {}", slot_no(e.slot)),
        None => format!("song {}", slot_no(outer.view_slot())),
    };
    let looped = app.rhythm_chain(cur).looped.map_or(String::new(), |(a, b)| format!(" · loop {}–{}", slot_no(a), slot_no(b)));
    let step = place.and_then(|p| App::rhythm_step(p.0)).map_or(String::new(), |(ch, k)| if ch == cur { format!(" · step {}", slot_no(k)) } else { format!(" · after {}chain {}'s bar", if ch / PAGE_CHAINS != cur / PAGE_CHAINS { format!("page {}, ", ch / PAGE_CHAINS + 1) } else { String::new() }, ch % PAGE_CHAINS + 1) });
    let line = format!("rhythm {} · page {} · chain {}{looped}{step} · {song} · {:.0} bpm", if on { "on" } else { "off" }, cur / PAGE_CHAINS + 1, cur % PAGE_CHAINS + 1, outer.song.bpm);
    two_level(c, &line, PLAY_X, PLAY_Y, 1.0, false);
    status_line(c, app, None, Some(now));
    draw_piano(c, app, now);
}

/// ON, what every hit is, the ticks a beat, FOLLOW: where the sequence is on the pattern.
fn draw_settings(c: &mut Canvas, app: &App) {
    let Some(inner) = app.inner.as_ref() else { return };
    strip_label(c, "RHYTHM", TOP - 22.0);
    let (zone, xr) = (app.rhythm_zone(), VX0 - 30.0);
    for (i, r) in app.rhythm_rows().iter().enumerate() {
        let y = TOP + i as f32 * SEQ_SP;
        let here = zone == Some(RhyZone::Settings) && inner.row == Some(*r);
        if here && app.is_held(Act::Edit) { c.rect_a(STRIP_L - 6.0, y - 11.0, xr - STRIP_L + 12.0, 22.0, col::CYAN, 0.15); }
        let lw = c.text(r.label(), STRIP_L, y, Face::R12, if here { col::TEXT } else { col::DIM }, Align::Left);
        if let RhyRow::On | RhyRow::Follow = r { switch(c, xr, y, if *r == RhyRow::On { inner.on } else { inner.follow }, track_color(app, 0)); }
        else {
            let v = clip_text(c, &app.rhythm_show(*r), Face::R12, xr - STRIP_L - lw - 8.0);
            c.text(&v, xr, y, Face::R12, if here { col::TEXT } else { 0xbdbdbd }, Align::Right);
        }
        if here { c.stroke_rect(STRIP_L - 6.0, y - 11.0, xr - STRIP_L + 12.0, 22.0, col::CYAN); c.pop_at = Some((STRIP_L, xr, y)); }
    }
}

/// The pages, a number each on the chains' lines: the one on screen lit, an arrow at the one that plays, one with no chain dimmer.
fn draw_pages(c: &mut Canvas, app: &App, zone: RhyZone, playing: Option<(usize, usize)>) {
    c.text("PAGES", X, CHAIN_Y - 26.0, Face::B9, LABEL, Align::Left);
    let (cur, colour) = (app.rhythm_page(), track_color(app, 0));
    for p in 0..PAGES {
        let (y, here) = (CHAIN_Y + p as f32 * CHAIN_SP, p == cur);
        let used = (0..PAGE_CHAINS).any(|k| !app.rhythm_chain(p * PAGE_CHAINS + k).steps.is_empty());
        if here { c.rect_a(X - 6.0, y - 13.0, 40.0, 26.0, colour, 0.16); }
        if playing.is_some_and(|q| q.0 / PAGE_CHAINS == p) { c.triangle([(X - 1.0, y - 5.0), (X + 6.0, y), (X - 1.0, y + 5.0)], col::CYAN); }
        c.text(&(p + 1).to_string(), X + 17.0, y, Face::B16, if here { col::TEXT } else if used { col::DIM } else { 0x4a4a4a }, Align::Center);
        if here { c.stroke_rect(X - 6.0, y - 13.0, 40.0, 26.0, if zone == RhyZone::Pages { col::CYAN } else { col::BOX_DIM }); }
    }
}

/// The page's chains, each its steps by their bars' numbers, then "+": the one picked lit, the step playing tinted, the loops bracketed.
fn draw_chains(c: &mut Canvas, app: &App, zone: RhyZone, playing: Option<(usize, usize)>) {
    let x0 = CHAINS_X;
    c.text("CHAINS", x0, CHAIN_Y - 26.0, Face::B9, LABEL, Align::Left);
    let (cur, at) = app.rhythm_cursor();
    let colour = track_color(app, 0);
    let sel = app.chain_sel().filter(|_| app.seq_anchor.is_some());
    let cx = |k: usize| x0 + 50.0 + k as f32 * STEP_SP;
    for n in 0..PAGE_CHAINS {
        let i = app.rhythm_page() * PAGE_CHAINS + n;
        let (y, here) = (CHAIN_Y + n as f32 * CHAIN_SP, i == cur);
        let ch = app.rhythm_chain(i);
        if here { c.rect_a(x0 - 6.0, y - 13.0, RIGHT - x0 + 6.0, 26.0, colour, 0.09); }
        // the arrow: the chain that sounds now; nothing playing: the one that will
        if playing.map_or(here, |p| p.0 == i) {
            let k = if playing.is_some() { col::CYAN } else { 0x6a6a6a };
            c.triangle([(x0 + 1.0, y - 5.0), (x0 + 8.0, y), (x0 + 1.0, y + 5.0)], k);
        }
        c.text(&(n + 1).to_string(), x0 + 17.0, y, Face::B16, if here { colour } else if ch.steps.is_empty() { 0x4a4a4a } else { col::DIM }, Align::Left);
        if let (true, Some((a, b))) = (here, sel) { c.rect_a(cx(a) - 6.0, y - 11.0, cx(b) - cx(a) + 38.0, 22.0, col::SEL, 0.6); }
        for (k, p) in ch.steps.iter().enumerate() {
            if playing == Some((i, k)) { c.rect_a(cx(k) - 6.0, y - 11.0, 38.0, 22.0, col::CYAN, 0.28); }
            c.text(&bar_no(*p), cx(k) + 13.0, y, Face::B16, if here { col::TEXT } else { 0x8a8a8a }, Align::Center);
        }
        if ch.steps.len() < STEPS { c.text("+", cx(ch.steps.len()) + 13.0, y, Face::R14, if here { 0x8a8a8a } else { col::FAINT }, Align::Center); }
        if here && at < STEPS { c.stroke_rect(cx(at) - 6.0, y - 11.0, 38.0, 22.0, if zone == RhyZone::Chains { col::CYAN } else { col::BOX_DIM }); }
        if let Some((a, b)) = ch.looped {
            let g = if here { col::LOOP } else { dim(col::LOOP, 0.5) };
            let (x0, x1) = (cx(a) - 10.0, cx(b) + 34.0);
            c.rect(x0, y - 11.0, 2.0, 24.0, g); c.rect(x0, y + 12.0, x1 - x0 + 2.0, 2.0, g); c.rect(x1, y - 11.0, 2.0, 24.0, g);
        }
    }
}

/// Every bar of the page small: its number, its beats as a line each, a stroke where each hit falls (nudges and divisions too).
fn draw_bars(c: &mut Canvas, app: &App, zone: RhyZone, shown: usize, playing: Option<(usize, f64)>) {
    c.text("BARS", X, BARS_Y - 15.0, Face::B9, LABEL, Align::Left);
    let used = app.rhythm_chain(app.rhythm_cursor().0).steps;
    // the box: the cursor's bar here, elsewhere the one shown large
    let boxed = if zone == RhyZone::Bars { app.view_slot() } else { shown };
    let (colour, beats, end) = (track_color(app, 0), app.song.beats_per_bar.max(1) as usize, time_of(app.song.bar_end()) as f32);
    for (p, bar) in app.song.patterns.iter().enumerate().skip(app.rhythm_page() * PAGE_BARS).take(PAGE_BARS) {
        let (x, y) = (X + (p % PER_ROW) as f32 * BARS_SP.0, BARS_Y + (p % PAGE_BARS / PER_ROW) as f32 * BARS_SP.1);
        let v = &bar[0];
        let (chained, empty) = (used.contains(&p), v.notes.is_empty());
        c.text(&bar_no(p), x + 4.0, y + 11.0, Face::B12, if chained { colour } else if empty { 0x4a4a4a } else { 0xbdbdbd }, Align::Left);
        let bw = STRIP_W / beats as f32;
        for b in 0..beats { c.rect(x + 4.0 + b as f32 * bw, y + 43.0, bw - 2.0, 1.0, if empty { 0x2a2a2a } else { 0x4a4a4a }); }
        let xs: Vec<f32> = v.notes.iter().map(|(k, n)| x + 4.0 + (time_of(*k + n.off) as f32).clamp(0.0, end) / end * STRIP_W).collect();
        for (i, hx) in xs.iter().enumerate() {
            // close hits (16th triplets) are thinner, a gap between them
            let w = xs.get(i + 1).map_or(5.0, |nx| (nx - hx - 2.0).clamp(2.0, 5.0));
            c.rect_a(*hx, y + 23.0, w, 18.0, colour, if chained || p == shown { 1.0 } else { 0.55 });
        }
        if let Some((_, t)) = playing.filter(|q| q.0 == p) { c.rect(x + 4.0 + t as f32 / end * STRIP_W, y + 20.0, 1.5, 25.0, col::CYAN); }
        if p == boxed { c.stroke_rect(x - 3.0, y, 140.0, 50.0, if zone == RhyZone::Bars { col::CYAN } else { col::BOX_DIM }); }
    }
}

/// The status line off the bar.
pub(super) fn status(app: &App) -> String {
    let (c, k) = app.rhythm_cursor();
    let (bar, ch, cn) = (bar_no(app.view_slot()), app.rhythm_chain(c), c % PAGE_CHAINS + 1);
    let full = k >= STEPS;
    let (head, keys) = match (app.rhythm_zone(), app.inner.as_ref().and_then(|i| i.row)) {
        (Some(RhyZone::Settings), Some(r)) => ("every hit".to_string(), match r {
            RhyRow::On => return "rhythm · {D} on / off: the chain plays with the song ({F}+{U} from any page) · → the bar".into(),
            RhyRow::Sound => "sound · {D}+↑↓ the next one · {D}+←→ metronome, drums · {G} hear it · {BKSP} the first",
            RhyRow::Note => "note · {D}+←→ a semitone · {D}+↑↓ an octave · {G} hear it · {BKSP} its own",
            RhyRow::Vel => "velocity · {D}+←→ change · {D}+↑↓ ×10 · {G} hear it · {BKSP} 100",
            RhyRow::Len => "length, of a whole note · {D}+←→ a 64th · {D}+↑↓ a 16th · {BKSP} a 16th",
            RhyRow::Level => "level · {D}+←→ change · {D}+↑↓ 3 dB · {G} hear it · {BKSP} 0 dB",
            RhyRow::Follow => return "follow · {D} on / off: while the chain plays, the large bar is the one that sounds · → the bar".into(),
            RhyRow::Ticks => return "ticks a beat, the grid of every bar · {D}+←→ 1–9 (when stopped; hits keep their time) · {BKSP} 4".into(),
        }),
        (Some(RhyZone::Bars), _) => (format!("bar {bar}"), if full { "{G} hear it · {Z} copy it to a free one · {X}+{D} empty it · ← the bar" } else { "" }),
        (Some(RhyZone::Pages), _) => (format!("page {} of {PAGES}", app.rhythm_page() + 1), "its own chains and bars · ↑↓ another page · → its chains · {G} hear the bar"),
        _ if k >= ch.steps.len() => (format!("chain {cn} · step {}", slot_no(k)), ""),
        _ => (format!("chain {cn} · step {} · bar {bar}", slot_no(k)), "{D}+arrows another bar · {A} loop · {Z} copy · {X}+{D} delete · ↑↓ another chain"),
    };
    let keys = match (app.rhythm_zone(), keys) {
        (Some(RhyZone::Bars), "") => format!("{{D}} puts it on step {} of chain {} · {{G}} hear it · {{Z}} copy it to a free one · {{X}}+{{D}} empty it", slot_no(k), cn),
        (_, "") => format!("{{D}} adds bar {bar} · I / O the bars, to pick another · ↑↓ another chain"),
        (_, k) => k.to_string(),
    };
    match app.ms_msg.as_ref().filter(|(at, _)| *at == app.last_key_at) { Some((_, m)) => format!("{head} · {m}"), None => format!("{head} · {keys}") }
}
