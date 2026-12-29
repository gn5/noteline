//! Play mode (pad X + Y, keyboard H; the PLAY line's EDIT / PLAY): on the pattern the edit key (pad A) plays the cursor's
//! column, with its chord group, and the velocity key (pad B) every column in view on that tick, and puts the cursor on the
//! next note (its column's, or the next in any column) ready to play it. The notes ring on after the key is let go, until
//! the cursor plays at or past their written end (or before their start: a step back), or their column's next note: a
//! voice held while another moves still sounds. Space or leaving play mode stops them, and the PLAY line's STOP
//! (`App.ring`, `RING`) makes each stop by itself a time after its key comes up.
//! Muted columns, or those outside a solo, play nothing. Around them: again (pad X, keyboard C: what the last A / B
//! played, held, the cursor staying) and back (pad Y tapped, keyboard F tapped: the cursor up to where the last A / B
//! played, again for the one before, and so on, then on up the written notes; held, it keeps going). Everything else moves the cursor as in edit mode.
use super::*;

/// How long a note play mode plays sounds on once its key is let go, at most, in seconds, and how the PLAY line says it (the session keeps the place
/// in the list). The first: it isn't stopped.
pub const RING: [(f64, &str); 7] = [(f64::INFINITY, "don't stop"), (0.25, "0.25 s"), (0.5, "0.5 s"), (1.0, "1 s"), (2.0, "2 s"), (4.0, "4 s"), (8.0, "8 s")];
/// How many A / B places Y can walk back up.
const TRAIL: usize = 4096;
/// Back (pad Y, keyboard F) held goes on back after this long, then a note every `BACK_EVERY`.
pub(crate) const BACK_AFTER: f64 = 0.4;
const BACK_EVERY: f64 = 0.1;
/// A place in the song: (slot, column, time in its pattern).
pub(crate) type Spot = (usize, usize, Tk);
/// Play mode's places (`App.perf_at`).
#[derive(Clone, Debug, Default)]
pub(crate) struct PerfAt {
    /// What the last A / B played: its place, whether it was B (every column), the columns it played.
    pub last: Option<(Spot, bool, Vec<usize>)>,
    /// Where each A / B played, oldest first, with where the song's repeats were then (Y tapped walks back up them).
    pub trail: Vec<(Spot, Route)>,
    /// Where the cursor's slot is in the song's repeats and jumps (`Song::next_slot`), and that slot: the steps follow the
    /// marks; a cursor moved to another slot by hand starts them afresh (the first pass).
    pub route: Route,
    pub route_slot: Option<usize>,
    /// The notes ringing: (latch id, its slot, where it starts, where its written length ends: from that slot's start, on over
    /// the bars after it). When the steps go on to another slot they count from there (`perf_step`).
    pub ringing: Vec<(u32, usize, Tk, Tk)>,
    /// Back (pad Y, keyboard F) is down: when it goes back next if it stays down alone, and whether it did already.
    pub back: Option<(f64, bool)>,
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
        self.picks_in(if all { self.cols_in_view() } else { (a..=b).collect() })
    }
    /// The notes of these columns that start on the cursor's own time, wherever they are nudged: a finer column's (or a tuplet's)
    /// note half a 16th away is played when the cursor gets there, not struck early and again.
    fn picks_in(&self, cols: Vec<usize>) -> Vec<(usize, Note, i32, i64)> {
        let (here, slot) = (self.row_time(), self.view_slot());
        cols.into_iter().filter(|vi| *vi < self.song.tracks.len() && !self.is_cc(*vi) && self.song.audible(*vi)).filter_map(|vi| {
            let v = self.voice(vi);
            let n = v.notes.get(&here).filter(|n| !n.is_blank())?;
            Some((vi, n.clone(), v.root_at(here, self.song.tonality_entering(slot, vi).0), here))
        }).collect()
    }
    /// The columns whose next note the cursor goes to: its own, or every one in view that plays.
    fn perform_cols(&self, all: bool) -> Vec<usize> {
        if all { self.cols_in_view().into_iter().filter(|vi| self.song.audible(*vi)).collect() } else { vec![self.cur_v] }
    }
    /// Edit (`Act::Edit`) or velocity (`Act::Velocity`) down in play mode: its notes held, the cursor on to the next.
    /// On a row with nothing to play the cursor goes to the next note first and plays that.
    pub(crate) fn perform_down(&mut self, k: Act, now: f64) {
        self.last_key_at = now;
        if self.perf.iter().any(|p| p.0 == k) { return; }
        let all = k == Act::Velocity;
        self.pat_anchor = None; self.cur_fx = None;
        if self.perform_picks(all).is_empty() {
            let cols = self.perform_cols(all);
            self.perf_step(&cols);
            if self.perform_picks(all).is_empty() { self.perf_settle(now); return; }   // still nothing (a muted column)
        }
        self.perf_settle(now);
        let picks = self.perform_picks(all);
        self.perf_at.last = Some((self.spot(), all, picks.iter().map(|p| p.0).collect()));
        if self.perf_at.route_slot != Some(self.view_slot()) { self.perf_at.route = Route::default(); }
        if self.perf_at.trail.len() >= TRAIL { self.perf_at.trail.remove(0); }
        self.perf_at.trail.push((self.spot(), self.perf_at.route));
        self.perf_hold(k, picks, now);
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
            // on over the bars where they rest, as the song goes
            let (mut r, mut s, mut played) = (self.perf_at.route, slot, 0);
            for _ in 0..ROUTE_MAX {
                played += self.song.slot_end(s);
                let Some(n) = self.song.next_slot(s, &mut r) else { break };
                if let Some((t, vi)) = self.note_in(n, cols, None, true) {
                    // what rings goes on in time played, not by its place: a repeat back to its bar isn't that bar's first time
                    let from = self.song.slot_start(slot) + played;
                    for i in 0..self.perf_at.ringing.len() {
                        let by = self.song.slot_start(self.perf_at.ringing[i].1) - from;
                        let q = &mut self.perf_at.ringing[i];
                        (q.1, q.2, q.3) = (n, q.2 + by, q.3 + by);
                    }
                    self.go_note(n, t, vi);
                    self.perf_at.route = r;
                    break;
                }
                s = n;
            }
        }
        self.scroll_cols();                                    // (the drum grid shows two views: the one the note is in)
        self.perf_at.route_slot = Some(self.view_slot());
    }
    /// Where the cursor is: (slot, column, time).
    fn spot(&self) -> Spot { (self.view_slot(), self.cur_v, self.row_time()) }
    /// A place in the whole song: where its slot starts (the bars before it, each its own length) + time.
    fn pos(&self, slot: usize, t: Tk) -> i64 { self.song.slot_start(slot) + t }
    /// The ringing notes the cursor's place has left behind (their written end at or before it) or not reached (they start
    /// after it) stop; those another note took over are forgotten.
    fn perf_settle(&mut self, now: f64) {
        let p = self.pos(self.view_slot(), self.row_time());
        let alive: Vec<u32> = self.player.latch_ids().into_iter().map(|l| l.0).collect();
        let (gone, keep): (Vec<_>, Vec<_>) = std::mem::take(&mut self.perf_at.ringing).into_iter()
            .filter(|r| alive.contains(&r.0)).partition(|&(_, s, from, to)| self.pos(s, to) <= p || self.pos(s, from) > p);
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
    fn perf_hold(&mut self, k: Act, picks: Vec<(usize, Note, i32, i64)>, now: f64) {
        let before = self.player.latch_ids();
        let slot = self.view_slot();
        let at: Vec<(usize, i64, i64)> = picks.iter().map(|(vi, n, _, k)| (*vi, *k, k + n.off + n.len)).collect();
        self.latch_picks(picks, now);
        let mut ids = vec![];
        for (id, vi) in self.player.latch_ids().into_iter().filter(|l| !before.contains(l)) {
            if let Some(&(_, from, to)) = at.iter().find(|a| a.0 == vi) { self.perf_at.ringing.push((id, slot, from, to)); ids.push(id); }
        }
        self.perf.push((k, ids));
    }
    /// Again (pad X, keyboard C): what the last A / B played, ringing as theirs do; the cursor stays where it waits.
    pub(crate) fn perform_again(&mut self, k: Act, now: f64) {
        self.last_key_at = now;
        let Some((at, _, cols)) = self.perf_at.last.clone() else { return };
        if self.perf.iter().any(|p| p.0 == k) { return; }
        let back = self.spot();
        if !self.go_spot(at) { return; }                     // its slot or column is gone: nothing to play again
        let picks = self.picks_in(cols);                     // (those it played, whatever view shows now)
        self.perf_hold(k, picks, now);
        let _ = self.go_spot(back);
    }
    /// Back (pad Y tapped, keyboard F tapped): the cursor up to where the last A / B played, ready to play it again; tapped
    /// again, the one before, and so on back; where nothing was played before it, on to the note written before (in the
    /// column if A played last, else in any column), bar after bar.
    pub(crate) fn perform_back(&mut self, now: f64) {
        self.last_key_at = now;
        if let Some((at, r)) = self.perf_at.trail.pop() { let _ = self.go_spot(at); self.perf_at.route = r; self.perf_at.route_slot = Some(at.0); }
        else {
            let cols = self.perform_cols(self.perf_at.last.as_ref().is_none_or(|l| l.1));
            let (slot, here) = (self.view_slot(), self.row_time());
            let Some((s, (t, vi))) = (0..=slot).rev().find_map(|s| self.note_in(s, &cols, (s == slot).then_some(here), false).map(|n| (s, n))) else { return };
            self.go_note(s, t, vi);
            if s != slot { self.perf_at.route = Route::default(); self.perf_at.route_slot = Some(s); }
        }
        self.scroll_cols();                                    // (played in another view: that one again)
        self.perf_settle(now);
    }
    /// Back held down with nothing else: it keeps going back, note after note. Called each frame (`pad_tick`); true when it went.
    pub(crate) fn perf_back_held(&mut self, now: f64) -> bool {
        let Some((at, _)) = self.perf_at.back else { return false };
        if !self.perform_here() || !self.input.mod_alone(Key::F) { self.perf_at.back = self.perf_at.back.filter(|b| b.1).map(|b| (f64::INFINITY, b.1)); return false; }
        if now < at { return false; }
        // (from when it was due, as `pad_tick`'s repeats; after a hold-up from now, no burst)
        self.perf_at.back = Some((if now - at < BACK_EVERY { at } else { now } + BACK_EVERY, true));
        self.perform_back(now);
        true
    }
    /// Its key up: nothing stops at once; its notes ring on, with STOP set for that long from now. False when it went down
    /// as no play mode key.
    pub(crate) fn perform_up(&mut self, k: Act, now: f64) -> bool {
        let Some(i) = self.perf.iter().position(|p| p.0 == k) else { return false };
        let (_, ids) = self.perf.remove(i);
        if self.ring > 0 { self.player.let_ring(&ids, RING[self.ring].0, now); }
        true
    }
    /// Every play mode key up (the window lost the keyboard, another page took the keys).
    pub(crate) fn perf_keys_up(&mut self) {
        let now = self.up_at.max(self.last_key_at);
        while let Some(&(k, _)) = self.perf.last() { self.perform_up(k, now); }
    }
    /// Every note play mode set ringing stops (leaving play mode).
    pub(crate) fn perf_release_all(&mut self, now: f64) {
        self.perf.clear();
        let ids: Vec<u32> = std::mem::take(&mut self.perf_at.ringing).iter().map(|r| r.0).collect();
        self.player.release_ids(&ids, now);
    }
}
