use super::*;


/// Every symbol with its number, over the PLAY line while the cursor is on SIGNS.
pub(super) fn draw_signs_legend(c: &mut Canvas) {
    use crate::signs::Sign;
    let (w, h) = (640.0, 250.0);
    let (x, y) = (RIGHT - w, PLAY_Y - 20.0 - h);
    c.bar(x, y, w, h, col::BG);
    c.stroke_rect(x, y, w, h, col::BOX_DIM);
    let vels = [0, 5, 15, 25, 35, 45, 55, 65, 75, 85, 95, 100];
    type Row = (&'static str, Vec<(Sign, String, Color)>);
    let rows: [Row; 3] = [
        ("DEGREE", (0..12).map(|p| (Sign::Degree(p), NAMES[p as usize].to_string(), col::TEXT)).collect()),
        ("OCTAVE", (-1..=9).map(|o| (Sign::Octave(o, 0), o.to_string(), col::TEXT)).collect()),
        ("VELOCITY", vels.iter().map(|v| (Sign::Vel(*v), v.to_string(), VEL)).collect()),
    ];
    for (r, (name, signs)) in rows.iter().enumerate() {
        let ry = y + 30.0 + r as f32 * 66.0;
        c.text(name, x + 16.0, ry, Face::R12, col::DIM, Align::Left);
        for (i, (g, n, cl)) in signs.iter().enumerate() {
            let sx = x + 112.0 + i as f32 * 45.0;
            match g {
                Sign::Degree(p) => degree_sign(c, *p, sx, ry, 11.0),
                Sign::Octave(o, _) => octave_sign(c, *o, sx, ry, 11.0),
                Sign::Vel(0) => c.ring(sx, ry, 3.3, 1.0, col::DIM),        // (silent: as on the pattern)
                _ => c.sign(*g, sx, ry, 11.0, *cl),
            }
            c.text(n, sx, ry + 27.0, Face::R12, col::TEXT, Align::Center);
        }
    }
    // the pin, on an example: a 2 and its octave, in the 2's colour
    let (sx, ry) = (x + 112.0, y + 228.0);
    c.text("PIN", x + 16.0, ry, Face::R12, col::DIM, Align::Left);
    degree_sign(c, 2, sx, ry, 11.0);
    octave_sign(c, 6, sx + 30.0, ry, 10.0);
    c.sign(Sign::Pin, sx + 30.0, ry, 10.0, sign_color(2));
    c.text("the octaves turn up here", sx + 60.0, ry, Face::R12, col::TEXT, Align::Left);
}

/// The right end of the PLAY line: the global transpose (an icon and the semitones), the tempo, the meter (beats a bar / 4) and how many ticks a beat, always shown. In the
/// PLAY fields (after follow, →) each is a field: {D}+←→ changes it. Returns the x where it starts.
pub(super) fn draw_tempo(c: &mut Canvas, app: &App) -> f32 {
    let in_fields = app.focus == Focus::Sequence && app.seq_field.is_some();
    let bpm = app.song.bpm.round() as i64;
    let y = PLAY_Y;
    let items = [
        (Field::Snap, if app.tick_exact { "exact".to_string() } else { "snap".to_string() }),
        (Field::Ticks, format!("·{}", app.song.ticks)),
        (Field::Meter, format!("{}/4", app.song.slot_beats(app.view_slot()))),
        (Field::Bpm, if app.shell.bpm_editable { bpm.to_string() } else { format!("{bpm} host") }),
    ];
    let gap = |f: Field| if f == Field::Ticks { 2.0 } else { 14.0 };   // ·4 right after 4/4
    let mut x = RIGHT;
    for (f, text) in items.iter() {
        let here = in_fields && app.seq_field == Some(*f);
        let quiet = !in_fields && match f { Field::Bpm => bpm == 120, Field::Meter => app.song.slot_beats(app.view_slot()) == 4 && app.song.one_meter(), Field::Snap => !app.tick_exact, _ => app.song.ticks == 4 };
        let cl = if here || !quiet { col::TEXT } else { 0x8a8a8a };
        let w = c.measure(text, Face::B13);
        c.text(text, x - w, y, Face::B13, cl, Align::Left);
        if here {
            if app.is_held(Act::Edit) { c.bar_a(x - w - 4.0, y - 10.0, w + 8.0, 20.0, col::CYAN, 0.15); }
            c.stroke_rect(x - w - 4.0, y - 11.0, w + 9.0, 22.0, col::CYAN);
        }
        x -= w + gap(*f);
    }
    let lw = c.measure("bpm", Face::R12);
    c.text("bpm", x - lw, y, Face::R12, col::DIM, Align::Left);
    x -= lw;
    // the global transpose left of the tempo: its icon (up and down arrows) and the semitones, "0" grey, else bright
    {
        let tr = app.song.transpose;
        let here = in_fields && app.seq_field == Some(Field::Transpose);
        let text = if tr == 0 { "0".to_string() } else { format!("{tr:+}") };
        let cl = if here || tr != 0 { col::TEXT } else { 0x8a8a8a };
        let w = c.measure(&text, Face::B13);
        x -= 18.0;
        c.text(&text, x - w, y, Face::B13, cl, Align::Left);
        if here {
            if app.is_held(Act::Edit) { c.bar_a(x - w - 4.0, y - 10.0, w + 8.0, 20.0, col::CYAN, 0.15); }
            c.stroke_rect(x - w - 4.0, y - 11.0, w + 9.0, 22.0, col::CYAN);
        }
        x -= w + 8.0;
        let iw = transpose_icon(c, x - 10.0, y, if tr != 0 { col::CYAN } else { 0x707070 });
        x -= iw;
    }
    // the bars the columns show at once, left of the transpose: its icon (two bars, one over the other) and how many
    {
        let n = app.song.bars_shown;
        let here = in_fields && app.seq_field == Some(Field::Shown);
        let text = n.to_string();
        let cl = if here || n != 1 { col::TEXT } else { 0x8a8a8a };
        let w = c.measure(&text, Face::B13);
        x -= 18.0;
        c.text(&text, x - w, y, Face::B13, cl, Align::Left);
        if here {
            if app.is_held(Act::Edit) { c.bar_a(x - w - 4.0, y - 10.0, w + 8.0, 20.0, col::CYAN, 0.15); }
            c.stroke_rect(x - w - 4.0, y - 11.0, w + 9.0, 22.0, col::CYAN);
        }
        x -= w + 8.0;
        let iw = bars_icon(c, x - 10.0, y, if n != 1 { col::CYAN } else { 0x707070 });
        x -= iw;
    }
    // the score's staves, left of the bars: their clefs side by side (each marked 8va / 8vb when its octave is fixed),
    // the cursor's staff bright; outlined grey while all automatic, filled cyan when set by hand
    {
        let here = in_fields && app.seq_field == Some(Field::Staff);
        let set = app.song.score_set;
        let plan = app.score_plan();
        let cur = app.score_staff();
        let n = plan.clefs.len().max(1);
        let w = 11.0 * n as f32 + 4.0;
        let bx = x - 12.0 - w - 10.0;
        let hand = !set.is_auto();
        if hand { c.bar(bx, y - 9.0, w + 10.0, 18.0, col::CYAN); } else { c.stroke_rect(bx, y - 9.0, w + 10.0, 18.0, 0x5a5a5a); }
        for (st, clef) in plan.clefs.iter().enumerate() {
            let k = match (hand, st == cur) { (true, true) => col::BG, (true, false) => 0x1d5a60, (false, true) => if here { col::TEXT } else { 0xb0b0b0 }, _ => 0x6a6a6a };
            let i = (set.oct[st].unwrap_or(0).clamp(-2, 2) + 2) as usize;
            let cx = bx + 7.0 + st as f32 * 11.0;
            match clef {
                crate::score::Clef::Treble => c.music(crate::music::G_CLEFS[i], cx, y + 3.5, 2.3, k),
                crate::score::Clef::Bass => c.music(crate::music::F_CLEFS[i], cx, y - 1.8, 2.9, k),
            }
        }
        if here {
            if app.is_held(Act::Edit) { c.bar_a(bx - 4.0, y - 12.0, w + 18.0, 24.0, col::CYAN, 0.15); }
            c.stroke_rect(bx - 4.0, y - 13.0, w + 19.0, 26.0, col::CYAN);
        }
        x = bx + 10.0;
    }
    // the score's transpose, left of the bars: the G clef and the transpose's arrows in a box, filled cyan as heard (the
    // global transpose counted), outlined grey as written
    {
        let here = in_fields && app.seq_field == Some(Field::ScoreKey);
        let heard = !app.score_written;
        let (w, bx) = (26.0, x - 16.0 - 36.0);
        if heard { c.bar(bx, y - 9.0, w + 10.0, 18.0, col::CYAN); } else { c.stroke_rect(bx, y - 9.0, w + 10.0, 18.0, 0x5a5a5a); }
        let k = if heard { col::BG } else if here { col::TEXT } else { 0x8a8a8a };
        c.music(crate::music::G_CLEF, bx + 7.0, y + 3.5, 2.3, k);
        transpose_icon(c, bx + 20.0, y, k);
        if here {
            if app.is_held(Act::Edit) { c.bar_a(bx - 4.0, y - 12.0, w + 18.0, 24.0, col::CYAN, 0.15); }
            c.stroke_rect(bx - 4.0, y - 13.0, w + 19.0, 26.0, col::CYAN);
        }
        x = bx + 10.0;
    }
    // SCORE, left of that: a small G clef in a box, outlined grey off, cyan on
    {
        let here = in_fields && app.seq_field == Some(Field::Score);
        let (w, bx) = (16.0, x - 16.0 - 26.0);
        if app.score { c.bar(bx, y - 9.0, w + 10.0, 18.0, col::CYAN); } else { c.stroke_rect(bx, y - 9.0, w + 10.0, 18.0, 0x5a5a5a); }
        c.music(crate::music::G_CLEF, bx + 9.0, y + 3.5, 2.3, if app.score { col::BG } else if here { col::TEXT } else { 0x8a8a8a });
        if here {
            if app.is_held(Act::Edit) { c.bar_a(bx - 4.0, y - 12.0, w + 18.0, 24.0, col::CYAN, 0.15); }
            c.stroke_rect(bx - 4.0, y - 13.0, w + 19.0, 26.0, col::CYAN);
        }
        x = bx;
    }
    // NOTES, left of the bars: the notes' names (D5…) where their fx go; "C4" outlined grey off, cyan on
    {
        let here = in_fields && app.seq_field == Some(Field::Names);
        let text = "C4";
        let w = c.measure(text, Face::B12);
        x -= 8.0;
        let bx = x - w - 10.0;
        if app.names {
            c.bar(bx, y - 9.0, w + 10.0, 18.0, col::CYAN);
            c.text(text, bx + 5.0, y, Face::B12, col::BG, Align::Left);
        } else {
            c.stroke_rect(bx, y - 9.0, w + 10.0, 18.0, 0x5a5a5a);
            c.text(text, bx + 5.0, y, Face::B12, if here { col::TEXT } else { 0x8a8a8a }, Align::Left);
        }
        if here {
            if app.is_held(Act::Edit) { c.bar_a(bx - 4.0, y - 12.0, w + 18.0, 24.0, col::CYAN, 0.15); }
            c.stroke_rect(bx - 4.0, y - 13.0, w + 19.0, 26.0, col::CYAN);
        }
        x = bx;
    }
    // SIGNS, left of that: a crescent and its moon (the 7) in a box, outlined grey off, cyan on
    {
        let here = in_fields && app.seq_field == Some(Field::Signs);
        let bx = x - 8.0 - 26.0;
        if app.signs { c.bar(bx, y - 9.0, 26.0, 18.0, col::CYAN); } else { c.stroke_rect(bx, y - 9.0, 26.0, 18.0, 0x5a5a5a); }
        c.sign(crate::signs::Sign::Degree(11), bx + 13.0, y, 5.6, if app.signs { col::BG } else if here { col::TEXT } else { 0x8a8a8a });
        if here {
            if app.is_held(Act::Edit) { c.bar_a(bx - 4.0, y - 12.0, 34.0, 24.0, col::CYAN, 0.15); }
            c.stroke_rect(bx - 4.0, y - 13.0, 35.0, 26.0, col::CYAN);
        }
        x = bx;
    }
    // play mode's STOP, left of that, right beside EDIT / PLAY: a note cut off by a bar, outlined grey, while the notes ring
    // on; else the time each stops after, on cyan
    {
        let here = in_fields && app.seq_field == Some(Field::Ring);
        let on = app.ring > 0;
        let text = if on { crate::app::RING[app.ring].1 } else { "" };
        let w = if on { 10.0 + c.measure(text, Face::B12) } else { 30.0 };
        let bx = x - 8.0 - w;
        if on { c.bar(bx, y - 9.0, w, 18.0, col::CYAN); } else { c.stroke_rect(bx, y - 9.0, w, 18.0, 0x5a5a5a); }
        if on { c.text(text, bx + 5.0, y, Face::B12, col::BG, Align::Left); } else { stop_icon(c, bx + 6.0, y, if here { col::TEXT } else { 0x8a8a8a }); }
        if here {
            if app.is_held(Act::Edit) { c.bar_a(bx - 4.0, y - 12.0, w + 8.0, 24.0, col::CYAN, 0.15); }
            c.stroke_rect(bx - 4.0, y - 13.0, w + 9.0, 26.0, col::CYAN);
            c.pop_at = Some((bx - 4.0, bx + w + 5.0, y));
        }
        x = bx;
    }
    // edit or play mode, left of the bars: EDIT outlined in grey, PLAY filled green
    {
        let here = in_fields && app.seq_field == Some(Field::Perform);
        let text = if app.perform { "PLAY" } else { "EDIT" };
        let w = c.measure(text, Face::B12);
        x -= 5.0;
        let bx = x - w - 10.0;
        if app.perform {
            c.bar(bx, y - 9.0, w + 10.0, 18.0, col::LOOP);
            c.text(text, bx + 5.0, y, Face::B12, col::BG, Align::Left);
        } else {
            c.stroke_rect(bx, y - 9.0, w + 10.0, 18.0, 0x5a5a5a);
            c.text(text, bx + 5.0, y, Face::B12, if here { col::TEXT } else { 0x8a8a8a }, Align::Left);
        }
        if here {
            if app.is_held(Act::Edit) { c.bar_a(bx - 4.0, y - 12.0, w + 18.0, 24.0, col::CYAN, 0.15); }
            c.stroke_rect(bx - 4.0, y - 13.0, w + 19.0, 26.0, col::CYAN);
        }
        x = bx;
    }
    // HOLD, left of that: two notes under a tie, outlined grey off, cyan on
    {
        let here = in_fields && app.seq_field == Some(Field::Hold);
        let on = app.player.hold;
        let bx = x - 8.0 - 30.0;
        if on { c.bar(bx, y - 9.0, 30.0, 18.0, col::CYAN); } else { c.stroke_rect(bx, y - 9.0, 30.0, 18.0, 0x5a5a5a); }
        hold_icon(c, bx + 6.0, y, if on { col::BG } else if here { col::TEXT } else { 0x8a8a8a });
        if here {
            if app.is_held(Act::Edit) { c.bar_a(bx - 4.0, y - 12.0, 38.0, 24.0, col::CYAN, 0.15); }
            c.stroke_rect(bx - 4.0, y - 13.0, 39.0, 26.0, col::CYAN);
        }
        x = bx;
    }
    // CUE, left of that: an arrow over a bar line
    {
        let here = in_fields && app.seq_field == Some(Field::Cue);
        let on = app.player.cue.on();
        let bx = x - 8.0 - 30.0;
        if on { c.bar(bx, y - 9.0, 30.0, 18.0, col::CYAN); } else { c.stroke_rect(bx, y - 9.0, 30.0, 18.0, 0x5a5a5a); }
        cue_icon(c, bx + 6.0, y, if on { col::BG } else if here { col::TEXT } else { 0x8a8a8a });
        if here {
            if app.is_held(Act::Edit) { c.bar_a(bx - 4.0, y - 12.0, 38.0, 24.0, col::CYAN, 0.15); }
            c.stroke_rect(bx - 4.0, y - 13.0, 39.0, 26.0, col::CYAN);
        }
        x = bx;
    }
    x
}

/// CUE as a picture, 18 px wide from x, centred on y: a bar line, and a step over it.
pub(super) fn cue_icon(c: &mut Canvas, x: f32, y: f32, k: Color) {
    c.bar(x + 8.25, y - 0.5, 1.5, 6.5, k);
    let at = |i: i32| { let a = i as f32 / 8.0; (x + 2.0 + 13.0 * a, y + 3.0 - 7.5 * (a * std::f32::consts::PI).sin()) };
    for i in 0..7 { let ((x0, y0), (x1, y1)) = (at(i), at(i + 1)); c.line(x0, y0, x1, y1, 1.5, k); }
    for (dx, dy) in [(-4.6, -0.6), (0.6, -4.6)] { c.line(x + 15.5, y + 3.6, x + 15.5 + dx, y + 3.6 + dy, 1.5, k); }
}

/// Play mode's STOP as a picture, 18 px wide from x, centred on y: a note sounding on (its head and a line) up to a bar.
pub(super) fn stop_icon(c: &mut Canvas, x: f32, y: f32, k: Color) {
    c.disc(x + 3.0, y, 2.8, k);
    c.bar(x + 3.0, y - 0.75, 12.0, 1.5, k);
    c.bar(x + 15.0, y - 5.5, 2.0, 11.0, k);
}

/// HOLD as a picture, 18 px wide from x, centred on y: two note heads joined by a tie.
pub(super) fn hold_icon(c: &mut Canvas, x: f32, y: f32, k: Color) {
    for dx in [3.0, 15.0] { c.disc(x + dx, y + 3.0, 2.8, k); }
    let at = |i: i32| { let a = i as f32 / 8.0; (x + 3.0 + 12.0 * a, y - 2.0 - 4.5 * (a * std::f32::consts::PI).sin()) };
    for i in 0..8 { let ((x0, y0), (x1, y1)) = (at(i), at(i + 1)); c.line(x0, y0, x1, y1, 1.5, k); }
}

/// What the copy buffer holds, left of `x` on the PLAY line: rows × columns (a note: 1×1), and where it starts.
fn copy_text(c: &Canvas, app: &App, x: f32) -> Option<(String, f32)> {
    let n = app.clip.as_ref().map(|cl| format!("{}×{}", cl.rows, cl.voices.len()))?;
    let at = x - 28.0 - c.measure(&n, Face::B13) - c.measure("copy", Face::R12);
    Some((n, at))
}

pub(super) fn draw_play_block(c: &mut Canvas, app: &App) { let geo = Geo::slot(&app.song, app.view_slot());
    let tempo_x = draw_tempo(c, app);
    // one line under the columns: PLAY  from <mode>   beats <n>   bpm <n> 4/4   enter <K> then <A>.
    // In the PLAY fields all of it; elsewhere only what differs from the defaults (quiet otherwise)
    let y = PLAY_Y;
    let in_fields = app.focus == Focus::Sequence && app.seq_field.is_some();
    // the locks show in the from field only when it plays by them
    let by_locks = app.play_mode == PlayMode::Locks;
    let (ls, le) = if by_locks { (app.player.lock_start, app.player.lock_end) } else { (None, None) };
    // every field, always (2026-11-21: the line no longer hides what is at its default)
    let beats_on = app.play_mode.uses_beats() && ls.is_none();

    // the controller's edit step first, where the line starts (rows A's release steps down): cyan on, grey off;
    // while Share is held what its release makes it, cyan on / orange off
    let step_shown = app.pad.seen || app.pad.step_on || app.pad.share.is_some();
    if step_shown {
        let will = app.pad.step_will_be_on();
        let colr = match (app.pad.share.is_some(), will) { (_, true) => col::CYAN, (true, false) => 0xf08a24, _ => 0x5a5a5a };
        let lw = step_icon(c, PLAY_X + 1.0, y, colr) + 1.0;
        let w = c.text(&app.pad.step().to_string(), PLAY_X + 10.0 + lw, y, Face::B13, colr, Align::Left);
        if app.pad.share.is_some() { c.stroke_rect(PLAY_X + 6.0 + lw, y - 11.0, w + 9.0, 22.0, colr); }
    }

    let px = PLAY_X + if step_shown { STEP_W } else { 0.0 };
    let from_text = |short: bool| {
        // CUE: the loop's first bar, whatever this field says
        if app.player.cue.on() { let (a, b) = app.cue_range(); return if a == b { format!("cue {}", slot_no(a)) } else { format!("cue {}–{}", slot_no(a), slot_no(b)) }; }
        // the locks (I / O) override where play starts and where it loops back
        let lk = |(s, t): (usize, Tk)| if short { format!("{}:{}", slot_no(s), fmt_t(geo, t)) } else { format!("{} at {}", slot_no(s), fmt_t(geo, t)) };
        let from = ls.map_or(app.play_mode.label().to_string(), |l| format!("lock {}", lk(l)));
        match le { Some(e) if short => format!("{from}→{}", lk(e)), Some(e) => format!("{from} to {}", lk(e)), None => from }
    };
    // too wide for the line (long locks, a host's tempo, every field shown): the locks short, and the choices'
    // icons only on the field the cursor is on
    let wide = |short: bool, icons: bool| -> f32 {
        let vals = [("from", from_text(short), Field::Mode), ("beats", app.pre_beats.to_string(), Field::Beats),
            ("enter", app.listen.label().into(), Field::Listen), ("then", app.advance.label().into(), Field::Advance),
            ("follow", "off".into(), Field::Follow)];
        vals.iter().map(|(l, v, f)| c.measure(l, Face::R12) + 10.0 + c.measure(v, Face::B13) + 30.0
            + if icons { play_choices(app, *f).map_or(0.0, |(n, _)| n as f32 * 21.0 + 4.0) } else { 0.0 }).sum()
    };
    // the line's name, left out where the fields need its room too (long locks, a host's tempo, the edit step)
    let named = px + 48.0 + wide(true, false) - 5.0 * 20.0 <= tempo_x + 8.0;
    let (name_x, px) = (px, if named { px + 48.0 } else { px });
    // the copy buffer left of them, left out where even the closest fields would run into it
    let copy = copy_text(c, app, tempo_x).filter(|&(_, at)| px + wide(true, false) - 5.0 * 20.0 <= at + 8.0);   // (`wide` ends with a gap)
    let tempo_x = copy.as_ref().map_or(tempo_x, |c| c.1);
    let room = tempo_x - 30.0 - (px);         // bpm 4/4 ·4 at the right end
    let short = wide(false, true) > room;
    let all_icons = !short || wide(true, true) <= room;
    // still too wide (the edit step, the copy buffer, long labels): the fields closer together
    let gap = (30.0 - (wide(short, all_icons) - room).max(0.0) / 5.0).max(10.0);
    // else the icons only on the field the cursor is on, when they fit too (else its popup still shows them)
    let cur_icons = in_fields && app.seq_field.and_then(|f| play_choices(app, f)).is_some_and(|(n, _)| wide(true, false) + n as f32 * 21.0 + 4.0 <= room);
    // and when even the closest fields would run into what is right of them: ENTER, then and follow as their icon alone
    let small = px + wide(true, false) - 5.0 * 20.0 - 10.0 > tempo_x - 6.0;   // (the fields 10 px apart, no gap after the last)
    // (bpm, the meter and the ticks: at the right end, `draw_tempo`)
    let fields = [
        (Field::Mode, "from", from_text(short), true),
        (Field::Beats, "beats", app.pre_beats.to_string(), beats_on),
        (Field::Listen, "enter", app.listen.label().to_string(), true),
        (Field::Advance, "then", app.advance.label().to_string(), app.advance != Advance::Stay),
        (Field::Follow, "follow", if app.follow { "on".into() } else { "off".into() }, app.follow),
    ];
    if named { c.text("PLAY", name_x, y, Face::B12, if app.player.playing { col::CYAN } else if in_fields { col::TEXT } else { col::DIM }, Align::Left); }
    if let Some((n, at)) = &copy {
        let lw = c.text("copy", *at, y, Face::R12, col::DIM, Align::Left);
        c.text(n, at + lw + 10.0, y, Face::B13, col::CYAN, Align::Left);
    }
    let mut x = px;
    for (f, label, value, on) in fields.iter() {
        let f = *f;
        if let Some((_, cur)) = play_choices(app, f).filter(|_| small && f != Field::Mode) {
            let w = play_icon(c, f, cur, x, y, if *on { col::CYAN } else { 0x8a8a8a });
            if in_fields && app.seq_field == Some(f) {
                if app.is_held(Act::Edit) { c.bar_a(x - 4.0, y - 10.0, w + 8.0, 20.0, col::CYAN, 0.15); }
                c.stroke_rect(x - 4.0, y - 11.0, w + 9.0, 22.0, col::CYAN);
                c.pop_at = Some((x - 4.0, x + w + 5.0, y));
            }
            x += w + 16.0;
            continue;
        }
        let lw = c.text(label, x, y, Face::R12, col::DIM, Align::Left);
        // the choices as small icons, the current one lit, the others grey
        let icons = |c: &mut Canvas, mut ix: f32| -> f32 {
            if !all_icons && !(cur_icons && app.seq_field == Some(f)) { return ix; }
            let Some((n, cur)) = play_choices(app, f) else { return ix };
            for i in 0..n {
                let lit = i == cur && (f != Field::Follow || app.follow);
                let colr = if lit { if *on { col::CYAN } else { dim(col::CYAN, 0.55) } } else { 0x707070 };
                ix += play_icon(c, f, i, ix, y, colr) + 7.0;
            }
            ix + 4.0
        };
        let vx = icons(c, x + lw + 10.0);
        let w = c.text(value, vx, y, Face::B13, if *on { col::TEXT } else { 0x5a5a5a }, Align::Left);
        x = vx + w + gap;
        if in_fields && app.seq_field == Some(f) {
            if app.is_held(Act::Edit) { c.bar_a(vx - 4.0, y - 10.0, w + 8.0, 20.0, col::CYAN, 0.15); }
            c.stroke_rect(vx - 4.0, y - 11.0, w + 9.0, 22.0, col::CYAN);
            c.pop_at = Some((vx - 4.0, vx + w + 5.0, y));
        }
    }
}

/// A PLAY field that picks from a few: (how many, the current one); follow is one icon, lit while on.
pub(super) fn play_choices(app: &App, f: Field) -> Option<(usize, usize)> {
    Some(match f {
        Field::Mode => (PlayMode::ALL.len(), PlayMode::ALL.iter().position(|m| *m == app.play_mode)?),
        Field::Listen => (3, Audition::ALL.iter().position(|a| *a == app.listen)?),
        Field::Advance => (3, Advance::ALL.iter().position(|a| *a == app.advance)?),
        Field::Follow => (1, 0),
        Field::Ring => (crate::app::RING.len(), app.ring),
        _ => return None,
    })
}

pub(super) fn play_title(f: Field) -> &'static str {
    match f { Field::Mode => "PLAY FROM", Field::Listen => "ENTER PLAYS", Field::Advance => "THEN THE CURSOR", Field::Ring => "PLAY MODE'S NOTES", _ => "FOLLOW" }
}

/// A PLAY field's choice i: its name and what it does (the popup's lines).
pub(super) fn play_choice(f: Field, i: usize) -> (&'static str, &'static str) {
    match f {
        Field::Mode => [("bar start", "the cursor's bar, from its start"), ("loop bar", "the cursor's bar, over and over"),
            ("loop seq", "the SEQ loop (or the section), over and over"),
            ("locks", "from the start lock, back to it at the end lock"),
            ("before bar", "count-in beats, then the bar"), ("before cursor", "a few beats before the cursor")][i],
        Field::Listen => [("chord", "the note and its chord group"), ("tick", "every note on that tick"),
            ("all sounding", "the note and what still sounds")][i],
        Field::Advance => [("stay", "the cursor stays"), ("next note", "to the next note in any column"),
            ("next in column", "to this column's next note")][i],
        Field::Ring => (crate::app::RING[i].1, if i == 0 { "they ring on, as written" } else { "after you let go" }),
        _ => ("follow", "the view goes along with playback"),
    }
}

/// The bars on screen as a picture, 10 px wide from x, centred on y: two bars (outlined boxes) one over the other. Its width.
pub(super) fn bars_icon(c: &mut Canvas, x: f32, y: f32, k: Color) -> f32 {
    c.stroke_rect(x, y - 7.0, 10.0, 6.0, k);
    c.stroke_rect(x, y + 1.0, 10.0, 6.0, k);
    10.0
}

/// The global transpose as a picture, 10 px wide from x, centred on y: an arrow up beside an arrow down. Its width.
pub(super) fn transpose_icon(c: &mut Canvas, x: f32, y: f32, k: Color) -> f32 {
    c.triangle([(x, y - 2.0), (x + 5.0, y - 2.0), (x + 2.5, y - 7.0)], k);
    c.bar(x + 1.8, y - 2.5, 1.4, 8.5, k);
    c.triangle([(x + 5.0, y + 2.0), (x + 10.0, y + 2.0), (x + 7.5, y + 7.0)], k);
    c.bar(x + 6.8, y - 6.0, 1.4, 8.5, k);
    10.0
}

/// The controller's edit step as a picture: a note (a dot), then an arrow down from it, to the row A's release goes to.
/// Its width.
pub(super) fn step_icon(c: &mut Canvas, x: f32, y: f32, k: Color) -> f32 {
    c.disc(x + 3.5, y - 6.0, 2.6, k);
    c.bar(x + 2.7, y - 3.0, 1.6, 6.5, k);
    c.triangle([(x - 0.5, y + 2.5), (x + 7.5, y + 2.5), (x + 3.5, y + 8.0)], k);
    c.bar(x - 0.5, y + 9.0, 8.0, 1.5, k);
    8.0
}

/// A PLAY choice as a small picture, 12 px high, starting at x, centred on y. Returns its width.
/// from: |▶ bar start, ↻ loop, ··| before the bar, ··▯ before the cursor;
/// enter: a chord (stacked), a tick (all on one line), all sounding (held notes reaching the line);
/// then: stay (a ring), next note (down and across), next in column (straight down); follow: a playhead and the page.
pub(super) fn play_icon(c: &mut Canvas, f: Field, i: usize, x: f32, y: f32, k: Color) -> f32 {
    const S: f32 = 1.4;                                   // drawn on a 10 px grid, scaled up
    let p = |dx: f32, dy: f32| (x + dx * S, y + dy * S);
    let r = |c: &mut Canvas, dx: f32, dy: f32, w: f32, h: f32| { let (a, b) = p(dx, dy); c.bar(a, b, w * S, h * S, k) };
    let d = |c: &mut Canvas, dx: f32, dy: f32, rad: f32| { let (a, b) = p(dx, dy); c.disc(a, b, rad * S, k) };
    let w = match (f, i) {
        (Field::Mode, 0) => { r(c, 0.0, -5.0, 2.0, 10.0); c.triangle([p(4.0, -4.5), p(4.0, 4.5), p(11.0, 0.0)], k); 11.0 }
        (Field::Mode, 1) => { let (a, b) = p(6.0, 0.0); c.ring(a, b, 4.5 * S, 1.6 * S, k); c.triangle([p(6.0, -8.0), p(6.0, -1.5), p(10.5, -4.75)], k); 12.0 }
        (Field::Mode, 2) => {                             // loop seq: the ring between two bars (the loop's ends)
            r(c, 0.0, -5.0, 1.4, 10.0); let (a, b) = p(7.0, 0.0); c.ring(a, b, 3.6 * S, 1.4 * S, k);
            c.triangle([p(7.0, -6.6), p(7.0, -1.6), p(10.4, -4.1)], k); r(c, 12.6, -5.0, 1.4, 10.0); 14.0
        }
        (Field::Mode, 3) => {                             // locks: the start and end brackets, as on the dots
            r(c, 0.0, -5.0, 1.6, 10.0); r(c, 0.0, -5.0, 4.0, 1.6);
            r(c, 9.4, -5.0, 1.6, 10.0); r(c, 7.0, 3.4, 4.0, 1.6); 11.0
        }
        (Field::Mode, 4) => { d(c, 1.5, 0.0, 1.3); d(c, 5.0, 0.0, 1.3); r(c, 8.5, -5.0, 2.0, 10.0); 11.0 }
        (Field::Mode, _) => { d(c, 1.5, 0.0, 1.3); d(c, 5.0, 0.0, 1.3); let (a, b) = p(8.0, -5.0); c.stroke_rect(a, b, 5.0 * S, 10.0 * S, k); 13.0 }
        (Field::Listen, 0) => { for dy in [-4.0, 0.0, 4.0] { d(c, 5.0, dy, 1.7); } r(c, 7.0, -5.0, 1.0, 10.0); 9.0 }
        (Field::Listen, 1) => { r(c, 0.0, -0.5, 13.0, 1.0); for dx in [1.5, 6.5, 11.5] { d(c, dx, 0.0, 1.7); } 13.0 }
        (Field::Listen, _) => {
            r(c, 0.0, 4.5, 13.0, 1.0);
            for (dx, top) in [(1.5, -5.0), (6.5, -1.0), (11.5, 2.5)] { d(c, dx, top, 1.7); r(c, dx - 0.5, top, 1.0, 4.5 - top); }
            13.0
        }
        (Field::Advance, 0) => { let (a, b) = p(5.0, 0.0); c.ring(a, b, 4.0 * S, 1.5 * S, k); d(c, 5.0, 0.0, 1.3); 10.0 }
        (Field::Advance, 1) => {
            d(c, 1.5, -4.0, 1.5); let (a0, b0) = p(1.5, -4.0); let (a1, b1) = p(8.0, 2.0); c.line(a0, b0, a1, b1, 1.3 * S, k);
            c.triangle([p(11.0, 5.0), p(5.5, 3.5), p(9.5, -0.5)], k);
            12.0
        }
        (Field::Advance, _) => { d(c, 4.0, -4.5, 1.5); r(c, 3.4, -4.5, 1.2, 6.0); c.triangle([p(0.5, 1.0), p(7.5, 1.0), p(4.0, 5.5)], k); 8.0 }
        _ => { let (a, b) = p(0.0, -5.0); c.stroke_rect(a, b, 13.0 * S, 10.0 * S, k); r(c, 6.0, -5.0, 1.5, 10.0); c.triangle([p(8.5, -2.5), p(8.5, 2.5), p(11.5, 0.0)], k); 13.0 }
    };
    w * S
}

/// A choice that has a picture: oscillator waves (saw square pulse triangle sine), filter types (low band high pass,
/// as response curves), a column's kind (notes: a note head; CC: a curve). Drawn 18 × 12 px from x, centred on y;
/// None for any other name. Used beside the value on SOUNDS and the tracks page, and in the popups.
pub(super) fn pick_icon(c: &mut Canvas, name: &str, x: f32, y: f32, k: Color) -> Option<f32> {
    let pts: Vec<(f32, f32)> = match name {
        "saw" => vec![(0.0, 5.0), (8.0, -5.0), (8.0, 5.0), (16.0, -5.0), (16.0, 5.0)],
        "square" => vec![(0.0, 5.0), (0.0, -5.0), (8.0, -5.0), (8.0, 5.0), (16.0, 5.0), (16.0, -5.0)],
        "pulse" => vec![(0.0, 5.0), (0.0, -5.0), (3.0, -5.0), (3.0, 5.0), (8.0, 5.0), (8.0, -5.0), (11.0, -5.0), (11.0, 5.0), (16.0, 5.0)],
        "triangle" => vec![(0.0, 0.0), (4.0, -5.0), (12.0, 5.0), (16.0, 0.0)],
        "tempo" => vec![(2.0, 6.0), (6.0, -6.0), (10.0, -6.0), (14.0, 6.0), (2.0, 6.0), (8.0, 6.0), (11.0, -4.0)],
        "sine" | "CC" => (0..=16).map(|i| (i as f32, -5.0 * (i as f32 / 16.0 * std::f32::consts::TAU).sin())).collect(),
        "low" => vec![(0.0, -2.0), (8.0, -2.0), (10.0, -4.0), (12.0, 0.0), (16.0, 5.0)],
        "band" => vec![(0.0, 5.0), (5.0, 2.0), (8.0, -5.0), (11.0, 2.0), (16.0, 5.0)],
        "high" => vec![(0.0, 5.0), (4.0, 0.0), (6.0, -4.0), (8.0, -2.0), (16.0, -2.0)],
        // the NES triangle's stairs, the noises (long: ragged; metal: a short ragged run repeated), notch, peak
        "nes tri" => vec![(0.0, 4.0), (2.0, 4.0), (2.0, 1.0), (4.0, 1.0), (4.0, -2.0), (6.0, -2.0), (6.0, -5.0), (10.0, -5.0), (10.0, -2.0), (12.0, -2.0), (12.0, 1.0), (14.0, 1.0), (14.0, 4.0), (16.0, 4.0)],
        "noise" => vec![(0.0, 1.0), (2.0, -4.0), (3.0, 3.0), (5.0, -1.0), (6.0, 5.0), (8.0, -5.0), (9.0, 2.0), (11.0, -3.0), (12.0, 4.0), (14.0, -2.0), (16.0, 3.0)],
        "metal" => vec![(0.0, 3.0), (2.0, -4.0), (4.0, 4.0), (6.0, -2.0), (8.0, 3.0), (10.0, -4.0), (12.0, 4.0), (14.0, -2.0), (16.0, 3.0)],
        "notch" => vec![(0.0, -2.0), (6.0, -2.0), (8.0, 5.0), (10.0, -2.0), (16.0, -2.0)],
        "peak" => vec![(0.0, 2.0), (6.0, 2.0), (8.0, -5.0), (10.0, 2.0), (16.0, 2.0)],
        "notes" => { c.disc(x + 6.0, y + 3.0, 3.5, k); c.bar(x + 8.6, y - 7.0, 1.6, 10.0, k); c.bar(x + 8.6, y - 7.0, 5.0, 1.6, k); return Some(16.0) }
        _ => return None,
    };
    for w in pts.windows(2) { c.line(x + 1.0 + w[0].0, y + w[0].1, x + 1.0 + w[1].0, y + w[1].1, 1.5, k); }
    Some(18.0)
}
