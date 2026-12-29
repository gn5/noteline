//! The sessions page (pad L3, F+S): a panel over whatever page is up. The eight pages, the page's eight sessions, the songs
//! of the one under the cursor.

use super::*;
use crate::sessions::{ago, PAGES, PER_PAGE};

const X: f32 = 136.0;
const Y: f32 = 48.0;
const PW: f32 = 1120.0;
const ROW_H: f32 = 48.0;
const HEAD: f32 = 62.0;
const PH: f32 = HEAD + PER_PAGE as f32 * ROW_H + 62.0;
/// The three columns: left edge and width.
const PAGE_X: (f32, f32) = (X + 16.0, 228.0);
const SLOT_X: (f32, f32) = (X + 262.0, 456.0);
const SONG_X: (f32, f32) = (X + 736.0, 368.0);

pub(super) fn draw_sessions(c: &mut Canvas, app: &App) {
    let s = &app.sess;
    let page = s.page();
    let (here, now) = (app.sess_here(), crate::sessions::now());
    // (and the page's headings over it, else cut in two; what the pattern has at its edge: numbers left of it, a row under it)
    c.rect(X - 7.0, 0.0, W as f32 - X + 7.0, Y + PH + 8.0, col::BG);
    c.stroke_rect(X, Y, PW, PH, col::BOX_DIM);
    page_title(c, "SESSIONS", X + 16.0, Y + 20.0);
    // the song open now, and where it is kept
    let open = match here {
        Some((i, _)) => format!("open: {} · page {} session {}", app.files.name(), i / PER_PAGE + 1, i % PER_PAGE + 1),
        None => format!("open: {} · in no session{}", app.files.name(), if app.files.dirty { " · unsaved changes" } else { "" }),
    };
    let open = clip_text(c, &open, Face::R12, SONG_X.0 + SONG_X.1 - SLOT_X.0);
    two_level(c, &open, SONG_X.0 + SONG_X.1, Y + 20.0, 1.0, true);
    for (t, x) in [("PAGE", PAGE_X.0), ("SESSION", SLOT_X.0), ("SONGS IN IT", SONG_X.0)] { c.text(t, x + 8.0, Y + HEAD - 12.0, Face::B9, col::DIM, Align::Left); }
    let top = |r: usize| Y + HEAD + r as f32 * ROW_H;
    let held = s.rename.as_ref();
    // the cursor's row in its column: boxed in cyan; where the other columns stand: a grey box
    let mark = |c: &mut Canvas, col: SessCol, r: usize, (x, w): (f32, f32)| {
        c.stroke_rect(x, top(r), w, ROW_H - 6.0, if s.col == col { col::CYAN } else { col::BOX_DIM });
    };
    for p in 0..PAGES {
        let (y, on) = (top(p) + (ROW_H - 6.0) / 2.0, p == page);
        let k = if on { col::TEXT } else { col::DIM };
        c.text(&format!("{}", p + 1), PAGE_X.0 + 10.0, y, Face::B16, k, Align::Left);
        if let (true, SessCol::Pages, Some(r)) = (on, s.col, held) { letters(c, r, PAGE_X.0 + 34.0, y, Face::B13, PAGE_X.1 - 42.0); }
        else if !s.book.pages[p].is_empty() { let t = clip_text(c, &s.book.pages[p], Face::B13, PAGE_X.1 - 104.0); c.text(&t, PAGE_X.0 + 34.0, y, Face::B13, k, Align::Left); }
        // which of its sessions hold something; the open song's in cyan
        if !(on && s.col == SessCol::Pages && held.is_some()) {
            for r in 0..PER_PAGE {
                let i = p * PER_PAGE + r;
                let k = if here.is_some_and(|h| h.0 == i) { col::CYAN } else if s.book.slots[i].is_empty() { 0x2e2e2e } else { 0x9a9a9a };
                c.bar(PAGE_X.0 + PAGE_X.1 - 58.0 + r as f32 * 6.0, y - 4.0, 4.0, 8.0, k);
            }
        }
        if on { mark(c, SessCol::Pages, p, PAGE_X); }
    }
    for r in 0..PER_PAGE {
        let i = page * PER_PAGE + r;
        let (sl, y, on, open) = (&s.book.slots[i], top(r), i == s.slot, here.is_some_and(|h| h.0 == i));
        let mid = y + (ROW_H - 6.0) / 2.0;
        let (x, w) = (SLOT_X.0 + 44.0, SLOT_X.1 - 54.0);
        c.text(&format!("{}", r + 1), SLOT_X.0 + 12.0, mid, Face::B16, if open { col::CYAN } else if on { col::TEXT } else if sl.is_empty() { 0x4a4a4a } else { col::DIM }, Align::Left);
        if open { c.bar(SLOT_X.0 + 3.0, y + 4.0, 3.0, ROW_H - 14.0, col::CYAN); }
        if let (true, SessCol::Slots, Some(n)) = (on, s.col, held) { letters(c, n, x, mid, Face::B16, w); }
        else if let Some(h) = sl.last() {
            let when = if open { "open".to_string() } else { ago(h.when, now) };
            let ww = c.measure(&when, Face::R12);
            c.text(&when, SLOT_X.0 + SLOT_X.1 - 10.0, y + 13.0, Face::R12, if open { col::CYAN } else { col::DIM }, Align::Right);
            let t = clip_text(c, &sl.shown(), Face::B16, w - ww - 12.0);
            c.text(&t, x, y + 13.0, Face::B16, if on || open { col::TEXT } else { 0xc8c8c8 }, Align::Left);
            // its song (when the session has a name of its own), where in it, how many more
            let mut line = if sl.name.is_empty() { String::new() } else { format!("{} · ", h.name()) };
            line += &facts(h);
            if sl.songs.len() > 1 { line += &format!(" · {} songs", sl.songs.len()); }
            let t = clip_text(c, &line, Face::R12, w);
            c.text(&t, x, y + 31.0, Face::R12, col::DIM, Align::Left);
        } else if !sl.name.is_empty() {
            c.text(&clip_text(c, &sl.name, Face::B16, w - 60.0), x, mid, Face::B16, col::DIM, Align::Left);
            c.text("empty", SLOT_X.0 + SLOT_X.1 - 10.0, mid, Face::R12, 0x5a5a5a, Align::Right);
        } else { c.text(if on { "empty: keep the open song here" } else { "—" }, x, mid, Face::R12, if on { col::DIM } else { 0x3a3a3a }, Align::Left); }
        if on { mark(c, SessCol::Slots, r, SLOT_X); }
    }
    // the songs: as many as fit, the cursor's in sight
    let (sl, rows) = (&s.book.slots[s.slot], app.sess_rows());
    let cur = if s.col == SessCol::Songs { s.song } else { 0 };
    let first = (cur + 1).saturating_sub(PER_PAGE);
    for (r, k) in (first..rows).take(PER_PAGE).enumerate() {
        let (y, on) = (top(r), s.col == SessCol::Songs && k == s.song);
        let mid = y + (ROW_H - 6.0) / 2.0;
        let w = SONG_X.1 - 20.0;
        match sl.songs.get(k) {
            Some(h) => {
                let open = here.is_some_and(|x| x.1 == h.id);
                if open { c.bar(SONG_X.0 + 3.0, y + 4.0, 3.0, ROW_H - 14.0, col::CYAN); }
                let t = clip_text(c, &h.name(), Face::B13, w);
                c.text(&t, SONG_X.0 + 12.0, y + 13.0, Face::B13, if on || open { col::TEXT } else { 0xc8c8c8 }, Align::Left);
                let line = format!("{} · {}", facts(h), if open { "open".into() } else { ago(h.when, now) });
                c.text(&clip_text(c, &line, Face::R12, w), SONG_X.0 + 12.0, y + 31.0, Face::R12, col::DIM, Align::Left);
            }
            None => {
                let t = clip_text(c, &format!("+ {}", app.files.name()), Face::R12, w);
                c.text(&t, SONG_X.0 + 12.0, mid, Face::R12, if on { col::TEXT } else { 0x6a6a6a }, Align::Left);
            }
        }
        if on { mark(c, SessCol::Songs, r, SONG_X); }
    }
    if rows > first + PER_PAGE { c.text("▼", SONG_X.0 + SONG_X.1 - 10.0, top(PER_PAGE) - 2.0, Face::R12, col::DIM, Align::Right); }
    // what to press, or what was done
    let y = Y + PH - 44.0;
    c.bar(X + 16.0, y - 10.0, PW - 32.0, 1.0, col::GUIDE);
    let what = match s.col {
        SessCol::Pages => "{D}: its sessions · {D}+↑↓←→ name the page · {X}+{D} no name",
        SessCol::Slots if sl.is_empty() => "{D}: keep the open song here, and your place in it · {D}+↑↓←→ name it · {V}+↑↓ move",
        SessCol::Slots => "{D}: go there, as you left it · → its songs · {D}+↑↓←→ name it · {V}+↑↓ move it · {X}+{D} empty it",
        SessCol::Songs if s.song >= sl.songs.len() => "{D}: the open song into this session (out of the one it is in)",
        SessCol::Songs => "{D}: go to this song · {V}+↑↓ move it · {X}+{D} take it out (its file stays)",
    };
    if s.msg.is_empty() { two_level(c, &app.hint(what), X + 24.0, y + 8.0, 1.0, false); }
    else { c.text(&clip_text(c, &s.msg, Face::R12, PW - 48.0), X + 24.0, y + 8.0, Face::R12, if s.confirm.is_some() { col::SOLO } else { col::LOOP }, Align::Left); }
    let pages = if app.pad.active { "L-stick ←→" } else { "{U} {P}" };
    two_level(c, &app.hint(&format!("{pages} pages · {{X}} back · where you are is kept by itself when you go to another session, load a song or quit")), X + 24.0, y + 28.0, 0.8, false);
}

/// Where in a song: its bar and tempo, whether it has changes not in its file.
fn facts(h: &crate::sessions::Held) -> String {
    format!("bar {} · {} bpm{}", h.slot + 1, (h.bpm * 10.0).round() / 10.0, if h.dirty { " · unsaved" } else { "" })
}

/// A name being edited: its letters, the one under the cursor on cyan; a long one shows the part round the cursor.
fn letters(c: &mut Canvas, (name, pos): &(Vec<char>, usize), x: f32, y: f32, f: Face, w: f32) {
    let cw = c.measure("m", f);
    let fit = ((w / cw) as usize).max(1);
    let first = (pos + 1).saturating_sub(fit);
    for (i, ch) in name.iter().enumerate().skip(first).take(fit) {
        let px = x + (i - first) as f32 * cw;
        if i == *pos { c.bar(px - 1.0, y - 11.0, cw + 1.0, 22.0, col::CYAN); }
        c.text(&ch.to_string(), px, y, f, if i == *pos { col::BG } else { col::TEXT }, Align::Left);
    }
}
