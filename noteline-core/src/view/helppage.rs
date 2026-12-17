use super::*;


/// The help page (/): the keys in three columns (`help::columns`), each key shown as the one that
/// does its job now (remapped ones in green). The cursor walks the keys; the top line says how to
/// remap, or what a remap under way needs.
pub(super) fn draw_help(c: &mut Canvas, app: &App) {
    use crate::help::{columns, show_keys, show_text, stops, tokens, KEY_W, LINE, TOP, XS};
    if app.help.page == crate::app::SOUND_PAGE { return draw_sound_help(c, app); }
    let keys = &app.keys;
    page_title(c, "HELP", 24.0, 28.0);
    // the pages, as tabs after the title: TAB (VIEW on a controller) goes round them
    let mut tx = 104.0;
    for (i, t) in crate::app::HELP_PAGES.iter().enumerate() {
        let w = c.measure(t, Face::B11) + 14.0;
        if i == app.help.page { c.rect_a(tx, 18.0, w, 20.0, col::CYAN, 0.15); c.stroke_rect(tx, 18.0, w, 20.0, col::CYAN); }
        c.text(t, tx + 7.0, 28.0, Face::B11, if i == app.help.page { col::TEXT } else { col::DIM }, Align::Left);
        tx += w + 6.0;
    }
    if app.help.page > 0 {
        let nav = if app.pad.active { "←→: the next page · VIEW: next, then files · LB+↑↓: back" } else { "←→ or TAB: the next page · /: next, then files · ESC: back" };
        c.text(nav, RIGHT, 28.0, Face::R12, col::DIM, Align::Right);
        match app.help.page { 1 => draw_help_pad(c), 2 => draw_help_combos(c, &crate::help::PAD_COLUMNS), _ => draw_help_combos(c, &crate::help::PIANO_COLUMNS) }
        return;
    }
    let holds: String = [Key::D, Key::X, Key::C, Key::B, Key::Z, Key::V, Key::S, Key::A, Key::F].iter()
        .map(|k| crate::keys::char_of(keys.physical(*k)).unwrap_or('?').to_string()).collect::<Vec<_>>().join(" ");
    let (top, tc) = match &app.help.msg {
        Some(m) => (m.clone(), if app.help.mode == crate::app::HelpMode::Browse { col::FX } else { col::SOLO }),
        None => (format!("arrows: a key · ENTER: remap it · BKSP: its own key · TAB: the controller · hold ({holds}) + arrows"), col::DIM),
    };
    c.text(&top, RIGHT, 28.0, Face::R12, tc, Align::Right);
    for (ci, secs) in columns(app.shell.sound_on).iter().enumerate() {
        let x = XS[ci];
        let right = if ci + 1 < XS.len() { XS[ci + 1] - 16.0 } else { W as f32 - 12.0 };
        let mut y = TOP;
        for (title, lines) in secs.iter() {
            c.text(title, x, y, Face::B12, col::CYAN, Align::Left);
            c.rect(x, y + 10.0, right - x, 1.0, col::GUIDE);
            y += 24.0;
            for (k, d) in lines.iter() {
                let shown = show_keys(k, keys);
                let moved: Vec<usize> = tokens(k).into_iter().filter(|(_, l)| keys.physical(*l) != *l).map(|(o, _)| o).collect();
                let base: String = shown.char_indices().map(|(i, ch)| if moved.contains(&i) { ' ' } else { ch }).collect();
                c.text(&base, x, y, Face::B12, col::TEXT, Align::Left);
                // a key that is on another key than its own, in green
                for (o, l) in tokens(k) {
                    if keys.physical(l) != l {
                        let px = x + c.measure(&shown[..o], Face::B12);
                        c.text(&shown[o..o + 1], px, y, Face::B12, col::FX, Align::Left);
                    }
                }
                let d = show_text(d, keys);
                c.text(&d, x + KEY_W, y, Face::R12, col::DIM, Align::Left);
                // every line must fit: the key in its column, the text before the next column, all on screen
                debug_assert!(c.measure(k, Face::B12) <= KEY_W - 6.0, "help key too wide: {k}");
                debug_assert!(x + KEY_W + c.measure(&d, Face::R12) <= right, "help text too wide: {d}");
                y += LINE;
            }
            y += 14.0;
        }
        debug_assert!(y - 14.0 <= H as f32 - 10.0, "help column {ci} too long");
    }
    // the cursor: on a key, or (a line with none) dimly round the line's keys
    let st = stops(app.shell.sound_on);
    if let Some(s) = st.get(app.help.cur.min(st.len() - 1)) {
        let x = XS[s.col];
        let shown = show_keys(s.key_text, keys);
        let busy = app.help.mode != crate::app::HelpMode::Browse;
        match s.tok {
            Some((o, _)) => {
                let px = x + c.measure(&shown[..o], Face::B12);
                let w = c.measure(&shown[o..o + 1], Face::B12);
                if busy { c.rect_a(px - 4.0, s.y - 11.0, w + 8.0, 22.0, col::SOLO, 0.25); }
                c.stroke_rect(px - 4.0, s.y - 11.0, w + 8.0, 22.0, if busy { col::SOLO } else { col::CYAN });
            }
            None => c.stroke_rect(x - 4.0, s.y - 11.0, c.measure(&shown, Face::B12) + 8.0, 22.0, col::BOX_DIM),
        }
    }
    let _ = PlayMode::ALL;
}

/// The help's controller page: an Xbox pad drawn in the middle, each button's job beside it with a line to it,
/// the face buttons in their own colours.
pub(super) fn draw_help_pad(c: &mut Canvas) {
    const BODY: Color = 0x1c1c1c; const PART: Color = 0x2c2c2c; const EDGE: Color = 0x4a4a4a; const LINK: Color = 0x3a3a3a;
    const GA: Color = 0x6cc06c; const RB_: Color = 0xe06a5c; const BX: Color = 0x5a9ae8; const YY: Color = 0xe8c84e;
    let (cx, cy) = (640.0f32, 330.0f32);
    // the body: two lobes, the grips under them, the middle between
    for (x, y, r) in [(cx - 140.0, cy - 10.0, 92.0), (cx + 140.0, cy - 10.0, 92.0), (cx - 190.0, cy + 70.0, 70.0), (cx + 190.0, cy + 70.0, 70.0)] { c.disc(x, y, r, BODY); }
    c.rect(cx - 140.0, cy - 102.0, 280.0, 160.0, BODY);
    c.rect(cx - 230.0, cy - 10.0, 460.0, 60.0, BODY);
    // shoulders and triggers on top
    let block = |c: &mut Canvas, x: f32, y: f32, w: f32, h: f32, t: &str| {
        c.rect(x, y, w, h, PART); c.stroke_rect(x, y, w, h, EDGE);
        c.text(t, x + w / 2.0, y + h / 2.0, Face::B11, col::TEXT, Align::Center);
    };
    let (lt, rt, lb, rb) = ((cx - 230.0, cy - 160.0), (cx + 150.0, cy - 160.0), (cx - 250.0, cy - 122.0), (cx + 130.0, cy - 122.0));
    block(c, lt.0, lt.1, 80.0, 28.0, "LT"); block(c, rt.0, rt.1, 80.0, 28.0, "RT");
    block(c, lb.0, lb.1, 120.0, 20.0, "LB"); block(c, rb.0, rb.1, 120.0, 20.0, "RB");
    // the sticks
    let stick = |c: &mut Canvas, x: f32, y: f32| { c.disc(x, y, 30.0, 0x101010); c.ring(x, y, 30.0, 2.0, EDGE); c.disc(x, y, 18.0, PART); };
    let (ls, rs) = ((cx - 150.0, cy - 30.0), (cx + 70.0, cy + 40.0));
    stick(c, ls.0, ls.1); stick(c, rs.0, rs.1);
    // the D-pad
    let dp = (cx - 70.0, cy + 40.0);
    c.rect(dp.0 - 11.0, dp.1 - 34.0, 22.0, 68.0, PART); c.rect(dp.0 - 34.0, dp.1 - 11.0, 68.0, 22.0, PART);
    for (ax, ay) in [(0.0, -26.0), (0.0, 26.0), (-26.0, 0.0), (26.0, 0.0)] { c.disc(dp.0 + ax, dp.1 + ay, 2.5, col::DIM); }
    // A B X Y
    let face = (cx + 150.0, cy - 30.0);
    let fb = [("Y", face.0, face.1 - 32.0, YY), ("X", face.0 - 32.0, face.1, BX), ("B", face.0 + 32.0, face.1, RB_), ("A", face.0, face.1 + 32.0, GA)];
    for (t, x, y, col_) in fb { c.disc(x, y, 15.0, col_); c.text(t, x, y, Face::B12, 0x101010, Align::Center); }
    // View, Share, Menu, the Xbox button
    let (vw, sh, mn) = ((cx - 40.0, cy - 40.0), (cx, cy - 8.0), (cx + 40.0, cy - 40.0));
    c.ring(cx, cy - 82.0, 15.0, 2.0, EDGE);
    for (x, y, r) in [(vw.0, vw.1, 9.0), (mn.0, mn.1, 9.0), (sh.0, sh.1, 7.0)] { c.disc(x, y, r, PART); c.ring(x, y, r, 1.5, EDGE); }

    // the labels: a name in bright (a face button in its colour), what it does under it, a line to the button
    let label = |c: &mut Canvas, x: f32, y: f32, right: bool, name: &str, nc: Color, lines: &[&str], to: (f32, f32)| {
        let al = if right { Align::Left } else { Align::Right };
        c.text(name, x, y, Face::B13, nc, al);
        for (i, l) in lines.iter().enumerate() { c.text(l, x, y + 17.0 + i as f32 * 16.0, Face::R12, col::DIM, al); }
        let lx = if right { x - 8.0 } else { x + 8.0 };
        c.line(lx, y, to.0, to.1, 1.0, LINK);
        c.disc(lx, y, 2.0, LINK);
        c.disc(to.0, to.1, 2.5, col::DIM);
    };
    let (lx, rx) = (360.0, 920.0);
    label(c, lx, 92.0, false, "LT", col::TEXT, &["tap: hear the note (ENTER)", "hold + D-pad: length", "A held: hear, the cursor stays"], (lt.0, lt.1 + 14.0));
    label(c, lx, 168.0, false, "LB", col::TEXT, &["tap: link the chord", "hold + D-pad: the pages", "held, then A B LT RT: the whole chord", "A held: degree 5"], (lb.0 + 30.0, lb.1 + 10.0));
    label(c, lx, 262.0, false, "LEFT STICK", col::TEXT, &["the song: ←→ pattern  ↑↓ view", "SOUNDS: ←→ page  ↑↓ sound", "Y held: ← start lock  → end lock", "A held: degrees ↓1 ←2 →3 ↑4", "press (L3): the sessions", "RB+L3: undo · VIEW+L3: redo"], (ls.0 - 30.0, ls.1));
    label(c, lx, 392.0, false, "D-PAD", col::TEXT, &["the cursor (held: repeats)"], (dp.0 - 34.0, dp.1));
    label(c, rx, 92.0, true, "RT", col::TEXT, &["hold + D-pad: nudge", "A held: tap flat / natural", "A held, RT held + ←→: semitones"], (rt.0 + 80.0, rt.1 + 14.0));
    label(c, rx, 184.0, true, "RB", col::TEXT, &["tap: the next layout", "hold + D-pad: move the column · A held: 6"], (rb.0 + 90.0, rb.1 + 10.0));
    label(c, rx, 240.0, true, "Y", YY, &["tap on an fx: the kinds map", "hold + ←→: the fx · ↑↓: next note (column)"], (fb[0].1 + 15.0, fb[0].2));
    label(c, rx, 300.0, true, "B", RB_, &["hold + D-pad: velocity · B then A: delete"], (fb[2].1 + 15.0, fb[2].2));
    label(c, rx, 342.0, true, "A", GA, &["tap: add a note · do it", "hold + ←→ scale step  ↑↓ octave"], (fb[3].1 + 15.0, fb[3].2));
    // X sits behind A: its line goes down past A, then across
    label(c, rx, 392.0, true, "X", BX, &["hold + D-pad: select"], (fb[1].1, 392.0));
    c.line(fb[1].1, fb[1].2 + 15.0, fb[1].1, 392.0, 1.0, LINK);
    c.disc(fb[1].1, fb[1].2 + 15.0, 2.5, col::DIM);
    label(c, rx, 450.0, true, "RIGHT STICK", col::TEXT, &["flick: ← mute  → solo", "↓ mute other views  ↑ all on", "press (R3): the score on / off", "VIEW+R3: the last action again", "R3 held + L3: quit"], (rs.0, rs.1 + 30.0));
    // the middle buttons: VIEW and MENU over the pad, SHARE under it, so no line crosses a part
    let mid = |c: &mut Canvas, x: f32, y: f32, name: &str, lines: &[&str], to: (f32, f32)| {
        c.text(name, x, y, Face::B13, col::TEXT, Align::Center);
        for (i, l) in lines.iter().enumerate() { c.text(l, x, y + 17.0 + i as f32 * 16.0, Face::R12, col::DIM, Align::Center); }
        let ly = if to.1 > y { y + 17.0 + lines.len() as f32 * 16.0 - 4.0 } else { y - 12.0 };
        c.line(x, ly, to.0, to.1, 1.0, LINK);
        c.disc(to.0, to.1, 2.5, col::DIM);
    };
    mid(c, 545.0, 84.0, "VIEW", &["tap: help, next page, files…", "hold + D-pad: the song", "+ MENU: the command menu"], (vw.0 - 4.0, vw.1 - 8.0));
    mid(c, 640.0, 560.0, "SHARE", &["edit step on / off", "held + right stick: its rows", "A held: degree 0"], (sh.0, sh.1 + 7.0));
    mid(c, 735.0, 84.0, "MENU", &["tap: play / stop", "A held: degree 7"], (mn.0 + 4.0, mn.1 - 8.0));
    c.text("combos (two buttons), the crosses and the command menu: the next page", 640.0, 680.0, Face::R12, 0x6a6a6a, Align::Center);
}

/// The help's controller combos page: in sections like the keyboard's.
pub(super) fn draw_help_combos(c: &mut Canvas, cols: &[&[crate::help::Sec]; 3]) {
    use crate::help::{KEY_W, LINE, TOP, XS};
    for (ci, secs) in cols.iter().enumerate() {
        let x = XS[ci];
        let right = if ci + 1 < XS.len() { XS[ci + 1] - 16.0 } else { W as f32 - 12.0 };
        let mut y = TOP + 6.0;
        for (title, lines) in secs.iter() {
            c.text(title, x, y, Face::B12, col::CYAN, Align::Left);
            c.rect(x, y + 10.0, right - x, 1.0, col::GUIDE);
            y += 24.0;
            for (k, d) in lines.iter() {
                if !k.is_empty() { c.text(k, x, y, Face::B12, col::TEXT, Align::Left); }
                c.text(d, x + if k.is_empty() { 0.0 } else { KEY_W }, y, Face::R12, col::DIM, Align::Left);
                debug_assert!(c.measure(k, Face::B12) <= KEY_W - 6.0, "pad help key too wide: {k}");
                debug_assert!(x + if k.is_empty() { 0.0 } else { KEY_W } + c.measure(d, Face::R12) <= right, "pad help text too wide: {d}");
                y += LINE;
            }
            y += 14.0;
        }
        debug_assert!(y - 14.0 <= H as f32 - 10.0, "pad help column {ci} too long");
    }
}

/// One section: its title over a line, then its lines (a key in the key column, or none: the text from the left).
#[allow(clippy::too_many_arguments)]
fn help_section(c: &mut Canvas, x: f32, right: f32, y: &mut f32, title: &str, title_col: Color, label: Option<&str>, lines: &[(&str, &str)]) {
    let tw = c.text(title, x, *y, Face::B12, title_col, Align::Left);
    if let Some(l) = label { c.text(l, x + tw + 10.0, *y, Face::B12, col::FX, Align::Left); }
    c.rect(x, *y + 10.0, right - x, 1.0, col::GUIDE);
    *y += 24.0;
    for (k, d) in lines {
        let dx = if k.is_empty() { 0.0 } else { crate::help::KEY_W };
        if !k.is_empty() { c.text(k, x, *y, Face::B12, col::TEXT, Align::Left); }
        c.text(d, x + dx, *y, Face::R12, if k.is_empty() && label.is_some() { col::TEXT } else { col::DIM }, Align::Left);
        debug_assert!(c.measure(k, Face::B12) <= crate::help::KEY_W - 6.0, "sound help key too wide: {k}");
        debug_assert!(x + dx + c.measure(d, Face::R12) <= right, "sound help text too wide: {d}");
        *y += crate::help::LINE;
    }
    *y += 14.0;
}

/// A built-in sound's own page (F on its SOUNDS page, pad: Y): what it is and how to put an articulation on a note
/// (left), then each of its articulations, by its label, in plain words (the two columns on the right).
pub(super) fn draw_sound_help(c: &mut Canvas, app: &App) {
    use crate::help::{sound_help, SOUND_HOW, TOP, XS};
    let s = app.help.sound;
    page_title(c, &format!("{} · ARTICULATIONS", s.to_uppercase()), 24.0, 28.0);
    let back = app.hint("{F} again or {ESC}: back to SOUNDS");
    c.text(&back, RIGHT, 28.0, Face::R12, col::DIM, Align::Right);
    let Some(h) = sound_help(s) else { return };
    let right = |ci: usize| if ci + 1 < XS.len() { XS[ci + 1] - 16.0 } else { W as f32 - 12.0 };
    let mut y = TOP + 6.0;
    let about: Vec<(&str, &str)> = h.about.iter().map(|l| ("", *l)).collect();
    help_section(c, XS[0], right(0), &mut y, &s.to_uppercase(), col::CYAN, None, &about);
    for (title, lines) in SOUND_HOW {
        let shown: Vec<String> = lines.iter().map(|(_, d)| app.hint(d)).collect();
        let lines: Vec<(&str, &str)> = lines.iter().zip(&shown).map(|((k, _), d)| (*k, d.as_str())).collect();
        help_section(c, XS[0], right(0), &mut y, title, col::CYAN, None, &lines);
    }
    debug_assert!(y - 14.0 <= H as f32 - 10.0, "sound help column 0 too long");
    // the articulations: the instrument's own list, half in each column
    let arts: Vec<u8> = (app.shell.sound_arts)(s).to_vec();
    let half = arts.len().div_ceil(2);
    for (ci, part) in arts.chunks(half.max(1)).enumerate().take(2) {
        let mut y = TOP + 6.0;
        for &a in part {
            let (label, name) = crate::sound::art(a as i32);
            let text: &[&str] = h.arts.iter().find(|(n, _)| *n == name).map_or(&[], |(_, t)| *t);
            let lines: Vec<(&str, &str)> = text.iter().map(|l| ("", *l)).collect();
            help_section(c, XS[ci + 1], right(ci + 1), &mut y, &name.to_uppercase(), col::CYAN, Some(label), &lines);
        }
        debug_assert!(y - 14.0 <= H as f32 - 10.0, "sound help column {} too long", ci + 1);
    }
}
