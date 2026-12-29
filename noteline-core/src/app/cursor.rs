use super::*;

impl App {

    // ----- lookups -----
    pub fn is_held(&self, k: impl Into<Act>) -> bool { self.input.is_held(k.into()) }
    pub fn any_held(&self) -> bool { HOLD_KEYS.iter().any(|k| self.input.is_held(*k)) }
    /// Whether the screen moves on its own now: playback (playhead, glows), held or fading notes, the
    /// cursor halo, the MIXER's meters, the SOUNDS page's live drawings. Otherwise nothing changes until a key.
    pub fn animating(&self, now: f64) -> bool {
        // playback moves the pattern screen (playhead, glows, piano); the pages show it in their piano and SEQ marker,
        // at a lower rate (`frame_due`)
        let shows_play = !self.help.open && matches!(self.focus, Focus::Pattern | Focus::Sequence);
        let smp = self.smp_moves();                             // (first: it tells the engine which channel to follow)
        shows_play && self.play_moves(now)
            || self.halo_at.is_some_and(|t| now - t < 1.8)          // gone from sight after ~1.76 s
            || self.focus == Focus::Mixer && !self.help.open && (self.play_moves(now) || self.meters_move(now))
            || self.live_moves(now)
            || self.flow_moves(now)
            || self.plug_moves(now)
            || smp
            || self.cap_moves()
            || self.rig_moves(now)
            || self.rhythm_moves(now)
    }
    /// Some meter shows sound and moves: an engine that stopped (a plugin suspended mid-sound) leaves its meters where they
    /// were, and the same picture was drawn 60 times a second from then on.
    pub(super) fn meters_move(&self, now: f64) -> bool {
        let (mut on, mut sum) = (false, 0u32);
        for c in 0..=crate::model::MASTER_CH + RIGS as u8 { let m = crate::sound::meter(&self.shell.meters, c); on |= m > 1e-4; sum = sum.wrapping_mul(31).wrapping_add(m.to_bits()); }
        let (seen, at) = self.mix.seen.get();
        let at = if sum != seen { now } else { at };
        self.mix.seen.set((sum, at));
        on && now - at < 0.3
    }
    /// The multi sound's channel the screen follows (SOUNDS on a multi sound, or its browser), told to the engine;
    /// moving while one of its voices sounds.
    fn smp_moves(&self) -> bool {
        use std::sync::atomic::Ordering::Relaxed;
        let ch = self.smp_shown();
        let smp = &self.shell.meters.smp;
        let w = ch.map_or(0, |c| c as u32 + 1);
        if smp.watch.load(Relaxed) != w { smp.watch.store(w, Relaxed); }
        let Some(_) = ch else { return false };
        // only while the engine counts blocks (a stopped stream keeps its last word), and once more after the last voice
        let (blocks, n) = (smp.blocks.load(Relaxed), smp.n.load(Relaxed));
        let (seen_blocks, seen_n) = self.snd.smp_seen.get();
        self.snd.smp_seen.set((blocks, n));
        blocks != seen_blocks && (n > 0 || seen_n > 0)
    }
    /// The multi sound's channel on screen: SOUNDS on a multi sound (or its browser).
    pub fn smp_shown(&self) -> Option<u8> {
        if self.focus != Focus::Sounds || self.help.open || !self.shell.sound_on { return None; }
        if let Some(b) = &self.snd.browse { return Some(b.ch); }
        let (ch, name, _) = self.snd_current();
        (name == "multi").then_some(ch)
    }
    /// The SOUNDS flow page: its wires light with the sound going through them (the channel's and the master's levels).
    /// Only while the engine keeps counting blocks, as `live_moves` (which runs first and notes when they last changed): a
    /// suspended plugin's meters stay where they were.
    fn flow_moves(&self, now: f64) -> bool {
        if self.focus != Focus::Sounds || self.help.open || self.snd.flow.is_none() { return false; }
        if now - self.snd.live_seen.get().1 >= 0.3 { return false; }
        let (ch, _, _) = self.snd_current();
        [ch, crate::model::MASTER_CH].iter().any(|c| crate::sound::meter(&self.shell.meters, *c) > 1e-4)
    }
    /// What the SOUNDS page shows live (2026-11-26): its channel and the live things on its page (`sound::live_on_page`);
    /// None off the page, on the master, an Audio Unit or the help.
    pub fn live_shown(&self) -> Option<(u8, crate::sound::LiveMask)> {
        if self.focus != Focus::Sounds || self.help.open || !self.shell.sound_on { return None; }
        let (ch, name, params) = self.snd_current();
        if ch > crate::model::MASTER_CH || name == crate::sound::AU || self.snd.plug.is_some() { return None; }
        // the page's groups, worked out again only when the sound, its preset or the cursor's setting changed (in a
        // target, also where it is: a DEST changed under it sends it back to the setting's own group)
        // (the flow page: the same for any block)
        let flow = self.snd.flow.is_some();
        let key = (ch, params.as_ptr() as usize, if flow { Some(usize::MAX) } else { self.snd.param }, self.snd.via.filter(|_| !flow).map(|_| self.snd_spot()));
        let mask = match self.snd.live_mask.get() { Some((k, m)) if k == key => m, _ => {
            let m = if flow { crate::flow::live_mask(&self.flow_places(), ch == crate::model::MASTER_CH) } else { crate::sound::live_on_page(params, self.snd_spot()) };
            self.snd.live_mask.set(Some((key, m)));
            m
        } };
        Some((ch, mask)).filter(|(_, m)| *m != 0)
    }
    /// Tell the engine what to watch (`sound::Live::watch`; nothing off the SOUNDS page, so it stores nothing) and say
    /// whether a drawing there moves: one of its things moves, or one came or went since the last frame. Only while
    /// the engine keeps counting blocks (a plugin whose host stopped processing shows its last values, still).
    pub(super) fn live_moves(&self, now: f64) -> bool {
        use std::sync::atomic::Ordering::Relaxed;
        let live = &self.shell.meters.live;
        let shown = self.live_shown();
        let w = crate::sound::watch_word(shown.map(|s| s.0), shown.map_or(0, |s| s.1));
        if live.watch.load(Relaxed) != w { live.watch.store(w, Relaxed); }
        let Some((ch, mask)) = shown else { return false };
        let (blocks, (on, moving)) = (live.blocks.load(Relaxed), live.flags_for(ch));
        let (seen_blocks, seen_at, seen_on) = self.snd.live_seen.get();
        let at = if blocks != seen_blocks { now } else { seen_at };
        let fresh = now - at < 0.3;
        let moves = fresh && (moving & mask != 0 || on & mask != seen_on);
        self.snd.live_seen.set((blocks, at, if moves { on & mask } else { seen_on }));
        moves
    }
    /// Playing, or a note still sounding / fading, as long as something on this screen shows it.
    pub(super) fn play_moves(&self, now: f64) -> bool {
        if self.player.playing && !self.shell.asleep { return true; }
        // the colour a note leaves (columns, MONO) melts for a while; everything else is gone soon after its end
        let smears = !self.is_page() && matches!(self.layout, Layout::Columns | Layout::Bars) || self.inner.is_some();
        // HARM and DRUM without the piano (its light breathes as long as a note is held): a held note's glow settles, then is still
        let settles = !smears && self.minimal && !self.is_page();
        self.player.sounding.iter().any(|s| {
            let end = if smears { crate::player::smear_end(s) } else { s.t1 + 0.35 };
            now < end && !(settles && now > s.t0 + 1.8 && now < s.t1)
        })
    }
    pub(super) fn is_page(&self) -> bool { !self.help.open && matches!(self.focus, Focus::Tracks | Focus::Files | Focus::Sounds | Focus::Mixer | Focus::Setup | Focus::Capture | Focus::Rig(_)) }
    /// Whether to draw a frame now, `since` seconds after the last one: at once while animating, the
    /// SETUP page's CPU meter 4 times a second, else not at all (keys draw by themselves).
    pub fn frame_due(&self, now: f64, since: f64) -> bool {
        // playback started or stopped by itself (a host, in a rest): one frame, so the playhead comes and goes
        let playing = (self.player.playing, self.rhythm.as_ref().is_some_and(|r| r.player.playing));
        self.shell.redraw.take() || self.shell.play_seen.replace(playing) != playing || self.animating(now) || (self.focus == Focus::Setup && since >= 0.25)
            || (self.is_page() && self.play_moves(now) && since >= 0.045)   // the pages' piano and SEQ marker while playing: 20 a second (every third tick of the timer, a little under it)
    }
    pub fn view_slot(&self) -> usize { if let Some(p) = self.program_slot() { return p; } self.seq_cur.min(self.song.seq.len() - 1) }
    /// The bars view and the overview: the first slot of the six cells shown (they page by six, by six × the bars each
    /// cell stacks when the song's BARS field is up).
    pub fn bar_first(&self) -> usize { let (s, n) = (self.view_slot(), BARS_SHOWN * self.stacked()); s - s % n }
    /// How many bars the screen stacks one under the other (the song's BARS field, 1–4): the columns layout (not the seam
    /// view, which is half a bar + half the next), and in the bars view and the overview each of their six cells; else one.
    /// With the score on (it covers the screen's lower half), the columns layout shows half its page at the usual size:
    /// (the page's span, the first half's length) in `Tk`, cut on a tick (an odd count: the shorter half first). None:
    /// the whole page (score off, another layout, one tick on the whole page).
    pub fn half_cut(&self) -> Option<(Tk, Tk)> {
        if !self.score || self.layout != Layout::Columns { return None; }
        let (span, g) = (self.page_span(), self.song.grid());
        let h = (span / g / 2) * g;
        (h > 0).then_some((span, h))
    }
    /// Where slot `s`, time `t` is on the page the cursor is on (its bars one under the other), in `Tk` from its top.
    pub fn page_pos(&self, s: usize, t: Tk) -> Tk {
        let first = self.page_first();
        (first..s.max(first)).map(|i| self.song.slot_end(i)).sum::<Tk>() + t
    }
    /// The page's first slot (its bars one under the other).
    pub fn page_first(&self) -> usize { self.view_slot() - self.view_slot() % self.stacked() }
    /// How long the page is: its bars, each in its own meter.
    pub fn page_span(&self) -> Tk { let f = self.page_first(); (f..f + self.stacked()).map(|s| self.song.slot_end(s)).sum() }
    pub fn stacked(&self) -> usize {
        let on = match self.layout { Layout::Columns => !self.seam, Layout::Bars | Layout::Overview => true, Layout::Drums => false };
        if on { self.song.bars_shown.clamp(1, MAX_SHOWN) as usize } else { 1 }
    }
    /// The overview: the note columns it shows (CC columns have no notes), six at a time, paging with the cursor.
    pub fn ov_voices(&self) -> Vec<usize> {
        // the view's note columns, the first six (the overview's bars have room for six)
        self.view_cols().into_iter().filter(|i| !self.is_cc(*i)).take(OV_VOICES).collect()
    }
    /// Open on the drum grid, at the top of the first bar (what a sound build starts with: the drums demo).
    /// Nothing changes when the cursor's view has no drum columns.
    pub fn show_drums(&mut self) {
        if self.drum_lanes().is_empty() { return; }
        self.layout = Layout::Drums; self.set_row(0);
    }
    /// A column the drum grid can show: notes played by the built-in drum kit.
    pub fn is_drum_col(&self, vi: usize) -> bool { self.song.kit_col(vi) }
    /// The views the drum grid shows with the cursor's: views made only of drum columns pair up in order
    /// (in a run of them, the first with the second, the third with the fourth…); a lone one shows alone.
    pub fn drum_views(&self) -> Vec<usize> {
        let vs = self.song.views();
        let drum = |i: usize| vs.get(i).is_some_and(|v| !v.is_empty() && v.iter().all(|c| self.is_drum_col(*c)));
        let v = self.view.min(vs.len() - 1);
        if !drum(v) { return vec![]; }
        let mut start = v;
        while start > 0 && drum(start - 1) { start -= 1; }
        let a = start + (v - start) / 2 * 2;
        if drum(a + 1) { vec![a, a + 1] } else { vec![a] }
    }
    /// The drum grid's lanes: the paired views' columns in order (each once), at most `DRUM_LANES`.
    /// Empty when the cursor's view isn't a drum view (the grid isn't offered then).
    pub fn drum_lanes(&self) -> Vec<usize> {
        let vs = self.song.views();
        let mut out: Vec<usize> = vec![];
        for v in self.drum_views() { for c in &vs[v] { if !out.contains(c) && out.len() < DRUM_LANES { out.push(*c); } } }
        out
    }
    /// How many lanes the first of the paired views has (the grid draws a divider after them).
    pub fn drum_split(&self) -> usize {
        let vs = self.song.views();
        self.drum_views().first().map_or(0, |v| vs[*v].len().min(DRUM_LANES))
    }
    /// A drum column's own drum: the pitch class it plays most often across the song (C, the kick, if none).
    pub fn lane_pc(&self, vi: usize) -> i32 {
        let mut count = [0usize; 12];
        for p in &self.song.patterns { if let Some(v) = p.get(vi) { for n in v.notes.values().filter(|n| !n.is_blank()) { count[pc_of(n.midi) as usize] += 1; } } }
        (0..12).max_by_key(|i| (count[*i as usize], -*i)).unwrap_or(0)
    }
    /// ←→ in the bars view: the previous / next bar; in the overview: the next column, then on into the next bar.
    pub(super) fn bars_lr(&mut self, dx: i32) {
        if self.inner.is_some() { return self.go_zone(if dx < 0 { RhyZone::Settings } else { RhyZone::Pages }); }   // RHY: what is beside the bar
        let (t, slot, n) = (self.row_time(), self.view_slot(), self.song.seq.len());
        let go_slot = |a: &mut App| -> bool {
            let ns = slot as i32 + dx;
            if ns < 0 || ns >= n as i32 { return false; }
            a.seq_cur = ns as usize; a.last_slot = ns as usize; true
        };
        if matches!(self.layout, Layout::Overview | Layout::Drums) {
            let vs = if self.layout == Layout::Drums { self.drum_lanes() } else { self.ov_voices() };
            let i = vs.iter().position(|v| *v == self.cur_v).unwrap_or(0) as i32 + dx;
            if vs.is_empty() { go_slot(self); }                  // only CC columns: nothing to walk
            else if i >= 0 && (i as usize) < vs.len() { self.cur_v = vs[i as usize]; }
            else if go_slot(self) { self.cur_v = if dx > 0 { vs[0] } else { vs[vs.len() - 1] }; }
        } else { go_slot(self); }
        self.set_row(self.voice(self.cur_v).nearest_row(t)); self.pat_anchor = None;
    }
    /// The overview has no CC columns: move the cursor to the nearest note column.
    pub(super) fn onto_note_voice(&mut self) {
        if !self.is_cc(self.cur_v) { return; }
        let cols = self.view_cols();
        let best = cols.iter().copied().filter(|i| !self.is_cc(*i)).min_by_key(|i| (*i as i32 - self.cur_v as i32).abs());
        if let Some(v) = best { let t = self.row_time(); self.cur_v = v; self.set_row(self.voice(v).nearest_row(t)); }
    }
    pub fn view_pat_index(&self) -> usize { self.song.seq[self.view_slot()] }
    pub fn voice(&self, vi: usize) -> &Voice { &self.song.patterns[self.view_pat_index()][vi] }
    pub(super) fn voice_mut(&mut self, vi: usize) -> &mut Voice { let p = self.view_pat_index(); &mut self.song.patterns[p][vi] }
    // A pattern is shared with the undo steps and the saved song until it is changed (`Pattern`'s `DerefMut` copies it):
    // these look through `&` first, so a key that finds nothing to change copies nothing.
    /// The note on row `r` of column `vi`, to change.
    pub(super) fn note_mut(&mut self, vi: usize, r: usize) -> Option<&mut Note> { self.voice(vi).note_at_row(r)?; self.voice_mut(vi).note_at_row_mut(r) }
    /// The note at key `k` of column `vi`, to change.
    pub(super) fn note_mut_at(&mut self, vi: usize, k: Tk) -> Option<&mut Note> { self.voice(vi).notes.get(&k)?; self.voice_mut(vi).notes.get_mut(&k) }
    /// The CC / tempo point on row `r` of column `vi`, to change.
    pub(super) fn point_mut(&mut self, vi: usize, r: usize) -> Option<&mut Point> { self.voice(vi).point_at_row(r)?; self.voice_mut(vi).point_at_row_mut(r) }
    /// Take out the note at key `k` of column `vi`, if there is one.
    pub(super) fn remove_note(&mut self, vi: usize, k: Tk) { if self.voice(vi).notes.contains_key(&k) { self.voice_mut(vi).notes.remove(&k); } }
    /// Take out the point at key `k` of column `vi`, if there is one.
    pub(super) fn remove_point(&mut self, vi: usize, k: Tk) { if self.voice(vi).points.contains_key(&k) { self.voice_mut(vi).points.remove(&k); } }
    pub fn row_time(&self) -> Tk { self.voice(self.cur_v).rows[self.cur_s()] }
    pub fn note_at(&self) -> Option<&Note> { self.voice(self.cur_v).note_at_row(self.cur_s()) }
    /// The selected columns in screen order: those of the view from the anchor's to the cursor's (just
    /// the cursor's without a selection). Columns not on screen are never in it.
    pub fn sel_cols(&self) -> Vec<usize> {
        let Some((av, _)) = self.pat_anchor else { return vec![self.cur_v] };
        let cols = self.screen_cols();
        match (cols.iter().position(|c| *c == av), cols.iter().position(|c| *c == self.cur_v)) {
            (Some(a), Some(b)) => cols[a.min(b)..=a.max(b)].to_vec(),
            _ => vec![self.cur_v],
        }
    }
    /// `cols` and the rest of their chord groups at time `t` (groups are neighbours by index), in order.
    pub(super) fn with_groups(&self, cols: &[usize], t: Tk) -> Vec<usize> {
        let mut out: Vec<usize> = vec![];
        for &c in cols { let (a, b) = self.group(c, t); for g in a..=b { if !out.contains(&g) { out.push(g); } } }
        out
    }
    /// The selected time span [t0, t1): from the anchor's row to the cursor's row, whole rows.
    pub fn sel_span(&self) -> (Tk, Tk) {
        let cv = self.voice(self.cur_v);
        let (t0, t1) = (cv.rows[self.cur_s()], cv.row_end(self.cur_s()));
        match self.pat_anchor {
            None => (t0, t1),
            Some((v, at)) => {
                let a = self.voice(v.min(self.song.tracks.len() - 1));
                let r = a.nearest_row(at);
                (t0.min(a.rows[r]), t1.max(a.row_end(r)))
            }
        }
    }
    /// The time a lead-in tuplet (SHIFT+D+n) fills: up to the start of the cursor's row, from one beat
    /// before it (from the row holding that time, so a split there is taken whole; not before the bar),
    /// or with a selection from its start. None when nothing is before the cursor.
    pub fn lead_in_span(&self) -> Option<(Tk, Tk)> {
        let v = self.voice(self.cur_v);
        let t1 = v.rows[self.cur_s()];
        let t0 = match self.pat_anchor {
            Some(_) => self.sel_span().0,
            None => { let want = (t1 - 4 * TK).max(0); v.rows.iter().copied().filter(|t| *t <= want).max().unwrap_or(0) }
        };
        (t0 < t1).then_some((t0, t1))
    }
    /// The rows of column `vi` that start inside [t0, t1), as first..=last.
    pub fn rows_in(&self, vi: usize, t0: Tk, t1: Tk) -> Option<(usize, usize)> {
        let v = self.voice(vi);
        let inside = |t: &Tk| *t >= t0 && *t < t1;
        Some((v.rows.iter().position(inside)?, v.rows.iter().rposition(inside)?))
    }
    /// The selected rows of the cursor's column.
    pub fn row_sel(&self) -> (usize, usize) {
        let (t0, t1) = self.sel_span();
        self.rows_in(self.cur_v, t0, t1).unwrap_or((self.cur_s(), self.cur_s()))
    }
    /// Which area has the cursor.
    pub fn area(&self) -> Area {
        match self.focus {
            Focus::Pattern => Area::Pattern,
            Focus::Tracks => Area::Tracks,
            Focus::Files => Area::Files,
            Focus::Sounds => Area::Sounds,
            Focus::Mixer => Area::Mixer,
            Focus::Setup => Area::Setup,
            Focus::Capture => Area::Capture,
            Focus::Rig(k) => Area::Rig(k),
            Focus::Rhythm => Area::Rhythm,
            Focus::Sequence => if self.seq_field.is_some() { Area::Play } else { Area::Sequence },
        }
    }
    /// Put the cursor in an area (Tab, Alt+1…4). The pattern cursor and the slot are kept.
    pub fn go_to(&mut self, a: Area) {
        if self.ask(Ask::Go(a)) { return; }
        if !matches!(a, Area::Files | Area::Setup) { self.util_back = None; }
        if a == Area::Files { self.window_home(); }
        self.fx_map = None;
        self.pat_anchor = None; self.seq_anchor = None; self.pending_oct = None;
        self.seq_cur = self.last_slot.min(self.song.seq.len() - 1); self.seq_field = None;
        match a {
            Area::Pattern => { self.focus = Focus::Pattern; self.clamp_row(); }
            Area::Sequence => self.focus = Focus::Sequence,
            Area::Play => { self.focus = Focus::Sequence; self.seq_field = Some(Field::Mode); }
            Area::Tracks => { self.focus = Focus::Tracks; self.trk.cur = self.cur_v; self.trk.view = None; self.trk_scroll(); }
            Area::Files => { self.focus = Focus::Files; self.files.rename = None; self.files.confirm = None; self.files.refresh(); if let Some(p) = self.files.file.clone() { self.files.select_path(&p); } }
            Area::Sounds if self.shell.sound_on => { self.focus = Focus::Sounds; self.snd.test_at = None; self.snd.inst = self.snd.inst.min(crate::sound::instruments(&self.song).len() - 1); }
            Area::Sounds => self.go_to(Area::Pattern),
            Area::Mixer if self.shell.sound_on => { self.focus = Focus::Mixer; self.mix.inst = self.mix_at(); }
            Area::Mixer => self.go_to(Area::Pattern),
            Area::Setup if self.setup.is_some() => { self.focus = Focus::Setup; self.setup_row = self.setup_row.min(self.setup.as_ref().map_or(0, |s| s.rows.len().saturating_sub(1))); }
            Area::Setup => self.go_to(Area::Pattern),
            Area::Capture if self.shell.capture.is_some() => { self.focus = Focus::Capture; self.cap_settle(); }
            Area::Capture => self.go_to(Area::Pattern),
            Area::Rig(k) if self.has_area(Area::Rig(k)) => self.focus = Focus::Rig(k),
            Area::Rig(_) => self.go_to(Area::Pattern),
            Area::Rhythm if self.has_area(Area::Rhythm) => self.focus = Focus::Rhythm,
            Area::Rhythm => self.go_to(Area::Pattern),
        }
        self.rig_side();
        if !self.nested { self.rhythm_side(); }
    }
    /// The columns side by side on screen, in order: the drum grid's lanes, else the view's columns.
    pub fn screen_cols(&self) -> Vec<usize> {
        match self.layout { Layout::Drums => self.drum_lanes(), Layout::Overview if !self.ov_voices().is_empty() => self.ov_voices(), _ => self.view_cols() }
    }
    /// The columns of the view on screen, in screen order.
    pub fn view_cols(&self) -> Vec<usize> {
        let vs = self.song.views();
        vs.get(self.view).or(vs.last()).cloned().unwrap_or_default()
    }
    /// The cursor's column on screen: in this view, else the first view that has it, else (a column in
    /// no view) the view's column nearest it.
    pub(super) fn follow_view(&mut self) {
        let vs = self.song.views();
        self.view = self.view.min(vs.len() - 1);
        if vs[self.view].contains(&self.cur_v) { return; }
        if let Some(i) = vs.iter().position(|v| v.contains(&self.cur_v)) { self.view = i; return; }
        let t = self.row_time();
        let c = *vs[self.view].iter().min_by_key(|c| (**c as i32 - self.cur_v as i32).abs()).unwrap();
        self.cur_v = c; self.set_row(self.voice(c).nearest_row(t)); self.pat_anchor = None;
    }
    /// Shift+V: the next view (with Alt, the one before). The cursor stays on its column when the new
    /// view has it, else goes back to where it was in that view, else to its first column.
    pub(super) fn cycle_view(&mut self, back: bool) {
        if self.layout == Layout::Bars && self.focus == Focus::Pattern {
            // the bars view shows one column: I / O step to the next / previous column (past a view's end: the next view's)
            let d = if back { -1 } else { 1 };
            let t = self.row_time();
            match self.view_step(d) {
                Some(v) => { self.cur_v = v; }
                None => {
                    let vs = self.song.views();
                    if vs.len() < 2 { return; }
                    let n = vs.len();
                    self.view = (self.view.min(n - 1) + if back { n - 1 } else { 1 }) % n;
                    let cols = &vs[self.view];
                    self.cur_v = if back { cols[cols.len() - 1] } else { cols[0] };
                }
            }
            self.set_row(self.voice(self.cur_v).nearest_row(t)); self.pat_anchor = None; self.cur_fx = None;
            return;
        }
        let vs = self.song.views();
        if vs.len() < 2 { return; }
        let n = vs.len();
        if self.view_pos.len() < n { self.view_pos.resize(n, usize::MAX); }
        self.view_pos[self.view.min(n - 1)] = self.cur_v;
        let nv = (self.view.min(n - 1) + if back { n - 1 } else { 1 }) % n;
        let cols = &vs[nv];
        let was = self.view_pos[nv];
        let to = if cols.contains(&self.cur_v) { self.cur_v } else if cols.contains(&was) { was } else { cols[0] };
        let t = self.row_time();
        self.view = nv;
        if to != self.cur_v { self.cur_v = to; self.set_row(self.voice(to).nearest_row(t)); }
        self.pat_anchor = None; self.cur_fx = None;
        if self.layout == Layout::Overview { self.onto_note_voice(); }
    }
    /// The column `dx` places along from the cursor's in the view (None past its ends).
    pub(super) fn view_step(&self, dx: i32) -> Option<usize> {
        let cols = self.view_cols();
        let p = cols.iter().position(|c| *c == self.cur_v)? as i32 + dx;
        (p >= 0).then(|| cols.get(p as usize).copied()).flatten()
    }
    /// M+←→: with views of its own the song keeps the columns where they are and the view's order
    /// changes; with the automatic ones the column itself moves (as on the tracks page).
    pub(super) fn move_in_view(&mut self, dx: i32) {
        if self.song.views.is_empty() {
            // automatic views: only within this one (its last column doesn't move on into the next view)
            let cols = self.view_cols();
            let ok = cols.iter().position(|c| *c == self.cur_v).is_some_and(|p| { let q = p as i32 + dx; q >= 0 && (q as usize) < cols.len() });
            if ok { let i = self.cur_v; self.cur_v = self.song.move_track(i, dx); self.columns_moved(&super::history::swapped(i, self.cur_v)); }
            return;
        }
        let vi = self.view;
        let cur = self.cur_v;
        let Some(v) = self.song.own_views().get_mut(vi) else { return };
        let Some(p) = v.iter().position(|c| *c == cur) else { return };
        let q = p as i32 + dx;
        if q >= 0 && (q as usize) < v.len() { v.swap(p, q as usize); }
    }
    /// Keep the cursor's column on screen.
    pub(super) fn scroll_cols(&mut self) {
        let n = self.song.tracks.len();
        self.cur_v = self.cur_v.min(n - 1);
        self.follow_view();
        self.marks_map_settle();
        if self.layout == Layout::Overview && self.focus == Focus::Pattern { self.onto_note_voice(); self.cur_fx = None; }
        if self.layout == Layout::Drums && !self.drum_lanes().contains(&self.cur_v) { self.layout = Layout::Columns; }
        if self.layout == Layout::Drums { self.cur_fx = None; }
        // an fx slot only exists on a note row of a note column, in the pattern
        if self.focus != Focus::Pattern || self.is_cc(self.cur_v) { self.cur_fx = None; }
        let slots = self.fx_slots();
        if self.cur_fx.is_some_and(|i| i >= slots) { self.cur_fx = None; }
    }
    /// The selected slots on the sequence (a folded section counts whole).
    pub fn seq_sel(&self) -> (usize, usize) {
        let (a, b) = match self.seq_anchor { None => (self.seq_cur, self.seq_cur), Some(a) => (a.min(self.seq_cur), a.max(self.seq_cur)) };
        let len = self.song.seq.len();
        if a >= len { return (a, b); }
        let span = |s: usize| { let i = self.song.section_of(s); if self.song.sections[i].fold { self.song.section_span(i) } else { (s, s) } };
        (span(a).0, span(b.min(len - 1)).1.max(b.min(len - 1)))
    }
    /// The SEQ list's rows: each slot, or a folded section as one (first, last).
    pub fn seq_rows(&self) -> Vec<(usize, usize)> {
        let mut out = vec![];
        for (i, s) in self.song.sections.iter().enumerate() {
            let (a, b) = self.song.section_span(i);
            if s.fold { out.push((a, b)); } else { out.extend((a..=b).map(|x| (x, x))); }
        }
        out
    }
    /// The SEQ list row slot `slot` is on (the "+" row: one past the last).
    pub fn seq_row_of(&self, slot: usize) -> usize {
        let rows = self.seq_rows();
        rows.iter().position(|(a, b)| (*a..=*b).contains(&slot)).unwrap_or(rows.len())
    }
    /// `dy` rows of the SEQ list on from slot `from` (onto a folded section: its first slot; `add`: the "+" row too).
    pub(super) fn seq_step(&self, from: usize, dy: i32, add: bool) -> usize {
        let rows = self.seq_rows();
        let last = rows.len() as i32 - if add { 0 } else { 1 };
        let r = (self.seq_row_of(from) as i32 + dy).clamp(0, last) as usize;
        rows.get(r).map_or(self.song.seq.len(), |x| x.0)
    }
    /// All MAX_PAT + 1 patterns hold notes or play in the sequence: none can be added (status line).
    pub(super) fn tell_full(&mut self) {
        self.ms_msg = Some((self.last_key_at, format!("all {} patterns in use: none added", MAX_PAT + 1)));
    }
    /// Patterns added to the sequence above or below the selected slots: copies of them (`copy`, `times` over) or
    /// `times` empty ones. The cursor goes onto what was added; the play locks stay on their bars.
    pub(crate) fn seq_add(&mut self, copy: bool, above: bool, times: usize) {
        if self.seq_cur >= self.song.seq.len() { return; }
        if self.inner.is_some() { return self.chain_add(copy, above, times); }
        let (a, b) = self.seq_sel();
        let mut pats = vec![];
        'add: for _ in 0..times {
            for s in if copy { a..=b } else { 0..=0 } {
                let p = if copy { self.song.patterns[self.song.seq[s]].clone() } else { self.song.empty_pattern() };
                let Some(i) = self.song.add_pattern(p, &pats) else { self.tell_full(); break 'add };
                pats.push(i);
            }
        }
        if pats.is_empty() { return; }
        let at = if above { a } else { b + 1 };
        self.song.insert_slots(at, &pats, above);
        let n = pats.len();
        self.move_slots(&|s| Some(if s >= at { s + n } else { s }), 0);
        self.seq_cur = at; self.last_slot = at;
        self.seq_anchor = if n > 1 { Some(at + n - 1) } else { None };
        self.clamp_row();
    }
    /// F + arrows on the sequence (pad: Y + D-pad): → a section starts at the cursor's slot (one starts there: its next
    /// colour), ← the cursor's section joins the one above, ↑↓ the previous / next section.
    pub(crate) fn section_key(&mut self, d: Act, now: f64) {
        if self.inner.is_some() { return; }
        let len = self.song.seq.len();
        let slot = self.seq_cur.min(len - 1);
        let i = self.song.section_of(slot);
        self.last_key_at = now;
        match d {
            Act::Right => self.as_edit(now, |a| {
                let s = &mut a.song.sections;
                if s[i].start == slot { s[i].color = (s[i].color + 1) % SECTION_COLORS; }
                else {
                    let color = (s[i].color + 1) % SECTION_COLORS;
                    s.insert(i + 1, Section { start: slot, color, fold: false });
                    s[i].fold = false;
                }
            }),
            Act::Left if i > 0 => self.as_edit(now, |a| { let f = a.song.sections[i].fold; a.song.sections.remove(i); a.song.sections[i - 1].fold &= f; }),
            Act::Up => { self.seq_cur = if slot > self.song.sections[i].start || i == 0 { self.song.sections[i].start } else { self.song.sections[i - 1].start }; self.seq_anchor = None; }
            Act::Down => if let Some(s) = self.song.sections.get(i + 1) { self.seq_cur = s.start; self.seq_anchor = None; },
            _ => {}
        }
        if self.seq_cur < self.song.seq.len() { self.last_slot = self.seq_cur; }
        self.clamp_row();
    }
    /// F tapped on the sequence (pad: Y): the cursor's section folds into one row, or opens again.
    pub(crate) fn fold_section(&mut self, now: f64) {
        if self.inner.is_some() { return; }
        let slot = self.seq_cur.min(self.song.seq.len() - 1);
        let i = self.song.section_of(slot);
        self.as_edit(now, |a| { a.song.sections[i].fold = !a.song.sections[i].fold; });
        if self.song.sections[i].fold { self.seq_cur = self.song.sections[i].start; self.seq_anchor = None; self.last_slot = self.seq_cur; }
    }
}
