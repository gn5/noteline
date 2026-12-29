use super::*;

impl App {

    /// An edit done outside the keys (a controller combo): one undo step, the groups and the cursor kept in order.
    pub(crate) fn as_edit(&mut self, now: f64, f: impl FnOnce(&mut Self)) {
        self.last_key_at = now;
        let before = self.snapshot();
        f(self);
        self.settle(None);
        self.commit(before, None);
        self.update_dirty();
    }

    /// The one pass every change ends with (a key, a controller edit, undo, a meter): the song's rules and the
    /// cursor put right. Chord groups (rows by the song's own rule, `Song::settle_rows`; triggers from the column
    /// just edited), the play locks inside the song (and the locks mode with none left), the cursor on a row (`keep`:
    /// the row nearest that time) and its column on screen.
    pub(crate) fn settle(&mut self, keep: Option<Tk>) {
        self.rhythm_tidy();
        self.rig_side();                                       // undo can move the focus too
        self.rigs_follow();
        self.mix_settle();
        // a pattern edited while playing may have changed a key fx carried into the bars already made
        if self.player.playing && (self.settled.0.len() != self.song.patterns.len() || self.settled.0.iter().zip(self.song.patterns.iter()).any(|(a, b)| !a.same(b))) { self.player.key_fx_changed(); }
        self.settle_groups();
        self.follow_seq();
        let len = self.song.seq.len();
        for l in [&mut self.player.lock_start, &mut self.player.lock_end] { if l.is_some_and(|(s, t)| s >= len || t >= self.song.slot_end(s)) { *l = None; } }
        self.locks_settled();
        match keep { Some(t) => self.set_row(self.voice(self.cur_v).nearest_row(t)), None => self.clamp_row() }
        self.scroll_cols();
        self.rhythm_settle();
        if self.rhythm.is_some() { self.rhythm_sync(); }
    }
    /// One undo step for a change (none if only mute / solo changed): `hold` = the hold key it was made under;
    /// changes under the same hold, still down, are one step.
    pub(super) fn commit(&mut self, before: Snapshot, hold: Option<Act>) {
        if same_but_mute(&self.song, &before.song) { return; }
        if hold.is_none() || hold != self.edit_group {
            self.undo.push(Step::Here(Box::new(before)));
            if self.undo.len() > UNDO_MAX { self.undo.remove(0); }
        }
        self.edit_group = hold;
        self.redo.clear();
    }
    /// The sequence's slots moved (inserted, deleted): each goes where `map` puts it (None: gone, `fallback` for
    /// playback), the play locks and playback with them.
    pub(super) fn move_slots(&mut self, map: &dyn Fn(usize) -> Option<usize>, fallback: usize) {
        for l in [&mut self.player.lock_start, &mut self.player.lock_end] { *l = l.and_then(|(s, t)| Some((map(s)?, t))); }
        self.locks_settled();
        self.player.slots_moved(map, fallback);
        self.perf_slots_moved(map);
        self.slots_seen.clone_from(&self.song.seq);
    }
    /// Play mode's places follow their slots (gone with them).
    /// Columns moved, put in or taken out: the player's (ENTER notes, glow, last CCs) and play mode's places follow them
    /// (a column taken out drops the places on it).
    pub(super) fn columns_moved(&mut self, at: &dyn Fn(usize) -> Option<usize>) {
        self.player.columns_moved(at);
        self.perf_moved(|(s, v, t)| Some((s, at(v)?, t)), &|s| Some(s));
    }
    /// Play mode's places (Y's trail, what X plays again) moved by `at` (None: that place is gone).
    fn perf_moved(&mut self, at: impl Fn(super::perform::Spot) -> Option<super::perform::Spot>, slot: &dyn Fn(usize) -> Option<usize>) {
        let p = &mut self.perf_at;
        p.route.remap(slot);
        for (_, r) in &mut p.trail { r.remap(slot); }
        p.trail = std::mem::take(&mut p.trail).into_iter().filter_map(|(spot, r)| Some((at(spot)?, r))).collect();
        p.last = p.last.take().and_then(|(spot, all, cols)| Some((at(spot)?, all, cols.into_iter().filter_map(|v| at((spot.0, v, spot.2)).map(|s| s.1)).collect())));
    }
    fn perf_slots_moved(&mut self, at: &dyn Fn(usize) -> Option<usize>) {
        self.perf_moved(|(s, v, t)| Some((at(s)?, v, t)), at);
        self.perf_at.route_slot = self.perf_at.route_slot.and_then(at);
        // (what rings in a slot that is gone stops at the next A / B)
        for r in &mut self.perf_at.ringing { match at(r.1) { Some(s) => r.1 = s, None => (r.1, r.2, r.3) = (0, 0, 0) } }
    }
    /// The player's slots after the sequence, whatever changed it: slots put in or taken out, by the longest run of patterns
    /// the two share (`slot_map`; an edit that knows exactly how they moved has called `move_slots` already). 2026-11-26: undo
    /// and redo had missed it (a looped bar became its neighbour); now no change to the sequence can.
    fn follow_seq(&mut self) {
        if self.slots_seen == self.song.seq { return; }
        if self.inner.is_some() { self.slots_seen.clone_from(&self.song.seq); return; }   // (RHY: its slots stay where they are)
        if let Some(m) = slot_map(&self.slots_seen, &self.song.seq) {
            let fallback = self.seq_cur.min(self.song.seq.len() - 1);
            self.player.slots_moved(&|s| m.get(s).copied().flatten(), fallback);
            self.perf_slots_moved(&|s| m.get(s).copied().flatten());
        }
        self.player.key_fx_changed();                         // (a slot playing another pattern: its key fx too)
        self.slots_seen.clone_from(&self.song.seq);
    }

    // ----- undo -----
    pub(super) fn new_id(&self) -> u64 { let i = self.next_id.get(); self.next_id.set(i + 1); i }

    /// The undo and redo steps by id, oldest first (the autosave writes each step once).
    pub fn history_ids(&self) -> (Vec<u64>, Vec<u64>) { (self.undo.iter().map(|s| s.id()).collect(), self.redo.iter().map(|s| s.id()).collect()) }
    /// One undo / redo step as text, by id.
    pub fn history_text(&self, id: u64) -> Option<String> { self.history_step(id).map(|s| s.text()) }
    /// One undo / redo step by id, to write later (off the app's lock: `HistoryStep::text`).
    pub fn history_step(&self, id: u64) -> Option<HistoryStep> { self.step_of(self.undo.iter().chain(&self.redo).find(|s| s.id() == id)?).map(|s| HistoryStep(*s)) }
    /// A step ready to go back to: one kept by the shell is read now. None: it can't be read any more.
    fn step_of(&self, s: &Step) -> Option<Box<Snapshot>> {
        match s {
            Step::Here(s) => Some(s.clone()),
            Step::Kept(id) => Snapshot::from_text(*id, &(self.kept.as_ref()?)(*id)?).map(Box::new),
        }
    }
    /// The last step of undo (or redo), taken off to go back to. One that can't be read any more goes, with those before
    /// it (they lead there), and the status line says so.
    fn take_step(&mut self, redo: bool) -> Option<Box<Snapshot>> {
        let last = if redo { self.redo.pop() } else { self.undo.pop() }?;
        let s = match last { Step::Here(s) => Some(s), kept => self.step_of(&kept) };
        if s.is_none() {
            if redo { self.redo.clear() } else { self.undo.clear() }
            self.ms_msg = Some((self.last_key_at, format!("the {} steps before this can't be read any more", if redo { "redo" } else { "undo" })));
        }
        s
    }

    pub(super) fn snapshot(&self) -> Snapshot {
        Snapshot { id: self.new_id(), song: self.song.clone(), cur_v: self.cur_v, cur_s: self.cur_s(), seq_cur: self.seq_cur, focus: self.focus, pat_anchor: self.pat_anchor,
            locks: (self.player.lock_start, self.player.lock_end), row: self.rhythm_row() }
    }
    /// How many undo steps there are.
    pub fn undo_len(&self) -> usize { self.undo.len() }
    pub(super) fn restore(&mut self, s: Snapshot) {
        // mute / solo stay as they are now (they are not part of undo)
        let ms: Vec<(bool, bool)> = self.song.tracks.iter().map(|t| (t.mute, t.solo)).collect();
        self.song = s.song;
        let len = self.song.seq.len();
        let no_locks = |a: &App| a.player.lock_start.is_none() && a.player.lock_end.is_none();
        let none = no_locks(self);
        (self.player.lock_start, self.player.lock_end) = (s.locks.0.filter(|l| l.0 < len), s.locks.1.filter(|l| l.0 < len));
        if none && !no_locks(self) { self.play_mode = PlayMode::Locks; }     // (they went with their slot, and the mode with them)
        if ms.len() == self.song.tracks.len() { for (t, (m, so)) in self.song.tracks.iter_mut().zip(ms) { t.mute = m; t.solo = so; } }
        else { let n = self.song.tracks.len(); self.columns_moved(&|c| (c < n).then_some(c)); }   // columns came back or went: the player's by column too (by index: an undo step doesn't say which)
        self.cur_v = s.cur_v.min(self.song.tracks.len() - 1);
        self.focus = s.focus;
        if !self.has_area(self.area()) { self.focus = Focus::Pattern; }     // (a step kept by a build with more pages)
        self.seq_cur = s.seq_cur.min(self.song.seq.len() - 1);
        self.last_slot = self.seq_cur;
        self.set_rhythm_row(s.row);
        self.seq_anchor = None; self.pat_anchor = s.pat_anchor.filter(|(v, _)| *v < self.song.tracks.len()); self.seq_field = None;   // the selection comes back too
        self.set_row(s.cur_s);
        self.trk.cur = if self.focus == Focus::Tracks { self.cur_v } else { self.trk.cur.min(self.song.tracks.len()) };
        self.settle(None);
    }
    pub fn can_undo(&self) -> bool { !self.undo.is_empty() }
    pub fn can_redo(&self) -> bool { !self.redo.is_empty() }
    /// Undo and redo both put the cursor where the edit was made.
    pub fn undo(&mut self) {
        let Some(s) = self.take_step(false) else { return };
        self.redo.push(Step::Here(Box::new(Snapshot { id: self.new_id(), song: self.song.clone(), locks: (self.player.lock_start, self.player.lock_end), ..(*s).clone() })));
        self.restore(*s);
        self.edit_group = None;
    }
    /// Undo, leaving no redo step (an edit taken back to be done another way).
    pub(crate) fn undo_quietly(&mut self) { if !self.undo.is_empty() { self.undo(); self.redo.pop(); } }
    /// Run `f` (a key held again) leaving the song as it was: no edit, no undo step.
    pub(crate) fn without_edit(&mut self, f: impl FnOnce(&mut Self)) {
        let (song, n) = (self.song.clone(), self.undo.len());
        f(self);
        if !same_but_mute(&song, &self.song) { self.song = song; self.undo.truncate(n); }
    }
    pub fn redo(&mut self) {
        let Some(s) = self.take_step(true) else { return };
        self.undo.push(Step::Here(Box::new(Snapshot { id: self.new_id(), song: self.song.clone(), locks: (self.player.lock_start, self.player.lock_end), ..(*s).clone() })));
        self.restore(*s);
        self.edit_group = None;
    }
}

/// Where each slot of `old` is in `new` when slots were put in or taken out (an undo or redo of it): the longest run of
/// patterns the two share, in order; a slot not in it, None. The same length (nothing moved: a slot's pattern changed): None.
fn slot_map(old: &[usize], new: &[usize]) -> Option<Vec<Option<usize>>> {
    if old.len() == new.len() { return None; }
    let (n, m) = (old.len(), new.len());
    let mut l = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() { for j in (0..m).rev() { l[i][j] = if old[i] == new[j] { l[i + 1][j + 1] + 1 } else { l[i + 1][j].max(l[i][j + 1]) }; } }
    let (mut map, mut i, mut j) = (vec![None; n], 0, 0);
    while i < n && j < m {
        if old[i] == new[j] { map[i] = Some(j); i += 1; j += 1; } else if l[i + 1][j] >= l[i][j + 1] { i += 1; } else { j += 1; }
    }
    Some(map)
}

/// Old → new column index after column `i` swapped with column `j` (`Song::move_track`).
pub(super) fn swapped(i: usize, j: usize) -> impl Fn(usize) -> Option<usize> { move |c| Some(if c == i { j } else if c == j { i } else { c }) }
/// Old → new column index after column `i` was taken out (`Song::delete_track`).
pub(super) fn removed(i: usize) -> impl Fn(usize) -> Option<usize> { move |c| if c == i { None } else { Some(if c > i { c - 1 } else { c }) } }
/// Old → new column index after a column was put in at `i` (`Song::add_track`).
pub(super) fn inserted(i: usize) -> impl Fn(usize) -> Option<usize> { move |c| Some(if c >= i { c + 1 } else { c }) }
