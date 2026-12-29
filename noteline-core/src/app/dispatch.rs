use super::*;

impl App {

    pub fn toggle_play(&mut self, now: f64) {
        if self.ask(Ask::Play) { return; }
        if self.player.playing { self.player.stop(now); return; }
        let rhy = self.rhythm.as_deref_mut().is_some_and(|r| r.player.release_latched(now));
        if self.player.release_latched(now) || rhy { return; }      // Space: note-offs for what ENTER holds
        // the pattern cursor counts wherever the focus is (you set "before cursor" in the PLAY fields)
        let cursor_t = self.voice(self.cur_v).rows.get(self.cur_s()).copied().unwrap_or(0);
        let slot = self.view_slot();
        self.player.start(&self.song, slot, cursor_t, self.play_mode, self.pre_beats, now);
    }

    // ----- input -----
    // The keyboard: no Alt or Shift needed. The right hand stays on three rows of arrows, one finger per direction
    // (index ←, middle ↓, ring ↑, little →): J K L ; move the cursor, U I O P the song (←→ view, ↑↓ pattern),
    // N M , . the pages (←→ previous / next, ↓ jump in, ↑ back), Space plays. The left hand: the number row types the
    // degrees 1–7, Q W E R T the flats; on the home row A chord (tapped: link), S select, D edit (pitch, do it),
    // F the extra layer (solo, mute, locks, paper, pages, fx slots), G hear (ENTER); below Z divide, X velocity
    // (X+D delete), C length, V column (held: move it; tapped: the next layout), B nudge; / help.
    // Each key becomes a job (`Act`, `act_down`), so editing is handled in one vocabulary, in one place.

    pub(super) fn tap(&mut self, k: Act, m: Mods, now: f64) { self.act_down(k, m, false, now); self.act_up(k); }
    pub fn phys_held(&self, k: Key) -> bool { self.input.mod_held(k) }

    /// The right hand's rows of arrows: (row, direction): 0 = U I O P, 1 = J K L ; (and the arrow keys), 2 = N M , .
    pub(super) fn arrow_row(k: Key) -> Option<(u8, Act)> {
        use Key::*;
        Some(match k {
            U => (0, Act::Left), I => (0, Act::Down), O => (0, Act::Up), P => (0, Act::Right),
            J => (1, Act::Left), K => (1, Act::Down), L => (1, Act::Up), Semicolon => (1, Act::Right),
            Left => (1, Act::Left), Down => (1, Act::Down), Up => (1, Act::Up), Right => (1, Act::Right),
            N => (2, Act::Left), M => (2, Act::Down), Comma => (2, Act::Up), Period => (2, Act::Right),
            _ => return None,
        })
    }

    /// A left-hand key's job: D edit, X velocity, Z divide, B nudge, G hear, C length; the number row the degrees,
    /// Q W E R T the flats, except while divide is held (the digits are its count then); the rest as they say.
    pub(super) fn action_of(&self, k: Key) -> Option<Act> {
        let dividing = self.is_held(Act::Divide);
        Some(match k {
            Key::D => Act::Edit, Key::X => Act::Velocity, Key::Z => Act::Divide, Key::B => Act::Nudge, Key::G => Act::Hear,
            Key::C => Act::Length,
            Key::Digit(d @ 1..=7) if !dividing => Act::Degree(d),
            Key::Q if !dividing => Act::Num(2), Key::W if !dividing => Act::Num(3), Key::E if !dividing => Act::Num(5),
            Key::R if !dividing => Act::Num(6), Key::T if !dividing => Act::Num(7),
            Key::Digit(d) => Act::Num(d),
            Key::Minus => Act::OctDown, Key::Plus => Act::OctUp,
            Key::Space => Act::Play, Key::Enter => Act::Hear, Key::Escape => Act::Back, Key::Backspace => Act::Delete,
            Key::Tab => Act::NextArea,
            _ => return None,                                     // Q W E R T while dividing, Y: nothing (H: play mode, in `logical_down`)
        })
    }

    /// A key pressed on the keyboard (remapped letters first, Cmd shortcuts as they are).
    pub fn key_down(&mut self, k: Key, m: Mods, repeat: bool, now: f64) { self.side(|a| { if a.inner.is_some() { a.last_key_at = now; } a.key_down_on(k, m, repeat, now) }) }
    fn key_down_on(&mut self, k: Key, m: Mods, repeat: bool, now: f64) {
        self.pad.active = false;                              // the keyboard: hints name its keys again
        // the help page waits for the new key of a remap: the key as it is on the keyboard
        if (self.help.open && matches!(self.help.mode, HelpMode::Waiting(_)) && !m.cmd) || m.cmd {
            if m.cmd && k == Key::Y { if !repeat && !self.sess.open { self.last_key_at = now; self.redo(); self.update_dirty(); } return; }   // Cmd+Y: redo, no Shift
            if !m.cmd && !repeat { self.input.raw_down(k); }   // (one held since before repeats: it goes up as it went down)
            return self.act_down(Act::of(k), m, repeat, now);
        }
        let k = self.keys.logical(k);
        self.logical_down(k, m, repeat, now);
    }

    /// The modifier letters down count as used (no tap job when they go up).
    pub(crate) fn phys_used(&mut self) { self.input.mods_used(); }
    /// Nothing down is a tap any more (a controller combo used them): no tap job when they go up.
    pub(crate) fn consume_taps(&mut self) { self.input.consume(); self.sess_consume(); }

    /// Every key the keyboard holds let go, none doing its tap job (the window lost the keyboard).
    pub fn release_keys(&mut self, keys: &[Key]) {
        self.side(|a| { a.consume_taps(); for k in keys { a.key_up(*k); } })
    }

    /// Copy the selection (or the cursor's row), then delete it.
    pub(crate) fn cut(&mut self, now: f64) {
        if self.focus != Focus::Pattern { return; }
        self.as_edit(now, |a| {
            // what goes is the whole chord, so the copy has it all too
            let cols = a.with_groups(&a.sel_cols(), a.sel_span().0);
            a.copy_cols(&cols);
            if a.pat_anchor.is_some() { a.clear_sel(); a.pat_anchor = None; } else { a.delete_note(); }
            // the copy starts at the chord's first column: the cursor goes there, so a paste puts it back where it was
            if let Some(&c0) = cols.first() { if c0 != a.cur_v && a.screen_cols().contains(&c0) { a.cur_v = c0; } }
        });
    }
    /// Copy the selection (or the cursor's row); the selection stays.
    pub(crate) fn copy(&mut self) { if self.focus == Focus::Pattern { self.copy_rows(); } }

    /// The selection (or the cursor's row) again right after itself; the selection (or the cursor) moves onto
    /// the copy, so doing it again stamps the next one. Nothing past the end of the bar.
    pub(crate) fn duplicate(&mut self, now: f64) {
        if self.focus != Focus::Pattern { return; }
        let (t0, t1) = self.sel_span();
        if t1 >= self.song.slot_end(self.view_slot()) { return; }
        let cols = self.sel_cols();
        let sel = self.pat_anchor.is_some();
        self.as_edit(now, |a| {
            a.copy_rows();
            a.cur_v = cols[0];
            a.set_row(a.voice(a.cur_v).nearest_row(t1));
            a.paste_at(t1);                                     // at the span's end, not the first column's nearest row
            let end = t1 + (t1 - t0);
            if sel {
                a.pat_anchor = Some((cols[0], t1));
                a.cur_v = *cols.last().unwrap();
                if let Some((_, last)) = a.rows_in(a.cur_v, t1, end) { a.set_row(last); }
            }
        });
    }

    /// The selection grows: none → the cursor's row → the whole bar in its column → the whole bar in every column
    /// on screen → none.
    pub(crate) fn widen(&mut self) {
        if self.focus != Focus::Pattern { return; }
        // the bars view shows one column: "every column" is that one
        let cols = if self.layout == Layout::Bars { vec![self.cur_v] } else { self.screen_cols() };
        let last = |a: &Self, vi: usize| a.voice(vi).rows.len() - 1;
        let level = match self.pat_anchor {
            None => 0,
            Some((av, at)) => {
                let one_col = av == self.cur_v;
                let whole = at == 0 && self.cur_s() == last(self, self.cur_v);
                let every = cols.first() == Some(&av) && cols.last() == Some(&self.cur_v);
                match (one_col, whole) {
                    (true, false) => 1,                       // part of a column: the whole column
                    (true, true) if cols.len() > 1 => 2,      // a whole column: every column
                    (true, true) => 3,                        // the only column, whole: off
                    (false, true) if every => 3,              // every column, whole: off
                    _ => 1,
                }
            }
        };
        self.cur_fx = None;
        match level {
            0 => self.pat_anchor = Some((self.cur_v, self.row_time())),
            1 => { self.pat_anchor = Some((self.cur_v, 0)); self.set_row(last(self, self.cur_v)); }
            2 => {
                let (first, end) = (cols[0], *cols.last().unwrap());
                self.pat_anchor = Some((first, 0));
                self.cur_v = end;
                self.set_row(last(self, end));
            }
            _ => self.pat_anchor = None,
        }
    }

    /// The help page waits for the new key of a remap.
    pub fn help_waiting(&self) -> bool { self.help.open && matches!(self.help.mode, HelpMode::Waiting(_)) }

    /// A key by its job (after the remap; a controller's buttons come in here).
    pub(crate) fn logical_down(&mut self, k: Key, m: Mods, repeat: bool, now: f64) {
        self.logical_down_inner(k, m, repeat, now);
        self.marks_map_settle();                             // whatever path the key took (help, a section step, a fold)
    }
    fn logical_down_inner(&mut self, k: Key, m: Mods, repeat: bool, now: f64) {
        let alt = Mods { alt: true, ..m };
        if self.sess.open { return self.sess_logical(k, repeat, now); }
        if k == Key::S && self.phys_held(Key::F) && !self.phys_held(Key::S) {   // F+S: the sessions
            if !repeat { self.toggle_sessions(now); }
            return;
        }
        if k == Key::H && self.phys_held(Key::F) && !self.help.open {   // F+H: only the sequence and the pattern, or all of the screen
            self.input.mods_used();
            if !repeat { self.toggle_minimal(now); }
            return;
        }
        if matches!(k, Key::S | Key::A | Key::F | Key::V) {
            if !repeat && self.input.mod_down(k) {
                if k == Key::V { self.act_down(Act::MoveCol, m, false, now); }   // V held: the column moves with the arrows
                if k == Key::F { self.perf_at.back = self.perform_here().then_some((now + BACK_AFTER, false)); }   // play mode: held, it goes on back
            }
            return;
        }
        self.input.mods_used();                                  // another key while it is down: not a tap
        let row = Self::arrow_row(k);
        if self.help.open && matches!(row, Some((2, _))) { if !repeat { self.last_key_at = now; self.util_leave(); } return; }
        if k == Key::H && !self.help.open && !self.any_held() {   // H: play mode on / off
            if !repeat { self.toggle_perform(now); }
            return;
        }
        if k == Key::Y && !self.help.open && !self.any_held() && !self.phys_held(Key::F) {   // Y: held chords ring on over the loop
            if !repeat { self.toggle_hold(now); }
            return;
        }
        if k == Key::Y && !self.help.open && !self.any_held() && self.phys_held(Key::F) {   // F+Y: playback waits for a cue on each bar
            if !repeat { self.toggle_cue(now); }
            return;
        }
        if let (true, Some((0, d))) = (self.phys_held(Key::V), row) {   // V + U I O P: a step on the layout map
            if !repeat { if let Some((dx, dy)) = dir(d) { self.last_key_at = now; self.layout_move(dx, dy, now); } }
            return;
        }
        if self.phys_held(Key::F) {                               // F: the extra layer
            match (k, row) {
                (Key::U, _) => if !repeat { self.toggle_rhythm(now) },      // the RHY page's chain plays with the song, or not
                (Key::T | Key::W | Key::R | Key::E | Key::Q, _) if self.inner.is_some() => {}   // (no score there)
                (Key::N, _) => if !repeat { self.tap(Act::Solo, Mods::default(), now) },
                (Key::M, _) => if !repeat { self.tap(Act::Mute, Mods::default(), now) },
                (Key::Comma, _) => if !repeat { self.tap(Act::AllOn, Mods::default(), now) },
                (Key::Period, _) => if !repeat { self.tap(Act::MuteOthers, Mods::default(), now) },
                (Key::I, _) => if !repeat { self.tap(Act::LockStart, Mods::default(), now) },
                (Key::O, _) => if !repeat { self.tap(Act::LockEnd, Mods::default(), now) },
                (Key::P, _) => if !repeat { self.tap(Act::Paper, Mods::default(), now) },
                (Key::T, _) => if !repeat { self.last_key_at = now; self.score_written = !self.score_written; },   // the score as written / as heard
                // the score's staves (one undo step each): W the next staves and clefs, R / E the cursor's staff written an octave
                // up / down, Q automatic
                (Key::W, _) => if !repeat { self.as_edit(now, |a| a.staff_layout(1)); },
                (Key::R, _) => self.as_edit(now, |a| a.staff_octave(1)),
                (Key::E, _) => self.as_edit(now, |a| a.staff_octave(-1)),
                (Key::Q, _) => if !repeat { self.as_edit(now, |a| a.staff_auto()); },
                (Key::Digit(d @ 1..=8), _) => if !repeat { self.tap(Act::Page(d), Mods::default(), now) },
                // velocity going down while F is held (either first: F + velocity + arrows)
                (Key::X, _) if self.focus == Focus::Pattern && self.pat_anchor.is_some() => self.act_down(Act::Velocity, m, repeat, now),
                // with velocity held on a selection: a crescendo / diminuendo (↑↓ ±10 at its end, ←→ ±1)
                (_, Some((1, d))) if self.focus == Focus::Pattern && self.pat_anchor.is_some() && self.is_held(Act::Velocity) => self.act_down(d, alt, repeat, now),
                // ↑↓: the next / previous note in any column in view (pad: Y + D-pad)
                (_, Some((1, d @ (Act::Up | Act::Down)))) if self.focus == Focus::Pattern => { self.last_key_at = now; self.jump_note(d == Act::Down); }
                // on the sequence: the sections
                (_, Some((1, d))) if self.focus == Focus::Sequence && self.seq_field.is_none() && !self.help.open => if !repeat || matches!(d, Act::Up | Act::Down) { self.section_key(d, now) },
                (_, Some((1, d))) => self.act_down(d, alt, repeat, now),               // ←→ onto a note's fx slots
                _ => {}
            }
            return;
        }
        match row {
            Some((0, d)) if self.inner.is_some() => {            // RHY: I / O the bar, the chains, the browser; U / P the chains
                if !repeat && !self.any_held() {
                    self.last_key_at = now;
                    match d { Act::Down => self.next_zone(1), Act::Up => self.next_zone(-1), Act::Left => self.step_chain(-1), _ => self.step_chain(1) }
                    self.edit_group = None;
                    self.rhythm_settle();
                }
                return;
            }
            Some((0, d)) if self.focus == Focus::Sounds && !self.help.open => {   // SOUNDS: U / P the sound's pages, I / O the instruments
                if !repeat && !self.any_held() {
                    match d { Act::Left => self.snd_turn_page(-1), Act::Right => self.snd_turn_page(1),
                              Act::Down => self.snd_turn_inst(1), _ => self.snd_turn_inst(-1) }
                }
                return;
            }
            // the EWI's page, on the app's own sounds: between them and the settings under them, family to family
            Some((0, d)) if self.own_here() => {
                if !repeat && !self.any_held() { self.last_key_at = now; self.own_stick(d); self.rigs_follow(); }
                return;
            }
            Some((0, d)) => {                                     // U I O P: the song
                match d {
                    // I / O: the next / previous view (the views list on the left runs down)
                    Act::Down | Act::Up => if !repeat { self.tap(Act::Layout, Mods { shift: true, alt: d == Act::Up, ..m }, now) },
                    // U / P: the previous / next pattern (bars view: column)
                    _ => self.act_down(if d == Act::Left { Act::Up } else { Act::Down }, alt, repeat, now),
                }
                return;
            }
            Some((2, d)) => {                                     // N M , .: a step on the page map
                if !repeat {
                    self.act_down(Act::PageMap, Mods::default(), false, now);
                    self.tap(d, Mods::default(), now);
                    self.act_up(Act::PageMap);
                }
                return;
            }
            _ => {}
        }
        if k == Key::Slash { if !repeat { self.last_key_at = now; self.util_cycle(); } return; }   // help → files → setup
        let Some(k) = (match row { Some((_, d)) => Some(d), None => self.action_of(k) }) else { return };
        if !repeat { self.input.armed.edit_alone = k == Act::Edit && !self.any_held(); }
        let mut m = m;
        if self.phys_held(Key::S) || self.phys_held(Key::A) { m.shift = true; }            // S: select · A: the whole chord
        self.act_down(k, m, repeat, now);
    }

    /// A key let go on the keyboard: a modifier letter that was only tapped does its tap job.
    /// As `key_up`, with when (play mode's STOP counts from there).
    pub fn key_up_at(&mut self, k: Key, now: f64) { self.came_up(now); self.key_up(k); }
    /// Keys are coming up at `now` (before `pad_release_all`, `release_keys`).
    pub fn came_up(&mut self, now: f64) { self.up_at = now; }
    pub fn key_up(&mut self, k: Key) { self.side(|a| a.key_up_on(k)) }
    fn key_up_on(&mut self, k: Key) {
        // a key that went down while the help waited goes up as it is; any other (held before) by its job
        if self.input.raw_up(k) { return self.act_up(Act::of(k)); }
        let k = self.keys.logical(k);
        self.logical_up(k);
    }

    /// The keys while the sessions page is open: the rows of arrows, the hold letters, F+S; a step on the page map (and `/`)
    /// closes it and does its own job.
    fn sess_logical(&mut self, k: Key, repeat: bool, now: f64) {
        self.input.mods_used();
        match (k, Self::arrow_row(k)) {
            (Key::F, _) => { self.input.mod_down(k); self.input.mods_used(); }
            (Key::S, _) => if !repeat && self.phys_held(Key::F) { self.toggle_sessions(now) },
            (Key::V, _) => self.sess_key(Act::MoveCol, repeat, now),
            (_, Some((0, d @ (Act::Left | Act::Right)))) => if !repeat { self.last_key_at = now; self.sess_page(if d == Act::Left { -1 } else { 1 }) },
            (_, Some((2, _))) | (Key::Slash, _) => if !repeat { self.sess_close(); self.logical_down_inner(k, Mods::default(), false, now); },
            (_, Some((_, d))) => self.sess_key(d, repeat, now),
            _ => if let Some(a) = self.action_of(k) { self.sess_key(a, repeat, now) },
        }
    }

    /// A key let go, by its job.
    pub(crate) fn logical_up(&mut self, k: Key) {
        self.logical_up_inner(k);
        self.marks_map_settle();
    }
    fn logical_up_inner(&mut self, k: Key) {
        if self.sess.open && k == Key::V { let now = self.last_key_at; self.sess_key_up(Act::MoveCol, now); }   // (edit, velocity: `act_up_on`)
        if let Some(tapped) = self.input.mod_up(k) {
            // (a tap is a key of its own, and happens now: not when the key before it was pressed)
            if tapped { self.last_key_at = self.last_key_at.max(self.up_at); }
            let now = self.last_key_at;
            let scrolled = k == Key::F && self.perf_at.back.take().is_some_and(|b| b.1);
            match k {
                Key::F if scrolled => {}                         // (held, it went back already: no tap)
                Key::V => {
                    self.act_up(Act::MoveCol);
                    if tapped {
                        // the next layout: columns, the seam (half a bar + half the next), bars, overview
                        match (self.layout, self.seam) {
                            (Layout::Columns, false) if self.focus == Focus::Pattern => self.tap(Act::Seam, Mods::default(), now),
                            (Layout::Columns, true) if self.focus == Focus::Pattern => { self.seam = false; self.tap(Act::Layout, Mods::default(), now); }
                            _ => self.tap(Act::Layout, Mods::default(), now),
                        }
                    }
                }
                Key::A if tapped => self.tap(Act::Link, Mods::default(), now),     // A: link the chord (on the sequence: loop)
                Key::S if tapped => self.tap(Act::Scale, Mods::default(), now),    // S: sort (files page)
                // F (pad: Y) on SOUNDS over Pianoteq: the piano page; on it, F again goes back
                Key::F if tapped && self.perform_here() => self.perform_back(now),             // play mode: back up to the last A / B
                Key::F if tapped && self.pianoteq_here() => self.open_help(crate::app::PIANO_PAGE),
                Key::F if tapped && self.help.open && self.help.page == crate::app::PIANO_PAGE && self.help.mode == HelpMode::Browse => self.util_leave(),
                // F (pad: Y) on SOUNDS over a built-in sound: its articulations; on that page, F again goes back
                Key::F if tapped && self.sound_help_here().is_some() => { let s = self.sound_help_here().unwrap(); self.open_sound_help(s) }
                Key::F if tapped && self.help.open && self.help.page == crate::app::SOUND_PAGE => self.util_leave(),
                Key::F if tapped && self.focus == Focus::Sequence && self.seq_field.is_none() && !self.help.open => self.fold_section(now),   // F (pad: Y) on the sequence: fold
                Key::F if tapped && self.focus == Focus::Pattern && !self.help.open && self.cur_fx.is_some() && self.note_at().is_some() => self.open_fx_map(),   // F (pad: Y) on an fx slot: the kinds
                _ => {}
            }
            return;
        }
        let k = match Self::arrow_row(k) {
            Some((_, d)) => d,
            None => {
                // a note key's up: every job it may have gone down as (a degree or flat, or a count while divide was held)
                match k {
                    Key::Digit(d) => self.act_up(Act::Num(d)),
                    Key::Q => self.act_up(Act::Num(2)), Key::W => self.act_up(Act::Num(3)), Key::E => self.act_up(Act::Num(5)),
                    Key::R => self.act_up(Act::Num(6)), Key::T => self.act_up(Act::Num(7)),
                    _ => {}
                }
                match self.action_of(k) { Some(a) => a, None => return }
            }
        };
        let tapped = k == Act::Edit && std::mem::take(&mut self.input.armed.edit_alone);
        let do_it = tapped && self.focus == Focus::Files && self.files.rename.is_none();
        if tapped { let now = self.last_key_at; self.setting_tap(now); }
        if tapped && self.focus == Focus::Sounds { self.au_window_key(); }
        if tapped && self.focus == Focus::Capture { self.cap_tap(); }
        if tapped && self.rig_here().is_some() { self.rig_tap(); self.rigs_follow(); }
        if tapped && self.focus == Focus::Setup && self.setup.as_ref().and_then(|s| s.rows.get(self.setup_row)).is_some_and(|r| r.key == "cue") {
            let on = !self.player.cue.learning();            // D tapped on the cue: learn it by touch (again: never mind)
            self.player.cue.learn(on);
        }
        if k == Act::Edit && self.focus == Focus::Capture { self.cap.before = None; self.cap.moved = false; }
        self.act_up(k);
        if do_it { let now = self.last_key_at; self.tap(Act::Hear, Mods::default(), now); }   // D on the files page: do it (load, save, open)
    }

    /// An action's key released (the actions are what the keyboard layer, `key_up`, turns keys into).
    pub fn act_up(&mut self, k: impl Into<Act>) { let k = k.into(); self.side(|a| a.act_up_on(k)) }
    fn act_up_on(&mut self, k: Act) {
        if self.sess.open && matches!(k, Act::Edit | Act::Velocity | Act::MoveCol) { let now = self.last_key_at; self.sess_key_up(k, now); }
        if matches!(k, Act::Edit | Act::Velocity | Act::Length) && self.perform_up(k, self.up_at.max(self.last_key_at)) { return; }
        if k == Act::Velocity { self.marks_map_up(); }
        if k == Act::Edit && matches!(self.focus, Focus::Sounds | Focus::Rig(_)) { self.plug_picked(); }
        if k == Act::Edit { self.rig_page.from = None; }
        self.input.release(k);
        if k == Act::Edit && std::mem::take(&mut self.input.armed.fx_map) && self.focus == Focus::Pattern && self.fx_at().is_some() {
            self.fx_map = self.fx_at().and_then(|f| self.fx_map_pos(&f)).or(Some((0, 0)));   // edit tapped on an fx: the kinds
        }
        if k == Act::Nudge && std::mem::take(&mut self.input.armed.flat) && self.is_held(Act::Edit) {
            let now = self.last_key_at;
            self.act_down(Act::Accidental, Mods::default(), false, now);
            self.act_up(Act::Accidental);
        }
        if k == Act::Edit { self.files_rename_done(); self.trk.name = None; self.snd.before = None; }
        if self.edit_group == Some(k) { self.edit_group = None; }
        if k == Act::Hear && self.snd.note.take().is_some() { self.player.release_key(self.up_at.max(self.last_key_at)); }   // the SOUNDS page's test note
        if k == Act::Hear { self.rig_hear_off(); }
    }

    /// One job done (Shift: select / the whole chord, Alt: the F layer). A `Key` here is its letter before the layout (`Act::of`).
    /// Tests drive these directly; the keyboard goes through `key_down`.
    pub fn act_down(&mut self, k: impl Into<Act>, m: Mods, repeat: bool, now: f64) { let k = k.into(); self.side(|a| a.act_down_on(k, m, repeat, now)) }
    fn act_down_on(&mut self, k: Act, m: Mods, repeat: bool, now: f64) {
        if self.sess.open {
            if m.cmd {                                           // Cmd+S saves the song from here too
                if k.key() == Key::S && !repeat { self.last_key_at = now; self.file_save(false); self.sess.msg = self.files.msg.clone(); }
                return;
            }
            return self.sess_key(k, repeat, now);
        }
        // CUE, playing: G (ENTER, pad LT) is the cue, the loop's next bar now
        if k == Act::Hear && !m.cmd && self.player.playing && self.player.waits() && !self.help.open && self.fx_map.is_none() && self.marks_map.is_none()
            && matches!(self.focus, Focus::Pattern | Focus::Sequence) {
            if !repeat { self.last_key_at = now; self.ms_msg = None; self.player.cue.fire(); }
            return;
        }
        // play mode: edit and velocity play (held), the cursor goes on to the next note
        if matches!(k, Act::Edit | Act::Velocity) && !m.cmd && !m.alt && self.perform_here() {     // (S / A held too: it plays)
            if !repeat { self.perform_down(k, now); }
            return;
        }
        if k == Act::Length && !m.cmd && !m.alt && self.perform_here() {   // C: again
            if !repeat { self.perform_again(k, now); }
            return;
        }
        // the F layer's jobs as the old letters named them (Alt + S M 0 1…8)
        let k = if m.alt { match k { Act::Scale => Act::Solo, Act::MoveCol => Act::Mute, Act::Num(0) => Act::AllOn, Act::Num(d @ 1..=8) => Act::Page(d), k => k } } else { k };
        self.last_key_at = now;
        // N tapped while X is held: flat / natural (an arrow in between makes it the semitone hold instead)
        if !repeat { self.input.armed.flat = k == Act::Nudge && self.is_held(Act::Edit) && !m.cmd; }
        if !repeat && k != Act::Edit { self.input.armed.fx_map = false; }                // edit was not just tapped
        self.key_down_inner(k, m, repeat, now);
        self.update_dirty();
    }
    pub(super) fn key_down_inner(&mut self, k: Act, m: Mods, repeat: bool, now: f64) {
        // the help page waits for the new key of a remap: the key as it is on the keyboard
        if self.help.open && matches!(self.help.mode, HelpMode::Waiting(_)) && !m.cmd { if !repeat { self.help_new_key(k.key()); } return; }
        if m.cmd {
            // Cmd+key never acts as a hold key or types a note
            if self.help.open { return; }
            if k.key() == Key::Z && !repeat { if m.shift { self.redo() } else { self.undo() } return; }
        } else if !repeat { self.input.press(k); }
        // Every change to the song becomes one undo step; changes made while the same hold key
        // stays down (X+→→→, Z+↑↑) are merged into one.
        let before = self.snapshot();
        let (layout, seam, view) = (self.layout, self.seam, self.view);
        self.handle_key(k, m, repeat, now);
        // only plain ↑↓ carry the fx column on; any other key leaves it where the cursor is
        if !(matches!(k, Act::Up | Act::Down) && !m.shift && !m.alt && self.focus == Focus::Pattern) { self.fx_col = self.cur_fx; }
        // the view changed under the cursor: show where it is (any other key puts the halo out)
        if self.player.cue.learning() && self.focus != Focus::Setup { self.player.cue.learn(false); }   // left SETUP: no more waiting for a touch
        let moved_view = self.layout != layout || self.seam != seam || self.view != view || (self.focus == Focus::Pattern && before.focus != Focus::Pattern);
        self.halo_at = if moved_view && self.focus == Focus::Pattern { Some(now) } else { None };
        // chord groups can change the cursor's column's rows (L): keep the cursor on its time
        let t = self.voice(self.cur_v).rows.get(self.cur_s()).copied();
        self.settle(t);
        // a hold that goes on in another area or bar is another edit (one undo step each)
        let slot = |s: usize| s.min(self.song.seq.len() - 1);
        if self.focus != before.focus || slot(self.seq_cur) != slot(before.seq_cur) { self.edit_group = None; }
        if self.focus != Focus::Files && before.focus != Focus::Files {          // the files page makes no undo steps
            let hold = HOLD_KEYS.iter().copied().find(|h| *h != k && self.is_held(*h));
            self.commit(before, hold);
        }
    }

    pub(super) fn handle_key(&mut self, k: Act, m: Mods, repeat: bool, now: f64) {
        self.cap_settle();
        if k == Act::Help && !repeat && self.help.mode == HelpMode::Browse { self.help.open = !self.help.open; self.help.msg = None; return; }
        if self.help.open { return self.help_key(k, repeat, now); }
        if self.fx_map.is_some() && self.fx_map_key(k, repeat) { return; }
        if self.marks_map.is_some() && self.marks_map_key(k, repeat) { return; }
        if m.cmd {
            if k.key() == Key::S && !repeat { if !self.ask(Ask::Save) { self.file_save(false); } return; }   // Cmd+S saves from anywhere
            if self.focus == Focus::Pattern && !repeat {
                match k.key() { Key::C => self.copy_rows(), Key::V => self.paste_rows(), _ => {} }   // copy keeps the selection (as the pad's)
            }
            return;
        }
        if self.is_held(Act::PageMap) {                                     // J + arrows: the page map
            if let (Some((dx, dy)), false) = (dir(k), repeat) { self.jump(dx, dy); }
            return;
        }
        if self.focus != Focus::Pattern { self.pending_oct = None; }
        if self.global_key(k, m, repeat, now) { return; }
        if matches!(k, Act::Mute | Act::Solo | Act::MuteOthers | Act::AllOn) { return self.mute_solo_key(k, repeat, now); }
        match self.focus {
            Focus::Files => self.files_key(k, repeat, now),
            Focus::Tracks => self.trk_key(k, repeat),
            Focus::Sounds => self.snd_key(k, repeat, now),
            Focus::Mixer => self.mix_key(k, repeat, now),
            Focus::Setup => self.setup_key(k, repeat),
            Focus::Capture => self.cap_key(k, repeat, now),
            Focus::Rig(_) => self.rig_key(k, repeat, now),
            Focus::Rhythm => {}                                           // (the page's own app has the keys)
            Focus::Sequence | Focus::Pattern => {
                if let (Some((_, dy)), true) = (dir(k), m.alt && self.inner.is_none()) {
                    if dy != 0 && !self.any_held() {                       // Alt+↑/↓: previous / next pattern (ALT+C+↑↓ is length)
                        let (lo, hi) = self.slot_span();
                        let ns = (self.seq_cur.min(hi) as i32 + dy).clamp(lo as i32, hi as i32) as usize;
                        self.seq_cur = ns; self.last_slot = ns;
                        self.seq_anchor = None; self.pat_anchor = None; self.seq_field = None;
                        self.clamp_row();
                        return;
                    }
                }
                if self.focus == Focus::Sequence { self.seq_key(k, m, repeat) } else { self.pat_key(k, m, repeat, now) }
            }
        }
    }

    /// The keys that do the same on every page (play, follow, seam, paper, locks, what ENTER plays / does, layouts and
    /// views, Tab, the pages): true when `k` was one of them.
    pub(super) fn global_key(&mut self, k: Act, m: Mods, repeat: bool, now: f64) -> bool {
        let free = !repeat && !self.any_held();                         // pressed alone, not repeating
        let on_pattern = matches!(self.focus, Focus::Pattern | Focus::Sequence);
        // RHY: what isn't its own to do is the app's; layouts, locks, follow there's no such thing
        if self.inner.is_some() {
            match k {
                Act::Play => if !repeat { self.toggle_play(now) },
                Act::Paper if free => { self.ask(Ask::Paper); }
                Act::NextArea => { self.ask(Ask::NextArea(m.shift)); }
                Act::Page(d @ 1..=8) => { self.ask(Ask::Go(AREAS[d as usize - 1])); }
                Act::Follow | Act::Seam | Act::Paper | Act::LockStart | Act::LockEnd | Act::Layout | Act::Solo | Act::Mute | Act::MuteOthers | Act::AllOn | Act::Scale => {}
                _ => return false,
            }
            return true;
        }
        match k {
            Act::Play => if !repeat { self.toggle_play(now) },
            Act::Follow if !repeat => self.follow = !self.follow,
            Act::Seam if free => self.seam = !self.seam,
            Act::Paper if free => self.paper = !self.paper,
            Act::LockStart | Act::LockEnd if free && on_pattern => self.toggle_lock(k == Act::LockStart),
            Act::Listen if free => self.listen = Audition::ALL[(Audition::ALL.iter().position(|a| *a == self.listen).unwrap_or(0) + 1) % Audition::ALL.len()],
            Act::Advance if free => self.advance = Advance::ALL[(Advance::ALL.iter().position(|a| *a == self.advance).unwrap_or(0) + 1) % Advance::ALL.len()],
            Act::Layout if free && m.shift && on_pattern => {             // Shift+V: the next view
                if self.focus == Focus::Sequence { self.go_to(Area::Pattern); }
                self.cycle_view(m.alt);
            }
            Act::Layout if free && self.focus == Focus::Pattern => self.next_layout(),   // V: the next layout
            Act::NextArea => self.next_area(m.shift),                      // Tab / Shift+Tab
            Act::Page(d @ 1..=8) => self.go_to(AREAS[d as usize - 1]),     // F+1…8
            _ => return false,
        }
        true
    }

    /// The next / previous area (Sounds and Mixer only with the engine, Setup only in the app).
    pub(super) fn next_area(&mut self, back: bool) {
        let areas: Vec<Area> = AREAS.iter().copied().filter(|a| self.has_area(*a)).collect();
        let i = areas.iter().position(|a| *a == self.area()).unwrap_or(0);
        self.go_to(areas[(i + if back { areas.len() - 1 } else { 1 }) % areas.len()]);
    }

    /// I / O: the start / end lock here (the pattern cursor's time in the cursor's slot), or off if set; a lock set
    /// plays by the locks, both gone go back to bar start.
    pub(super) fn toggle_lock(&mut self, start: bool) {
        let here = Some((self.view_slot(), self.row_time()));
        let l = if start { &mut self.player.lock_start } else { &mut self.player.lock_end };
        *l = if l.is_some() { None } else { here };
        if self.player.lock_start.is_some() || self.player.lock_end.is_some() { self.play_mode = PlayMode::Locks; }
        else if self.play_mode == PlayMode::Locks { self.play_mode = PlayMode::BarStart; }
    }

    /// V: the next layout (the drum grid only on drum views).
    pub(super) fn next_layout(&mut self) {
        let i = Layout::ALL.iter().position(|l| *l == self.layout).unwrap_or(0);
        self.layout = Layout::ALL[(i + 1) % Layout::ALL.len()];
        if self.layout == Layout::Drums && self.drum_lanes().is_empty() { self.layout = Layout::Columns; }
        self.pat_anchor = None; self.cur_fx = None;
        if self.layout == Layout::Overview { self.onto_note_voice(); }
    }

    /// Mute / solo / mute others / all on, by page: MIXER and SOUNDS the channel, the tracks page its row, the pattern
    /// the column or selection; nothing on files and setup.
    pub(super) fn mute_solo_key(&mut self, k: Act, repeat: bool, now: f64) {
        if repeat { return; }
        let solo = k == Act::Solo;
        match (self.focus, k) {
            (Focus::Files | Focus::Setup | Focus::Capture | Focus::Rhythm, _) => {}
            (Focus::Mixer, Act::Mute | Act::Solo) => {
                let (ch, _, _) = self.mix_current();
                self.strip_toggle(ch, solo);
            }
            (Focus::Rig(k), Act::Mute) => self.rigs[k as usize].flip("mute"),
            (Focus::Rig(_), _) => {}
            (Focus::Sounds, Act::Mute | Act::Solo) => {
                let list = crate::sound::instruments(&self.song);
                let (ch, _) = list[self.snd.inst.min(list.len() - 1)];
                if ch != crate::model::MASTER_CH {
                    crate::sound::toggle_ch(&mut self.song, ch, solo);
                    let on = if solo { crate::sound::ch_soloed(&self.song, ch) } else { crate::sound::ch_muted(&self.song, ch) };
                    self.ms_msg = Some((now, format!("channel {} {}", ch + 1, match (solo, on) { (true, true) => "soloed", (true, false) => "solo off", (false, true) => "muted", _ => "unmuted" })));
                }
            }
            (Focus::Tracks, Act::Mute | Act::Solo) => {
                if let Some(t) = self.song.tracks.get_mut(self.trk.cur) { if solo { t.solo = !t.solo } else { t.mute = !t.mute } }
            }
            (_, Act::Mute) => self.mute_key(now),                     // F+M: mute the column / selection
            (_, Act::Solo) => self.solo_cycle(now),                   // F+N: column → view → off
            (_, Act::MuteOthers) => self.mute_others(now),            // F+.: the other views off / on
            _ => for t in &mut self.song.tracks { t.mute = false; t.solo = false; },   // F+,: unmute and unsolo all
        }
    }
}
