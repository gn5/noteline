use super::*;

impl App {

    /// Which staff of the score the cursor is on: its column's, or (one column split over two staves) its note's.
    pub fn score_staff(&self) -> usize {
        let plan = self.score_plan();
        let midi = self.sent_pitch().map(|p| p - if self.score_written { self.song.shift_of(self.cur_v) } else { 0 });
        plan.staff_of(self.cur_v, midi).min(plan.clefs.len().saturating_sub(1))
    }

    /// The cursor's staff written `d` octaves higher (as played when it was automatic, then ±2 at most).
    pub fn staff_octave(&mut self, d: i32) {
        let st = self.score_staff();
        let o = &mut self.song.score_set.oct[st];
        *o = Some((o.unwrap_or(0) as i32 + d).clamp(-MAX_STAFF_OCT, MAX_STAFF_OCT) as i8);
        let n = o.unwrap_or(0);
        let which = if self.score_plan().clefs.len() > 1 { if st == 0 { "upper staff" } else { "lower staff" } } else { "staff" };
        self.ms_msg = Some((self.last_key_at, format!("score: the {which} {}", octave_words(Some(n)))));
    }

    /// The staves and clefs: the next (`d` > 0) or previous layout, round.
    pub fn staff_layout(&mut self, d: i32) {
        let all = StaffLayout::ALL;
        let i = all.iter().position(|l| *l == self.song.score_set.layout).unwrap_or(0) as i32;
        self.song.score_set.layout = all[(i + d).rem_euclid(all.len() as i32) as usize];
        self.ms_msg = Some((self.last_key_at, format!("score: {}", self.song.score_set.layout.label())));
    }

    /// Staves, clefs and octaves all automatic again.
    pub fn staff_auto(&mut self) {
        self.song.score_set = ScoreSet::default();
        self.ms_msg = Some((self.last_key_at, "score: staves, clefs and octaves automatic".into()));
    }

    /// Minimal on or off (not from the RHY page). What the last key had to say stays: minimal doesn't show it, off shows it again.
    pub fn toggle_minimal(&mut self, now: f64) {
        if self.inner.is_some() { return; }
        if let Some(m) = self.ms_msg.as_mut().filter(|m| m.0 == self.last_key_at) { m.0 = now; }
        self.last_key_at = now;
        self.minimal = !self.minimal;
    }

    /// HOLD (keyboard Y, pad Y + L3, the PLAY line's box): a chord held to the end of its loop rings on when it comes round
    /// again (`Player::hold`), while playing too: from the next time round.
    pub fn toggle_hold(&mut self, now: f64) {
        if self.ask(Ask::Hold) { return; }
        self.player.hold = !self.player.hold;
        self.last_key_at = now;
        self.ms_msg = Some((now, if self.player.hold { "hold on: notes held to the end of the loop ring on, not struck again" } else { "hold off: every note struck again" }.to_string()));
    }
    /// CUE (keyboard F+Y, pad LB + L3, the PLAY line's box): playback goes round each bar until a cue (G, or the signal picked
    /// on SETUP), then is at once on the loop's next one (`Player::cued`); while playing too: from the bar it is on.
    pub fn toggle_cue(&mut self, now: f64) {
        if self.ask(Ask::Cue) { return; }
        let on = !self.player.cue.on();
        self.player.cue.set_on(on);
        self.last_key_at = now;
        let sig = self.player.cue.signal();
        let what = if sig == crate::cue::Signal::None { "{G}".to_string() } else { format!("{{G}} or {}", sig.name()) };
        self.ms_msg = Some((now, if on { self.hint(&format!("cue on: each bar goes round until {what}, then the loop's next one")) } else { "cue off: bars follow each other by themselves".into() }));
    }
    /// The bars cues walk round, as they would from here (playing: as they do).
    pub fn cue_range(&self) -> (usize, usize) {
        if self.player.playing { return self.player.cue_range(&self.song, self.view_slot()); }
        self.player.cue_range_from(&self.song, self.view_slot(), self.play_mode == crate::player::PlayMode::Locks)
    }
    /// A touch while SETUP was learning: that signal, from that instrument (`devices`: their names, by the shell's number).
    /// True: SETUP's choices changed (the shell applies them).
    pub fn cue_learnt(&mut self, devices: &[String]) -> bool {
        let Some((sig, dev)) = self.player.cue.learnt() else { return false };
        let Some(s) = self.setup.as_mut() else { return false };
        let name = devices.get(dev).cloned();
        s.choose("cue", &sig.name());
        if let Some(n) = &name { s.choose("cue_from", n); }
        s.changed = true;
        self.ms_msg = Some((self.last_key_at, format!("the cue: {}{}", sig.name(), name.map_or(String::new(), |n| format!(" from {n}")))));
        self.shell.redraw.set(true);
        true
    }
    /// The song's score as it shows, worked out again only when the song changed.
    pub fn score_now(&self) -> std::sync::Arc<crate::score::Score> { self.seen(&self.score_seen, crate::score::Score::of_as) }
    /// Only its staves: clefs, which column goes where.
    pub fn score_plan(&self) -> std::sync::Arc<crate::score::Plan> { self.seen(&self.plan_seen, crate::score::Score::plan_of) }
    fn seen<T>(&self, at: &std::cell::RefCell<Option<Seen<T>>>, make: fn(&Song, bool) -> T) -> std::sync::Arc<T> {
        let (mut at, heard) = (at.borrow_mut(), !self.score_written);
        if let Some(s) = at.as_ref().filter(|s| s.heard == heard && s.song == self.song) { return s.what.clone(); }
        let what = std::sync::Arc::new(make(&self.song, heard));
        *at = Some(Seen { song: self.song.clone(), heard, what: what.clone() });
        what
    }

    pub(super) fn field_key(&mut self, k: Act) {
        let f = self.seq_field.unwrap();
        // the global transpose: BKSP (or {X}+{D}) back to 0
        if f == Field::Transpose && (k == Act::Delete || (k == Act::Edit && self.is_held(Act::Velocity))) { self.song.transpose = 0; return; }
        // the bars on screen: BKSP back to one
        if f == Field::Shown && (k == Act::Delete || (k == Act::Edit && self.is_held(Act::Velocity))) { self.song.bars_shown = 1; return; }
        // play mode's notes: BKSP back to ringing on
        if f == Field::Ring && (k == Act::Delete || (k == Act::Edit && self.is_held(Act::Velocity))) { self.ring = 0; return; }
        // the score's staves: BKSP (or {X}+{D}) all automatic again
        if f == Field::Staff && (k == Act::Delete || (k == Act::Edit && self.is_held(Act::Velocity))) { self.staff_auto(); return; }
        let Some((dx, dy)) = dir(k) else { return };
        if self.is_held(Act::Edit) {
            match f {
                Field::Mode => {
                    let i = PlayMode::ALL.iter().position(|m| *m == self.play_mode).unwrap() as i32;
                    self.play_mode = PlayMode::ALL[(i + if dx != 0 { dx } else { -dy }).rem_euclid(PlayMode::ALL.len() as i32) as usize];
                }
                Field::Beats => self.pre_beats = (self.pre_beats as i32 + if dx != 0 { dx } else { -dy * 4 }).clamp(0, 16) as u32,
                Field::Bpm => if self.shell.bpm_editable && !self.player.playing {
                    self.song.bpm = (self.song.bpm + if dx != 0 { dx } else { -dy * 10 } as f64).clamp(20.0, 300.0);
                },
                Field::Meter => if !self.player.playing {
                    // ←→ this bar's pattern (every slot that plays it), ↑↓ the whole song
                    let b = self.song.pat_beats(self.view_pat_index()) as i32;
                    if dx != 0 { self.set_pat_meter((b + dx).clamp(1, 7) as u32); } else { self.set_meter((b - dy).clamp(1, 7) as u32); }
                },
                Field::Snap => self.tick_exact = !self.tick_exact,
                Field::Ticks => if !self.player.playing { self.set_ticks((self.song.ticks as i32 + if dx != 0 { dx } else { -dy }).clamp(1, 9) as u32); },
                Field::Listen => { let i = Audition::ALL.iter().position(|a| *a == self.listen).unwrap_or(0) as i32; self.listen = Audition::ALL[(i + if dx != 0 { dx } else { -dy }).rem_euclid(Audition::ALL.len() as i32) as usize]; }
                Field::Advance => { let i = Advance::ALL.iter().position(|a| *a == self.advance).unwrap_or(0) as i32; self.advance = Advance::ALL[(i + if dx != 0 { dx } else { -dy }).rem_euclid(Advance::ALL.len() as i32) as usize]; }
                Field::Follow => self.follow = !self.follow,
                Field::Hold => { let now = self.last_key_at; self.toggle_hold(now); }
                Field::Cue => { let now = self.last_key_at; self.toggle_cue(now); }
                Field::Perform => { let now = self.last_key_at; self.toggle_perform(now); }
                Field::Ring => self.ring = (self.ring as i32 + if dx != 0 { dx } else { -dy }).rem_euclid(RING.len() as i32) as usize,
                Field::Signs => self.signs = !self.signs,
                Field::Names => self.names = !self.names,
                Field::Score => self.score = !self.score,
                Field::ScoreKey => self.score_written = !self.score_written,
                Field::Staff => if dx != 0 { self.staff_layout(dx) } else { self.staff_octave(-dy) },
                // any time, playing too: what is struck from then on moves (a note already sounding ends where it began)
                Field::Shown => self.song.bars_shown = (self.song.bars_shown as i32 + if dx != 0 { dx } else { -dy }).clamp(1, MAX_SHOWN as i32) as u32,
                Field::Transpose => self.song.transpose = (self.song.transpose + if dx != 0 { dx } else { -dy * 12 }).clamp(-MAX_TRANSPOSE, MAX_TRANSPOSE),
            }
        } else if !self.any_held() {
            // a line under the columns: ←→ between the fields, ↑ back up to the pattern
            if dy < 0 { self.go_to(Area::Pattern); return; }
            let i = FIELDS.iter().position(|x| *x == f).unwrap() as i32;
            self.seq_field = Some(FIELDS[(i + dx).clamp(0, FIELDS.len() as i32 - 1) as usize]);
        }
    }

    pub(super) fn seq_key(&mut self, k: Act, m: Mods, repeat: bool) {
        if self.seq_field.is_some() { return self.field_key(k); }
        if self.inner.is_some() { return self.rhythm_key(k, m, repeat); }
        if self.seq_cur < self.song.seq.len() { self.last_slot = self.seq_cur; }
        let on_add = self.seq_cur == self.song.seq.len();
        if let Some((dx, dy)) = dir(k) {
            if self.is_held(Act::Edit) && !on_add {
                let p = (self.song.seq[self.seq_cur] as i32 + if dx != 0 { dx } else { -dy * 10 }).clamp(0, MAX_PAT as i32) as usize;
                self.song.ensure_pattern(p);
                self.song.seq[self.seq_cur] = p;
                self.song.trim_patterns();                      // the empty ones passed on the way past the last go
                self.clamp_row();
            } else if !self.any_held() {
                if dx > 0 {                                     // → back to the columns, which are right of it
                    self.focus = Focus::Pattern;
                    if on_add { self.seq_cur = self.song.seq.len() - 1; }
                    self.clamp_row();
                    return;
                }
                if dy != 0 {
                    // by rows of the SEQ list: a folded section is one
                    if m.shift {
                        if self.seq_anchor.is_none() { self.seq_anchor = Some(self.seq_cur.min(self.song.seq.len() - 1)); }   // never the "+" row
                        self.seq_cur = self.seq_step(self.seq_cur, dy, false);
                    } else if dy > 0 && on_add {
                        self.seq_anchor = None; self.seq_field = Some(Field::Mode); self.seq_cur = self.last_slot;
                    } else {
                        self.seq_anchor = None;
                        self.seq_cur = self.seq_step(self.seq_cur, dy, true);
                        if self.seq_cur < self.song.seq.len() { self.last_slot = self.seq_cur; }
                    }
                    self.clamp_row();
                }
            }
            return;
        }
        match k {
            Act::Edit if !repeat => {
                if self.is_held(Act::Velocity) { if !on_add { self.delete_slots(); } }
                else if on_add {
                    let p = self.song.empty_pattern();
                    match self.song.add_pattern(p, &[]) {
                        Some(p) => { let at = self.song.seq.len(); self.song.insert_slots(at, &[p], false); self.seq_anchor = None; }
                        None => self.tell_full(),
                    }
                }
            }
            Act::Delete if !on_add => self.delete_slots(),
            Act::Nudge if !repeat && !on_add => self.open_marks_map(),          // B (pad: RT): repeats and jumps
            Act::Divide if !repeat && !on_add => self.seq_add(true, false, 1),   // a copy of the slot (the selection) under it
            Act::Link if !repeat && !on_add => {
                let r = self.seq_sel();
                self.song.loop_range = if self.song.loop_range == Some(r) { None } else { Some(r) };
                self.seq_anchor = None;
            }
            _ => {}
        }
    }

    /// Play by the locks with none left: back to bar start.
    pub(super) fn locks_settled(&mut self) {
        if self.play_mode == PlayMode::Locks && self.player.lock_start.is_none() && self.player.lock_end.is_none() { self.play_mode = PlayMode::BarStart; }
    }

    pub(super) fn delete_slots(&mut self) {
        let (a, b) = self.seq_sel();
        let n = b - a + 1;
        if n >= self.song.seq.len() { return; }
        self.song.remove_slots(a, b);
        self.song.trim_patterns();                              // empty ones at the end no slot plays now go
        // the play locks and playback stay on their bars (and the locks go with a deleted one)
        let len = self.song.seq.len();
        self.move_slots(&|s| if s > b { Some(s - n) } else if s >= a { None } else { Some(s) }, a.min(len - 1));
        self.seq_cur = a.min(self.song.seq.len() - 1);
        self.last_slot = self.seq_cur;                          // the pattern area comes back to a slot that exists
        self.seq_anchor = None;
        self.clamp_row();
    }
}

/// What a staff's octave setting does, in words.
pub fn octave_words(o: Option<i8>) -> &'static str {
    match o {
        None => "octave auto",
        Some(0) => "as played",
        Some(1) => "written an octave higher (8vb)",
        Some(2) => "written two octaves higher (15mb)",
        Some(-1) => "written an octave lower (8va)",
        _ => "written two octaves lower (15ma)",
    }
}
