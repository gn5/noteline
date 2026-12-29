use super::*;

/// The tracks page: the VIEWS block's first line, its line height, a track row's height, and where the rows must end (above the piano).
const TRK_VIEWS_Y: f32 = 108.0;
const TRK_VIEW_H: f32 = 26.0;
const TRK_ROW_H: f32 = 28.0;
const TRK_END: f32 = 582.0;
/// How many view lines show (the views and the "+" line, five at most), the first track row's y, and how many
/// track rows fit: the app scrolls by it.
pub fn trk_geometry(app: &App) -> (usize, f32, usize) {
    let lines = (app.song.views().len() + 1).min(5);
    let top = TRK_VIEWS_Y + lines as f32 * TRK_VIEW_H + 14.0 + 32.0;
    (lines, top, ((TRK_END - top) / TRK_ROW_H) as usize + 1)
}


/// A length (% of a whole note) in 16ths: 1/16 1/8 1/4 (a beat) 1/2 1, else n/16.
pub(super) fn len_label(len: f64) -> String {
    let n = (len / 6.25 * 100.0).round() / 100.0;
    match n { 1.0 => "1/16".into(), 2.0 => "1/8".into(), 4.0 => "1/4".into(), 8.0 => "1/2".into(), 16.0 => "1".into(),
        x if x.fract() == 0.0 => format!("{x}/16"), x => format!("{x:.1}/16") }
}

/// An Audio Unit channel's instrument name, upper case, short enough for the SOUNDS list.
pub(super) fn inst_name(app: &App, ch: u8) -> String {
    if let Some(k) = crate::rig::rig_of(ch) { return crate::rig::KINDS[k].name.into(); }
    let n = app.chain(ch).and_then(|c| c.first()).map_or("AU".to_string(), |p| p.name.to_uppercase());
    n.chars().take(14).collect()
}

/// A list's row of an effect (`s` its place in channel `ch`'s chain), or the one that adds one (`ADD_FX`): SOUNDS, the rigs.
pub(super) fn fx_row(c: &mut Canvas, app: &App, ch: u8, s: usize, y: f32, here: bool, box_col: Color) {
    let colour = ch_colour(ch);
    if s == crate::app::ADD_FX {
        // on the row: the effect ←→ chose, D puts it in
        let pick = app.shell.au_effects.get(app.snd.fx_pick).filter(|_| here).map(|(_, n)| n.strip_prefix("Valhalla").unwrap_or(n).to_uppercase());
        match pick {
            Some(nm) => {
                c.text("+", 52.0, y, Face::R12, col::CYAN, Align::Left);
                let nm = clip_text(c, &nm, Face::B12, 118.0);
                c.text(&nm, 64.0, y, Face::B12, col::CYAN, Align::Left);
                c.text("←→", 202.0, y, Face::R12, col::DIM, Align::Right);
            }
            None => { c.text("+ effect", 52.0, y, Face::R12, if here { col::CYAN } else { col::DIM }, Align::Left); }
        }
        if here { c.stroke_rect(46.0, y - 10.0, 160.0, 20.0, box_col); c.pop_at = Some((46.0, 206.0, y)); }
        return;
    }
    let p = app.chain(ch).and_then(|c| c.get(s));
    let nm = p.map_or(String::new(), |p| p.name.strip_prefix("Valhalla").unwrap_or(&p.name).to_uppercase());
    let nm = clip_text(c, &nm, Face::B12, 130.0);
    c.bar(40.0, y - 1.0, 6.0, 2.0, colour);
    c.text(&nm, 52.0, y, Face::B12, if here { col::TEXT } else { col::DIM }, Align::Left);
    switch(c, 196.0, y, p.is_some_and(|p| !p.bypass), colour);
    if here { c.stroke_rect(46.0, y - 10.0, 160.0, 20.0, box_col); if app.snd.param.is_none() { c.pop_at = Some((46.0, 206.0, y)); } }
}

/// The SOUNDS page on an Audio Unit channel: its plugins side by side (instrument first), each with PRESET (its factory
/// presets) and then all its settings, a window of them following the cursor. Values as the plugin reports its range
/// (most 0–1); one the song sets is bright, the others (the preset's) dim.
pub(super) fn draw_au(c: &mut Canvas, app: &App, ch: u8) {
    const ROWS: usize = 17;
    let chain: Vec<crate::model::Plug> = app.chain(ch).map_or(vec![], |c| c.iter().take(1).filter(|p| p.is_instrument()).cloned().collect());
    let colour = ch_colour(ch);
    let n = chain.len().clamp(1, 4);
    let (x0, cw) = (250.0, (right(c) - 250.0) / n as f32);
    let vw = cw - 30.0;
    let in_grid = app.snd.param.is_some();
    // four units at a time: past the fourth they scroll with the cursor
    let first_u = if in_grid { app.snd.au.0.saturating_sub(3) } else { 0 };
    // Pianoteq: its piano page is one key away
    if app.pianoteq_here() {
        let hint = app.hint("{F} piano guide: tempo · pedal · re-pedal · rolled chords · crescendo");
        c.text(&hint, x0, 56.0, Face::R12, col::CYAN, Align::Left);
    }
    if chain.len() > 4 { c.text(&format!("{}–{} of {}", first_u + 1, (first_u + 4).min(chain.len()), chain.len()), right(c), 56.0, Face::R12, col::DIM, Align::Right); }
    for (u, plug) in chain.iter().enumerate().skip(first_u).take(4) {
        let x = x0 + (u - first_u) as f32 * cw;
        let here = in_grid && app.snd.au.0 == u;
        let name = clip_text(c, &plug.name.to_uppercase(), Face::B12, vw - 100.0);   // room for its ON dot, WINDOW and the count
        let w = c.text(&name, x, 80.0, Face::B12, if here { col::TEXT } else { colour }, Align::Left);
        if app.shell.au_open == Some((ch, u)) { c.text("WINDOW", x + w + 12.0, 80.0, Face::R12, col::CYAN, Align::Left); }
        let Some(info) = app.shell.au_info.get(&plug.id) else {
            c.text("loading… (or not installed here)", x, 108.0, Face::R12, col::DIM, Align::Left);
            continue;
        };
        let head = plug.head_rows();
        let total = info.params.len() + head;
        let cur = if here { app.snd.au.1.min(total - 1) } else { 0 };
        let first = cur.saturating_sub(ROWS / 2).min(total.saturating_sub(ROWS));
        if total > ROWS + head { c.text(&format!("{}/{}", (cur + 1).saturating_sub(head).max(1), total - head), x + vw, 80.0, Face::R12, col::DIM, Align::Right); }
        if head > 1 { switch(c, x + w + 18.0, 80.0, !plug.bypass, colour); }   // an effect: on or off
        for (k, row) in (first..total.min(first + ROWS)).enumerate() {
            let y = 108.0 + k as f32 * 24.0;
            let on = here && row == cur;
            let (label, value, set, frac) = if row + 1 < head {
                ("ON".to_string(), if plug.bypass { "off".to_string() } else { "on".to_string() }, plug.bypass, None)
            } else if row + 1 == head {
                let name = app.au_preset_name(ch, u);
                ("PRESET".to_string(), name, plug.preset.is_some(), None)
            } else {
                let p = &info.params[row - head];
                let v = app.au_value(ch, u, row - head);
                let set = plug.params.iter().any(|(k, _)| *k == p.name);
                let txt = if (p.max - p.min).abs() <= 1.0 { format!("{v:.2}") } else if (p.max - p.min).abs() <= 100.0 { format!("{v:.1}") } else { format!("{v:.0}") };
                let f = if p.max > p.min { ((v - p.min) / (p.max - p.min)).clamp(0.0, 1.0) } else { 0.0 };
                (p.name.to_uppercase(), txt, set, Some(f))
            };
            let vc = if set { col::TEXT } else { col::DIM };
            let value = clip_text(c, &value, Face::B13, vw * 0.65);   // a long preset name leaves its label some room
            let w = if row + 1 < head { switch(c, x + vw, y, !plug.bypass, colour) } else { c.text(&value, x + vw, y, Face::B13, vc, Align::Right) };
            // the name, cut to the room left of the value
            let locked = row >= head && app.plug_locked(ch, u, row - head);
            let room = vw - w - 12.0 - if locked { super::aufx::LOCK_W } else { 0.0 };
            let mut l = label.clone();
            while l.len() > 1 && c.measure(&l, Face::R12) > room { l.pop(); }
            let lw = c.text(&l, x, y, Face::R12, col::DIM, Align::Left);
            if locked { super::aufx::lock_icon(c, x + lw + 5.0, y, col::LOCK); }
            if let Some(f) = frac {
                c.bar(x, y + 11.0, vw, 1.0, col::GUIDE);
                c.bar(x, y + 10.5, vw * f, 2.0, colour);
            }
            if on {
                c.pop_at = Some((x - 6.0, x + vw + 6.0, y));
                if app.is_held(Act::Edit) { c.bar_a(x - 6.0, y - 11.0, vw + 12.0, 25.0, col::CYAN, 0.15); }
                c.stroke_rect(x - 6.0, y - 11.0, vw + 12.0, 25.0, col::CYAN);
            }
        }
    }
}

/// A notes track's SOUND on the tracks page: its channel's Audio Unit instrument, else its built-in sound.
pub(super) fn sound_name(app: &App, i: usize) -> String {
    let t = &app.song.tracks[i];
    match app.chain(t.ch).and_then(|c| c.first()).filter(|p| p.is_instrument()) {
        Some(p) => p.name.clone(),
        None => SOUNDS[t.sound as usize % SOUNDS.len()].to_string(),
    }
}
/// Its channel's Audio Unit effects, "—" for none (or without an instrument to follow).
pub(super) fn au_fx_name(app: &App, i: usize) -> String {
    let ch = app.song.tracks[i].ch;
    let fx: Vec<&str> = app.chain(ch).filter(|c| c.first().is_some_and(|p| p.is_instrument()))
        .map(|c| c.iter().skip(1).map(|p| p.name.as_str()).collect()).unwrap_or_default();
    if fx.is_empty() { "—".into() } else { fx.join(" + ") }
}

/// The tracks page: a row per column with its MIDI channel, scale and root.
/// The files page: SAVE / SAVE AS NEW / NEW SONG / EXPORT MIDI, then the folder: folders first, then
/// songs, newest first (S: A–Z, numbers in number order).
/// The SETUP page (Alt+8, standalone app): the shell's settings in groups, one a line; on the right
/// what runs now and the audio callback's CPU load.
pub(super) fn draw_setup(c: &mut Canvas, app: &App) {
    page_title(c, "SETUP", 24.0, 36.0);
    c.text(&app.hint("{TAB} or {ESC}: back to the pattern"), right(c), 36.0, Face::R12, col::DIM, Align::Right);
    let Some(s) = app.setup.as_ref() else { return };
    let (lx, vx) = (40.0, 230.0);
    let mut y = 80.0;
    let mut group = "";
    // closer together when several instruments are plugged in: all above the piano
    let groups = s.rows.windows(2).filter(|w| w[0].group != w[1].group).count() as f32 + 1.0;
    let step = ((580.0 - 80.0 - groups * 32.0 - (groups - 1.0) * 14.0) / s.rows.len().max(1) as f32).clamp(20.0, 30.0);
    for (i, r) in s.rows.iter().enumerate() {
        if r.group != group {
            if !group.is_empty() { y += 14.0; }
            group = r.group;
            c.text(group, 24.0, y, Face::B12, col::TEXT, Align::Left);
            y += 32.0;
        }
        let on = i == app.setup_row;
        let ear = s.ear(&r.key);
        if let Some(e) = ear {
            // an instrument: a light while it sends something, and what it sent last
            let fresh = e.fresh();
            c.disc(lx - 9.0, y, 3.0, if fresh { col::LOOP } else { 0x3a3a3a });
            if let Some(m) = e.last() { c.text(&crate::cue::msg_name(m), 622.0, y, Face::R12, if fresh { col::TEXT } else { col::DIM }, Align::Right); }
        }
        let label = clip_text(c, &r.label, Face::R12, vx - lx - 16.0);
        c.text(&label, lx, y, Face::R12, if ear.is_some() { col::TEXT } else { col::DIM }, Align::Left);
        if r.key == "cue" && app.player.cue.learning() {
            let w = c.text("touch it now…", vx, y, Face::B13, col::LOOP, Align::Left);
            c.stroke_rect(vx - 6.0, y - 11.0, w + 12.0, 22.0, col::LOOP);
            y += step;
            continue;
        }
        let v = clip_text(c, r.value(), Face::B13, 640.0 - vx - 80.0);   // a long device name stops short of NOW
        let v = v.as_str();
        let w = c.measure(v, Face::B13);
        c.text(v, vx, y, Face::B13, if on { col::TEXT } else { col::DIM }, Align::Left);
        if r.choices.len() > 1 && on { c.text(&format!("{} / {}", r.cur + 1, r.choices.len()), vx + w + 14.0, y, Face::R12, col::DIM, Align::Left); }
        if on {
            c.stroke_rect(vx - 6.0, y - 11.0, w + 12.0, 22.0, col::CYAN);
            c.pop_at = Some((vx - 6.0, vx + w + 6.0, y));
        }
        y += step;
    }
    // what runs now, and the CPU
    let rx = 640.0;
    let mut ry = 80.0;
    c.text("NOW", rx, ry, Face::B12, col::TEXT, Align::Left);
    ry += 32.0;
    // a line too long for the room left goes on to the next at a " · " (the audio line names the device latency last)
    let room = right(c) - rx;
    for line in &s.info {
        let mut cur = String::new();
        for part in line.split(" · ") {
            let part = clip_text(c, part, Face::R12, room);     // a piece longer than the room (a device name) is cut
            let part = part.as_str();
            let next = if cur.is_empty() { part.to_string() } else { format!("{cur} · {part}") };
            if !cur.is_empty() && c.measure(&next, Face::R12) > room {
                c.text(&cur, rx, ry, Face::R12, col::DIM, Align::Left); ry += 20.0;
                cur = part.to_string();
            } else { cur = next; }
        }
        c.text(&cur, rx, ry, Face::R12, col::DIM, Align::Left); ry += 24.0;
    }
    if let Some(cpu) = &s.cpu {
        let v = cpu.get().clamp(0.0, 1.0);
        ry += 6.0;
        c.text("CPU", rx, ry, Face::R12, col::DIM, Align::Left);
        let (bx, bw) = (rx + 50.0, 300.0);
        c.bar(bx, ry - 1.0, bw, 2.0, col::BOX_DIM);
        c.bar(bx, ry - 3.0, (bw * v).max(2.0), 6.0, if v > 0.7 { col::MUTE } else { col::CYAN });
        c.text(&format!("{:.0} %", v * 100.0), bx + bw + 12.0, ry, Face::B13, col::TEXT, Align::Left);
        ry += 24.0;
    }
    // the app: version, build date, commit
    if !s.about.is_empty() {
        ry += 30.0;
        c.text("APP", rx, ry, Face::B12, col::TEXT, Align::Left);
        ry += 32.0;
        for line in &s.about { c.text(line, rx, ry, Face::R12, col::DIM, Align::Left); ry += 24.0; }
    }
}

pub(super) fn draw_files(c: &mut Canvas, app: &App) {
    let f = &app.files;
    let rel = f.dir.strip_prefix(&f.root).map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    let top = f.root.file_name().map_or("songs".into(), |s| s.to_string_lossy().to_string());
    let here = if rel.is_empty() { top } else { format!("{top}/{rel}") };
    page_title(c, "FILES", 24.0, 36.0);
    c.text(&here, 92.0, 36.0, Face::R12, col::DIM, Align::Left);
    let room = right(c) - 92.0 - c.measure(&here, Face::R12) - 30.0;   // never over the folder's name
    c.text(&clip_text(c, &format!("song: {}{}", f.name(), if f.dirty { " *" } else { "" }), Face::B12, room), right(c), 36.0, Face::B12, if f.dirty { col::LEN } else { col::TEXT }, Align::Right);
    let row_h = 24.0;
    let cursor = |c: &mut Canvas, y: f32, x: f32, w: f32| c.stroke_rect(x - 6.0, y - 11.0, w + 12.0, 22.0, col::CYAN);
    // the actions, on one line
    let labels = ["SAVE", "SAVE AS NEW", "NEW SONG", "EXPORT MIDI"];
    let mut x = 40.0;
    for (i, l) in labels.iter().enumerate() {
        let w = c.text(l, x, 76.0, Face::B13, if f.cur == i { col::TEXT } else { col::DIM }, Align::Left);
        if f.cur == i { cursor(c, 76.0, x, w); }
        x += w + 40.0;
    }
    let (xn, xm, xb, xs, xp, xc) = (60.0, 520.0, 700.0, 780.0, 860.0, 940.0);
    let hy = 116.0;
    c.text(if f.sort == Sort::Recent { "NAME · newest first (S: A–Z)" } else { "NAME · A–Z (S: newest first)" }, xn, hy, Face::R12, col::DIM, Align::Left);
    for (h, x) in [("SAVED", xm), ("BPM", xb), ("SLOTS", xs), ("PATS", xp), ("COLS", xc)] { c.text(h, x, hy, Face::R12, col::DIM, Align::Left); }
    c.bar(40.0, hy + 12.0, right(c) - 40.0, 1.0, col::GUIDE);
    let y0 = hy + 34.0;
    let fit = ((580.0 - y0) / row_h) as usize;
    let sel = f.cur.checked_sub(FILE_ACTIONS.len());
    let first = sel.map_or(0, |s| (s + 1).saturating_sub(fit)).min(f.entries.len().saturating_sub(fit));
    if f.entries.is_empty() { c.text("no songs here yet · SAVE puts this one here", xn, y0, Face::R13, col::FAINT, Align::Left); }
    let now = std::time::SystemTime::now();
    for (i, e) in f.entries.iter().enumerate().skip(first).take(fit) {
        let y = y0 + (i - first) as f32 * row_h;
        let on = sel == Some(i);
        let current = f.file.as_ref() == Some(&e.path);
        if current { c.text("▶", 40.0, y, Face::R12, col::CYAN, Align::Left); }
        let (name, colr) = match e.kind {
            EntryKind::Up => ("..  (up)".to_string(), col::DIM),
            EntryKind::Folder => (format!("{}/", e.name), col::QUARTER),
            EntryKind::Song => (e.name.clone(), if e.info.is_some() || !e.read { col::TEXT } else { col::FAINT }),
        };
        match (&f.rename, on) {
            (Some((chars, pos)), true) => {
                // the name being edited: one box per character, the cursor's lit
                let cw = c.measure("M", Face::B13);
                for (k, ch) in chars.iter().enumerate() {
                    let cx = xn + k as f32 * cw;
                    if k == *pos { c.bar_a(cx - 1.0, y - 10.0, cw + 2.0, 20.0, col::CYAN, 0.3); }
                    c.text(&ch.to_string(), cx, y, Face::B13, col::TEXT, Align::Left);
                }
                c.stroke_rect(xn - 6.0, y - 11.0, chars.len() as f32 * cw + 12.0, 22.0, col::CYAN);
            }
            _ => {
                let name = clip_text(c, &name, Face::B13, xm - xn - 16.0);   // never over SAVED
                let w = c.text(&name, xn, y, Face::B13, colr, Align::Left);
                if on { cursor(c, y, xn, w); }
            }
        }
        if e.kind == EntryKind::Song {
            c.text(&library::age(e.modified, now), xm, y, Face::R13, col::DIM, Align::Left);
            match &e.info {
                Some(s) => for (v, x) in [(format!("{:.0}", s.bpm), xb), (s.slots.to_string(), xs), (s.patterns.to_string(), xp), (s.columns.to_string(), xc)] {
                    c.text(&v, x, y, Face::R13, col::DIM, Align::Left);
                },
                None if !e.read => {}                        // (coming in: `library::Reading`)
                None => { c.text("not a song", xb, y, Face::R13, col::FAINT, Align::Left); }
            }
        }
    }
    if first > 0 { c.text("↑ more", right(c), y0, Face::R12, col::FAINT, Align::Right); }
    if first + fit < f.entries.len() { c.text("↓ more", right(c), y0 + (fit - 1) as f32 * row_h, Face::R12, col::FAINT, Align::Right); }
    if !f.msg.is_empty() { c.text(&f.msg, 40.0, 588.0, Face::B12, col::FX, Align::Left); }
}

pub(super) fn draw_tracks(c: &mut Canvas, app: &App) {
    page_title(c, "TRACKS", 24.0, 36.0);
    c.text(&app.hint("{TAB} or {ESC}: back to the pattern"), right(c), 36.0, Face::R12, col::DIM, Align::Right);
    let (lines, top, rows) = app.trk_geometry();
    // the views, above the tracks: each one's columns in screen order (Shift+V cycles them in the pattern)
    let views = app.song.views();
    let nv = views.len();
    c.text("VIEW", 40.0, 80.0, Face::R12, col::DIM, Align::Left);
    c.text(&app.hint("COLUMNS ON SCREEN TOGETHER · {I} {O} IN THE PATTERN").to_uppercase(), 110.0, 80.0, Face::R12, col::DIM, Align::Left);
    let slot_x = |k: usize| 110.0 + k as f32 * 48.0;
    #[allow(clippy::needless_range_loop)]                    // one past the views: the "+" line
    for li in app.trk.vfirst..(app.trk.vfirst + lines).min(nv + 1) {
        let y = TRK_VIEWS_Y + (li - app.trk.vfirst) as f32 * TRK_VIEW_H;
        let here = |k: usize| app.trk.view == Some((li, k));
        if li == nv {
            c.text("+", 40.0, y, Face::R14, if here(0) { col::TEXT } else { col::FAINT }, Align::Left);
            if here(0) { c.stroke_rect(34.0, y - 11.0, 20.0, 22.0, col::CYAN); }
            continue;
        }
        c.text(&(li + 1).to_string(), 40.0, y, Face::B13, if li == app.view.min(nv - 1) { col::TEXT } else { col::DIM }, Align::Left);
        for (k, &vi) in views[li].iter().enumerate() {
            let x = slot_x(k);
            c.bar(x - 8.0, y - 7.0, 3.0, 14.0, track_color(app, vi));
            let w = c.text(&(vi + 1).to_string(), x, y, Face::B13, col::TEXT, Align::Left);
            if here(k) {
                c.pop_at = Some((x - 12.0, x + w + 5.0, y));
                if app.is_held(Act::Edit) || app.is_held(Act::MoveCol) { c.bar_a(x - 12.0, y - 10.0, w + 17.0, 20.0, col::CYAN, 0.15); }
                c.stroke_rect(x - 12.0, y - 11.0, w + 17.0, 22.0, col::CYAN);
            }
        }
        let len = views[li].len();
        if len < crate::model::VIEW_COLS {
            let x = slot_x(len);
            c.text("+", x, y, Face::R14, if here(len) { col::TEXT } else { col::FAINT }, Align::Left);
            if here(len) { c.stroke_rect(x - 6.0, y - 11.0, 20.0, 22.0, col::CYAN); }
        }
    }
    if nv + 1 > lines { c.text(&format!("{}–{} of {nv}", app.trk.vfirst + 1, (app.trk.vfirst + lines).min(nv)), right(c), 80.0, Face::R12, col::DIM, Align::Right); }
    // the tracks
    let all = [(TrkField::Name, "NAME", 90.0), (TrkField::Kind, "TYPE", 200.0), (TrkField::Ch, "MIDI CH", 290.0), (TrkField::Scale, "SCALE", 390.0), (TrkField::Root, "ROOT", 520.0), (TrkField::Cc, "CC", 580.0), (TrkField::Vel, "VEL", 630.0), (TrkField::Len, "LEN", 690.0), (TrkField::Sound, "SOUND", 760.0), (TrkField::Fx, "AU FX", 930.0)];
    let fields = &all[..app.trk_fields()];   // SOUND only in a build with the sound engine, AU FX only with Audio Units
    let head = top - 32.0;
    c.text("COL", 40.0, head, Face::R12, col::DIM, Align::Left);
    for (_, h, x) in fields.iter().copied() { c.text(h, x, head, Face::R12, col::DIM, Align::Left); }
    let n = app.song.tracks.len();
    let entries = n + usize::from(n < MAX_TRACKS);
    if entries > rows { c.text(&format!("{}–{} of {n}", app.trk.first + 1, (app.trk.first + rows).min(n)), right(c), head, Face::R12, col::DIM, Align::Right); }
    let on_tracks = app.trk.view.is_none();
    let y_row = |i: usize| top + (i - app.trk.first) as f32 * TRK_ROW_H;
    for i in app.trk.first..(app.trk.first + rows).min(n) {
        let t = &app.song.tracks[i];
        let y = y_row(i);
        c.bar(24.0, y - 8.0, 4.0, 16.0, track_color(app, i));
        c.text(&(i + 1).to_string(), 40.0, y, Face::B13, if i == app.trk.cur && on_tracks { col::TEXT } else { col::DIM }, Align::Left);
        let dash = || "—".to_string();
        let (notes, cc) = (!t.points(), t.cc());
        let values = [app.song.track_name(i), if notes { "notes".into() } else if t.is_tempo() { "tempo".into() } else { "CC".into() }, (t.ch + 1).to_string(),
            if notes { SCALES[t.scale].0.to_string() } else { dash() }, if notes { ROOTS[t.root as usize].to_string() } else { dash() },
            cc.map_or_else(dash, |n| n.to_string()), if notes { t.vel.to_string() } else { dash() }, if notes { len_label(t.len) } else { dash() },
            if notes { sound_name(app, i) }
                else { app.cc_target(i).map_or_else(dash, |(s, p)| format!("→ {s} {}", crate::sound::long_name(p))) },   // a CC column: what it drives
            if notes { au_fx_name(app, i) } else { dash() }];
        for (fi, ((f, _, x), v)) in fields.iter().zip(values).enumerate() {
            // never into the next column (a long plugin name, an AU FX chain): cut with "…"
            let room = fields.get(fi + 1).map_or(right(c), |n| n.2) - x - 14.0;
            let v = if *f == TrkField::Name { v } else { clip_text(c, &v, Face::B13, room) };
            // the name being edited: a box per letter, the cursor's lit (as a file's name on the files page)
            if let (TrkField::Name, true, Some((chars, pos))) = (*f, i == app.trk.cur && on_tracks, &app.trk.name) {
                let cw = c.measure("M", Face::B13);
                for (k, ch) in chars.iter().enumerate() {
                    let cx = x + k as f32 * cw;
                    if k == *pos { c.bar_a(cx - 1.0, y - 10.0, cw + 2.0, 20.0, col::CYAN, 0.3); }
                    c.text(&ch.to_string(), cx, y, Face::B13, col::TEXT, Align::Left);
                }
                c.stroke_rect(x - 4.0, y - 11.0, chars.len() as f32 * cw + 9.0, 22.0, col::CYAN);
                continue;
            }
            // an automatic name dim, its own bright
            let colr = if *f == TrkField::Name && t.name.is_empty() { col::DIM } else { col::TEXT };
            // the kind: its picture first (a note head, a CC curve)
            let ix = if *f == TrkField::Kind { pick_icon(c, &v, *x, y, colr).map_or(0.0, |w| w + 8.0) } else { 0.0 };
            let w = ix + c.text(&v, *x + ix, y, Face::B13, colr, Align::Left);
            if i == app.trk.cur && app.trk.field == *f && on_tracks {
                c.pop_at = Some((x - 4.0, x + w + 5.0, y));
                if app.is_held(Act::Edit) || app.is_held(Act::MoveCol) { c.bar_a(x - 4.0, y - 10.0, w + 8.0, 20.0, col::CYAN, 0.15); }
                c.stroke_rect(x - 4.0, y - 11.0, w + 9.0, 22.0, col::CYAN);
            }
        }
    }
    if n < MAX_TRACKS && n < app.trk.first + rows {
        let y = y_row(n);
        let on = app.trk.cur == n && on_tracks;
        c.text("+", 40.0, y, Face::R14, if on { col::TEXT } else { col::FAINT }, Align::Left);
        if on { c.stroke_rect(34.0, y - 11.0, 20.0, 22.0, col::CYAN); }
    }
}

/// The SOUNDS page: the instruments (channels playing a built-in sound, then the master) on the left,
/// the one under the cursor's settings on the right, in groups side by side.
pub(super) fn draw_sounds(c: &mut Canvas, app: &App) {
    use crate::sound::{groups, instruments, value};
    page_title(c, "SOUNDS", 24.0, 36.0);
    c.text(&app.hint("{TAB} or {ESC}: back to the pattern"), right(c), 36.0, Face::R12, col::DIM, Align::Right);
    let list = instruments(&app.song);
    let cur = app.snd.inst.min(list.len() - 1);
    let on_list = app.snd.param.is_none();
    c.text("INSTRUMENT", 24.0, 80.0, Face::R12, col::DIM, Align::Left);
    // a row per instrument and per effect under it (and the row that adds one): 30 px a row, closer when they
    // wouldn't fit above the piano (16 channels and the master: 17 rows)
    let rows = app.snd_rows();
    let step = if rows.len() > 1 { (30.0f32).min((566.0 - 112.0 - 14.0) / (rows.len() - 1) as f32) } else { 30.0 };
    let fx_step = step.min(24.0);
    let mut y = 112.0 - step;
    for (i, plug) in &rows {
        let (ch, name) = list[*i];
        let master = ch == MASTER_CH;
        y += if plug.is_some() { fx_step } else { step } + if master && plug.is_none() { 14.0 } else { 0.0 };
        let here = *i == cur && (*plug == app.snd.plug || plug.is_none() && app.snd.plug.is_some_and(|s| s != crate::app::ADD_FX) && app.plug_here().is_none());
        let colour = ch_colour(ch);
        let box_col = if on_list { col::CYAN } else { col::BOX_DIM };
        match plug {
            None => {
                if !master { c.bar(24.0, y - 8.0, 4.0, 16.0, colour); }
                let shown = if name == crate::sound::AU { inst_name(app, ch) } else { name.to_uppercase() };
                let w = c.text(&shown, 40.0, y, Face::B13, if here || (*i == cur && app.snd.plug.is_some()) { col::TEXT } else { col::DIM }, Align::Left);
                if !master { c.text(&format!("ch {}", ch + 1), 196.0, y, Face::R12, col::DIM, Align::Right); }
                if here { c.stroke_rect(34.0, y - 11.0, if master { w + 12.0 } else { 172.0 }, 22.0, box_col); }
            }
            Some(s) => fx_row(c, app, ch, *s, y, here, box_col),
        }
    }
    if list.len() == 1 && rows.len() == 1 {
        c.text("No column plays a built-in sound yet:", 24.0, 200.0, Face::R12, col::DIM, Align::Left);
        c.text(&app.hint("pick one under SOUND on the tracks page ({F}+4)."), 24.0, 220.0, Face::R12, col::DIM, Align::Left);
    }
    // an effect's own page (the add row: what it puts in)
    if let Some(s) = app.snd.plug.filter(|s| *s == crate::app::ADD_FX || app.plug_here().is_some()) { return super::aufx::draw_plug(c, app, list[cur].0, s); }
    // the settings, a few groups to a line
    let (ch, name, params) = app.snd_current();
    if name == crate::sound::AU { return draw_au(c, app, ch); }
    let colour = ch_colour(ch);
    let gs = groups(params);
    let x0 = 250.0;
    // its articulations explained: one key away
    if app.sound_help_here().is_some() {
        let hint = app.hint("{F} its articulations: what each does, how to use them");
        c.text(&hint, x0, 56.0, Face::R12, col::CYAN, Align::Left);
    }
    // the TEST line: the note ENTER / G plays (pad: LT held) and its velocity, ↑ from the settings' top row
    if ch < 16 {
        let (tn, tv) = app.snd.test.get(&ch).copied().unwrap_or((None, crate::app::TEST_VEL));
        let note = tn.or(crate::app::snd_auto_note(params, app.snd.param));
        let name = note.map_or("-".to_string(), |n| {
            let s = note_name(n as i32);
            if crate::sound::by_note(params) { format!("{s} {}", crate::sound::DRUM_KINDS[n as usize % 12]) } else { s }
        });
        // the third: what ENTER plays, the test note or the pattern's row at its cursor (then the note and VEL go grey)
        let pat = app.snd.from_pattern;
        let fields = [("TEST NOTE", name, tn.is_some() && !pat, 200.0), ("VEL", tv.to_string(), tv != crate::app::TEST_VEL && !pat, 80.0),
                      ("PLAYS", if pat { "pattern".to_string() } else { "test note".to_string() }, pat, 150.0)];
        let mut x = x0;
        for (i, (label, v, set, w)) in fields.into_iter().enumerate() {
            let lw = c.text(label, x, 36.0, Face::R12, col::DIM, Align::Left);
            if i == 0 && tn.is_none() { c.text("auto", x + lw + 8.0, 36.0, Face::R12, col::DIM, Align::Left); }
            let vc = if i == 2 && pat { col::CYAN } else if set { col::TEXT } else { col::DIM };
            c.text(&v, x + w, 36.0, Face::B13, vc, Align::Right);
            if app.snd.test_at == Some(i) {
                if app.is_held(Act::Edit) { c.bar_a(x - 6.0, 25.0, w + 12.0, 25.0, col::CYAN, 0.15); }
                c.stroke_rect(x - 6.0, 25.0, w + 12.0, 25.0, col::CYAN);
            }
            x += w + 36.0;
        }
    }
    // the multisample browser (D tapped on MULTI) over the settings
    if name == "multi" && app.snd.browse.as_ref().is_some_and(|b| b.ch == ch) { return super::multi::draw_browse(c, app, x0, colour); }
    // more lines than fit: pages of them, the cursor's shown, the others named top right
    // (the same pages the app watches the live drawings of: `App::live_shown`)
    use crate::sound::Slot;
    let spot = app.snd_spot();
    let (lines, pages, page) = crate::sound::sound_pages(params, spot);
    // (the last page: the signal flow, `flow`)
    let n_set = pages.last().map_or(1, |p| p + 1);
    let n_pages = n_set + 1;
    let flow_on = app.snd.flow.is_some();
    let page = if flow_on { n_set } else { page };
    let names = |pg: usize| lines.iter().zip(&pages).filter(|(_, p)| **p == pg)
        .flat_map(|(l, _)| l.slots.iter().filter_map(|s| match s { Slot::Group(g) => Some(gs[*g].0), _ => None })).collect::<Vec<_>>();
    // the next page's groups (else the one before), first … last
    let other = if page + 1 == n_set { "↓ SIGNAL FLOW".to_string() } else {
        let (arrow, n) = if page + 1 < n_set { ("↓", names(page + 1)) } else { ("↑", names(page - 1)) };
        match n[..] { [] => String::new(), [one] => format!("{arrow} {one}"), [a, .., z] => format!("{arrow} {a} … {z}") }
    };
    let title = if flow_on { "SIGNAL FLOW   ".to_string() } else { String::new() };
    c.text(&format!("{title}page {}/{}   {other}", page + 1, n_pages), right(c), 56.0, Face::R12, if flow_on { col::TEXT } else { col::DIM }, Align::Right);
    // the engine's live values, for this channel only (one it watched before may still be in them)
    let live = app.shell.meters.live.read_for(ch);
    if flow_on { return super::flow::draw_flow(c, app, ch, params, &live); }
    // what each LFO and envelope moves, and by how much now (only those on the page shown are watched, so live)
    let hits: Vec<Hit> = if ch < 16 { gs.iter().enumerate().filter(|(_, (g, _))| crate::sound::SOURCES.contains(g)).filter_map(|(src, (g, idx))| {
        let t = app.snd_target(src)?;
        let depth = idx.iter().map(|i| &params[*i]).find(|p| p.key.ends_with("_depth")).map_or(0.0, |p| value(&app.song, ch, name, p) / 100.0);
        let kind = crate::sound::LIVE_GROUPS.iter().position(|l| l == g)?;
        Some(Hit { src, tag: short_source(g), t, m: crate::sound::source_mod(kind, &live, depth) })
    }).collect() } else { vec![] };
    let rc = RowCtx { ch, name, params, colour, drums: crate::sound::by_note(params), hits: &hits };
    let mut gy = crate::sound::SND_TOP;
    // the slot with the cursor, if its group has a drawing: where it is, for the big one while a setting is changed
    let mut zoom: Option<(f32, f32, f32, usize, usize, usize, Color)> = None;
    // the multi sound's SAMPLE / LOOP group with the cursor: where, for the sample editor
    let mut mzoom: Option<(f32, f32, f32, usize, usize, Color)> = None;
    for (li, line) in lines.iter().enumerate() {
        if pages[li] != page { continue; }
        let cw = (right(c) - x0) / line.cols as f32;
        let vw = cw - if line.cols > 4 { 18.0 } else { 30.0 };
        for (k, sl) in line.slots.iter().enumerate() {
            let x = x0 + k as f32 * cw;
            let here = spot == Some(*sl);
            let g = match *sl {
                Slot::Group(g) => g,
                Slot::Target(src) => { draw_target(c, app, &rc, src, x, gy, vw, here); continue; }
            };
            let (g, idx) = (gs[g].0, &gs[g].1);
            // a drum's group in its lane colour (as on the drum grid)
            let gc = crate::sound::drum_group(g).filter(|_| rc.drums).map_or(colour, |k| DRUM_COLORS[k]);
            let gw = c.text(g, x, gy, Face::B12, if here { col::TEXT } else { gc }, Align::Left);
            // an effect with an ON switch: on or off, by its name
            let on = &params[idx[0]];
            if crate::sound::is_on_switch(on) { switch(c, x + gw + 18.0, gy, value(&app.song, ch, name, on) >= 0.5, gc); }
            // the drums: the note each one is on (as typed in a column: degree, octave)
            // (the group's first setting that plays a note: the kit's PRESET plays none)
            let first_note = idx.iter().map(|&i| params[i].note).find(|n| *n > 0).unwrap_or(0);
            // only the group that note plays (AMP, MIX carry a test note but play none of their own)
            let owns = crate::sound::param_for_note(params, first_note as i32).is_some_and(|i| idx.contains(&i));
            let tag = rc.drums && first_note > 0 && owns;
            if tag { note_tag(c, x + gw + 8.0, gy, first_note); }
            // the multi sound: the sample by SAMPLE, the key zones by PLAY
            if rc.name == "multi" && matches!(g, "SAMPLE" | "LOOP" | "PLAY") {
                let (dx, dw) = (x + gw + 14.0, vw - gw - 14.0);
                let r = viz::Rect { x: dx, y: gy - 8.0, w: dw, h: if g == "PLAY" { 14.0 } else { 16.0 } };
                if g == "PLAY" { super::multi::play_drawing(c, app, ch, params, r, gc) } else { super::multi::group_drawing(c, app, ch, params, g, r, gc) }
                if here && g != "PLAY" { mzoom = Some((x, gy, cw, k, line.cols, gc)); }
            }
            // what moves (an LFO, an envelope, a sweep): its drawing, with a dot where the sound is in it now
            if let (Some(kind), true) = (crate::sound::LIVE_GROUPS.iter().position(|l| *l == g), ch <= MASTER_CH) {
                let room = vw - gw - if crate::sound::is_on_switch(on) { 40.0 } else { 16.0 } - if tag { 34.0 } else { 0.0 };
                let w = viz::width(kind, room);
                let r = viz::Rect { x: x + vw - w, y: gy - viz::LIVE_H / 2.0, w, h: viz::LIVE_H };
                viz::draw(c, &viz::Viz { app, ch, name, params, gc, live: &live, big: false, edit: None, over: None }, kind, r);
                if here { zoom = Some((x, gy, cw, k, line.cols, kind, gc)); }
            }
            for (r, &pi) in idx.iter().enumerate() {
                setting_row(c, app, &rc, x, gy + 28.0 + r as f32 * 24.0, vw, pi, first_note, here);
            }
        }
        gy += crate::sound::SND_LINE_GAP + line.rows as f32 * 24.0;
    }
    // changing a setting of a group with a drawing (not one that picks from a list: that shows its list): the drawing
    // big, beside the group, the part the setting moves lit (Elektron-style)
    let editing = app.is_held(Act::Edit) && app.snd.test_at.is_none();
    let edit_p = app.snd.param.and_then(|i| params.get(i)).filter(|p| !matches!(p.fmt, crate::sound::Fmt::Pick(_)));
    if let (true, Some(p), Some((x, gy, cw, k, cols, kind, gc))) = (editing, edit_p, zoom) {
        // how it was when D + arrows began: a line of its own under the drawing (the drawing's own numbers sit top right)
        let v = crate::sound::value(&app.song, ch, name, p);
        let was = app.snd_before(ch, p.key).filter(|w| (w - v).abs() > 1e-6);
        let pw = 2.0 * cw - 24.0;
        let ph0 = 28.0 + 6.0 * 24.0;
        let ph = ph0 + if was.is_some() { 20.0 } else { 0.0 };
        let px = if k + 2 < cols { x + cw - 6.0 } else { (x - 2.0 * cw + 18.0).max(x0 - 6.0) };
        let py = (gy - 14.0).min(crate::sound::SND_BOTTOM - ph);
        c.bar(px, py, pw, ph, col::BG);
        c.stroke_rect(px, py, pw, ph, col::BOX_DIM);
        c.text(crate::sound::LIVE_GROUPS[kind], px + 12.0, py + 14.0, Face::B12, gc, Align::Left);
        if let Some(was) = was {
            let y = py + ph - 16.0;
            let mut tx = px + 16.0;
            tx += c.text(p.label, tx, y, Face::B12, col::TEXT, Align::Left) + 12.0;
            tx += c.text(&format!("was {}", p.show(was)), tx, y, Face::R12, viz::GHOST, Align::Left) + 10.0;
            c.text(&format!("→  {}", p.show(v)), tx, y, Face::R12, col::TEXT, Align::Left);
        }
        let r = viz::Rect { x: px + 16.0, y: py + 38.0, w: pw - 32.0, h: ph0 - 38.0 - 26.0 };
        viz::draw_edit(c, &viz::Viz { app, ch, name, params, gc, live: &live, big: true, edit: Some(p.key), over: None }, kind, r, app.snd_before(ch, p.key));
    }
    // changing a SAMPLE / LOOP setting of the multi sound: the sample editor, big, beside the group
    if let (true, Some(p), Some((x, gy, cw, k, cols, gc))) = (editing, edit_p, mzoom) {
        // three columns wide: room for the whole sample and its seam
        let pw = 3.0 * cw - 24.0;
        let ph = 28.0 + 8.0 * 24.0;
        let px = if k + 3 < cols { x + cw - 6.0 } else { (x - 3.0 * cw + 18.0).max(x0 - 6.0) };
        let py = (gy - 14.0).min(crate::sound::SND_BOTTOM - ph);
        c.bar(px, py, pw, ph, col::BG);
        c.stroke_rect(px, py, pw, ph, col::BOX_DIM);
        c.text(p.group, px + 12.0, py + 14.0, Face::B12, gc, Align::Left);
        c.text(&format!("{}  {}", p.label, p.show(crate::sound::value(&app.song, ch, name, p))), px + pw - 12.0, py + 14.0, Face::B12, col::TEXT, Align::Right);
        super::multi::sample_editor(c, app, ch, params, p.key, viz::Rect { x: px + 16.0, y: py + 34.0, w: pw - 32.0, h: ph - 46.0 }, gc);
    }
    // a drum's group: what its four octaves play, each by its note
    let kind = app.snd.param.and_then(|i| params.get(i)).and_then(|p| crate::sound::drum_group(p.group));
    if let (Some(k), true) = (kind, crate::sound::by_note(params)) {
        let y = gy + 4.0;
        let mut x = x0;
        x += c.text(&format!("{} VARIATIONS", crate::sound::DRUM_KINDS[k].to_uppercase()), x, y, Face::B12, DRUM_COLORS[k], Align::Left) + 16.0;
        for v in 0..4 {
            let note = crate::sound::DRUM_BASE as i32 - 12 + 12 * v as i32 + k as i32;
            x += note_tag(c, x, y, note as u8) + 6.0;
            x += c.text(crate::sound::DRUM_VARIATIONS[k][v], x, y, Face::R12, if v == 1 { col::TEXT } else { col::DIM }, Align::Left) + 18.0;
        }
    }
}

/// A column's number, on a filled red box while it is muted, yellow while soloed (else plain in `plain`),
/// so mute and solo read in every layout and in the views list. Returns its width.
#[allow(clippy::too_many_arguments)]
pub(super) fn ms_num(c: &mut Canvas, app: &App, vi: usize, x: f32, y: f32, f: Face, plain: Color, a: Align) -> f32 {
    let t = &app.song.tracks[vi];
    let s = (vi + 1).to_string();
    let on = if t.mute { Some(col::MUTE) } else if t.solo { Some(col::SOLO) } else { None };
    let Some(bg) = on else { return c.text(&s, x, y, f, plain, a) };
    let w = c.measure(&s, f);
    let x0 = match a { Align::Left => x, Align::Center => x - w / 2.0, _ => x - w };
    let h = if f == Face::B9 { 10.0 } else { 14.0 };
    c.bar(x0 - 2.0, y - h / 2.0, w + 4.0, h, bg);
    c.text(&s, x, y, f, col::BG, a)
}

/// On / off, the same everywhere (an effect's ON, a plugin's, MUTE, SOLO): a filled dot in `on_col` when on, a grey
/// ring when off, ending at `xr`. Returns its width.
pub(super) fn switch(c: &mut Canvas, xr: f32, y: f32, on: bool, on_col: Color) -> f32 {
    if on { c.disc(xr - 5.0, y, 4.5, on_col); } else { c.ring(xr - 5.0, y, 4.0, 1.2, 0x5a5a5a); }
    10.0
}

/// A small mute / solo mark: the letter in a box, filled with `on_col` when set.
pub(super) fn flag(c: &mut Canvas, x: f32, y: f32, letter: &str, on_col: Color) {
    c.bar(x, y - 7.0, 13.0, 14.0, on_col);
    c.text(letter, x + 6.5, y, Face::B11, col::BG, Align::Center);
}

/// The MIXER page: a strip per instrument (as on the SOUNDS page), the master last. Each has a live
/// level meter with its volume beside it, then its mix settings (the same values as on the SOUNDS
/// page) and, for a channel, MUTE and SOLO of its columns.
pub(super) fn draw_mixer(c: &mut Canvas, app: &App) {
    use crate::sound::{ch_soloed, meter, row_line, strip_rows, MixRow};
    page_title(c, "MIXER", 24.0, 36.0);
    c.text(&app.hint("{TAB} or {ESC}: back to the pattern"), right(c), 36.0, Face::R12, col::DIM, Align::Right);
    let list = app.mix_list();
    let cur = app.mix_at();
    const SW: f32 = 150.0;
    let shown = ((right(c) - 24.0) / SW) as usize;
    let first = cur.saturating_sub(shown - 1).min(list.len().saturating_sub(shown));
    if first > 0 { c.text(&format!("← {first}"), 24.0, 56.0, Face::R12, col::DIM, Align::Left); }
    if list.len() > first + shown { c.text(&format!("{} →", list.len() - first - shown), right(c), 56.0, Face::R12, col::DIM, Align::Right); }
    let (m_top, m_h) = (124.0, 170.0);
    let db_y = |db: f32| m_top + m_h * (1.0 - ((db.clamp(-48.0, 6.0) + 48.0) / 54.0));
    for (j, &(ch, name)) in list.iter().enumerate().skip(first).take(shown) {
        let master = ch == MASTER_CH;
        let x = 24.0 + (j - first) as f32 * SW + if master { 16.0 } else { 0.0 };
        let colour = ch_colour(ch);
        let params = app.params_of(ch, name);
        let rows = strip_rows(ch, params);
        let (muted, soloed) = (!master && app.strip_muted(ch), !master && ch_soloed(&app.song, ch));
        let rig = crate::rig::rig_of(ch).map(|k| &app.rigs[k]);
        let silent = if let Some(r) = rig { muted || !r.on } else { !master && !(0..app.song.tracks.len()).any(|i| app.song.tracks[i].ch == ch && app.song.audible(i)) };
        if !master { c.bar(x, 72.0, 4.0, 16.0, colour); }
        let label = if name == crate::sound::AU || rig.is_some() { inst_name(app, ch).chars().take(10).collect() } else { name.to_uppercase() };
        c.text(&label, x + 12.0, 80.0, Face::B13, if j == cur { col::TEXT } else { col::DIM }, Align::Left);
        if let Some(r) = rig { c.text(if r.on { "live" } else { "off" }, x + 12.0, 102.0, Face::R12, col::DIM, Align::Left); }
        else if !master { c.text(&format!("ch {}", ch + 1), x + 12.0, 102.0, Face::R12, col::DIM, Align::Left); }
        if muted { c.text("M", x + SW - 34.0, 102.0, Face::B12, col::MUTE, Align::Left); }
        if soloed { c.text("S", x + SW - 22.0, 102.0, Face::B12, col::SOLO, Align::Left); }
        // the meter: the peak, in dB from -48 to +6, 0 dB marked; the volume as a mark beside it
        let mx = x + 12.0;
        c.bar(mx, m_top, 10.0, m_h, col::GUIDE);
        for db in [-36.0f32, -24.0, -12.0, 0.0] {
            let y = db_y(db);
            c.bar(mx - 4.0, y, 3.0, 1.0, col::BOX_DIM);
            if j == first { c.text(&format!("{}", db as i32), mx - 6.0, y, Face::B9, col::BOX_DIM, Align::Right); }
        }
        let peak = meter(&app.shell.meters, ch);
        let db = if peak > 0.0 { 20.0 * peak.log10() } else { -120.0 };
        if db > -48.0 {
            let y = db_y(db);
            c.bar(mx, y, 10.0, m_top + m_h - y, if silent { col::BOX_DIM } else { colour });
            if db > 0.0 { c.bar(mx, db_y(6.0), 10.0, db_y(0.0) - db_y(6.0), col::MUTE); }   // over 0 dB: red
        }
        let pw = c.text("peak", mx, m_top + m_h + 18.0, Face::R12, col::BOX_DIM, Align::Left);
        c.text(&if db > -48.0 { format!("{:.0} dB", db) } else { "–".into() }, mx + pw + 6.0, m_top + m_h + 18.0, Face::R12, col::DIM, Align::Left);
        if let Some(p) = params.iter().find(|p| p.key == "volume") {
            let y = db_y(app.strip_value(ch, name, p));
            c.bar(mx + 14.0, y - 1.0, 16.0, 2.0, col::TEXT);
        }
        // the rows
        let vw = SW - 30.0;
        for (r, row) in rows.iter().enumerate() {
            let y = 336.0 + row_line(*row, params) as f32 * 34.0;
            let rx = x + 12.0;
            match *row {
                MixRow::Param(i, label) => {
                    let p = &params[i];
                    let v = app.strip_value(ch, name, p);
                    let changed = (v - p.default).abs() > p.step * 0.01;
                    if rig.is_some() && crate::rig::is_switch(p.key) {
                        c.text(label, rx, y, Face::R12, col::DIM, Align::Left);
                        switch(c, rx + vw, y, v >= 0.5, colour);
                        if j == cur && r == app.mix.row.min(rows.len() - 1) { c.stroke_rect(rx - 6.0, y - 12.0, vw + 12.0, 28.0, col::CYAN); }
                        continue;
                    }
                    let lw = c.text(label, rx, y, Face::R12, col::DIM, Align::Left);
                    if let Some((_, n)) = app.cc_driving(ch, p.key) { c.text(&n.to_string(), rx + lw + 6.0, y, Face::B9, col::FX, Align::Left); }   // a CC column moves it
                    c.text(&p.show(v), rx + vw, y, Face::B13, if changed { col::TEXT } else { col::DIM }, Align::Right);
                    c.bar(rx, y + 11.0, vw, 1.0, col::GUIDE);
                    let into = !rig.is_some_and(|r| p.key == "reverb" && !r.main);       // (past the main reverb: what it would send, grey)
                    c.bar(rx, y + 10.5, vw * p.place(v), 2.0, if into { colour } else { col::BOX_DIM });
                    c.bar(rx + vw * p.place(p.default) - 0.5, y + 8.0, 1.0, 6.0, col::BOX_DIM);
                }
                MixRow::Mute | MixRow::Solo => {
                    let (label, on, oc) = if *row == MixRow::Mute { ("MUTE", muted, col::MUTE) } else { ("SOLO", soloed, col::SOLO) };
                    c.text(label, rx, y, Face::R12, col::DIM, Align::Left);
                    switch(c, rx + vw, y, on, oc);
                }
            }
            if j == cur && r == app.mix.row.min(rows.len() - 1) {
                if app.is_held(Act::Edit) { c.bar_a(rx - 6.0, y - 12.0, vw + 12.0, 28.0, col::CYAN, 0.15); }
                c.stroke_rect(rx - 6.0, y - 12.0, vw + 12.0, 28.0, col::CYAN);
            }
        }
    }
    if list.len() == 1 {
        c.text(&app.hint("No column plays a built-in sound yet: pick one under SOUND on the tracks page ({F}+4)."), 24.0, 680.0, Face::R12, col::DIM, Align::Left);
    }
}

/// A modulation source on the SOUNDS page's sound (2026-11-26): its group, its short tag ("L1", "E2"), what it moves,
/// and by how much now (None: not shown live).
struct Hit { src: usize, tag: &'static str, t: crate::sound::Target, m: Option<f32> }
/// What a setting's row needs from the page.
struct RowCtx<'a> { ch: u8, name: &'a str, params: &'a [crate::sound::SoundParam], colour: Color, drums: bool, hits: &'a [Hit] }

fn short_source(g: &str) -> &'static str {
    match g { "LFO 1" => "L1", "LFO 2" => "L2", "LFO 3" => "L3", "ENV 1" => "E1", "ENV 2" => "E2", _ => "E3" }
}

/// One setting's row (label, value, its bar with a tick at the default) at `x`, `y`, `vw` wide; the cursor's box when it
/// is on it in this slot (`here`). An LFO or envelope sent to it is named by its tag beside the label, and while it
/// plays a white mark rides the bar where it takes the value now (all of them on it summed).
#[allow(clippy::too_many_arguments)]
fn setting_row(c: &mut Canvas, app: &App, rc: &RowCtx, x: f32, y: f32, vw: f32, pi: usize, first_note: u8, here: bool) {
    use crate::sound::value;
    if rc.params[pi].key == crate::sound::MULTI_KEY { return super::multi::multi_row(c, app, rc.ch, x, y, vw, rc.colour); }
    let p = &rc.params[pi];
    let v = value(&app.song, rc.ch, rc.name, p);
    let changed = (v - p.default).abs() > p.step * 0.01;
    // locked against presets (A tapped on it): a padlock after its label
    let lock_w = if app.snd_locked(rc.ch, rc.name, p.key) { super::aufx::LOCK_W } else { 0.0 };
    // a value too long to leave its label room (a kit preset's name in a narrow group) is shown alone
    let fits = crate::sound::is_on_switch(p) || c.measure(p.label, Face::R12) + lock_w + 8.0 + c.measure(&p.show(v), Face::B13) <= vw;
    let hits: Vec<&Hit> = rc.hits.iter().filter(|h| h.t.param == Some(pi)).collect();
    let lc = if hits.is_empty() { col::DIM } else { rc.colour };
    let lw = if fits { c.text(p.label, x, y, Face::R12, lc, Align::Left) } else {
        // cut short where a few letters still say which (ENV AM… in a narrow target column)
        let room = vw - 8.0 - lock_w - c.measure(&p.show(v), Face::B13);
        if room >= 48.0 { c.text(&super::status::clip_text(c, p.label, Face::R12, room), x, y, Face::R12, lc, Align::Left) } else { 0.0 }
    };
    if lock_w > 0.0 { super::aufx::lock_icon(c, x + lw + 5.0, y, col::LOCK); }
    let mut tx = x + lw + 8.0 + lock_w;
    if rc.drums && p.note > 0 && p.note != first_note { tx += note_tag(c, tx, y, p.note) + 8.0; }
    // a CC column moves it: which one; an LFO / envelope: which
    if let Some((_, n)) = app.cc_driving(rc.ch, p.key) { tx += c.text(&format!("CC {n}"), tx, y, Face::R12, col::FX, Align::Left) + 6.0; }
    // the sources' tags, where they leave the value room (else the label's colour says it alone)
    let tags = hits.iter().map(|h| h.tag).collect::<Vec<_>>().join(" ");
    if fits && !tags.is_empty() && tx - x + c.measure(&tags, Face::R12) + 8.0 + c.measure(&p.show(v), Face::B13) <= vw {
        c.text(&tags, tx, y, Face::R12, col::FX, Align::Left);
    }
    if crate::sound::is_on_switch(p) {
        switch(c, x + vw, y, v >= 0.5, rc.colour);
    } else {
        // the delay's settings a published patch has its own of: they wait
        let patched = crate::delays::ITS_OWN.contains(&p.key) && rc.params.iter().find(|q| q.key == "d_mode")
            .is_some_and(|q| crate::delays::patch(value(&app.song, rc.ch, rc.name, q) as usize).is_some());
        let shown = if patched { "patch".into() } else { p.show(v) };
        let vc = if changed && !patched { col::TEXT } else { col::DIM };
        let sw = c.text(&shown, x + vw, y, Face::B13, vc, Align::Right);
        if matches!(p.fmt, crate::sound::Fmt::Pick(_)) { pick_icon(c, &shown, x + vw - sw - 24.0, y, vc); }
        // where the value sits in its range, and a tick at the default
        let frac = |v: f32| p.place(v);
        c.bar(x, y + 11.0, vw, 1.0, col::GUIDE);
        c.bar(x, y + 10.5, vw * frac(v), 2.0, rc.colour);
        c.bar(x + vw * frac(p.default) - 0.5, y + 8.0, 1.0, 6.0, col::BOX_DIM);
        // where the modulation takes it now
        let live: Vec<f32> = hits.iter().filter_map(|h| h.m).collect();
        if let (false, Some(h)) = (live.is_empty(), hits.first()) {
            let to = crate::sound::modulated(p, v, live.iter().sum(), h.t.swing);
            let (xa, xb) = (x + vw * frac(v), x + vw * frac(to));
            c.bar_a(xa.min(xb), y + 9.5, (xb - xa).abs(), 4.0, col::TEXT, 0.25);
            c.bar(xb - 1.0, y + 6.0, 2.0, 11.0, col::TEXT);
        }
    }
    if here && app.snd.param == Some(pi) && app.snd.test_at.is_none() {
        c.pop_at = Some((x - 6.0, x + vw + 6.0, y));
        if app.is_held(Act::Edit) { c.bar_a(x - 6.0, y - 11.0, vw + 12.0, 25.0, col::CYAN, 0.15); }
        c.stroke_rect(x - 6.0, y - 11.0, vw + 12.0, 25.0, col::CYAN);
    }
}

/// A modulation source's target, beside it (2026-11-26): "→ FILTER" and that whole group, live and editable (the same
/// settings as on their own page), the one it moves marked; a DEST with no setting of its own (pitch) a readout of how
/// far it is moved now; DEST off: an empty place waiting for one.
#[allow(clippy::too_many_arguments)]
fn draw_target(c: &mut Canvas, app: &App, rc: &RowCtx, src: usize, x: f32, gy: f32, vw: f32, here: bool) {
    let gs = crate::sound::groups(rc.params);
    let Some(h) = rc.hits.iter().find(|h| h.src == src) else {
        c.text("→", x, gy, Face::B12, col::BOX_DIM, Align::Left);
        c.text("no target", x + 18.0, gy, Face::R12, col::BOX_DIM, Align::Left);
        c.text("its DEST picks one", x, gy + 28.0, Face::R12, col::FAINT, Align::Left);
        return;
    };
    let t = h.t;
    let title = match (t.param, t.group) { (Some(_), Some(g)) => gs[g].0.to_string(), _ => t.dest.to_uppercase() };
    let hc = if here { col::TEXT } else { rc.colour };
    let aw = c.text("→ ", x, gy, Face::B12, hc, Align::Left);
    c.text(&title, x + aw, gy, Face::B12, hc, Align::Left);
    let mut r = 0;
    // no setting of its own: a readout of where the modulation is now (pitch: semitones, wah: its pedal)
    if t.param.is_none() {
        let y = gy + 28.0;
        let all: Vec<f32> = rc.hits.iter().filter(|o| o.t.dest == t.dest).filter_map(|o| o.m).collect();
        let m: f32 = all.iter().sum();
        let (shown, centred, f) = match t.swing {
            crate::sound::Swing::Semis(n) => (format!("{:+.2} st", m * n), true, (m * 0.5 + 0.5).clamp(0.0, 1.0)),
            _ => (format!("{:.0} %", m.clamp(0.0, 1.0) * 100.0), false, m.clamp(0.0, 1.0)),
        };
        c.text(if matches!(t.swing, crate::sound::Swing::Share) { "PEDAL" } else { "NOW" }, x, y, Face::R12, rc.colour, Align::Left);
        c.text(&shown, x + vw, y, Face::B13, if all.is_empty() { col::DIM } else { col::TEXT }, Align::Right);
        c.bar(x, y + 11.0, vw, 1.0, col::GUIDE);
        if centred { c.bar(x + vw * 0.5 - 0.5, y + 8.0, 1.0, 6.0, col::BOX_DIM); }
        if !all.is_empty() {
            let (xa, xb) = (x + if centred { vw * 0.5 } else { 0.0 }, x + vw * f);
            c.bar_a(xa.min(xb), y + 9.5, (xb - xa).abs(), 4.0, rc.colour, 0.8);
            c.bar(xb - 1.0, y + 6.0, 2.0, 11.0, col::TEXT);
        }
        r = 1;
    }
    if let Some(g) = t.group {
        for (j, &pi) in gs[g].1.iter().enumerate() {
            setting_row(c, app, rc, x, gy + 28.0 + (r + j) as f32 * 24.0, vw, pi, 0, here);
        }
    }
}
