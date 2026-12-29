use super::*;

impl App {
    /// The cursor's time onto the start of the row holding it (past the bar's end: the last row).
    pub(super) fn clamp_row(&mut self) { self.cur_t = self.row_time(); }
    /// The cursor's row in its column: the one holding its time.
    pub fn cur_s(&self) -> usize { self.voice(self.cur_v).row_of(self.cur_t) }
    /// The cursor onto row `s` of its column (the last one past the end).
    pub fn set_row(&mut self, s: usize) { let v = self.voice(self.cur_v); self.cur_t = v.rows[s.min(v.rows.len() - 1)]; }

    // ----- editing helpers -----
    /// What a new note at the cursor copies: the note above (in this pattern, else the last one in the slots before it),
    /// else the column's own velocity and length (tracks page VEL / LEN) at the pitch of the note below, if any.
    pub(super) fn copy_source(&self) -> Note {
        let k = key(self.row_time());
        if let Some(n) = self.note_before(self.cur_v, k, false) { return n; }
        self.fresh_note(self.cur_v, k)
    }
    /// A note with the column's own velocity and length, at the pitch of the first note after `k` (none: middle C).
    pub(super) fn fresh_note(&self, vi: usize, k: i64) -> Note {
        let below = self.voice(vi).notes.range(k + 1..).map(|(_, n)| n).find(|n| !n.is_blank());
        let t = self.song.tracks.get(vi);
        Note { midi: below.map_or(DEFAULT_NOTE.midi, |n| n.midi), vel: t.map_or(DEFAULT_NOTE.vel, |t| t.vel), len: t.map_or(DEFAULT_NOTE.len, |t| len_of_pct(t.len)), off: 0, fx: vec![] }
    }
    /// The last note before time key `k` in column `vi`: in this pattern, else the last one of the slots before it in
    /// the sequence (nearest first). `blanks`: a blank counts too (a chord voicing carries on as it was).
    pub(super) fn note_before(&self, vi: usize, k: i64, blanks: bool) -> Option<Note> {
        let ok = |n: &&Note| blanks || !n.is_blank();
        if let Some(n) = self.voice(vi).notes.range(..k).map(|(_, n)| n).rev().find(ok) { return Some(n.clone()); }
        (0..self.view_slot().min(self.song.seq.len())).rev()
            .find_map(|s| self.song.patterns[self.song.seq[s]].get(vi).and_then(|v| v.notes.values().rev().find(ok).cloned()))
    }
    pub(super) fn has_note_above(&self) -> bool {
        let v = self.voice(self.cur_v);
        (0..self.cur_s()).any(|i| v.note_at_row(i).is_some_and(|n| !n.is_blank()))
    }
    pub(super) fn insert_note(&mut self) -> Note {
        if let Some(n) = self.note_at() { return n.clone(); }
        let mut n = self.page_hit().unwrap_or_else(|| self.copy_source());      // (RHY: every hit is the page's one)
        if self.layout == Layout::Drums { n.midi = crate::sound::DRUM_BASE as i32 + self.lane_pc(self.cur_v); }   // the lane's own drum
        n.fx.clear();                               // a new note copies pitch, velocity, length: not the fx
        if !self.has_note_above() { n.off = 0; }    // and the nudge only from the note above it
        let k = key(self.row_time());
        let (v, s) = (self.cur_v, n.clone());
        self.voice_mut(v).notes.insert(k, s);
        self.place_len(v, k);
        self.voice(v).notes[&k].clone()
    }
    pub(super) fn delete_note(&mut self) { let k = key(self.row_time()); self.delete_in_group(self.cur_v, k); }
    /// The scale and root in force at row `r` of column `vi`: what the column came into this slot in
    /// (the track's, changed by the fx of the slots before), changed by any scale / key fx up to that row.
    pub fn track_at(&self, vi: usize, r: usize) -> Track {
        let mut t = self.song.tracks[vi].clone();
        let v = self.voice(vi);
        (t.root, t.scale) = self.song.tonality_at(self.view_slot(), vi, v.rows[r.min(v.rows.len() - 1)]);
        t
    }
    pub(super) fn with_note(&mut self, f: impl FnOnce(&mut Note, &Track)) -> Option<Note> {
        let (v, s) = (self.cur_v, self.cur_s());
        let track = self.track_at(v, s);
        let n = self.note_mut(v, s)?;
        f(n, &track);
        Some(n.clone())
    }
    pub fn is_cc(&self, vi: usize) -> bool { self.song.tracks.get(vi).is_some_and(|t| t.points()) }
    pub fn point_at(&self) -> Option<&Point> { self.voice(self.cur_v).point_at_row(self.cur_s()) }
    /// The fx the cursor is on, if it is on one (not on the "+" slot).
    pub fn fx_at(&self) -> Option<Fx> { self.note_at()?.fx.get(self.cur_fx?).copied() }
    /// How many fx slots a note row offers: its fx, plus a "+" while there is room.
    pub(super) fn fx_slots(&self) -> usize { self.note_at().map_or(0, |n| (n.fx.len() + 1).min(MAX_FX)) }
    pub(super) fn cur_track_ch(&self) -> u8 { self.song.tracks[self.cur_v].ch }
    /// Copy the selection (columns × time; just the cursor row without one).
    pub(super) fn copy_rows(&mut self) { let cols = self.sel_cols(); self.copy_cols(&cols); }
    /// Copy the selected time of these columns.
    pub(super) fn copy_cols(&mut self, cols: &[usize]) {
        let (t0, t1) = self.sel_span();
        fn grab<T: Clone>(m: &std::collections::BTreeMap<Tk, T>, t0: Tk, t1: Tk) -> Vec<(Tk, T)> {
            m.range(t0..t1).map(|(t, x)| (t - t0, x.clone())).collect()
        }
        let voices = cols.iter().map(|&vi| { let v = self.voice(vi); ClipVoice { notes: grab(&v.notes, t0, t1), points: grab(&v.points, t0, t1) } }).collect();
        let rows = cols.iter().map(|&vi| self.voice(vi).rows.iter().filter(|t| **t >= t0 && **t < t1).count()).max().unwrap_or(1).max(1);
        self.clip = Some(Clip { span: t1 - t0, voices, rows });
    }

    /// Paste at the cursor row, the copied columns going into the cursor's column and the ones to its
    /// right: in each, the copied span (cut at the end of the bar) is cleared, then each note (or CC
    /// point) lands on the nearest row of that span. Works across tracks, patterns and different splits.
    pub(super) fn paste_rows(&mut self) { self.paste_at(self.row_time()); }
    /// Paste with the copy starting at `t0` (duplicate: right after the span, whatever the columns' rows).
    pub(super) fn paste_at(&mut self, t0: Tk) {
        let Some(clip) = self.clip.clone() else { return };
        let t1 = (t0 + clip.span).min(self.song.slot_end(self.view_slot()));
        /// Into the span's rows; returns how many landed on a row already taken (merged away).
        fn put<T>(m: &mut std::collections::BTreeMap<Tk, T>, rows: &[Tk], t0: Tk, t1: Tk, items: Vec<(Tk, T)>) -> usize {
            m.retain(|t, _| *t < t0 || *t >= t1);
            let mut lost = 0;
            for (dt, x) in items {
                let want = t0 + dt;
                if want >= t1 { continue; }
                let best = rows.iter().copied().fold(rows[0], |p, r| if (r - want).abs() < (p - want).abs() { r } else { p });
                if let std::collections::btree_map::Entry::Vacant(e) = m.entry(best) { e.insert(x); } else { lost += 1; }
            }
            lost
        }
        // into the cursor's column and the ones right of it on screen (a CC column takes only points, a note one notes)
        // (the bars view shows one column: only that one, 2026-11-26: a wider copy went into columns off screen)
        let cols = if self.layout == Layout::Bars { vec![self.cur_v] } else { self.screen_cols() };
        let after: Vec<usize> = match cols.iter().position(|c| *c == self.cur_v) { Some(p) => cols[p..].to_vec(), None => vec![self.cur_v] };
        let mut lost = 0;
        for (cv, vi) in clip.voices.into_iter().zip(after) {
            let cc = self.is_cc(vi);
            // a point lands in its new column's range (a CC value of 0 pasted into a tempo column is no 0 bpm, 2026-11-26)
            let (lo, hi) = self.song.tracks[vi].point_range();
            let points: Vec<(Tk, Point)> = cv.points.into_iter().map(|(t, p)| (t, Point { val: p.val.clamp(lo, hi), ..p })).collect();
            let v = self.voice_mut(vi);
            let rows: Vec<Tk> = v.rows.iter().copied().filter(|t| *t >= t0 && *t < t1).collect();
            if rows.is_empty() { continue; }
            lost += if cc { put(&mut v.points, &rows, t0, t1, points) } else { put(&mut v.notes, &rows, t0, t1, cv.notes) };
        }
        self.tell_merged(lost);
    }
    /// Says on the status line how many notes (CC points too) this key merged onto others: several on one row keep
    /// the first (dividing into fewer rows, re-ticking, pasting onto fewer rows, a chained column taking its leader's).
    pub(super) fn tell_merged(&mut self, n: usize) {
        if n == 0 { return; }
        let at = self.last_key_at;
        let n = if self.merged.0 == at { self.merged.1 + n } else { n };
        self.merged = (at, n);
        let (what, them) = if n == 1 { ("note", "it") } else { ("notes", "them") };
        self.ms_msg = Some((at, format!("{n} {what} merged onto others (undo brings {them} back)")));
    }

    /// Delete every note and CC point in the selection.
    pub(super) fn clear_sel(&mut self) {
        let (t0, t1) = self.sel_span();
        let out = |k: &Tk| *k < t0 || *k >= t1;
        let mut gone: Vec<(usize, i64)> = vec![];
        for vi in self.sel_cols() {
            let v = self.voice_mut(vi);
            gone.extend(v.notes.keys().filter(|k| !out(k)).map(|k| (vi, *k)));
            v.notes.retain(|k, _| out(k)); v.points.retain(|k, _| out(k));
        }
        for (vi, k) in gone { self.delete_in_group(vi, k); }   // a chord goes as a whole
    }

    /// The longest the note at row `r` of column `vi` can get without reaching the next note
    /// (a whole note if it is the last one).
    pub fn len_cap(&self, vi: usize, r: usize) -> Tk {
        let v = self.voice(vi);
        let (Some(n), Some(t)) = (v.note_at_row(r), v.rows.get(r)) else { return WHOLE };
        match v.notes.range(*t + 1..).next() {
            Some((nk, nn)) => (nk + nn.off - t - n.off).clamp(0, WHOLE),
            None => WHOLE,
        }
    }

    /// A note just placed at key `k` of column `vi` plays legato (`Voice::place_len`).
    pub(super) fn place_len(&mut self, vi: usize, k: Tk) { self.voice_mut(vi).place_len(k); }
    /// Apply `f` to the note at the cursor, or (`all`) to every note of its chord group at that time.
    /// Gives each changed note with its column and root, to audition them.
    pub(super) fn edit_notes(&mut self, all: bool, mut f: impl FnMut(&mut Note, &Track, Tk)) -> Vec<(usize, Note, i32)> {
        let t = self.row_time();
        let k = key(t);
        let (a, b) = if all { self.group(self.cur_v, t) } else { (self.cur_v, self.cur_v) };
        let mut out = vec![];
        for g in a..=b {
            let r = self.voice(g).nearest_row(t);
            if !near(self.voice(g).rows[r], t) { continue; }
            let (track, cap) = (self.track_at(g, r), self.len_cap(g, r));
            if let Some(n) = self.note_mut_at(g, k) { f(n, &track, cap); out.push((g, n.clone(), track.root)); }
        }
        out
    }
    /// SHIFT+X on an empty row of a chord group: every column of the group gets a copy of its own note
    /// above (pitch, velocity, length; a blank stays a blank), so a chord voicing carries on as it was.
    pub(super) fn add_chord_above(&mut self, now: f64) {
        let t = self.row_time();
        let k = key(t);
        let (a, b) = self.group(self.cur_v, t);
        for g in a..=b {
            // the note above (this pattern, else the slots before it); none: the column's own velocity and length
            let above = self.note_before(g, k, true);
            let in_pat = self.voice(g).notes.range(..k).next_back().is_some();
            let mut n = above.unwrap_or_else(|| {
                let below = self.voice(g).notes.range(k + 1..).next().map(|(_, n)| n.midi);
                Note { midi: below.unwrap_or(BLANK), ..self.fresh_note(g, k) }
            });
            n.fx.clear();
            if !in_pat { n.off = 0; }                // the nudge comes only from the note above in this bar
            let fresh = !self.voice(g).notes.contains_key(&k);
            self.voice_mut(g).notes.entry(k).or_insert(n.clone());
            if fresh { self.place_len(g, k); }
            let n = self.voice(g).notes[&k].clone();
            let root = self.track_at(g, self.voice(g).nearest_row(t)).root;
            self.player.preview(&self.song, g, &n, root, false, now);
        }
    }
    /// Apply `f` to every note and `p` to every CC point in the selection (all selected columns).
    /// Returns each column's first changed note, to preview them.
    pub(super) fn sel_edit(&mut self, wide: bool, mut f: impl FnMut(&mut Note, &Track, Tk), mut p: impl FnMut(&mut Point, &Track)) -> Vec<(usize, Note, i32)> {
        let (t0, t1) = self.sel_span();
        let cols = if wide { self.with_groups(&self.sel_cols(), t0) } else { self.sel_cols() };
        let mut first: Vec<(usize, Note, i32)> = vec![];
        for vi in cols {
            let Some((a, b)) = self.rows_in(vi, t0, t1) else { continue };
            let cc = self.is_cc(vi);
            for r in a..=b {
                if cc { let tr = self.song.tracks[vi].clone(); if let Some(pt) = self.point_mut(vi, r) { p(pt, &tr); } continue; }
                let (track, cap) = (self.track_at(vi, r), self.len_cap(vi, r));
                if let Some(n) = self.note_mut(vi, r) {
                    f(n, &track, cap);
                    if first.last().is_none_or(|(v, _, _)| *v != vi) { first.push((vi, n.clone(), track.root)); }
                }
            }
        }
        first
    }

    /// Hold-key edits with a selection act on everything in it: X+arrows pitch (CC: value), Z+arrows
    /// velocity, C+arrows length (CC: smoothing), N+arrows nudge, S+arrows the columns' scale / root,
    /// B flat/natural, Z+X deletes. X alone adds nothing. Returns false for keys it leaves alone.
    pub(super) fn sel_key(&mut self, k: Act, m: Mods, repeat: bool, now: f64) -> bool {
        let (wide, over) = (m.shift, m.alt);   // SHIFT: the whole chords the selection touches · ALT+C: over the next note
        let step = |dx: i32, dy: i32| if dx != 0 { dx } else { -dy * 10 };
        let changed = if let Some((dx, dy)) = dir(k) {
            let d = step(dx, dy);
            let semis = self.is_held(Act::Nudge);   // X+N+←→: semitones
            if self.is_held(Act::Edit) {
                self.sel_edit(wide, |n, t, _| if !n.is_blank() { n.midi = pitch_step(t, n.midi, dx, dy, semis) },
                              |p, t| { let (lo, hi) = t.point_range(); p.val = (p.val + d).clamp(lo, hi) })
            } else if self.is_held(Act::Velocity) && over {
                self.hairpin(wide, d);                // F + velocity: a crescendo / diminuendo over the selection
                return true;
            } else if self.is_held(Act::Velocity) {
                self.sel_edit(wide, |n, _, _| n.vel = (n.vel + d).clamp(0, 100), |_, _| {})
            } else if self.is_held(Act::Length) {
                self.sel_edit(wide, |n, _, cap| n.len = grow_c(n.len, d, cap, over, !repeat), |p, _| p.smooth = (p.smooth + d).clamp(0, 100))
            } else if self.is_held(Act::Nudge) {
                let dn = if dx != 0 { dx as Tk * NUDGE_SMALL } else { dy as Tk * NUDGE_BIG };
                let max = self.song.grid() / 2;
                self.sel_edit(wide, |n, _, _| n.off = nudge_step(n.off, dn, max.max(n.off.abs())), |_, _| {})
            } else if self.is_held(Act::Scale) {
                for vi in self.sel_cols() {
                    let t = &mut self.song.tracks[vi];
                    if dx != 0 { t.scale = (t.scale as i32 + dx).rem_euclid(SCALES.len() as i32) as usize; } else { t.root = (t.root - dy).rem_euclid(12); }
                }
                return true;
            } else { return false; }
        } else {
            match k {
                Act::Edit if self.is_held(Act::Velocity) => { if !repeat { self.clear_sel(); self.pat_anchor = None; } return true; }
                Act::Edit => return true,
                // N+BKSP / N+0: no nudge on anything selected
                Act::Delete | Act::Num(0) if self.is_held(Act::Nudge) => self.sel_edit(wide, |n, _, _| n.off = 0, |_, _| {}),
                Act::Accidental => self.sel_edit(wide, |n, _, _| {
                    if n.is_blank() { return; }
                    flip_accidental(n);
                }, |_, _| {}),
                _ => return false,
            }
        };
        if self.is_held(Act::Edit) || k == Act::Accidental { for (vi, n, root) in changed { self.player.preview(&self.song, vi, &n, root, false, now); } }
        true
    }

    /// A crescendo (`d` > 0) or diminuendo over the selection: its first notes keep their velocity, the last ones move by
    /// `d`, the ones between by their share of the way (by time). Again and again: the hairpin grows.
    pub(super) fn hairpin(&mut self, wide: bool, d: i32) {
        let (t0, t1) = self.sel_span();
        let cols = if wide { self.with_groups(&self.sel_cols(), t0) } else { self.sel_cols() };
        let mut last = t0;
        for &vi in &cols { for (k, n) in self.voice(vi).notes.range(t0..t1) { if !n.is_blank() { last = last.max(*k); } } }
        if last <= t0 { return; }                                  // all at one time: nothing to ramp
        for &vi in &cols {
            for (k, n) in self.voice_mut(vi).notes.range_mut(t0..t1) {
                if n.is_blank() { continue; }
                let u = (*k - t0) as f64 / (last - t0) as f64;
                n.vel = (n.vel + (d as f64 * u).round() as i32).clamp(0, 100);
            }
        }
    }

    pub(super) fn preview(&mut self, n: &Note, full: bool, now: f64) {
        let (v, root) = (self.cur_v, self.track_at(self.cur_v, self.cur_s()).root);
        self.player.preview(&self.song, v, n, root, full, now);
    }
    /// The MIDI note the note at the cursor sends (its degree moved up by the root in force there, then the global transpose).
    pub fn sent_pitch(&self) -> Option<i32> { Some(self.note_at().filter(|n| !n.is_blank())?.midi + self.track_at(self.cur_v, self.cur_s()).root + self.song.shift_of(self.cur_v)).filter(|p| (0..=127).contains(p)) }

    /// Keys on a CC column, same grammar as notes: X adds a point (on the curve), X+←→ / X+↑↓ moves
    /// its value ±1 / ±10, C+←→ / C+↑↓ its smoothing into the next point, Z+X or Backspace deletes it.
    /// Returns false for what the note grammar handles the same way (moving, selecting, D splits…).
    pub(super) fn cc_key(&mut self, k: Act, repeat: bool, now: f64) -> bool {
        let (vi, s) = (self.cur_v, self.cur_s());
        let has = self.point_at().is_some();
        let (ch, cc) = (self.cur_track_ch(), self.song.tracks[vi].cc().unwrap_or(0));
        let (tempo, pedal) = (self.song.tracks[vi].is_tempo(), self.song.tracks[vi].pedal());
        let (lo, hi) = self.song.tracks[vi].point_range();
        if let Some((dx, dy)) = dir(k) {
            let d = if dx != 0 { dx } else { -dy * 10 };
            if self.is_held(Act::Edit) || self.is_held(Act::Length) {
                let val_edit = self.is_held(Act::Edit);
                if let Some(p) = self.point_mut(vi, s) {
                    if val_edit { p.val = (p.val + d).clamp(lo, hi); } else { p.smooth = (p.smooth + d).clamp(0, 100); }
                    let v = p.val;
                    if val_edit && !tempo { self.player.send_cc(ch, cc, v, now); }
                }
                return true;
            }
            return self.is_held(Act::Velocity) || self.is_held(Act::Nudge);      // no velocity / nudge on points
        }
        match k {
            Act::Edit if !repeat => {
                if self.is_held(Act::Velocity) { let t = key(self.row_time()); self.remove_point(vi, t); }
                else if !has {
                    // the new point sits on the line where it is (so adding one doesn't change the sound)
                    let t = self.row_time();
                    let v = self.voice(vi);
                    let smooth = v.points.range(..=key(t)).next_back().or(v.points.iter().next()).map_or(DEFAULT_POINT.smooth, |(_, p)| p.smooth);
                    // a tempo point: the tempo there, held (no ramp unless asked); a pedal point: the pedal turned over
                    let (val, smooth) = if tempo {
                        (self.song.tempo_at(self.view_slot(), time_of(t)).round() as i32, 0)
                    } else if pedal {
                        (if v.step_at(time_of(t)).is_some_and(|x| x > 0) { 0 } else { 127 }, 0)
                    } else { (v.cc_at(time_of(t)).map_or(DEFAULT_POINT.val, |x| x.round() as i32), smooth) };
                    self.voice_mut(vi).points.insert(key(t), Point { val, smooth });
                    if !tempo { self.player.send_cc(ch, cc, val, now); }
                }
                true
            }
            Act::Delete if self.pat_anchor.is_none() => { let t = key(self.row_time()); self.remove_point(vi, t); true }
            Act::Hear => { if let Some(p) = self.point_at().copied().filter(|_| !tempo) { self.player.send_cc(ch, cc, p.val, now); } true }
            Act::OctDown | Act::OctUp | Act::Accidental => true,
            Act::Num(0) if !self.is_held(Act::Divide) => true,         // no blank notes on a CC column
            _ if note_key(k).is_some() && !self.is_held(Act::Divide) => true,
            _ => false,
        }
    }

    /// The kinds map over the cursor's fx slot, on its kind; on the "+" slot on the kind a new one would get.
    pub(super) fn open_fx_map(&mut self) {
        let f = self.fx_at().or_else(|| self.fx_above(self.cur_fx.unwrap_or(0)))
            .or_else(|| self.note_at().and_then(|n| n.fx.last().copied()));
        self.fx_map = Some(f.and_then(|f| self.fx_map_pos(&f)).unwrap_or((0, 0)));
    }

    /// The fx kinds map's rows, (name, what each cell puts on the note): TIME, PITCH, TOUCH (`FX_MAP`), then the
    /// articulations the cursor column's instrument plays, five to a row (ART).
    pub fn fx_map_rows(&self) -> Vec<(&'static str, Vec<Fx>)> {
        let mut rows: Vec<(&'static str, Vec<Fx>)> = FX_MAP.iter().zip(FX_MAP_ROWS).map(|(r, n)| (n, r.iter().filter(|k| self.fx_kinds().contains(k)).map(|k| Fx::new(*k)).collect())).collect();
        for chunk in self.col_arts(self.cur_v).chunks(5) { rows.push(("ART", chunk.iter().map(|a| Fx { kind: FxKind::Art, val: *a as i32 }).collect())); }
        rows
    }
    /// The kinds of fx there are here: all, but the key's on RHY (one sound at one pitch; it would shift every chain's hits).
    fn fx_kinds(&self) -> &'static [FxKind] { if self.inner.is_some() { &FX_KINDS[..FX_KINDS.len() - 1] } else { &FX_KINDS } }
    /// Where an fx sits on the kinds map (an articulation on its own cell; one the instrument doesn't play: nowhere).
    pub fn fx_map_pos(&self, f: &Fx) -> Option<(usize, usize)> {
        self.fx_map_rows().iter().enumerate()
            .find_map(|(r, row)| row.1.iter().position(|g| g.kind == f.kind && (f.kind != FxKind::Art || g.val == f.val)).map(|c| (r, c)))
    }
    /// The articulations (places in `sound::ARTS`) column `vi`'s built-in instrument plays: none for MIDI, an Audio
    /// Unit, a CC column, a build without the sounds.
    pub fn col_arts(&self, vi: usize) -> &'static [u8] {
        if !self.shell.sound_on { return &[]; }
        let Some(t) = self.song.tracks.get(vi).filter(|t| t.cc().is_none() && t.sound != 0) else { return &[] };
        match crate::sound::instruments(&self.song).iter().find(|(c, _)| *c == t.ch) {
            Some((_, s)) if *s != crate::sound::AU => (self.shell.sound_arts)(s),
            _ => &[],
        }
    }
    /// A new articulation fx on column `vi`: its instrument's first.
    fn first_art(&self, vi: usize) -> i32 { self.col_arts(vi).first().map_or(0, |a| *a as i32) }

    /// The fx a kinds map cell puts on the cursor's slot, with its value: the slot's own when it already has that kind
    /// (an articulation: that one), else the nearest earlier note's in the column (this bar and the ones before it in
    /// the sequence) with that kind, else the kind's default (a key fx: the key in force). What the map shows, LT
    /// plays and picking keeps.
    pub fn fx_candidate(&self, pick: Fx) -> Fx {
        let same = |f: &Fx| f.kind == pick.kind && (pick.kind != FxKind::Art || f.val == pick.val);
        if let Some(f) = self.fx_at().filter(same) { return f; }
        let t = self.row_time();
        let slot = self.view_slot();
        for s in (0..=slot).rev() {
            let v = &self.song.patterns[self.song.seq[s]][self.cur_v];
            let found = v.notes.iter().rev().filter(|(k, _)| s < slot || **k < t).find_map(|(_, n)| n.fx.iter().find(|f| same(f)));
            if let Some(f) = found { return *f; }
        }
        if pick.kind == FxKind::Ton { let tr = self.track_at(self.cur_v, self.cur_s()); return Fx { kind: FxKind::Ton, val: ton_val(tr.root, tr.scale) }; }
        pick
    }
    /// `f` on the cursor's fx slot (on "+": a new one).
    fn put_fx(&mut self, f: Fx) {
        let i = self.cur_fx.unwrap_or(0);
        if self.fx_at() == Some(f) { return; }
        self.with_note(|n, _| if i < n.fx.len() { n.fx[i] = f; } else if n.fx.len() < MAX_FX { n.fx.push(f); });
    }
    /// LT / ENTER in the kinds map: the note heard with `f` on its slot, as ENTER plays it (its chord group sharing
    /// what the group shares), the cursor staying; the song is as it was after.
    fn hear_fx(&mut self, f: Fx, now: f64) {
        let before = self.song.clone();
        self.put_fx(f);
        let (p, v) = (self.view_pat_index(), self.cur_v);
        self.song.settle_triggers(p, v);
        let a = std::mem::replace(&mut self.advance, Advance::Stay);
        self.audition(self.listen, now);
        self.advance = a;
        self.song = before;
    }

    /// Keys while the fx kinds map is open: the arrows walk it (↑↓ keep the column as near as the row allows),
    /// edit picks the kind (one undo step; a new kind starts at its default value, a key fx at the column's key),
    /// velocity (pad B) or ESC closes it as it was; any other key closes it and does its own job.
    pub(super) fn fx_map_key(&mut self, k: Act, repeat: bool) -> bool {
        let Some((r, c)) = self.fx_map else { return false };
        if self.focus != Focus::Pattern || self.cur_fx.is_none() || self.note_at().is_none() { self.fx_map = None; return false; }
        let map = self.fx_map_rows();
        if let Some(d) = dir(k) {
            self.fx_map = Some(grid_step(&map.iter().map(|r| r.1.len()).collect::<Vec<_>>(), (r, c), d));
            return true;
        }
        if repeat { return true; }
        match k {
            Act::Edit => {
                self.fx_map = None;
                self.input.armed.edit_alone = false;
                let Some(&pick) = map.get(r).and_then(|row| row.1.get(c)) else { return true };
                self.put_fx(self.fx_candidate(pick));
                true
            }
            // hear the note with the kind under the cursor, as picking it would make it (the map stays open)
            Act::Hear => {
                if let Some(&pick) = map.get(r).and_then(|row| row.1.get(c)) { let now = self.last_key_at; self.hear_fx(self.fx_candidate(pick), now); }
                true
            }
            Act::Velocity | Act::Back => { self.fx_map = None; true }
            _ => { self.fx_map = None; false }
        }
    }

    /// Keys while the cursor is on a note's fx slot (→ from the note): X adds an effect on the "+"
    /// slot; X+←→ its value ±1, X+↑↓ ±10 (a key fx: ←→ root, ↑↓ scale), A+X+↑↓ (Shift) the kind; Z+X or Backspace deletes it.
    pub(super) fn fx_key(&mut self, k: Act, m: Mods, repeat: bool) -> bool {
        let kinds = self.fx_kinds();
        let Some(i) = self.cur_fx else { return false };
        let has = self.fx_at().is_some();
        let (arts, first_art) = (self.col_arts(self.cur_v), self.first_art(self.cur_v));
        if let Some((dx, dy)) = dir(k) {
            if !self.is_held(Act::Edit) { return false; }
            if has && self.fx_at().is_some_and(|f| f.kind == FxKind::Art) && !m.shift {
                // an articulation: X+arrows step through the instrument's (all of them where it has none)
                let d = if dx != 0 { dx } else { -dy };
                self.with_note(|n, _| {
                    let f = &mut n.fx[i];
                    f.val = match arts.iter().position(|a| *a as i32 == f.val) {
                        Some(j) => arts[(j as i32 + d).rem_euclid(arts.len() as i32) as usize] as i32,
                        None if !arts.is_empty() => arts[0] as i32,
                        None => (f.val + d).rem_euclid(crate::sound::ARTS.len() as i32),
                    };
                });
                return true;
            }
            if has {
                self.with_note(|n, track| {
                    let f = &mut n.fx[i];
                    let (lo, hi) = f.kind.range();
                    if dx != 0 && f.kind == FxKind::Ton {
                        // X+←→ the root, SHIFT+X+←→ the scale
                        let (r, s) = ton_parts(f.val);
                        f.val = if m.shift { ton_val(r, (s as i32 + dx).rem_euclid(SCALES.len() as i32) as usize) } else { ton_val(r + dx, s) };
                    } else if dx != 0 {
                        let d = dx * if m.shift { 10 } else { 1 };
                        f.val = fx_step(f, d, lo, hi);
                    } else if !m.shift {
                        // X+↑↓ a big step: ±10, or on a key fx the scale
                        if f.kind == FxKind::Ton { let (r, s) = ton_parts(f.val); f.val = ton_val(r, (s as i32 - dy).rem_euclid(SCALES.len() as i32) as usize); }
                        else { let d = -dy * 10; f.val = fx_step(f, d, lo, hi); }
                    } else {
                        // A+X+↑↓ (Shift): the kind
                        let j = kinds.iter().position(|x| *x == f.kind).unwrap_or(0) as i32;
                        *f = Fx::new(kinds[(j - dy).rem_euclid(kinds.len() as i32) as usize]);
                        if f.kind == FxKind::Ton { f.val = ton_val(track.root, track.scale); }
                        if f.kind == FxKind::Art { f.val = first_art; }
                    }
                });
            }
            return true;
        }
        let remove = |a: &mut App| { a.with_note(|n, _| { n.fx.remove(i); }); a.cur_fx = Some(i.min(a.fx_slots().saturating_sub(1))); };
        match k {
            Act::Edit if !repeat && self.is_held(Act::Velocity) => { if has { remove(self); } true }
            Act::Edit if !repeat => {
                self.input.armed.fx_map = has;                                  // let go untouched: the kinds map
                if !has {
                    // a copy of the fx above (the nearest note above with one: the same slot, else its last);
                    // none: the kind of this note's last fx, else a retrigger
                    let above = self.fx_above(i).filter(|f| FX_KINDS.contains(&f.kind));
                    let kind = self.note_at().and_then(|n| n.fx.last()).map_or(FxKind::Ret, |f| f.kind);
                    let kind = if FX_KINDS.contains(&kind) { kind } else { FxKind::Ton };
                    self.with_note(|n, track| {
                        let f = above.unwrap_or_else(|| {
                            let mut f = Fx::new(kind);
                            if kind == FxKind::Ton { f.val = ton_val(track.root, track.scale); }
                            if kind == FxKind::Art { f.val = first_art; }
                            f
                        });
                        n.fx.push(f)
                    });
                }
                true
            }
            Act::Delete if self.pat_anchor.is_none() => { if has { remove(self); } true }
            _ => false,
        }
    }

    /// Hold X / Z / C / N + arrows: the note's pitch, velocity, length, nudge; SHIFT: every note of its chord at once.
    /// C stops a note at the next one in its column; ALT+C+arrows lets it run over (holds).
    pub(super) fn edit_by_arrows(&mut self, h: Act, dx: i32, dy: i32, m: Mods, repeat: bool, now: f64) {
        let d = if dx != 0 { dx } else { -dy * 10 };
        let semis = self.is_held(Act::Nudge);   // X+N+←→: every semitone, not just the scale's
        let (all, over) = (m.shift, m.alt);
        let changed = match h {
            Act::Edit => self.edit_notes(all, |n, t, _| if !n.is_blank() { n.midi = pitch_step(t, n.midi, dx, dy, semis) }),
            Act::Velocity => self.edit_notes(all, |n, _, _| n.vel = (n.vel + d).clamp(0, 100)),
            Act::Length => self.edit_notes(all, |n, _, cap| n.len = grow_c(n.len, d, cap, over, !repeat)),
            _ => {
                let dn = if dx != 0 { dx as Tk * NUDGE_SMALL } else { dy as Tk * NUDGE_BIG };
                let max = self.song.grid() / 2;
                self.edit_notes(all, |n, _, _| n.off = nudge_step(n.off, dn, max.max(n.off.abs())))
            }
        };
        if h == Act::Edit { for (vi, n, root) in changed { self.player.preview(&self.song, vi, &n, root, false, now); } }
    }
    /// S + arrows: ←→ the column's scale, ↑↓ its root.
    pub(super) fn scale_by_arrows(&mut self, dx: i32, dy: i32) {
        let t = &mut self.song.tracks[self.cur_v];
        if dx != 0 { t.scale = (t.scale as i32 + dx).rem_euclid(SCALES.len() as i32) as usize; }
        else { t.root = (t.root - dy).rem_euclid(12); }
    }
    /// The arrows alone: the cursor (↑↓ rows, on into the next / previous slot; ←→ columns, fx slots, the sequence on
    /// the left); SHIFT: a selection, across columns too.
    pub(super) fn cursor_by_arrows(&mut self, dx: i32, dy: i32, m: Mods) {
        if m.shift {                                              // Shift+arrows: select, across columns too
            self.cur_fx = None;
            if self.pat_anchor.is_none() { self.pat_anchor = Some((self.cur_v, self.row_time())); }
            if dy != 0 {
                let last = self.voice(self.cur_v).rows.len() - 1;
                self.set_row((self.cur_s() as i32 + dy).clamp(0, last as i32) as usize);
            } else {
                if self.layout == Layout::Bars { return; }                   // the bars view shows one column
                let t = self.row_time();
                let cols = self.screen_cols();
                let p = cols.iter().position(|c| *c == self.cur_v).map_or(0, |p| p as i32 + dx);
                self.cur_v = cols.get(p.max(0) as usize).copied().unwrap_or(self.cur_v);
                self.set_row(self.voice(self.cur_v).nearest_row(t));
            }
            return;
        }
        if dy != 0 {
            let last = self.voice(self.cur_v).rows.len() - 1;
            self.pat_anchor = None;
            let slot = self.view_slot();
            if dy < 0 && self.cur_s() == 0 && slot > self.slot_span().0 {
                self.seq_cur = slot - 1; self.last_slot = slot - 1;
                self.set_row(self.voice(self.cur_v).rows.len() - 1);
            } else if dy > 0 && self.cur_s() == last && slot < self.slot_span().1 {
                self.seq_cur = slot + 1; self.last_slot = slot + 1; self.set_row(0);
            } else {
                self.set_row((self.cur_s() as i32 + dy).clamp(0, last as i32) as usize);
            }
            // in the fx column: stay in it, on empty rows too; a note with fewer fx: its empty "+" slot
            let want = self.cur_fx.max(self.fx_col).filter(|_| self.cur_fx.is_some() || self.fx_col.is_some());
            let slots = self.fx_slots();
            self.cur_fx = want.filter(|_| slots > 0).map(|i| i.min(slots - 1));
            self.fx_col = want;
        } else {
            // ←→ go note to note (column to column); Alt+→ steps onto the note's fx slots, where ←→
            // walk them (← from the first one back to the note, → past the last one to the next column)
            let slots = self.fx_slots();
            match (dx, self.cur_fx) {
                (1, None) if slots > 0 && m.alt && self.layout != Layout::Overview => { self.cur_fx = Some(0); return; }
                (1, Some(i)) if i + 1 < slots => { self.cur_fx = Some(i + 1); return; }
                (-1, Some(i)) => { self.cur_fx = i.checked_sub(1); return; }
                _ => {}
            }
            self.cur_fx = None;
            if self.layout != Layout::Columns { return self.bars_lr(dx); }
            if dx < 0 && self.view_step(-1).is_none() { self.focus = Focus::Sequence; self.pat_anchor = None; return; }   // the sequence is on the left
            let t = self.row_time();
            let nv = self.view_step(dx).unwrap_or(self.cur_v);
            if nv != self.cur_v {
                self.cur_v = nv; self.set_row(self.voice(nv).nearest_row(t)); self.pat_anchor = None;
                // F+← (Alt) from a note: straight onto the left column's last fx slot ("+" if it has room)
                if dx < 0 && m.alt && self.layout == Layout::Columns && !self.is_cc(nv) { self.cur_fx = self.fx_slots().checked_sub(1); }
            }
        }
    }

    pub(super) fn pat_key(&mut self, k: Act, m: Mods, repeat: bool, now: f64) {
        // RHY: edit, velocity and length with the arrows are the page's NOTE, VEL and LENGTH: every hit of every bar
        if let (Some((dx, dy)), true) = (dir(k), self.inner.is_some() && self.cur_fx.is_none()) {
            let row = [(Act::Edit, RhyRow::Note), (Act::Velocity, RhyRow::Vel), (Act::Length, RhyRow::Len)].into_iter().find(|(h, _)| self.is_held(*h));
            if let Some((_, r)) = row { self.rhythm_nudge(r, dx, dy, repeat); self.ms_msg = Some((now, format!("every hit: {} {}", r.label().to_lowercase(), self.rhythm_show(r)))); return; }
        }
        // ENTER plays what K says, from anywhere in the pattern (a CC column, a selection too)
        if k == Act::Hear && !repeat { self.audition(self.listen, now); return; }
        if self.pat_anchor.is_some() && self.sel_key(k, m, repeat, now) { return; }
        if self.is_cc(self.cur_v) { self.cur_fx = None; if self.cc_key(k, repeat, now) { return; } }
        if self.fx_key(k, m, repeat) { return; }
        let has_note = self.note_at().is_some();
        let force = self.pending_oct.take();
        if let Some((dx, dy)) = dir(k) {
            // which hold key the arrows go with, looked up once: an edit of the note (only on one), else scale, else move
            let edit = [Act::Edit, Act::Velocity, Act::Length, Act::Nudge].into_iter().find(|h| self.is_held(*h)).filter(|_| has_note);
            match edit.or_else(|| [Act::Scale, Act::MoveCol].into_iter().find(|h| self.is_held(*h))) {
                Some(Act::Scale) => self.scale_by_arrows(dx, dy),
                Some(Act::MoveCol) => if dx != 0 { self.move_in_view(dx); self.pat_anchor = None; },   // the column moves, the cursor with it
                Some(h) => self.edit_by_arrows(h, dx, dy, m, repeat, now),
                None if !self.any_held() => self.cursor_by_arrows(dx, dy, m),
                None => {}
            }
            return;
        }
        match k {
            // N+BKSP / N+0: the note back on the grid (SHIFT: the whole chord)
            Act::Delete | Act::Num(0) if self.is_held(Act::Nudge) => { self.edit_notes(m.shift, |n, _, _| n.off = 0); }
            Act::Num(d) if self.is_held(Act::Divide) && m.shift => {
                // SHIFT+D+n: a lead-in, n equal rows ending on the cursor's row (which stays where it is)
                if let Some((t0, t1)) = self.lead_in_span() {
                    let before = self.song.note_count();
                    for vi in self.with_groups(&self.sel_cols(), t0) {
                        self.voice_mut(vi).divide(t0, t1, d as u32);    // cut exactly at the span: every column the same rows
                    }
                    self.tell_merged(before.saturating_sub(self.song.note_count()));
                    self.set_row(self.voice(self.cur_v).nearest_row(t1)); self.pat_anchor = None;
                }
            }
            Act::Num(d) if self.is_held(Act::Divide) => {
                // every selected column gets the same division of the selected time
                let (t0, t1) = self.sel_span();
                let n = d as u32;
                let before = self.song.note_count();
                for vi in self.with_groups(&self.sel_cols(), t0) {   // and the rest of their chord groups
                    self.voice_mut(vi).divide(t0, t1, n);
                }
                self.tell_merged(before.saturating_sub(self.song.note_count()));
                self.set_row(self.voice(self.cur_v).nearest_row(t0)); self.pat_anchor = None;
            }
            Act::Link if !repeat && !self.any_held() => self.toggle_link(),
            Act::Num(0) if !self.any_held() => { self.insert_note(); self.with_note(|n, _| n.midi = BLANK); }   // 0: a blank (a chord note left out)
            Act::Delete if self.pat_anchor.is_some() => { self.clear_sel(); self.pat_anchor = None; }
            Act::Edit if !repeat => {
                if self.is_held(Act::Velocity) { self.delete_note(); }
                else if m.shift && !has_note && { let (a, b) = self.group(self.cur_v, self.row_time()); b > a } { self.add_chord_above(now); }
                else if !has_note { let n = self.insert_note(); self.preview(&n, false, now); }
            }
            Act::Delete => self.delete_note(),
            Act::OctDown | Act::OctUp if !self.any_held() => {
                // keeps a second press (‑ ‑) from cancelling: the last one wins
                self.pending_oct = Some(if k == Act::OctDown { -1 } else { 1 });
            }
            _ if note_key(k).is_some() && !self.any_held() => {
                let pc = note_key(k).unwrap();
                let midi = pick_octave(self.type_ref.unwrap_or_else(|| self.copy_source().midi), pc, force);
                self.insert_note();
                let n = self.with_note(|n, _| n.midi = midi).unwrap();
                self.preview(&self.page_hit().unwrap_or(n), false, now);      // (RHY: every hit is the page's one, whatever was typed)
            }
            Act::Accidental if has_note && !self.note_at().is_some_and(|n| n.is_blank()) => {
                let n = self.with_note(|n, _| {
                    flip_accidental(n);
                }).unwrap();
                self.preview(&self.page_hit().unwrap_or(n), false, now);
            }
            Act::Back => self.pat_anchor = None,
            _ => {}
        }
    }

    /// 3/4 or 4/4 for the whole song (an undo step). Going to 3/4 drops what is in each bar's last beat
    /// and the play locks there.
    /// Ticks a beat (1–9): every column onto the new grid, the cursor on the row nearest where it was.
    pub fn set_ticks(&mut self, ticks: u32) {
        let t = self.row_time();
        let before = self.song.note_count();
        self.song.set_ticks(ticks, self.tick_exact);
        self.tell_merged(before.saturating_sub(self.song.note_count()));
        self.settle(Some(t));                                  // the cursor on the row nearest where it was
        self.pat_anchor = None;
    }
    pub fn set_meter(&mut self, beats: u32) {
        self.song.set_meter(beats);
        self.settle(None);                                     // locks past the new end go
    }
    /// The cursor's pattern in `beats` / 4 (a meter per bar, 2026-12-18): every slot that plays it.
    pub fn set_pat_meter(&mut self, beats: u32) {
        let p = self.view_pat_index();
        self.song.set_pat_meter(p, beats);
        self.settle(None);
    }

    /// The notes ENTER auditions from the cursor, each with its column and root (muted columns left out):
    /// `Chord`: the note and the rest of its chord group; `Tick`: every note in every column on the same
    /// tick (nudged ones too: within half a 16th); `Above`: the note, and in each other column the last
    /// note at or above the cursor (what would be sounding there).
    pub fn audition_notes(&self, mode: Audition) -> Vec<(usize, Note, i32)> {
        self.audition_picks(mode).into_iter().map(|(vi, n, root, _)| (vi, n, root)).collect()
    }
    /// `audition_notes`, with the time key each note sits on (for its glow).
    pub(super) fn audition_picks(&self, mode: Audition) -> Vec<(usize, Note, i32, i64)> {
        let here = self.row_time() + self.note_at().map_or(0, |n| n.off);
        let mut out = vec![];
        for vi in 0..self.song.tracks.len() {
            if self.is_cc(vi) || !self.song.audible(vi) { continue; }
            let v = self.voice(vi);
            let base = self.song.tonality_entering(self.view_slot(), vi).0;
            let root = |k: i64| v.root_at(k, base);
            let pick: Option<(i64, &Note)> = match mode {
                Audition::Chord => {
                    let (a, b) = self.group(self.cur_v, self.row_time());
                    if vi < a || vi > b { None } else { let k = key(self.row_time()); v.notes.get(&k).map(|n| (k, n)) }
                }
                Audition::Tick => v.notes.iter().map(|(k, n)| ((k + n.off - here).abs(), *k, n)).filter(|(d, _, _)| 2 * *d <= self.song.grid())   // half a tick off (the most a nudge goes) still counts
                    .min_by_key(|a| a.0).map(|(_, k, n)| (k, n)),
                Audition::Above => v.notes.iter().rfind(|(k, n)| !n.is_blank() && **k + n.off <= here).map(|(k, n)| (*k, n)),
            };
            if let Some((k, n)) = pick { if !n.is_blank() { out.push((vi, n.clone(), root(k), k)); } }
        }
        out
    }
    /// ENTER: the notes keep sounding until Space (or that column's next ENTER note), then the cursor
    /// moves on as `advance` says.
    /// A rolled chord (its group's Arp fx) rolls as in playback: the group's notes on the cursor's tick start that many ms
    /// apart by pitch, low to high (below 0: high to low).
    pub(super) fn audition(&mut self, mode: Audition, now: f64) {
        let picks = self.audition_picks(mode);
        self.latch_picks(picks, now);
        self.advance_cursor();
    }
    /// The notes picked latched, a rolled chord rolled (`audition`).
    pub(super) fn latch_picks(&mut self, picks: Vec<(usize, Note, i32, i64)>, now: f64) {
        let slot = self.view_slot();
        let ((a, b), k0) = (self.group(self.cur_v, self.row_time()), key(self.row_time()));
        let rolled = |p: &(usize, Note, i32, i64)| (a..=b).contains(&p.0) && p.3 == k0 && a < b;
        let ms = picks.iter().filter(|p| rolled(p)).find_map(|p| p.1.fx_val(FxKind::Arp)).unwrap_or(0);
        let mut order: Vec<i32> = picks.iter().filter(|p| rolled(p)).map(|p| p.1.midi + p.2).collect();
        order.sort();
        if ms < 0 { order.reverse(); }
        // (rolled: from when the first can be heard, or the output's latency would eat the roll's first steps)
        let now = if ms != 0 { self.player.soon(now) } else { now };
        for p in picks {
            let at = if ms != 0 && rolled(&p) { order.iter().position(|m| *m == p.1.midi + p.2).unwrap_or(0) as f64 * ms.abs() as f64 / 1000.0 } else { 0.0 };
            let (vi, n, root, k) = p;
            self.player.latch(&self.song, vi, &n, root, Some((slot, k)), now + at);
        }
    }
    /// The note columns on screen (the bars view shows only the cursor's).
    pub fn cols_in_view(&self) -> Vec<usize> {
        let all: Vec<usize> = match self.layout {
            Layout::Columns => self.view_cols(),
            Layout::Bars => vec![self.cur_v],
            Layout::Overview => self.ov_voices(),
            Layout::Drums => self.drum_lanes(),
        };
        all.into_iter().filter(|vi| !self.is_cc(*vi)).collect()
    }
    /// After ENTER: on to the next time a note starts (in the columns in view, or the cursor's), in
    /// this bar or the next one of the sequence, at its exact time (a tuplet in another column too): the
    /// cursor stays in its column when that has a row there, else it goes to the column with the note.
    pub(super) fn advance_cursor(&mut self) {
        let cols = match self.advance { Advance::Stay => return, Advance::Any => self.cols_in_view(), Advance::Column => vec![self.cur_v] };
        self.note_step(&cols, true);
    }
    /// The ENTER notes heard, the cursor staying where it is (the pad's LT while A is held).
    pub(crate) fn hear_here(&mut self, now: f64) {
        if self.focus != Focus::Pattern || self.help.open { return; }
        self.last_key_at = now;
        let a = std::mem::replace(&mut self.advance, Advance::Stay);
        self.audition(self.listen, now);
        self.advance = a;
    }
    /// F + ↑↓ (pad: Y + D-pad ↑↓): the cursor to the next / previous note in its own column (on into the next / previous bar).
    pub(crate) fn jump_note(&mut self, fwd: bool) { let cols = [self.cur_v]; self.note_step(&cols, fwd); }
    /// The cursor onto the next (or previous) time a note starts in `cols`, in this bar or the next (previous) one
    /// of the sequence; it stays in its column when that has a row there, else it goes to the column with the note.
    pub(super) fn note_step(&mut self, cols: &[usize], fwd: bool) {
        let here = self.row_time();
        let slot = self.view_slot();
        let slots: Vec<usize> = if fwd { vec![slot, slot + 1] } else { std::iter::once(slot).chain(slot.checked_sub(1)).collect() };
        for s in slots {
            let (first, last) = self.slot_span();
            if s < first || s > last { break; }
            if let Some((t, vi)) = self.note_in(s, cols, (s == slot).then_some(here), fwd) { self.go_note(s, t, vi); return; }
        }
    }
    /// The first note (`fwd`; else the last) in `cols` of slot `s`, after (before) `here` when given: its time and column
    /// (the cursor's own column first at a time).
    pub(super) fn note_in(&self, s: usize, cols: &[usize], here: Option<Tk>, fwd: bool) -> Option<(Tk, usize)> {
        let pat = *self.song.seq.get(s)?;
        let pick = cols.iter().flat_map(|vi| self.song.patterns[pat][*vi].notes.iter().map(move |(k, n)| (*k, *vi, n)))
            .filter(|(t, _, n)| !n.is_blank() && here.is_none_or(|h| if fwd { *t > h } else { *t < h }));
        let by = |a: &(Tk, usize, &Note), b: &(Tk, usize, &Note)| a.0.cmp(&b.0);
        let own = |a: &(Tk, usize, &Note), b: &(Tk, usize, &Note)| (a.1 != self.cur_v).cmp(&(b.1 != self.cur_v));
        let next = if fwd { pick.min_by(|a, b| by(a, b).then(own(a, b))) } else { pick.min_by(|a, b| by(b, a).then(own(a, b))) };
        next.map(|(t, vi, _)| (t, vi))
    }
    /// The cursor onto the note at `t` of slot `s` (in its own column if that has a row there, else in `vi`).
    pub(super) fn go_note(&mut self, s: usize, t: Tk, vi: usize) {
        let pat = self.song.seq[s];
        let row = |vi: usize| self.song.patterns[pat][vi].rows.iter().position(|r| *r == t);
        let (vi, r) = match row(self.cur_v) { Some(r) => (self.cur_v, r), None => (vi, self.song.patterns[pat][vi].nearest_row(t)) };
        if s != self.view_slot() { self.seq_cur = s; self.last_slot = s; }
        self.cur_v = vi; self.set_row(r); self.pat_anchor = None; self.cur_fx = None;
    }

    // ----- chord groups: columns chained to their left neighbour over a time span (L) -----

    /// The chord group column `vi` belongs to at time `t`: first..=last (just `vi` if it is in none).
    pub fn group(&self, vi: usize, t: Tk) -> (usize, usize) { group_at(&self.song.patterns[self.view_pat_index()], vi, t) }
    /// F+M: mute the cursor's column, or every selected one (again: unmute them).
    pub(super) fn mute_key(&mut self, now: f64) {
        let cols = self.sel_cols();
        let on = cols.iter().any(|i| !self.song.tracks[*i].mute);
        for i in &cols { self.song.tracks[*i].mute = on; }
        self.ms_msg = Some((now, format!("{} {}", if on { "muted" } else { "unmuted" }, list_cols(&cols))));
    }
    /// What F+N solos first: the cursor's column with its chord group (columns chained to it anywhere in this
    /// pattern, a power chord's voices), or the selected columns. Then: the view (the drum grid: both its views).
    pub fn solo_sets(&self) -> (Vec<usize>, Vec<usize>) {
        let first = if self.pat_anchor.is_some() { self.sel_cols() } else {
            let n = self.song.tracks.len();
            let chained = |i: usize| !self.voice(i).links.is_empty();
            let (mut a, mut b) = (self.cur_v, self.cur_v);
            while a > 0 && chained(a) { a -= 1; }
            while b + 1 < n && chained(b + 1) { b += 1; }
            (a..=b).collect()
        };
        let mut first = first; first.sort_unstable();
        let mut view = self.screen_cols(); view.sort_unstable();
        (first, view)
    }
    /// F+N cycles: solo the column (+ its chord group) → solo the view (the drum grid's two) → no solo.
    /// Where the solos are anything else, it starts at the column. Mutes stay as they are.
    pub(super) fn solo_cycle(&mut self, now: f64) {
        let (col, view) = self.solo_sets();
        let soloed: Vec<usize> = (0..self.song.tracks.len()).filter(|i| self.song.tracks[*i].solo).collect();
        let next = if soloed == view || (soloed == col && col == view) { None } else if soloed == col { Some(view.clone()) } else { Some(col.clone()) };
        for t in &mut self.song.tracks { t.solo = false; }
        let msg = match &next {
            None => "solo off".to_string(),
            Some(set) => {
                for i in set { self.song.tracks[*i].solo = true; }
                if *set == view && set != &col {
                    let dv = self.drum_views();
                    if self.layout == Layout::Drums && dv.len() > 1 { format!("solo views {}+{}", dv[0] + 1, dv[1] + 1) } else { format!("solo view {}", self.view + 1) }
                } else { format!("solo {}", list_cols(set)) }
            }
        };
        self.ms_msg = Some((now, format!("{msg} (next: {})", match &next { None => "column", Some(s) if *s == view => "off", _ => "view" })));
    }
    /// F+.: mute every column not on screen (the other views); again (none of them playing): unmute them.
    pub(super) fn mute_others(&mut self, now: f64) {
        let here = self.screen_cols();
        let others: Vec<usize> = (0..self.song.tracks.len()).filter(|i| !here.contains(i)).collect();
        if others.is_empty() { return; }
        let on = others.iter().any(|i| !self.song.tracks[*i].mute);
        for i in &others { self.song.tracks[*i].mute = on; }
        self.ms_msg = Some((now, format!("{} the {} columns of other views", if on { "muted" } else { "unmuted" }, others.len())));
    }
    /// Is column `vi` chained to its left neighbour over the whole of [t0, t1)?
    pub(super) fn linked_over(&self, vi: usize, t0: Tk, t1: Tk) -> bool {
        self.voice(vi).links.iter().any(|(a, b)| *a <= t0 && *b >= t1)
    }
    /// L: chain the selected columns (or the cursor's column, to the one on its left) over the selected
    /// time, so they trigger as one chord; again on a span that is all chained: unchain it.
    pub(super) fn toggle_link(&mut self) {
        let (t0, t1) = self.sel_span();
        // each to its left neighbour (by index; in a view of its own, only where that one is selected too)
        let cols = self.sel_cols();
        let on_screen = self.screen_cols();   // one column: to its left neighbour, only if that one is on screen too
        let targets: Vec<usize> = if cols.len() > 1 { cols.iter().copied().filter(|vi| *vi > 0 && cols.contains(&(vi - 1))).collect() }
                                  else if self.cur_v > 0 && on_screen.contains(&(self.cur_v - 1)) { vec![self.cur_v] } else { vec![] };
        let targets: Vec<usize> = targets.into_iter().filter(|vi| *vi > 0 && !self.is_cc(*vi) && !self.is_cc(*vi - 1)).collect();
        if targets.is_empty() { return; }
        let on = !targets.iter().all(|vi| self.linked_over(*vi, t0, t1));
        for vi in targets { self.voice_mut(vi).set_link(t0, t1, on); }
    }
    /// Delete the note at key `k` of column `vi`, and in its whole chord group.
    pub(super) fn delete_in_group(&mut self, vi: usize, k: Tk) {
        let (a, b) = self.group(vi, k);
        for g in a..=b { self.remove_note(g, k); }
    }
    /// Keep chord groups whole (part of `settle`), in every pattern that changed since the last pass (and the cursor's):
    /// the rows by the song's rule (`Song::settle_pattern_rows`), then one trigger for the whole group, its nudge,
    /// retrigger and chance taken from the column just edited (`Song::settle_triggers`). A pattern that did not change
    /// is the same copy as last time (`Pattern::same`), so a key costs the same in a long song as in a short one.
    pub(super) fn settle_groups(&mut self) {
        let kinds: Vec<bool> = self.song.tracks.iter().map(|t| t.points()).collect();
        let all = kinds != self.settled.1;                     // a column turned CC (or back): its chains go everywhere
        let cur = self.view_pat_index();
        let mut lost = 0;
        for p in 0..self.song.patterns.len() {
            let same = self.settled.0.get(p).is_some_and(|s| s.same(&self.song.patterns[p]));
            if all || p == cur || !same {
                let before = pattern_notes(&self.song.patterns[p]);
                self.song.settle_pattern_rows(p);              // a chained column takes its leader's rows: may merge
                lost += before.saturating_sub(pattern_notes(&self.song.patterns[p]));
                self.song.settle_triggers(p, self.cur_v);
            }
        }
        self.tell_merged(lost);
        self.settled = (self.song.patterns.clone(), kinds);
    }
    /// The song as it is now counts as settled (a new or loaded song: its own groups as written, `Song::settle_rows`).
    pub(super) fn mark_settled(&mut self) {
        self.settled = (self.song.patterns.clone(), self.song.tracks.iter().map(|t| t.points()).collect());
        self.slots_seen.clone_from(&self.song.seq);   // a new song: the player starts on it afresh
    }

    /// What the piano shows of the written notes while stopped, a note a column, muted columns out (but the cursor's own
    /// while editing): those on the cursor's tick, the ones play mode's A plays (the cursor's column with its chord
    /// group) and the ones only B adds (the others in view); and, in edit mode, the notes before it in view whose written
    /// length reaches past the cursor. Play mode has none of those: there a note rings or it doesn't.
    pub fn cursor_notes(&self) -> Vec<CursorNote> {
        let (slot, here) = (self.view_slot(), self.row_time());
        let (a, b) = self.group(self.cur_v, here);
        let view = self.cols_in_view();
        let mut out = vec![];
        for vi in 0..self.song.tracks.len() {
            let mine = (a..=b).contains(&vi);
            if self.is_cc(vi) || !(mine || view.contains(&vi)) { continue; }
            if !self.song.audible(vi) && (self.perform || vi != self.cur_v) { continue; }
            let note = |s: usize, k: Tk, n: &Note, at: CursorAt| {
                let root = self.song.patterns[self.song.seq[s]][vi].root_at(k, self.song.tonality_entering(s, vi).0);
                CursorNote { track: vi, rel: n.midi, sent: n.midi + root + self.song.shift_of(vi), at }
            };
            if let Some(n) = self.voice(vi).notes.get(&here).filter(|n| !n.is_blank()) {
                out.push(note(slot, here, n, if mine { CursorAt::Column } else { CursorAt::Tick }));
                continue;
            }
            if self.perform { continue; }
            // the column's last note before the cursor, in the bars before this one too
            let mut back = here;                                    // from slot `s`'s start to the cursor
            for s in (0..=slot).rev() {
                if s < slot { back += self.song.slot_end(s); }
                if let Some((k, n)) = self.song.patterns[self.song.seq[s]][vi].notes.range(..if s == slot { here } else { Tk::MAX }).rev().find(|(_, n)| !n.is_blank()) {
                    if k + n.off + n.len > back { out.push(note(s, *k, n, CursorAt::Held)); }
                    break;
                }
                if back >= MAX_LEN { break; }
            }
        }
        out
    }
    /// What a CC column drives in the built-in sound of its channel: (sound, the setting), if anything.
    pub fn cc_target(&self, track: usize) -> Option<(&'static str, &'static crate::sound::SoundParam)> {
        if !self.shell.sound_on { return None; }
        let t = self.song.tracks.get(track)?;
        let n = t.cc()?;
        let (_, name) = *crate::sound::instruments(&self.song).iter().find(|(c, _)| *c == t.ch)?;
        let ps = self.params_of(t.ch, name);
        crate::sound::cc_param(ps, n).map(|i| (name, &ps[i]))
    }
    /// The fx a new one in slot `i` copies: of the nearest note above the cursor in its column (this
    /// bar, then the bars before it in the sequence) that has any, the one in the same slot, else its last.
    pub(super) fn fx_above(&self, i: usize) -> Option<Fx> {
        let t = self.row_time();
        let slot = self.view_slot();
        for s in (0..=slot).rev() {
            let v = &self.song.patterns[self.song.seq[s]][self.cur_v];
            let found = v.notes.iter().rev().filter(|(k, _)| s < slot || **k < t).find(|(_, n)| !n.fx.is_empty());
            if let Some((_, n)) = found { return n.fx.get(i).or(n.fx.last()).copied(); }
        }
        None
    }
}

/// Flat ↔ natural: a note on a white key a semitone above a black one goes down to it, a black key up to the natural.
fn flip_accidental(n: &mut Note) {
    let pc = pc_of(n.midi);
    if [2, 4, 7, 9, 11].contains(&pc) { n.midi -= 1; } else if [1, 3, 6, 8, 10].contains(&pc) { n.midi += 1; }
}
/// An fx's value moved by `d` in [lo, hi]: an old song's scale / key fx goes round, the others stop at the ends.
fn fx_step(f: &Fx, d: i32, lo: i32, hi: i32) -> i32 {
    if matches!(f.kind, FxKind::Scl | FxKind::Key) { lo + (f.val - lo + d).rem_euclid(hi - lo + 1) } else { (f.val + d).clamp(lo, hi) }
}
/// How a written note stands to the cursor (`App::cursor_notes`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorAt {
    /// On its tick, in its column or that one's chord group.
    Column,
    /// On its tick, in another column in view.
    Tick,
    /// Begun before it, its written length lasting past it.
    Held,
}
/// A written note the piano shows: its column, its number (as if the root were C), the MIDI note it sends (moved by the root and the
/// transpose; it may be past 0–127).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CursorNote { pub track: usize, pub rel: i32, pub sent: i32, pub at: CursorAt }
