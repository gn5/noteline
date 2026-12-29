use super::*;

/// A session to write (`App::session`): the cursor, the view and the history's ids, and the song.
#[derive(Clone, Debug, PartialEq)]
pub struct Session { head: String, song: Song, rhythm: Option<RhythmSave> }

impl Session {
    /// As `session_text` reads it back (`App::restore_session`).
    pub fn text(&self) -> String { format!("{}{}song\n{}", self.head, self.rhythm.as_ref().map_or(String::new(), |r| r.lines()), self.song.to_text()) }
}

/// An undo / redo step to write (`App::history_step`), quick to take; `text` makes what `restore_session` reads.
pub struct HistoryStep(pub(super) Snapshot);
impl HistoryStep { pub fn text(&self) -> String { self.0.to_text() } }

impl App {

    // ----- session (autosave) -----
    /// Everything needed to come back exactly here: the song, its file, whether it had unsaved changes,
    /// the cursor, the area, the view and PLAY settings (`session().text()`).
    pub fn session_text(&self) -> String { self.session().text() }
    /// The session as it is now, quick to take (the song shares its patterns): the standalone app takes one after
    /// every key and turns it into text on its writer thread, not while it holds the app.
    pub fn session(&self) -> Session {
        let area = AREAS.iter().position(|a| *a == self.area()).unwrap_or(0);
        let mode = PlayMode::SAVED.iter().position(|m| *m == self.play_mode).unwrap_or(0);
        let mut s = String::from("tracker-session 1\n");
        if let Some(f) = &self.files.file { s += &format!("file {}\n", f.display()); }
        s += &format!("dir {}\n", self.files.dir.display());
        s += &format!("dirty {}\n", self.files.dirty as u8);
        s += &format!("cursor {} {} {} {} {} {}\n", self.cur_v, self.cur_s(), self.view_slot(), self.view, area, self.trk.cur);
        s += &format!("view {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {} {}\n", self.seam as u8, self.follow as u8, mode, self.pre_beats,
                      if self.files.sort == Sort::Name { 1 } else { 0 }, self.paper as u8,
                      Layout::ALL.iter().position(|l| *l == self.layout).unwrap_or(0),
                      Advance::ALL.iter().position(|a| *a == self.advance).unwrap_or(0),
                      Audition::ALL.iter().position(|a| *a == self.listen).unwrap_or(0), self.live_pad().step_on as u8, self.live_pad().step(), self.tick_exact as u8, self.perform as u8, self.names as u8, self.score as u8, self.score_written as u8, self.player.hold as u8, self.player.cue.on() as u8, self.ring, self.signs as u8, self.minimal as u8);
        let lk = |l: Option<(usize, Tk)>| l.map_or("- -".to_string(), |(s, t)| format!("{s} {}", time_of(t)));
        s += &format!("locks {} {}\n", lk(self.player.lock_start), lk(self.player.lock_end));
        // the SOUNDS page's test notes: channel, pitch (- auto), velocity
        if !self.snd.test.is_empty() {
            s += "test";
            for (ch, (n, v)) in &self.snd.test { s += &format!(" {ch} {} {v}", n.map_or("-".to_string(), |n| n.to_string())); }
            s += "\n";
        }
        if self.snd.from_pattern { s += "testfrom pattern\n"; }
        // the SAMPLE page: settings off their defaults, the channels picked
        let set: String = crate::capture::SETTINGS.iter().zip(&self.cap.vals).filter(|(p, v)| (**v - p.default).abs() > 1e-6).map(|(p, v)| format!(" {} {v}", p.key)).collect();
        if !set.is_empty() { s += &format!("capture{set}\n"); }
        if !self.cap.on.is_empty() { s += &format!("capturech{}\n", self.cap.on.iter().map(|c| format!(" {c}")).collect::<String>()); }
        let ids = |v: &[Step]| v.iter().map(|s| format!(" {}", s.id())).collect::<String>();
        s += &format!("undo{}\nredo{}\nnext {}\n", ids(&self.undo), ids(&self.redo), self.next_id.get());
        Session { head: s, song: self.song.clone(), rhythm: self.rhythm_save() }
    }

    /// The song and the place in it, as a session keeps them (`sessions`; `restore_session` reads it back): not what belongs to
    /// the app whichever session it is in (the undo steps, the files page's folder, the SAMPLE page, the RHY page's bars).
    pub(super) fn place_text(&self) -> String {
        let s = self.session();
        let mut head = String::new();
        for l in s.head.lines() {
            let k = l.split(' ').next().unwrap_or("");
            if matches!(k, "file" | "dir" | "undo" | "redo" | "next" | "capture" | "capturech") { continue; }
            // left from the files page or SETUP: it comes back on the page before those
            if let ("cursor", Focus::Files | Focus::Setup) = (k, self.focus) {
                let back = self.util_back.unwrap_or(Area::Pattern);
                let mut w: Vec<String> = l.split(' ').map(String::from).collect();
                w[5] = AREAS.iter().position(|a| *a == back).unwrap_or(0).to_string();
                head += &w.join(" ");
            } else { head += l; }
            head.push('\n');
        }
        if let Some(r) = &s.rhythm { head += &r.place(); }
        format!("{head}song\n{}", s.song.to_text())
    }

    /// Come back to a `session_text`. False (nothing changed) if it can't be read.
    /// `step(id)` gives the text of an undo / redo step (the autosave keeps each in its own file).
    pub fn restore_session(&mut self, text: &str, now: f64, step: &dyn Fn(u64) -> Option<String>) -> bool {
        self.restore_with(text, now, &|i| step(i).and_then(|t| Snapshot::from_text(i, &t)).map(|s| Step::Here(Box::new(s))))
    }
    /// The same, each step read only once undo or redo comes to it: `there(id)` says which are kept, `read` gives one's text.
    pub fn restore_session_later(&mut self, text: &str, now: f64, there: &dyn Fn(u64) -> bool, read: ReadStep) -> bool {
        let ok = self.restore_with(text, now, &|i| there(i).then_some(Step::Kept(i)));
        if ok { self.kept = Some(read); }
        ok
    }
    fn restore_with(&mut self, text: &str, now: f64, step: &dyn Fn(u64) -> Option<Step>) -> bool {
        let Some((head, song)) = text.split_once("\nsong\n") else { return false };
        let mut lines = head.lines();
        if lines.next() != Some("tracker-session 1") { return false; }
        let Some(song) = Song::from_text(song) else { return false };
        let old = crate::model::old_text(text);
        let (mut file, mut dir, mut dirty, mut cursor, mut view) = (None, None, false, vec![], vec![]);
        let (mut undo, mut redo, mut next) = (vec![], vec![], 1u64);
        let mut locks = (None, None);
        let mut test = std::collections::BTreeMap::new();
        let mut from_pattern = false;
        let mut cap_vals = crate::capture::defaults();
        let mut cap_on = std::collections::BTreeSet::new();
        let ids = |v: &str| v.split_whitespace().filter_map(|x| x.parse::<u64>().ok()).collect::<Vec<_>>();
        for l in lines {
            let (k, v) = l.split_once(' ').unwrap_or((l, ""));
            let nums = || v.split_whitespace().filter_map(|x| x.parse::<usize>().ok()).collect::<Vec<_>>();
            match k {
                "file" => file = Some(PathBuf::from(v)),
                "dir" => dir = Some(PathBuf::from(v)),
                "dirty" => dirty = v == "1",
                "cursor" => cursor = nums(),
                "view" => view = nums(),
                "locks" => {
                    let w: Vec<&str> = v.split_whitespace().collect();
                    let lk = |i: usize| -> Option<(usize, Tk)> { Some((w.get(i)?.parse().ok()?, crate::model::text_tk(w.get(i + 1)?, old).filter(|t| (0..key(28.0)).contains(t))?)) };
                    locks = (lk(0), lk(2));
                }
                "test" => for t in v.split_whitespace().collect::<Vec<_>>().chunks(3) {
                    if let [ch, n, vel] = t {
                        if let (Ok(ch @ 0..16), Ok(vel)) = (ch.parse::<u8>(), vel.parse::<u8>()) {
                            test.insert(ch, (n.parse::<u8>().ok().filter(|n| *n < 128), vel.clamp(1, 127)));
                        }
                    }
                },
                "testfrom" => from_pattern = v.trim() == "pattern",
                "capture" => for kv in v.split_whitespace().collect::<Vec<_>>().chunks(2) {
                    if let [k, x] = kv { if let (Some(i), Ok(x)) = (crate::capture::SETTINGS.iter().position(|p| p.key == *k), x.parse::<f32>()) {
                        let p = &crate::capture::SETTINGS[i];
                        cap_vals[i] = x.clamp(p.min, p.max);
                    } }
                },
                "capturech" => cap_on = v.split_whitespace().filter_map(|x| x.parse::<u8>().ok()).filter(|c| *c < 16).collect(),
                "undo" => undo = ids(v),
                "redo" => redo = ids(v),
                "next" => next = v.trim().parse().unwrap_or(1),
                _ => {}
            }
        }
        self.load_song(song, now);
        self.rhythm_restore(head, now);
        let len = self.song.seq.len();
        let ok = |l: &(usize, Tk)| l.0 < len && l.1 < self.song.slot_end(l.0);
        (self.player.lock_start, self.player.lock_end) = (locks.0.filter(ok), locks.1.filter(ok));
        self.snd.test = test;
        self.snd.from_pattern = from_pattern;
        self.cap.vals = cap_vals;
        self.cap.on = cap_on;
        // what "unsaved changes" compares with: the file as it is on disk (or, never saved, this song)
        let on_disk = file.as_ref().and_then(|f| std::fs::read_to_string(f).ok());
        let lost = file.is_some() && on_disk.is_none();   // its file is gone: the song lives only here now
        self.files.file = file.filter(|_| on_disk.is_some());
        self.files.saved = match on_disk { Some(t) => Song::from_text(&t), None if dirty || lost => None, None => Some(self.song.clone()) };
        self.files.dirty = self.differs_from_saved();
        if let Some(d) = dir.filter(|d| d.starts_with(&self.files.root) && d.is_dir()) { self.files.dir = d; }
        if let Some(l) = view.get(6) { self.layout = Layout::ALL[(*l).min(3)]; }     // (first: where the cursor may be depends on it)
        if let [v, s, slot, first, area, trk] = cursor[..] {
            self.cur_v = v.min(self.song.tracks.len() - 1);
            self.seq_cur = slot.min(self.song.seq.len() - 1); self.last_slot = self.seq_cur;
            self.set_row(s);
            self.clamp_row();
            self.view = first;
            self.go_to(AREAS[area.min(AREAS.len() - 1)]);
            self.trk.cur = trk.min(self.song.tracks.len());
            self.scroll_cols();
        }
        // undo / redo: the steps next to now, as far back as they are all there
        let load = |ids: &[u64]| -> Vec<Step> {
            let mut out: Vec<Step> = ids.iter().rev().map_while(|i| step(*i)).collect();
            out.reverse();
            out
        };
        self.undo = load(&undo); self.redo = load(&redo);
        let top = undo.iter().chain(&redo).max().map_or(0, |m| m + 1);
        self.next_id.set(next.max(top));
        if let [seam, follow, mode, pre, sort, ..] = view[..] {
            self.paper = view.get(5) == Some(&1);
            self.layout = Layout::ALL[view.get(6).copied().unwrap_or(0).min(3)];
            self.advance = Advance::ALL[view.get(7).copied().unwrap_or(0).min(2)];
            self.listen = Audition::ALL[view.get(8).copied().unwrap_or(0).min(2)];
            let pad = self.live_pad_mut();                       // (the cursor may be on RHY by now: its app has the pad)
            pad.step_on = view.get(9) == Some(&1);
            pad.step = view.get(10).map_or(1, |n| (*n as u8).clamp(1, crate::pad::STEP_MAX));
            self.tick_exact = view.get(11) == Some(&1);
            self.perform = view.get(12) == Some(&1);
            self.names = view.get(13) == Some(&1);
            self.score = view.get(14) == Some(&1);
            self.score_written = view.get(15) == Some(&1);
            self.player.hold = view.get(16) == Some(&1);
            self.player.cue.set_on(view.get(17) == Some(&1));
            self.ring = view.get(18).copied().filter(|r| *r < RING.len()).unwrap_or(0);
            // (kept by a build that hadn't them: as they are)
            if let Some(v) = view.get(19) { self.signs = *v == 1; }
            if let Some(v) = view.get(20) { self.minimal = *v == 1; }
            self.seam = seam == 1; self.follow = follow == 1;
            self.play_mode = PlayMode::SAVED[mode.min(PlayMode::SAVED.len() - 1)];
            self.locks_settled();                                // "locks" with its locks gone: bar start
            self.pre_beats = (pre as u32).min(16);
            self.files.sort = if sort == 1 { Sort::Name } else { Sort::Recent };
            if self.focus == Focus::Files { self.files.refresh(); }
        }
        true
    }
}
