use super::*;

impl App {
    /// The layout map's cells that can be shown now (the drum grid only on drum views).
    pub fn layout_cells(&self) -> Vec<(Layout, bool, i32, i32)> {
        let drums = !self.drum_lanes().is_empty();
        Self::LAYOUT_MAP.iter().copied().filter(|c| c.0 != Layout::Drums || drums).collect()
    }

    /// The layout map's cell the screen is in: (layout, seam).
    pub fn layout_here(&self) -> (Layout, bool) { (self.layout, self.seam && self.layout == Layout::Columns) }

    /// One step on the layout map (`LAYOUT_MAP`).
    pub fn layout_move(&mut self, dx: i32, dy: i32, now: f64) {
        if self.focus != Focus::Pattern || self.inner.is_some() { return; }
        let here = self.layout_here();
        let cells = self.layout_cells();
        let Some(&(_, _, x, y)) = cells.iter().find(|c| (c.0, c.1) == here) else { return };
        let xy: Vec<(i32, i32)> = cells.iter().map(|c| (c.2, c.3)).collect();
        let Some(i) = map_step(&xy, (x, y), (dx, dy)) else { return };
        let (layout, seam, _, _) = cells[i];
        self.layout = layout; self.seam = seam;
        self.pat_anchor = None; self.cur_fx = None;
        if layout == Layout::Overview { self.onto_note_voice(); }
        self.halo_at = Some(now);
    }

    /// The page map (M8 style): the pages used all the time on a little 2D map, drawn at the foot of the left strip;
    /// N M , . (or J + arrows) step to the page beside the one you are on. Each page's place, (x, y):
    ///
    /// ```text
    ///   EWI    SAMPLE  SL88
    ///          SOUNDS
    ///   SEQ    PAT     TRACKS
    ///   RHYTHM PLAY    MIXER
    /// ```
    ///
    /// The rarely used ones, HELP FILE SET, are a little map of their own (`util_cycle`).
    ///
    /// A step carries what the cursor is on (`map_enter`): the pattern's column ↑ its instrument (a drum note: that
    /// drum's setting; a CC column: the setting it drives), → its row on the tracks page ↓ its mixer strip, and back.
    /// Up or down goes to the page nearest above / below, the same from a page whichever way you came.
    pub const MAP: [(Area, i32, i32); 10] = [
        (Area::Capture, 1, -1),
        (Area::Sounds, 1, 0),
        (Area::Sequence, 0, 1), (Area::Pattern, 1, 1), (Area::Tracks, 2, 1),
        (Area::Rhythm, 0, 2), (Area::Play, 1, 2), (Area::Mixer, 2, 2),
        (Area::Rig(0), 0, -1), (Area::Rig(1), 2, -1),          // (last: a step between two as near goes to the others)
    ];

    /// `/`: the rarely used pages, HELP → FILE → SET → back. From any other page it opens help and remembers the page,
    /// which the / after SET (or ESC, or a page-map step: `util_leave`) goes back to.
    pub fn util_cycle(&mut self) {
        if self.ask(Ask::Util) { return; }
        self.fx_map = None;
        if self.help.open {
            self.help.open = false; self.help.msg = None; self.help.mode = HelpMode::Browse;
            self.go_to(Area::Files);
            return;
        }
        match self.focus {
            Focus::Files if self.setup.is_some() => self.go_to(Area::Setup),
            Focus::Files | Focus::Setup => self.util_leave(),
            _ => { self.util_back = Some(self.area()); self.help.open = true; self.help.msg = None; self.help.page = 0; }
        }
    }
    /// The help on page `page`, from any page (files and setup too: leaving it goes back where `/` started).
    pub fn open_help(&mut self, page: usize) {
        if self.ask(Ask::Help(page)) { return; }
        self.fx_map = None;
        self.util_back = Some(self.area());                    // leaving it comes back here
        self.help.open = true; self.help.msg = None; self.help.mode = HelpMode::Browse;
        self.help.page = page.min(HELP_PAGES.len() - 1);
    }
    /// Which of HELP FILE SET is open, if one is.
    pub fn util_here(&self) -> Option<usize> {
        if self.help.open { Some(0) } else { match self.focus { Focus::Files => Some(1), Focus::Setup => Some(2), _ => None } }
    }
    /// Out of help / files / setup: back to the page `/` was pressed on (else the pattern).
    pub fn util_leave(&mut self) {
        if self.help.open { self.help.open = false; self.help.msg = None; self.help.mode = HelpMode::Browse; }
        let back = self.util_back.take();
        let to = back.unwrap_or(if matches!(self.focus, Focus::Files | Focus::Setup) { Area::Pattern } else { self.area() });
        if to != self.area() || matches!(self.focus, Focus::Files | Focus::Setup) { self.go_to(to); }
    }
    /// Whether this build has that page.
    // an EWI / SL88 page only once one was plugged in or set up (2026-12-17): a newcomer's page map stays small
    pub fn has_area(&self, a: Area) -> bool {
        match a { Area::Sounds | Area::Mixer => self.shell.sound_on, Area::Setup => self.setup.is_some(), Area::Capture => self.shell.capture.is_some(), Area::Rig(k) => self.shell.rigs.get(k as usize).is_some_and(|r| r.wanted.load(std::sync::atomic::Ordering::Relaxed) || self.rigs[k as usize].own.on || !self.rigs[k as usize].chain.is_empty()), Area::Rhythm => self.rhythm.is_some(), _ => true }
    }
    /// The map's pages this build has, with their places.
    pub fn map_cells(&self) -> Vec<(Area, i32, i32)> { Self::MAP.iter().copied().filter(|c| self.has_area(c.0)).collect() }

    /// One step on the page map (see `MAP`).
    pub fn map_move(&mut self, dx: i32, dy: i32) {
        if self.util_here().is_some() { return self.util_leave(); }   // out of help / files / setup: back where you were
        let cells = self.map_cells();
        let here = self.area();
        let Some(&(_, x, y)) = cells.iter().find(|c| c.0 == here) else { return };
        let xy: Vec<(i32, i32)> = cells.iter().map(|c| (c.1, c.2)).collect();
        // always the same step from a page, wherever you came from (SND ↓ is PAT, even after TRK ↑)
        let Some(to) = map_step(&xy, (x, y), (dx, dy)).map(|i| cells[i].0) else { return };
        self.map_enter(here, to);
    }

    /// The SOUNDS cursor onto instrument `k`, on its setting `param` (None: its name in the list, or the effect of it the cursor was
    /// left on). Off whatever effect, TEST line or flow block it was on: they would take the setting's place.
    fn snd_land(&mut self, k: usize, param: Option<usize>) {
        if k != self.snd.inst || param.is_some() { self.snd.plug = None; self.snd.fx_list = false; }
        if param.is_some() { self.snd.flow = None; self.snd.test_at = None; }
        (self.snd.inst, self.snd.param, self.snd.via) = (k, param, None);
    }
    /// Go from page `from` to `to`, taking along what the cursor is on (see `MAP`).
    pub(super) fn map_enter(&mut self, from: Area, to: Area) {
        let notes_field = if self.shell.sound_on { TrkField::Sound } else { TrkField::Ch };
        let field_of = |t: &Track| if t.points() { TrkField::Cc } else { notes_field };
        match (from, to) {
            (Area::Pattern, Area::Tracks) => {
                let i = self.cur_v;
                self.go_to(Area::Tracks); self.trk.cur = i;
                if let Some(t) = self.song.tracks.get(i) { self.trk.field = field_of(t); }
            }
            (Area::Tracks, Area::Pattern) => {
                let i = self.trk.cur.min(self.song.tracks.len() - 1);
                let keep = i == self.cur_v;
                self.go_to(Area::Pattern);
                if !keep { self.cur_v = i; self.cur_fx = None; self.clamp_row(); }
            }
            (Area::Tracks, Area::Sounds) => {
                let Some(t) = self.song.tracks.get(self.trk.cur.min(self.song.tracks.len() - 1)).cloned() else { return };
                let target = self.cc_target(self.trk.cur);
                self.go_to(Area::Sounds);
                if let Some((sound, p)) = target {
                    // a CC column: the setting it drives
                    if let Some(k) = self.inst_of(t.ch) { let at = self.params_of(t.ch, sound).iter().position(|q| q.key == p.key); self.snd_land(k, at); }
                } else if let Some(k) = self.inst_of(t.ch).filter(|_| !t.points()) {
                    // its instrument; a drum note under the pattern cursor: that drum's setting
                    let ps = self.params_of(t.ch, crate::sound::instruments(&self.song)[k].1);
                    let on = if self.trk.cur == self.cur_v {
                        self.note_at().filter(|n| !n.is_blank()).and_then(|n| crate::sound::param_for_note(ps, n.midi + t.root))
                    } else { None };
                    self.snd_land(k, on);
                }
            }
            (Area::Sounds, Area::Tracks) => {
                // back to the column that belongs with the setting (the CC column driving it, a note playing that drum)
                let (ch, _, ps) = self.snd_current();
                let p = self.snd.param.and_then(|i| ps.get(i).copied());
                self.back_from_setting(ch, p, ps);
                let i = self.cur_v;
                self.go_to(Area::Tracks); self.trk.cur = i;
                if let Some(t) = self.song.tracks.get(i) { self.trk.field = field_of(t); }
            }
            (Area::Sounds, Area::Capture) => {
                let ch = crate::sound::instruments(&self.song).get(self.snd.inst).map(|x| x.0);
                self.go_to(Area::Capture);
                if let Some(i) = ch.and_then(|c| self.cap_list().iter().position(|x| x.0 == c)) { self.cap.inst = i; }
            }
            (Area::Capture, Area::Sounds) => {
                let ch = self.cap_cur();
                self.go_to(Area::Sounds);
                if let Some(k) = ch.and_then(|c| self.inst_of(c)) { self.snd_land(k, None); }
            }
            (Area::Sounds, Area::Mixer) => { let k = self.strip_of(self.snd_current().0); self.go_to(Area::Mixer); if let Some(k) = k { self.mix.inst = k; } }
            // up from the pattern: the cursor column's instrument (as through its tracks row); down: back to the column
            (Area::Pattern, Area::Sounds) => { self.trk.cur = self.cur_v; self.map_enter(Area::Tracks, Area::Sounds); }
            (Area::Sounds, Area::Pattern) => {
                let (ch, _, ps) = self.snd_current();
                let p = self.snd.param.and_then(|i| ps.get(i).copied());
                self.back_from_setting(ch, p, ps);
                self.go_to(Area::Pattern);
            }
            // down from a track's row: its channel's mixer strip; up: the first row on that channel
            (Area::Tracks, Area::Mixer) => {
                let ch = self.song.tracks.get(self.trk.cur.min(self.song.tracks.len() - 1)).map(|t| t.ch);
                self.go_to(Area::Mixer);
                if let Some(k) = ch.and_then(|c| self.strip_of(c)) { self.mix.inst = k; }
            }
            (Area::Mixer, Area::Tracks) => {
                let ch = self.mix_list().get(self.mix_at()).map(|i| i.0);
                let row = ch.and_then(|c| self.song.tracks.iter().position(|t| t.ch == c && !t.points()));
                self.go_to(Area::Tracks);
                if let Some(i) = row { self.trk.cur = i; if let Some(t) = self.song.tracks.get(i) { self.trk.field = field_of(t); } }
            }
            (Area::Mixer, Area::Sounds) => {
                let ch = self.mix_current().0;
                self.go_to(Area::Sounds);
                if let Some(k) = crate::sound::instruments(&self.song).iter().position(|(c, _)| *c == ch) { self.snd_land(k, None); }
            }
            // round from a rig's page: its strip
            (Area::Rig(k), Area::Mixer) => { self.go_to(Area::Mixer); if let Some(k) = self.strip_of(crate::rig::rig_ch(k as usize)) { self.mix.inst = k; } }
            _ => self.go_to(to),
        }
    }

    /// J + arrows: a step on the page map (`map_move`).
    pub fn jump(&mut self, dx: i32, dy: i32) { if !self.ask(Ask::Step(dx, dy)) { self.map_move(dx, dy); } }
    /// The CC column (track index) that drives setting `key` of the sound on channel `ch`, if any.
    pub fn cc_driving(&self, ch: u8, key: &str) -> Option<(usize, u8)> {
        (0..self.song.tracks.len()).find_map(|i| {
            let t = &self.song.tracks[i];
            (t.ch == ch).then(|| self.cc_target(i)).flatten().filter(|(_, p)| p.key == key).map(|_| (i, t.cc().unwrap_or(0)))
        })
    }

    /// From a setting of the SOUNDS page back into the pattern: the CC column driving it, else (a drum)
    /// a note playing that drum in the bar, else the instrument's first column.
    pub(super) fn back_from_setting(&mut self, ch: u8, p: Option<crate::sound::SoundParam>, params: &'static [crate::sound::SoundParam]) {
        self.go_to(Area::Pattern);
        if ch == crate::model::MASTER_CH { return; }
        let Some(p) = p else { return self.col_on(ch) };
        if let Some((i, _)) = self.cc_driving(ch, p.key) { self.cur_v = i; self.cur_fx = None; self.clamp_row(); return; }
        if crate::sound::by_note(params) && p.note > 0 {
            let pat = self.song.seq[self.view_slot()];
            for vi in 0..self.song.tracks.len() {
                let t = &self.song.tracks[vi];
                if t.ch != ch || t.points() { continue; }
                let v = &self.song.patterns[pat][vi];
                let hit = v.rows.iter().position(|rt| v.notes.get(&key(*rt)).is_some_and(|n| !n.is_blank()
                    && crate::sound::param_for_note(params, n.midi + t.root).is_some_and(|j| params[j].note == p.note)));
                if let Some(r) = hit { self.cur_v = vi; self.set_row(r); self.cur_fx = None; return; }
            }
        }
        self.col_on(ch);
    }
}
