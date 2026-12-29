use super::*;
use crate::sessions::{self, Book, Held, PER_PAGE, SLOTS};

/// The part of the sessions page the cursor is in: the eight pages, the page's eight sessions, the session's songs.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SessCol { Pages, #[default] Slots, Songs }

/// The sessions page (2026-12-16; pad L3, F+S): a panel over whatever page is up. It has every key while it is open.
#[derive(Clone, Debug, Default)]
pub struct SessPage {
    pub open: bool,
    /// the list as it was read last (on opening, and at each change)
    pub book: Book,
    /// the session under the cursor (of all pages), the part the cursor is in, the song in it (its length: the "+")
    pub slot: usize,
    pub col: SessCol,
    pub song: usize,
    pub msg: String,
    /// what edit / delete said it would do if pressed again
    pub confirm: Option<SessConfirm>,
    /// a name being edited (edit held + arrows): its letters, the one under the cursor
    pub rename: Option<(Vec<char>, usize)>,
    /// the keys it holds: edit (used: an arrow came), velocity (the same), move
    edit: Option<bool>,
    vel: Option<bool>,
    mv: bool,
    seen: sessions::Seen,
}

/// What became of the open song's place: kept, the song in no session, the list unreadable, not written.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kept { Yes, Nowhere, Unread, Failed }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SessConfirm { Enter(u64), Empty(usize), /// the open song out of its session, into this one
    Move(usize) }

impl SessPage {
    pub fn page(&self) -> usize { self.slot / PER_PAGE }
}

impl App {
    /// The open song's file as the sessions name it: from the library's folder.
    fn sess_path(&self) -> Option<PathBuf> { self.files.file.as_ref().map(|f| self.sess_rel(f)) }
    fn sess_rel(&self, f: &Path) -> PathBuf { f.strip_prefix(&self.files.root).unwrap_or(f).to_path_buf() }
    /// The session (and the song's id) the open song is in, by the list read last.
    pub fn sess_here(&self) -> Option<(usize, u64)> {
        let (i, k) = self.sess.book.find(&self.sess_path()?)?;
        Some((i, self.sess.book.slots[i].songs[k].id))
    }
    /// Read the list again. False (with a message): it is there but can't be read, so nothing may be written over it.
    fn sess_load(&mut self) -> bool {
        match Book::load(&self.files.root) {
            Ok(b) => { self.sess.book = b; true }
            Err(e) => { self.sess.msg = format!("can't read the sessions: {e}"); false }
        }
    }
    fn sess_save(&mut self) -> bool {
        match self.sess.book.save(&self.files.root) {
            Ok(()) => true,
            Err(e) => { self.sess.msg = format!("can't save the sessions: {e}"); false }
        }
    }

    /// The open song's place in its session brought up to now: the song with its unsaved changes, the cursor, the page, the PLAY
    /// settings. Whenever the song is about to be left (another session, a file loaded, quitting). False: it is in none,
    /// or it couldn't be written.
    pub fn sessions_keep(&mut self) -> bool { self.sess_keep(false) == Kept::Yes }
    /// `as_saved`: with the song as its file has it, not with its changes.
    fn sess_keep(&mut self, as_saved: bool) -> Kept {
        self.update_dirty();                                     // (a plugin's window closed since the last key changed the song)
        if !self.sess_load() { return Kept::Unread; }
        let Some((i, k)) = self.sess_path().and_then(|p| self.sess.book.find(&p)) else { return Kept::Nowhere };
        let (root, mut text) = (self.files.root.clone(), self.place_text());
        let saved = self.files.saved.as_ref().filter(|_| as_saved);
        if let (Some(s), Some((head, _))) = (saved, text.split_once("\nsong\n")) { text = format!("{head}\nsong\n{}", s.to_text()); }
        let held = self.sess.book.slots[i].songs[k].clone();
        // kept since by another copy of the app (the plugin), with changes not in its file: those go to autosaves first
        if held.when > 0 && self.sess.seen.get(&held.id) != Some(&held.when) { self.sess_spare(&held, Some(&self.song.clone())); }
        if let Err(e) = Book::write_state(&root, held.id, &text) { self.sess.msg = format!("can't keep the song's place: {e}"); return Kept::Failed; }
        let when = sessions::now();
        self.sess.seen.insert(held.id, when);
        let of = self.files.saved.as_ref().filter(|_| as_saved).unwrap_or(&self.song);
        let (bpm, slot, dirty) = (of.bpm, self.view_slot().min(of.seq.len() - 1), self.files.dirty && !as_saved);
        let s = &mut self.sess.book.slots[i];
        s.last = held.id;
        s.songs[k] = Held { when, bpm, slot, dirty, ..held };
        if self.sess_save() { Kept::Yes } else { Kept::Failed }
    }
    /// The open song was saved (or goes on under another name): its session has no changes of it that aren't in its file. What
    /// it was left with before would else come back over the newer file.
    /// (`as_new`: called before the name changes; the changes go to the new file, the song left is its file again.)
    pub(super) fn sess_saved(&mut self, as_new: bool) { self.sess_keep(as_new); }
    /// A copy in autosaves of a held song's unsaved changes, before its state goes (not when they are `same` song's).
    fn sess_spare(&self, h: &Held, same: Option<&Song>) {
        if !h.dirty { return; }
        let Some(song) = Book::read_state(&self.files.root, h.id).and_then(|t| Song::from_text(t.split_once("\nsong\n")?.1)) else { return };
        if same.is_some_and(|s| *s == song) { return; }
        let _ = library::autosave(&self.files.root, &format!("{} replaced {}", library::stamp_now(), h.name()), &song);
    }

    /// Go to a song of a session as it was left: its unsaved changes, the cursor, the page, the PLAY settings. The song
    /// open now must have been looked after (`sessions_keep`, `keep_replaced`).
    pub(super) fn sess_enter(&mut self, id: u64, now: f64) -> bool {
        let Some((i, k)) = self.sess.book.by_id(id) else { return false };
        let held = self.sess.book.slots[i].songs[k].clone();
        let root = self.files.root.clone();
        let path = root.join(&held.path);
        let state = Book::read_state(&root, id);
        let on_disk = std::fs::read_to_string(&path).ok().filter(|t| Song::from_text(t).is_some());
        let body = state.as_ref().and_then(|t| t.split_once("\nsong\n")).filter(|b| Song::from_text(b.1).is_some());
        let (head, kept) = match body { Some((h, s)) => (h.to_string(), Some(s.to_string())), None => ("tracker-session 1".to_string(), None) };
        // the song as its file has it, unless it was left with changes not saved there
        let mut back = false;
        let song = match (on_disk, kept) {
            (Some(f), Some(s)) => if held.dirty { s } else { f },
            (Some(f), None) => f,
            (None, Some(s)) if !path.exists() => {            // its file is gone: written again from here
                let Some(made) = Song::from_text(&s) else { return false };
                back = library::save(&path, &made).is_ok();
                s
            }
            (None, Some(s)) => s,
            (None, None) => { self.sess.msg = format!("{} can't be read", held.name()); return false; }
        };
        let text = format!("{}\nfile {}\n{}\nsong\n{song}", "tracker-session 1", path.display(), head.split_once('\n').map_or("", |h| h.1));
        let (bpm, ids, paper, sort, minimal) = (self.song.bpm, self.next_id.get(), self.paper, self.files.sort, self.minimal);
        let (vals, on) = (self.cap.vals.clone(), std::mem::take(&mut self.cap.on));
        let ok = self.restore_session(&text, now, &|_| None);
        // what isn't the session's: the look, the files page's order, the SAMPLE page, the ids of undo steps
        self.paper = paper; self.minimal = minimal; self.files.sort = sort; self.cap.vals = vals; self.cap.on = on;
        self.next_id.set(ids.max(self.next_id.get()));
        if !ok { self.sess.msg = format!("{} can't be read", held.name()); return false; }
        if !self.shell.bpm_editable { self.song.bpm = bpm; }                       // the host sets the tempo
        self.update_dirty();
        self.rhythm_place(&text);
        self.perf_at = PerfAt::default();
        self.halo_at = (self.focus == Focus::Pattern).then_some(now);
        self.sess.seen.insert(id, held.when);
        self.sess.book.slots[i].last = id;
        self.sess.slot = i;
        self.sess_save();
        self.last_key_at = now;
        let name = self.sess.book.slots[i].shown();
        let song = self.files.name();
        self.ms_msg = Some((now, format!("{}{}{}", if name == song { format!("session {song}") } else { format!("session {name} · {song}") },
            if self.files.dirty { " · with its unsaved changes" } else { "" }, if back { " · its file was gone: written again" } else { "" })));
        true
    }

    /// The files page loads a song that is in a session: it comes back as it was left there. False: it is in none.
    pub(super) fn sess_enter_file(&mut self, p: &Path, now: f64) -> bool {
        if !self.sess_load() { return false; }
        let Some((i, k)) = self.sess.book.find(&self.sess_rel(p)) else { return false };
        self.sess_enter(self.sess.book.slots[i].songs[k].id, now)
    }
    /// A song's file got another name.
    pub(super) fn sess_renamed(&mut self, from: &Path, to: &Path) {
        if !self.sess_load() { return; }
        let (from, to) = (self.sess_rel(from), self.sess_rel(to));
        if from == to { return; }
        // one whose file was gone, of that name: it isn't this song
        if self.sess.book.find(&from).is_some() { if let Some((i, k)) = self.sess.book.find(&to) { self.sess_drop(i, k); } }
        if let Some((i, k)) = self.sess.book.find(&from) { self.sess.book.slots[i].songs[k].path = to; self.sess_save(); }
    }
    /// A song's file went to the trash: out of its session.
    pub(super) fn sess_trashed(&mut self, p: &Path) {
        if !self.sess_load() { return; }
        if let Some((i, k)) = self.sess.book.find(&self.sess_rel(p)) { self.sess_drop(i, k); self.sess_save(); }
    }
    /// Song `k` out of session `i`: its file stays; its unsaved changes, unless it is the one open, go to autosaves.
    fn sess_drop(&mut self, i: usize, k: usize) {
        let h = self.sess.book.slots[i].songs.remove(k);
        let open = self.sess_path().as_ref() == Some(&h.path);
        if !open { self.sess_spare(&h, None); }
        Book::drop_state(&self.files.root, h.id);
    }

    // ----- the page -----

    /// The sessions page opened or closed (pad L3, keyboard F+S, the command menu).
    pub fn toggle_sessions(&mut self, now: f64) {
        if self.ask(Ask::Sessions) { return; }
        if self.help_waiting() { return; }
        self.last_key_at = now;
        if self.sess.open { return self.sess_close(); }
        if self.help.open { self.util_leave(); }
        self.consume_taps();
        self.window_home();
        self.fx_map = None; self.marks_map = None; self.marks_x = None;
        self.pad.menu.clear(); self.pad.cross = None;
        self.sess.msg.clear();
        // the list as it is now, the open song's place in it; the cursor on that song's session (else where it was)
        self.sess_keep(false);
        let s = &mut self.sess;
        s.open = true; s.col = SessCol::Slots; s.confirm = None; s.rename = None; s.edit = None; s.vel = None; s.mv = false;
        if let Some((i, _)) = self.sess_here() { self.sess.slot = i; }
        self.sess_song_home();
    }
    pub(crate) fn sess_close(&mut self) {
        let s = &mut self.sess;
        s.open = false; s.rename = None; s.confirm = None; s.edit = None; s.vel = None; s.mv = false;
    }
    /// The songs column's cursor on the song the session opens on.
    fn sess_song_home(&mut self) {
        let sl = &self.sess.book.slots[self.sess.slot];
        self.sess.song = sl.songs.iter().position(|h| h.id == sl.last).unwrap_or(0);
    }
    /// The songs column's rows: the session's songs, and "+ the open song" unless it is one of them.
    pub fn sess_rows(&self) -> usize {
        let sl = &self.sess.book.slots[self.sess.slot];
        sl.songs.len() + !self.sess_here().is_some_and(|h| h.0 == self.sess.slot) as usize
    }
    /// Edit / velocity down on the page: no tap any more (the window lost the keyboard, the controller went).
    pub(super) fn sess_consume(&mut self) {
        if self.sess.edit.is_some() { self.sess.edit = Some(true); }
        if self.sess.vel.is_some() { self.sess.vel = Some(true); }
    }
    fn sess_go(&mut self, slot: usize) {
        if slot != self.sess.slot { self.sess.slot = slot; self.sess_song_home(); }
    }

    /// A key while the page is open.
    pub(super) fn sess_key(&mut self, k: Act, repeat: bool, now: f64) {
        self.last_key_at = now;
        if let Some((dx, dy)) = dir(k) {
            if let Some(used) = self.sess.edit.as_mut() { *used = true; return self.sess_name(dx, dy); }
            if self.sess.vel.is_some() { return; }
            self.sess.confirm = None; self.sess.msg.clear();
            if self.sess.mv { return self.sess_move(dy); }
            let (s, rows) = (self.sess.slot, self.sess_rows());
            match (self.sess.col, dx, dy) {
                (SessCol::Pages, 0, _) => { let p = (s / PER_PAGE) as i32 + dy; if (0..sessions::PAGES as i32).contains(&p) { self.sess_go(p as usize * PER_PAGE + s % PER_PAGE); } }
                (SessCol::Pages, 1, _) => self.sess.col = SessCol::Slots,
                (SessCol::Slots, 0, _) => { let r = (s % PER_PAGE) as i32 + dy; if (0..PER_PAGE as i32).contains(&r) { self.sess_go(s - s % PER_PAGE + r as usize); } }
                (SessCol::Slots, -1, _) => self.sess.col = SessCol::Pages,
                (SessCol::Slots, ..) => if rows > 0 { self.sess.col = SessCol::Songs; self.sess.song = self.sess.song.min(rows - 1); },
                (SessCol::Songs, 0, _) => self.sess.song = (self.sess.song as i32 + dy).clamp(0, rows.max(1) as i32 - 1) as usize,
                (SessCol::Songs, -1, _) => self.sess.col = SessCol::Slots,
                _ => {}
            }
            return;
        }
        if repeat { return; }
        match k {
            Act::Edit if self.sess.vel.is_some() => { self.sess.vel = Some(true); self.sess_delete(); }
            Act::Edit => self.sess.edit = Some(false),                              // done when let go untouched
            Act::Hear => self.sess_do(now),
            Act::Velocity => self.sess.vel = Some(false),                           // closes when let go untouched
            Act::MoveCol => self.sess.mv = true,
            Act::Delete => self.sess_delete(),
            Act::Back => if self.sess.rename.take().is_some() { self.sess.msg = "name left as it was".into(); } else { self.sess_close() },
            Act::Play => self.toggle_play(now),
            _ => {}
        }
    }
    /// A key of the page let go.
    pub(super) fn sess_key_up(&mut self, k: Act, now: f64) {
        match k {
            Act::Edit => match self.sess.edit.take() {
                Some(false) => self.sess_do(now),
                Some(true) => self.sess_named(),
                None => {}
            },
            Act::Velocity => if self.sess.vel.take() == Some(false) { self.sess_close() },
            Act::MoveCol => self.sess.mv = false,
            _ => {}
        }
    }
    /// The next / previous page (U / P, pad: left stick ←→).
    pub(super) fn sess_page(&mut self, d: i32) {
        if self.sess.edit.is_some() || self.sess.vel.is_some() || self.sess.mv { return; }
        self.sess.confirm = None; self.sess.msg.clear();
        let p = self.sess.page() as i32 + d;
        if (0..sessions::PAGES as i32).contains(&p) {
            self.sess_go(p as usize * PER_PAGE + self.sess.slot % PER_PAGE);
            if self.sess.col == SessCol::Songs { self.sess.col = SessCol::Slots; }
        }
    }

    /// Edit let go (G, ENTER): into the session or the song under the cursor; an empty session or "+": the open song goes in it.
    fn sess_do(&mut self, now: f64) {
        self.sess.msg.clear();
        let sl = &self.sess.book.slots[self.sess.slot];
        let id = match self.sess.col {
            SessCol::Pages => { self.sess.col = SessCol::Slots; return; }
            SessCol::Slots => sl.last().map(|h| h.id),
            SessCol::Songs => sl.songs.get(self.sess.song).map(|h| h.id),
        };
        let Some(id) = id else { return self.sess_add(now) };
        let here = self.sess_here();
        if here.is_some_and(|h| h.1 == id) {                                      // the one open: back to it
            self.ms_msg = Some((now, format!("session {} · already open, kept", self.sess.book.slots[self.sess.slot].shown())));
            return self.sess_close();
        }
        let kept = self.sess_keep(false);
        if kept == Kept::Unread { return; }                                        // (it says so) nothing is written over a list that can't be read
        if kept != Kept::Yes && (self.files.dirty || kept == Kept::Failed) {
            let c = Some(SessConfirm::Enter(id));
            if self.sess.confirm != c {
                self.sess.confirm = c;
                let (again, name) = (self.hint("{D}"), self.files.name());
                self.sess.msg = if kept == Kept::Failed { format!("{} · {again} again to go all the same", self.sess.msg) }
                    else { format!("unsaved changes in {name}, which is in no session · {again} again to leave it") };
                return;
            }
            if self.files.dirty { self.keep_replaced(); }
        }
        self.sess.confirm = None;
        // (the list was read again: the song may have gone from it meanwhile)
        if self.sess.book.by_id(id).is_none() { self.sess.msg = "that song is no longer in the list".into(); return; }
        if self.sess_enter(id, now) { self.sess_close(); }
    }
    /// The open song into the session under the cursor; never saved: it gets a file first. In another session already: asked
    /// first, as it leaves that one (a D too many on "+" took a song out of its session unnoticed, 2026-12-19).
    fn sess_add(&mut self, now: f64) {
        let own = |d: &Path| library::is_kept_folder(d, &self.files.root);
        if self.files.file.as_ref().is_none_or(|p| p.parent().is_some_and(own)) {
            self.file_save(false);
            if self.files.file.is_none() || self.files.dirty { self.sess.msg = self.files.msg.clone(); return; }
        }
        let Some(path) = self.sess_path() else { return };
        if !self.sess_load() { return; }
        let from = self.sess.book.find(&path).map(|f| f.0);
        let to = self.sess.slot;
        if let Some(f) = from.filter(|f| *f != to && self.sess.confirm != Some(SessConfirm::Move(to))) {
            self.sess.confirm = Some(SessConfirm::Move(to));
            let (again, name) = (self.hint("{D}"), self.sess.book.slots[f].shown());
            self.sess.msg = format!("{} is in {name} (page {}, session {}) · {again} again to move it here", self.files.name(), f / PER_PAGE + 1, f % PER_PAGE + 1);
            return;
        }
        self.sess.confirm = None;
        self.sess.book.put(to, &path);
        if !self.sess_save() || !self.sessions_keep() { return; }
        self.sess_song_home();
        self.last_key_at = now;
        self.sess.msg = match from {
            Some(f) if f != to => format!("{} moved here from page {}, session {}", self.files.name(), f / PER_PAGE + 1, f % PER_PAGE + 1),
            _ => format!("{} is in this session: it keeps your place from now on", self.files.name()),
        };
    }
    /// BKSP (velocity + edit): the song out of its session, or the session emptied (asked first). No file is touched.
    fn sess_delete(&mut self) {
        let s = self.sess.slot;
        self.sess.msg.clear();
        match self.sess.col {
            SessCol::Pages => { self.sess_write(|b| b.pages[s / PER_PAGE].clear()); }
            SessCol::Songs => {
                let Some(id) = self.sess.book.slots[s].songs.get(self.sess.song).map(|h| h.id) else { return };
                if !self.sess_load() { return; }
                let Some((i, k)) = self.sess.book.by_id(id) else { return };
                let name = self.sess.book.slots[i].songs[k].name();
                self.sess_drop(i, k);
                self.sess_save();
                self.sess.song = self.sess.song.min(self.sess_rows().max(1) - 1);
                self.sess.msg = format!("{name} taken out (the song stays in the library)");
            }
            SessCol::Slots => {
                let (n, named) = (self.sess.book.slots[s].songs.len(), !self.sess.book.slots[s].name.is_empty());
                if n == 0 && !named { return; }
                if n > 0 && self.sess.confirm != Some(SessConfirm::Empty(s)) {
                    self.sess.confirm = Some(SessConfirm::Empty(s));
                    self.sess.msg = format!("{} again to empty this session (its song{} in the library)", self.hint("{X}+{D}"), if n == 1 { " stays" } else { "s stay" });
                    return;
                }
                if !self.sess_load() { return; }
                while !self.sess.book.slots[s].songs.is_empty() { self.sess_drop(s, 0); }
                self.sess.book.slots[s] = Default::default();
                self.sess_save();
                self.sess.song = 0;
                self.sess.msg = "emptied".into();
            }
        }
        self.sess.confirm = None;
    }
    /// A change to the list as it is on disk now.
    fn sess_write(&mut self, f: impl FnOnce(&mut Book)) -> bool { self.sess_load() && { f(&mut self.sess.book); self.sess_save() } }

    /// Move held + ↑↓: the session (or the song in it) changes places with the one above / below, on into the next page.
    fn sess_move(&mut self, dy: i32) {
        if dy == 0 || !self.sess_load() { return; }
        let (s, k) = (self.sess.slot, self.sess.song);
        match self.sess.col {
            SessCol::Slots => {
                let to = s as i32 + dy;
                if !(0..SLOTS as i32).contains(&to) { return; }
                self.sess.book.slots.swap(s, to as usize);
                self.sess.slot = to as usize;
            }
            SessCol::Songs => {
                let to = k as i32 + dy;
                let songs = &mut self.sess.book.slots[s].songs;
                if k >= songs.len() || !(0..songs.len() as i32).contains(&to) { return; }
                songs.swap(k, to as usize);
                self.sess.song = to as usize;
            }
            SessCol::Pages => return,
        }
        self.sess_save();
    }

    /// Edit held + arrows: the name under the cursor, letter by letter, as on the files page.
    fn sess_name(&mut self, dx: i32, dy: i32) {
        self.sess.confirm = None; self.sess.msg.clear();
        if self.sess.col == SessCol::Songs { self.sess.msg = "a song is renamed on the files page".into(); return; }
        let s = self.sess.slot;
        if self.sess.rename.is_none() {
            let name = if self.sess.col == SessCol::Pages { self.sess.book.pages[s / PER_PAGE].clone() } else { self.sess.book.slots[s].shown() };
            let mut v: Vec<char> = name.chars().take(sessions::NAME_MAX).collect();
            if v.is_empty() { v.push(' '); }
            self.sess.rename = Some((v, 0));
        }
        let Some((name, pos)) = self.sess.rename.as_mut() else { return };
        library::edit_name(name, pos, dx, dy, sessions::NAME_MAX);
    }
    fn sess_named(&mut self) {
        let Some((name, _)) = self.sess.rename.take() else { return };
        let name = sessions::clean(&name.into_iter().collect::<String>());
        let (s, pages) = (self.sess.slot, self.sess.col == SessCol::Pages);
        self.sess_write(|b| if pages { b.pages[s / PER_PAGE] = name } else {
            // the song's own name: the session follows its songs again
            b.slots[s].name.clear();
            if b.slots[s].shown() != name { b.slots[s].name = name; }
        });
    }
}
