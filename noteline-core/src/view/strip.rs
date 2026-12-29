use super::*;

/// The SEQ list writes marks on a row near `y` (the pattern screen's labels by the dots, which sit where those go, give
/// way to them).
pub(super) fn seq_marks_near(app: &App, y: f32) -> bool {
    let l = SeqList::of(app);
    l.shown().any(|i| (l.y(i) - y).abs() < 14.0 && l.list.get(i).is_some_and(|&(s0, s1)| (s0..=s1).any(|s| !app.song.mark(s).is_none())))
}

/// The SEQ list as drawn: its rows (each slot, a folded section as one, then "+"), the cursor's, the first shown.
struct SeqList { list: Vec<(usize, usize)>, rows: usize, cur_row: usize, first: usize, dots: bool }
impl SeqList {
    fn of(app: &App) -> SeqList {
        let list = app.seq_rows();
        // minimal, the cursor elsewhere: a dot a row instead of the numbers, no "+", and what stands right of them closer
        let dots = bare(app) && !(app.focus == Focus::Sequence && app.seq_field.is_none());
        let rows = list.len() + usize::from(!dots);
        let cur_row = list.iter().position(|(a, b)| (*a..=*b).contains(&app.seq_cur)).unwrap_or(rows - 1);
        let first = (cur_row as i32 - SEQ_ROWS as i32 / 2).clamp(0, (rows as i32 - SEQ_ROWS as i32).max(0)) as usize;
        SeqList { list, rows, cur_row, first, dots }
    }
    fn rows(&self) -> usize { self.rows }
    /// The row a slot is on ("+": past the last).
    fn row_of(&self, slot: usize) -> usize { self.list.iter().position(|(a, b)| (*a..=*b).contains(&slot)).unwrap_or(self.list.len()) }
    fn shown(&self) -> std::ops::Range<usize> { self.first..self.rows().min(self.first + SEQ_ROWS) }
    fn y(&self, i: usize) -> f32 { TOP + (i as f32 - self.first as f32) * SEQ_SP }
}

pub(super) fn draw_sequence(c: &mut Canvas, app: &App, playing_slot: Option<usize>) {
    let seq_focus = app.focus == Focus::Sequence;
    // the list's rows: each slot, a folded section as one, then "+"
    let l = SeqList::of(app);
    let dots = l.dots;
    let left = if dots { 46.0 } else { 0.0 };
    // the dots say which view (set of columns) is on screen: the first seven in the degrees' seven colours, 1 to 7, the rest grey
    let dot = SIGN_COLORS.get(app.view.min(app.song.views().len().max(1) - 1)).copied().unwrap_or(0xbdbdbd);
    let (list, rows, cur_row, first) = (&l.list, l.rows(), l.cur_row, l.first);
    let row_of = |slot: usize| l.row_of(slot);
    let y_row = |i: usize| l.y(i);
    let (a, b) = app.seq_sel();
    // a song longer than the list: a thin bar right of it, its height the whole list, lit where the list is, a cyan
    // tick at the cursor's row
    if rows > SEQ_ROWS {
        let (top, h) = (TOP - 9.0, (SEQ_ROWS as f32 - 1.0) * SEQ_SP + 18.0);
        let at = |s: f32| top + h * s / rows as f32;
        let x = SEQ_X + 100.0 - left;
        c.bar(x, top, 2.0, h, 0x262626);
        c.bar(x, at(first as f32), 2.0, at((first + SEQ_ROWS) as f32) - at(first as f32), 0x5a5a5a);
        c.bar(x - 1.0, at(row_of(app.view_slot()) as f32 + 0.5) - 1.0, 4.0, 2.0, col::CYAN);
    }
    let shown = l.shown();
    if let Some((la, lb)) = app.song.loop_range {
        let (ra, rb) = (row_of(la), row_of(lb));
        if rb >= first && ra < first + SEQ_ROWS {                                       // when on screen
            let y0 = y_row(ra.max(first)) - 9.0; let y1 = y_row(rb.min(first + SEQ_ROWS - 1)) + 9.0;
            c.bar(SEQ_X + 4.0, y0, 3.0, y1 - y0, col::LOOP); c.bar(SEQ_X + 4.0, y0, 8.0, 2.0, col::LOOP); c.bar(SEQ_X + 4.0, y1 - 2.0, 8.0, 2.0, col::LOOP);
        }
    }
    // the selection: one block
    if app.seq_anchor.is_some() {
        let mut sel = shown.clone().filter(|i| list.get(*i).is_some_and(|&(s0, s1)| s0 >= a && s1 <= b));
        if let Some(i) = sel.next() { let j = sel.next_back().unwrap_or(i); c.bar_a(SEQ_X + 12.0, y_row(i) - 11.0, 74.0, y_row(j) - y_row(i) + 22.0, col::SEL, 0.38); }
    }
    let (end, mut line) = (shown.end, None);              // (where the section's line on hand began)
    for i in shown {
        let y = y_row(i);
        let Some(&(s0, s1)) = list.get(i) else {
            if app.seq_anchor.is_none() && i == cur_row && seq_focus { c.stroke_rect(SEQ_X + 48.0, y - 11.0, 33.0, 22.0, if app.seq_field.is_none() { col::CYAN } else { col::BOX_DIM }); }
            else if i == cur_row { c.stroke_rect(SEQ_X + 48.0, y - 11.0, 33.0, 22.0, col::BOX_DIM); }
            c.text("+", SEQ_X + 54.0, y, Face::R14, col::FAINT, Align::Left);
            continue;
        };
        // the section: a coloured line down the left, broken where the next one starts
        let si = app.song.section_of(s0);
        let sec = app.song.sections[si];
        let sc = SECTION_COLORS[sec.color as usize % SECTION_COLORS.len()];
        let starts = sec.start == s0 && si > 0;
        let ends = app.song.sections.get(si + 1).is_some_and(|n| n.start == s1 + 1);
        let (ty, by) = (if starts { y - 8.0 } else { y - 11.0 }, if ends { y + 8.0 } else { y + 11.0 });
        // (drawn whole with its last row on screen: one line with round ends)
        let top = *line.get_or_insert(ty);
        if ends || !list.get(i + 1).is_some_and(|_| i + 1 < end) { c.bar(SEQ_X - 3.0, top, 3.0, by - top, sc); line = None; }
        // the locks' slots: the same brackets as on the dot line
        if app.player.lock_start.is_some_and(|l| (s0..=s1).contains(&l.0)) { c.bar(SEQ_X + 86.0 - left, y - 6.0, 8.0, 2.0, col::PLAY_LOCK); c.bar(SEQ_X + 86.0 - left, y - 6.0, 2.0, 8.0, col::PLAY_LOCK); }
        if app.player.lock_end.is_some_and(|l| (s0..=s1).contains(&l.0)) { c.bar(SEQ_X + 86.0 - left, y + 4.0, 8.0, 2.0, col::PLAY_LOCK); c.bar(SEQ_X + 86.0 - left, y - 2.0, 2.0, 8.0, col::PLAY_LOCK); }
        if playing_slot.is_some_and(|p| (s0..=s1).contains(&p)) { c.triangle([(SEQ_X + 13.0, y - 5.0), (SEQ_X + 20.0, y), (SEQ_X + 13.0, y + 5.0)], col::CYAN); }
        if !dots { c.text(&slot_no(s0), SEQ_X + 23.0, y, Face::R12, col::DIM, Align::Left); }
        // the slots' marks (a folded section: what each of its slots has, as far as they fit)
        let mut mx = SEQ_X + 109.0 - left;
        for s in s0..=s1 { let m = app.song.mark(s); if !m.is_none() { mx += mark_signs(c, &m, mx, y, true, VX0 - 12.0, col::MARK) + 2.0; } }
        let here = i == cur_row;
        if dots { c.disc(SEQ_X + 32.0, y, if here { 4.5 } else { 2.0 }, dot); continue; }
        let w = if sec.fold {
            // folded: how many slots it hides, in its colour
            let fc = if here { sc } else { dim(sc, 0.8) };
            c.triangle([(SEQ_X + 55.0, y - 5.0), (SEQ_X + 61.0, y), (SEQ_X + 55.0, y + 5.0)], fc);
            // smaller as it grows: it ends before the locks' brackets
            let n = (s1 - s0 + 1).to_string();
            let face = [Face::B16, Face::B12, Face::B11, Face::B9].into_iter().find(|f| c.measure(&n, *f) <= 19.0).unwrap_or(Face::B9);
            c.text(&n, SEQ_X + 64.0, y, face, fc, Align::Left) + 10.0
        } else {
            c.text(&pat_no(app.song.seq[s0]), SEQ_X + 54.0, y, Face::B16, if here { col::TEXT } else { 0xbdbdbd }, Align::Left)
        };
        if here { c.stroke_rect(SEQ_X + 48.0, y - 11.0, (w + 12.0).clamp(33.0, 36.0), 22.0, if seq_focus && app.seq_field.is_none() { col::CYAN } else { col::BOX_DIM }); }
    }
    if app.marks_map.is_some() && seq_focus { c.pop_at = Some((SEQ_X, VX0, y_row(cur_row))); }   // the marks map: drawn last, beside it
}

/// The sections' colours (the SEQ list's lines), by `Section::color`.
pub const SECTION_COLORS: [Color; crate::model::SECTION_COLORS as usize] = [0x5aa9ff, 0xffa94d, 0xa6e05a, 0xff6fae, 0xb08cff, 0xf2d64b, 0x4fd1c5, 0xff6b5b];

/// A strip block's label: small, dim, over its top row.
pub(super) fn strip_label(c: &mut Canvas, t: &str, y: f32) { c.text(t, STRIP_L - 4.0, y, Face::B9, 0x4a4a4a, Align::Left); }

/// The page map (M8 style), bottom right just above the piano on every page: where you are among the pages
/// (`App::MAP`), the current one lit; N M , . step to its neighbours.
pub(super) fn draw_map(c: &mut Canvas, app: &App) {
    // at the foot of the left strip on every page, its lowest row on the PLAY line; PAGES over its top row (no SND
    // row without the sounds)
    let here = app.area();
    let top = app.map_cells().iter().map(|c| c.2).min().unwrap_or(0) as f32;
    strip_label(c, "PAGES", MAP_Y + top * MAP_CH - LABEL_UP);
    for (a, x, y) in app.map_cells() {
        let label = match a {
            Area::Sequence => "SEQ", Area::Pattern => "PAT", Area::Tracks => "TRK", Area::Sounds => "SND", Area::Mixer => "MIX",
            Area::Files => "FILE", Area::Setup => "SET", Area::Play => "PLAY", Area::Capture => "SMP", Area::Rhythm => "RHY", Area::Rig(k) => crate::rig::KINDS[k as usize].name,
        };
        map_cell(c, map_cx(x as usize), MAP_Y + y as f32 * MAP_CH, MAP_CW, label, a == here);
        // the RHY page's chain plays with the song: its dot, on every page
        if a == Area::Rhythm && app.rhythm_on() { c.disc(map_cx(x as usize) - 16.0, MAP_Y + y as f32 * MAP_CH, 2.5, col::TRACK[9]); }
    }
}

/// The middle of the strip maps' column `i`.
pub(super) fn map_cx(i: usize) -> f32 { MAP_X + i as f32 * MAP_CW + MAP_CW / 2.0 }

/// A cell of one of the strip's maps: its label, lit when it is where you are.
pub(super) fn map_cell(c: &mut Canvas, cx: f32, cy: f32, cw: f32, label: &str, on: bool) {
    if on { c.bar_a(cx - cw / 2.0 + 1.0, cy - 7.0, cw - 2.0, MAP_CH, col::CYAN, 0.16); }
    c.text(label, cx, cy, Face::B11, if on { col::CYAN } else { 0x5a5a5a }, Align::Center);
}

/// The views list, in the left strip above the maps: a row per view (I / O go down / up it), each with its columns'
/// colours and numbers, a number bright where the cursor's pattern has notes (or points) in that column; the view on
/// screen lit. Like the views block of the tracks page, where they are edited. Its last row sits a block gap above the
/// LAYOUT label, its own label VIEWS over its first row; a row too wide for the strip shows its numbers alone (coloured),
/// or its columns as bars only.
pub(super) fn draw_views_list(c: &mut Canvas, app: &App) {
    const ROWS: usize = 5;
    const GAP: f32 = 3.0;
    let views = app.song.views();
    let n = views.len();
    let cur = app.view.min(n - 1);
    let first = cur.saturating_sub(ROWS / 2).min(n.saturating_sub(ROWS));
    let shown = n.min(ROWS);
    let bottom = VIEWS_BOTTOM + strip_dy(app);
    let y0 = bottom - (shown as f32 - 1.0) * MAP_CH;
    let pat = &app.song.patterns[app.song.seq[app.view_slot().min(app.song.seq.len() - 1)]];
    let x0 = STRIP_L;
    strip_label(c, "VIEWS", y0 - LABEL_UP);
    // the columns start after the widest view number shown (10 and up take two digits)
    let cols_x = x0 + c.measure(&n.min(first + ROWS).to_string(), Face::B11) + 6.0;
    let room = VX0 - 24.0 - cols_x;
    #[allow(clippy::needless_range_loop)]
    for li in first..n.min(first + ROWS) {
        let y = y0 + (li - first) as f32 * MAP_CH;
        let on = li == cur;
        if on { c.bar_a(x0 - 4.0, y - 7.0, VX0 - 24.0 - x0, MAP_CH, col::CYAN, 0.16); }
        // a view none of whose columns plays (all muted, or something else soloed): its number dim
        let silent = !views[li].iter().any(|vi| app.song.audible(*vi));
        c.text(&(li + 1).to_string(), x0, y, Face::B11, if on { if silent { dim(col::CYAN, 0.5) } else { col::CYAN } } else if silent { 0x343434 } else { 0x5a5a5a }, Align::Left);
        let mut x = cols_x;
        // two-digit numbers may not fit the strip: then the numbers alone, in their column's colour; if even
        // that is too wide, the columns as bars only (full, empty, muted, soloed by colour)
        let width = |extra: f32| views[li].iter().map(|vi| extra + c.measure(&(vi + 1).to_string(), Face::B9) + GAP).sum::<f32>();
        let (wide, bare) = (width(0.0) > room, width(4.0) > room);
        for &vi in &views[li] {
            if bare && !wide {
                let (t, audible) = (&app.song.tracks[vi], app.song.audible(vi));
                let full = pat.get(vi).is_some_and(|v| !v.notes.is_empty() || !v.points.is_empty());
                let k = if t.mute { col::MUTE } else if t.solo { col::SOLO } else if !audible { dim(track_color(app, vi), 0.3) }
                    else if full { track_color(app, vi) } else { dim(track_color(app, vi), 0.45) };
                x += c.text(&(vi + 1).to_string(), x, y, Face::B9, k, Align::Left) + GAP;
                continue;
            }
            if wide {
                let (t, audible) = (&app.song.tracks[vi], app.song.audible(vi));
                let full = pat.get(vi).is_some_and(|v| !v.notes.is_empty() || !v.points.is_empty());
                let k = if t.mute { col::MUTE } else if t.solo { col::SOLO } else if !audible { dim(track_color(app, vi), 0.3) }
                    else if full { track_color(app, vi) } else { dim(track_color(app, vi), 0.45) };
                c.bar(x, y - 4.0, 3.0, 8.0, k);
                x += 7.0;
                continue;
            }
            let audible = app.song.audible(vi);
            c.bar(x, y - 4.0, 2.0, 8.0, if audible { track_color(app, vi) } else { dim(track_color(app, vi), 0.3) });
            let full = pat.get(vi).is_some_and(|v| !v.notes.is_empty() || !v.points.is_empty());
            // the number in red while muted, yellow while soloed (no box: the list is narrow)
            let t = &app.song.tracks[vi];
            let fc = if t.mute { col::MUTE } else if t.solo { col::SOLO } else if !audible { 0x3a3a3a } else if full { 0xbdbdbd } else { 0x4a4a4a };
            x += 4.0 + c.text(&(vi + 1).to_string(), x + 3.0, y, Face::B9, fc, Align::Left) + GAP;
        }
    }
    if first > 0 { c.text("↑", x0 - 12.0, y0, Face::B9, col::FAINT, Align::Left); }
    if first + ROWS < n { c.text("↓", x0 - 12.0, bottom, Face::B9, col::FAINT, Align::Left); }
}

/// The layout map, in the left strip between the views list and the HELP FILE SET row: how the pattern is shown
/// (`App::LAYOUT_MAP`), the current one lit; V + U I O P step on it, V tapped goes to the next.
pub(super) fn draw_layout_map(c: &mut Canvas, app: &App) {
    let here = app.layout_here();
    let can = app.layout_cells();
    let ly = LAYOUT_Y + strip_dy(app);
    strip_label(c, "LAYOUT", ly - LABEL_UP);
    for &(l, seam, x, y) in App::LAYOUT_MAP.iter() {
        // a cross: HARM on top, MONO MULTI SPLIT, DRUM under MULTI (the steps go by the same grid)
        let row = y as f32;
        let label = match (l, seam) {
            (Layout::Columns, false) => "MULTI", (Layout::Columns, true) => "SPLIT", (Layout::Bars, _) => "MONO", (Layout::Overview, _) => "HARM",
            (Layout::Drums, _) => "DRUM",
        };
        let (cx, cy) = (map_cx(x as usize), ly + row * MAP_CH);
        // DRUM only on drum views: elsewhere it is there, faint, and steps pass it by
        if can.iter().any(|c| (c.0, c.1) == (l, seam)) { map_cell(c, cx, cy, MAP_CW, label, (l, seam) == here); }
        else { c.text(label, cx, cy, Face::B11, 0x2c2c2c, Align::Center); }
    }
}

/// The rarely used pages, HELP FILE SET, as a row of their own above the page map: `/` goes along it (from another
/// page: into help), ESC or a page-map step back out. The one open lit.
pub(super) fn draw_util_map(c: &mut Canvas, app: &App) {
    let here = app.util_here();
    let names: &[&str] = if app.has_area(Area::Setup) { &["HELP", "FILE", "SET"] } else { &["HELP", "FILE"] };
    let uy = UTIL_Y + strip_dy(app);
    strip_label(c, "SETTINGS", uy - LABEL_UP);
    for (i, name) in names.iter().enumerate() {
        map_cell(c, map_cx(i), uy, MAP_CW, name, here == Some(i));
    }
}
