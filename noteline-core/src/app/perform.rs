//! Play mode (pad X + Y, keyboard H; the PLAY line's EDIT / PLAY): on the pattern the edit key (pad A) plays the cursor's
//! column, with its chord group, and the velocity key (pad B) every column in view on that tick, and puts the cursor on the
//! next note (its column's, or the next in any column) ready to play it. The notes ring on after the key is let go, until
//! the cursor plays at or past their written end (or before their start: a step back), or their column's next note: a
//! voice held while another moves still sounds. Space or leaving play mode stops them.
//! Muted columns, or those outside a solo, play nothing. Around them: again (pad X, keyboard C: what the last A / B
//! played, held, the cursor staying) and back (pad Y tapped, keyboard F tapped: the cursor up to where the last A / B
//! played, again for the one before, and so on). Everything else moves the cursor as in edit mode.
use super::*;

/// How many A / B places Y can walk back up.
const TRAIL: usize = 4096;
/// A place in the song: (slot, column, time in its pattern).
pub(crate) type Spot = (usize, usize, Tk);
/// Play mode's places (`App.perf_at`).
#[derive(Clone, Debug, Default)]
pub(crate) struct PerfAt {
    /// What the last A / B played: its place, and whether it was B (every column).
    pub last: Option<(Spot, bool)>,
    /// Where each A / B played, oldest first, with where the song's repeats were then (Y tapped walks back up them).
    pub trail: Vec<(Spot, Route)>,
    /// Where the cursor's slot is in the song's repeats and jumps (`Song::next_slot`), and that slot: the steps follow the
    /// marks; a cursor moved to another slot by hand starts them afresh (the first pass).
    pub route: Route,
    pub route_slot: Option<usize>,
    /// The notes ringing: (latch id, where it starts, where its written length ends), as places in the whole song
    /// (`pos`: slot × bar + time).
    pub ringing: Vec<(u32, i64, i64)>,
}

impl App {
    /// Play mode on the pattern: edit and velocity play instead of editing.
    pub fn perform_here(&self) -> bool { self.perform && self.focus == Focus::Pattern && !self.help.open && self.fx_map.is_none() }
    /// X + Y (keyboard H, the PLAY line): play mode on / off. Notes it holds stop.
    pub fn toggle_perform(&mut self, now: f64) {
        if self.inner.is_some() { return; }                     // (RHY is for editing)
        self.perform = !self.perform;
        self.last_key_at = now;
        self.perf_release_all(now);
        self.cur_fx = None;
        self.perf_at = PerfAt::default();
        let msg = if self.perform { "play mode: edit plays the column, velocity every column, each on to the next note" } else { "edit mode" };
        self.ms_msg = Some((now, msg.to_string()));
    }
    /// What play mode's key plays here: the cursor's column with its chord group (`all` false), or every column in view.
    fn perform_picks(&self, all: bool) -> Vec<(usize, Note, i32, i64)> {
        let (a, b) = self.group(self.cur_v, self.row_time());
        let view = self.cols_in_view();
        let here = self.row_time();
        // only what starts on the cursor's own time: a finer column's (or a tuplet's) note half a 16th away is played
        // when the cursor gets there, not struck early and again
        self.audition_picks(Audition::Tick).into_iter()
            .filter(|p| p.3 == here && if all { view.contains(&p.0) } else { (a..=b).contains(&p.0) }).collect()
    }
    /// The columns whose next note the cursor goes to: its own, or every one in view that plays.
    fn perform_cols(&self, all: bool) -> Vec<usize> {
        if all { self.cols_in_view().into_iter().filter(|vi| self.song.audible(*vi)).collect() } else { vec![self.cur_v] }
    }
    /// Edit (`Act::Edit`) or velocity (`Act::Velocity`) down in play mode: its notes held, the cursor on to the next.
    /// On a row with nothing to play the cursor goes to the next note first and plays that.
    pub(crate) fn perform_down(&mut self, k: Act, now: f64) {
        self.last_key_at = now;
        if self.perf.contains(&k) { return; }
        let all = k == Act::Velocity;
        self.pat_anchor = None; self.cur_fx = None;
        if self.perform_picks(all).is_empty() {
            let cols = self.perform_cols(all);
            self.perf_step(&cols);
            if self.perform_picks(all).is_empty() { self.perf_settle(now); return; }   // still nothing (a muted column)
        }
        self.perf_settle(now);
        self.perf_at.last = Some((self.spot(), all));
        if self.perf_at.route_slot != Some(self.view_slot()) { self.perf_at.route = Route::default(); }
        if self.perf_at.trail.len() >= TRAIL { self.perf_at.trail.remove(0); }
        self.perf_at.trail.push((self.spot(), self.perf_at.route));
        self.perf_hold(k, all, now);
        let cols = self.perform_cols(all);
        self.perf_step(&cols);
    }
    /// The cursor on to the next note in `cols`: later in its slot, else in the slot the song plays next (its repeats and
    /// jumps followed: at a `:‖` back to its start the first time, on the second).
    fn perf_step(&mut self, cols: &[usize]) {
        let slot = self.view_slot();
        if self.perf_at.route_slot != Some(slot) { self.perf_at.route = Route::default(); }
        if let Some((t, vi)) = self.note_in(slot, cols, Some(self.row_time()), true) { self.go_note(slot, t, vi); }
        else {
            let mut r = self.perf_at.route;
            if let Some(n) = self.song.next_slot(slot, &mut r) {
                if let Some((t, vi)) = self.note_in(n, cols, None, true) { self.go_note(n, t, vi); self.perf_at.route = r; }
            }
        }
        self.perf_at.route_slot = Some(self.view_slot());
    }
    /// Where the cursor is: (slot, column, time).
    fn spot(&self) -> Spot { (self.view_slot(), self.cur_v, self.row_time()) }
    /// A place in the whole song: slot × bar + time.
    fn pos(&self, slot: usize, t: Tk) -> i64 { slot as i64 * self.song.bar_end() + t }
    /// The ringing notes the cursor's place has left behind (their written end at or before it) or not reached (they start
    /// after it) stop; those another note took over are forgotten.
    fn perf_settle(&mut self, now: f64) {
        let p = self.pos(self.view_slot(), self.row_time());
        let alive: Vec<u32> = self.player.latch_ids().into_iter().map(|l| l.0).collect();
        let (gone, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.perf_at.ringing).into_iter()
            .filter(|r| alive.contains(&r.0)).partition(|&(_, from, to)| to <= p || from > p);
        self.perf_at.ringing = keep;
        let ids: Vec<u32> = gone.iter().map(|r| r.0).collect();
        self.player.release_ids(&ids, now);
    }
    /// The cursor onto a place (its row nearest that time).
    fn go_spot(&mut self, (s, v, t): Spot) -> bool {
        if s >= self.song.seq.len() || v >= self.song.tracks.len() { return false; }
        self.seq_cur = s; self.last_slot = s; self.cur_v = v;
        let r = self.voice(v).nearest_row(t);
        self.set_row(r); self.pat_anchor = None; self.cur_fx = None;
        true
    }
    /// The notes here latched (ringing on, `perf_settle` stops them), key `k` down.
    fn perf_hold(&mut self, k: Act, all: bool, now: f64) {
        let before = self.player.latch_ids();
        let picks = self.perform_picks(all);
        let slot = self.view_slot();
        let at: Vec<(usize, i64, i64)> = picks.iter().map(|(vi, n, _, k)| (*vi, self.pos(slot, *k), self.pos(slot, k + n.off + n.len))).collect();
        self.latch_picks(picks, now);
        for (id, vi) in self.player.latch_ids().into_iter().filter(|l| !before.contains(l)) {
            if let Some(&(_, from, to)) = at.iter().find(|a| a.0 == vi) { self.perf_at.ringing.push((id, from, to)); }
        }
        self.perf.push(k);
    }
    /// Again (pad X, keyboard C): what the last A / B played, ringing as theirs do; the cursor stays where it waits.
    pub(crate) fn perform_again(&mut self, k: Act, now: f64) {
        self.last_key_at = now;
        let Some((at, all)) = self.perf_at.last else { return };
        if self.perf.contains(&k) { return; }
        let back = self.spot();
        if !self.go_spot(at) { return; }                     // its slot or column is gone: nothing to play again
        self.perf_hold(k, all, now);
        let _ = self.go_spot(back);
    }
    /// Back (pad Y tapped, keyboard F tapped): the cursor up to where the last A / B played, ready to play it again; tapped
    /// again, the one before, and so on back.
    pub(crate) fn perform_back(&mut self, now: f64) {
        self.last_key_at = now;
        if let Some((at, r)) = self.perf_at.trail.pop() { let _ = self.go_spot(at); self.perf_at.route = r; self.perf_at.route_slot = Some(at.0); self.perf_settle(now); }
    }
    /// Its key up: nothing stops (the notes ring on). False when it went down as no play mode key.
    pub(crate) fn perform_up(&mut self, k: Act, _now: f64) -> bool {
        let Some(i) = self.perf.iter().position(|p| *p == k) else { return false };
        self.perf.remove(i);
        true
    }
    /// Every note play mode set ringing stops (leaving play mode).
    pub(crate) fn perf_release_all(&mut self, now: f64) {
        self.perf.clear();
        let ids: Vec<u32> = std::mem::take(&mut self.perf_at.ringing).iter().map(|r| r.0).collect();
        self.player.release_ids(&ids, now);
    }
}
