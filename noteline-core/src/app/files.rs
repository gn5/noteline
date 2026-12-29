use super::*;

/// The files page (Alt+5): songs in a folder, M8 style. Nothing touches the disk until it's opened or
/// something is saved.
pub struct Files {
    /// The top folder (`~/Documents/Noteline` in the app and the plugin; ← never goes above it).
    pub root: PathBuf,
    pub dir: PathBuf,
    pub sort: Sort,
    pub entries: Vec<Entry>,
    /// Row under the cursor: the actions first (`FILE_ACTIONS`), then the entries.
    /// The action last chosen on the action line (↑ from the list goes back to it).
    pub act: usize,
    pub cur: usize,
    /// The file the song was loaded from / saved to.
    pub file: Option<PathBuf>,
    /// The song as it was last loaded or saved (what "unsaved changes" compares with; it shares the patterns, so
    /// that costs nothing); None: never the same (a song whose file is gone).
    pub(super) saved: Option<Song>,
    /// The song differs from `saved` (kept up to date after every key).
    pub dirty: bool,
    pub msg: String,
    /// A song Enter would load over unsaved changes: Enter on it again loads it.
    pub confirm: Option<usize>,
    /// X held on a song: the name being edited and the character under the cursor.
    pub rename: Option<(Vec<char>, usize)>,
    /// What was read of the songs listed so far (`library::list`).
    known: library::Infos,
    /// The rest of a big folder, being read while its list shows.
    reading: Option<library::Reading>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FileAction { Save, SaveNew, NewSong, Export }
pub const FILE_ACTIONS: [FileAction; 4] = [FileAction::Save, FileAction::SaveNew, FileAction::NewSong, FileAction::Export];

impl Files {
    pub(super) fn new(song: &Song) -> Files {
        let root = library::default_root();
        Files { dir: root.clone(), root, sort: Sort::Recent, entries: vec![], cur: 0, act: 0, file: None, saved: Some(song.clone()), dirty: false,
            msg: String::new(), confirm: None, rename: None, known: Default::default(), reading: None }
    }
    /// The song's name: its file's, or "untitled".
    pub fn name(&self) -> String {
        self.file.as_ref().and_then(|p| p.file_stem()).map_or("untitled".into(), |s| s.to_string_lossy().to_string())
    }
    pub fn refresh(&mut self) {
        self.read_on();                                      // (what came in since: not read twice)
        self.entries = library::list(&self.dir, &self.root, self.sort, &mut self.known);
        self.reading = library::Reading::start(&self.entries);
        self.cur = self.cur.min(FILE_ACTIONS.len() + self.entries.len() - 1);
    }
    /// The songs of a big folder read since the last time go on the list: whether any did (every frame, `App::pad_tick`).
    pub fn read_on(&mut self) -> bool {
        let Some(r) = &self.reading else { return false };
        let (any, more) = r.take(&mut self.entries, &mut self.known);
        if !more { self.reading = None; }
        any
    }
    pub fn entry(&self) -> Option<&Entry> { self.cur.checked_sub(FILE_ACTIONS.len()).and_then(|i| self.entries.get(i)) }
    pub(super) fn select_path(&mut self, p: &Path) {
        if let Some(i) = self.entries.iter().position(|e| e.path == p) { self.cur = FILE_ACTIONS.len() + i; }
    }
    pub(super) fn mark_saved(&mut self, song: &Song) { self.saved = Some(song.clone()); self.dirty = false; }
}

impl App {

    // ----- files -----
    /// Where songs live (the shells pass `~/Documents/Noteline`; tests a temporary folder).
    pub fn set_library(&mut self, root: PathBuf) { self.files.dir = root.clone(); self.files.root = root; self.files.file = None; }

    /// A copy of the song in autosaves before a load or a new song replaces its unsaved changes (undo goes with it).
    pub(super) fn keep_replaced(&mut self) {
        let stem = format!("{} replaced {}", library::stamp_now(), self.files.name());
        let _ = library::autosave(&self.files.root, &stem, &self.song);
    }

    /// Save the song: to its file, or (`new`, or never saved) under the next free name in the folder shown.
    pub fn file_save(&mut self, new: bool) {
        self.save_song(new);
        // from another page (Cmd+S): the status line says how it went
        if self.focus != Focus::Files { self.ms_msg = Some((self.last_key_at, self.files.msg.clone())); }
    }
    fn save_song(&mut self, new: bool) {
        let f = &mut self.files;
        // autosaves and the trash are the app's own folders: work saved from there goes to the library itself
        let own = |d: &Path| library::is_kept_folder(d, &f.root);
        let path = match (&f.file, new) {
            (Some(p), false) if !p.parent().is_some_and(own) => p.clone(),
            _ => {
                let dir = if new { f.file.as_ref().and_then(|p| p.parent()).map_or(f.dir.clone(), |d| d.to_path_buf()) } else { f.dir.clone() };
                let dir = if own(&dir) { f.root.clone() } else { dir };
                let base = if f.file.is_some() { f.name() } else { String::new() };   // never saved: "song 1", "song 2", …
                dir.join(format!("{}.{}", library::next_name(&dir, &base), library::EXT))
            }
        };
        let other = f.file.as_ref().is_some_and(|p| *p != path);
        match library::save(&path, &self.song) {
            Ok(()) => {
                if other { self.sess_saved(true); }
                let f = &mut self.files;
                f.mark_saved(&self.song);
                f.file = Some(path.clone());
                f.msg = format!("saved {}", f.name());
                if self.focus == Focus::Files { f.refresh(); f.select_path(&path); }
                self.sess_saved(false);
            }
            Err(e) => f.msg = format!("can't save: {e}"),
        }
    }

    /// The song as a MIDI file in `<root>/exports/<name>.mid`.
    pub fn file_export(&mut self) -> Option<PathBuf> {
        let f = &mut self.files;
        let stem = if f.file.is_some() { f.name() } else {        // never saved: "untitled", "untitled 2", … (never over another)
            let ex = f.root.join("exports");
            (1..).map(|i| if i == 1 { "untitled".to_string() } else { format!("untitled {i}") })
                .find(|n| !ex.join(format!("{n}.mid")).exists()).unwrap()
        };
        let path = f.root.join("exports").join(format!("{stem}.mid"));
        let r = std::fs::create_dir_all(path.parent().unwrap()).and_then(|_| std::fs::write(&path, library::export_midi(&self.song)));
        f.msg = match &r { Ok(()) => format!("exported exports/{stem}.mid ({} bars)", self.song.seq.len()), Err(e) => format!("can't export: {e}") };
        r.ok().map(|_| path)
    }

    pub(super) fn files_open(&mut self, now: f64) {
        let i = self.files.cur;
        self.update_dirty();                                     // (a plugin's window closed since the last key changed the song)
        if let Some(a) = FILE_ACTIONS.get(i) {
            match a {
                FileAction::Save => self.file_save(false),
                FileAction::SaveNew => self.file_save(true),
                FileAction::Export => { self.file_export(); }
                FileAction::NewSong => {
                    let kept = self.sessions_keep();             // in a session: it keeps its changes and its place
                    if !kept && self.files.dirty && self.files.confirm != Some(i) {
                        self.files.confirm = Some(i);
                        self.files.msg = format!("unsaved changes · {} again for a new song", self.again_key());
                        return;
                    }
                    if !kept && self.files.dirty { self.keep_replaced(); }
                    let mut s = self.song.clone();
                    // one empty pattern in 4/4, a tick a 16th, one section
                    s.beats_per_bar = 4; s.ticks = 4; s.sections = vec![FIRST_SECTION];
                    s.patterns = vec![s.empty_pattern()]; s.seq = vec![0]; s.loop_range = None; s.marks.clear();
                    for t in &mut s.tracks { t.mute = false; t.solo = false; }
                    self.load_song(s, now);
                    self.files.file = None;
                    self.files.msg = "new song (same columns)".into();
                    self.focus = Focus::Files;
                }
            }
            self.files.confirm = None;
            return;
        }
        let Some(e) = self.files.entry().cloned() else { return };
        match e.kind {
            EntryKind::Up | EntryKind::Folder => {
                let from = self.files.dir.clone();
                self.files.dir = e.path; self.files.cur = FILE_ACTIONS.len(); self.files.refresh();
                if e.kind == EntryKind::Up { self.files.select_path(&from); }
            }
            EntryKind::Song => {
                let open = self.files.file.as_ref() == Some(&e.path);
                if open && !self.files.dirty {                  // already open as it is on disk: keep undo
                    self.files.msg = format!("{} is already open", e.name);
                    self.files.confirm = None;
                    return;
                }
                // in a session: it keeps its changes and its place (the open song loaded again goes back to the saved one)
                let kept = !open && self.sessions_keep();
                if !kept && self.files.dirty && self.files.confirm != Some(i) {
                    self.files.confirm = Some(i);
                    self.files.msg = if open { format!("unsaved changes · {} again to go back to the saved {}", self.again_key(), e.name) }
                                     else { format!("unsaved changes in {} · {} again to load {}", self.files.name(), self.again_key(), e.name) };
                    return;
                }
                if !kept && self.files.dirty { self.keep_replaced(); }
                // a song of a session: as it was left there (again: the file as it is saved)
                if !open && self.sess_enter_file(&e.path, now) {
                    self.files.msg = format!("loaded {} as you left it in its session{}", e.name, if self.files.dirty { ", unsaved changes too" } else { "" });
                    self.focus = Focus::Files;
                    self.files.confirm = None;
                    return;
                }
                match library::load(&e.path) {
                    Some(s) => {
                        let bpm = self.song.bpm;
                        self.load_song(s, now);
                        if !self.shell.bpm_editable { self.song.bpm = bpm; self.files.mark_saved(&self.song); }  // the host sets the tempo
                        self.files.file = Some(e.path);
                        self.files.msg = format!("loaded {}", e.name);
                        self.focus = Focus::Files;
                    }
                    None => self.files.msg = format!("{} is not a song file", e.name),
                }
            }
        }
        self.files.confirm = None;
    }

    pub(super) fn files_key(&mut self, k: Act, repeat: bool, now: f64) {
        let rows = FILE_ACTIONS.len() + self.files.entries.len();
        let on_song = self.files.entry().filter(|e| e.kind == EntryKind::Song).map(|e| e.path.clone());
        if let Some((dx, dy)) = dir(k) {
            if self.is_held(Act::Edit) {                       // X + arrows: edit the name, M8 style
                if self.files.rename.is_none() {
                    if on_song.is_none() { return; }
                    let name: Vec<char> = self.files.entry().unwrap().name.chars().collect();
                    self.files.rename = Some((name, 0));
                }
                let (name, pos) = self.files.rename.as_mut().unwrap();
                library::edit_name(name, pos, dx, dy, usize::MAX);
                return;
            }
            if self.any_held() { return; }
            if dx <= 0 { self.files.confirm = None; }       // → on the same song is the second "load"
            let na = FILE_ACTIONS.len();
            if self.files.cur < na {                        // the action line: ←→ along it, ↓ into the folder
                if dx != 0 { self.files.cur = (self.files.cur as i32 + dx).clamp(0, na as i32 - 1) as usize; self.files.act = self.files.cur; }
                if dy > 0 && rows > na { self.files.cur = na; }
                return;
            }
            if dy < 0 && self.files.cur == na { self.files.cur = self.files.act; return; }
            if dy != 0 { self.files.cur = (self.files.cur as i32 + dy).clamp(na as i32, rows as i32 - 1) as usize; }
            if dx > 0 { self.files_open(now); }
            if dx < 0 && self.files.dir != self.files.root {
                let from = self.files.dir.clone();
                if let Some(up) = from.parent() { self.files.dir = up.to_path_buf(); }
                self.files.refresh(); self.files.select_path(&from);
            }
            return;
        }
        if repeat { return; }
        match k {
            Act::Hear => self.files_open(now),
            Act::Back if self.files.rename.is_some() => { self.files.rename = None; self.files.msg = "name left as it was".into(); }
            Act::Back => self.util_leave(),
            Act::Scale => {
                self.files.sort = if self.files.sort == Sort::Recent { Sort::Name } else { Sort::Recent };
                let at = self.files.entry().map(|e| e.path.clone());
                self.files.refresh();
                if let Some(p) = at { self.files.select_path(&p); }
            }
            Act::Divide => if let Some(p) = on_song {
                match library::duplicate(&p) {
                    Ok(to) => { self.files.refresh(); self.files.select_path(&to); self.files.msg = format!("copied to {}", to.file_stem().unwrap().to_string_lossy()); }
                    Err(e) => self.files.msg = format!("can't copy: {e}"),
                }
            },
            Act::Edit if self.is_held(Act::Velocity) => if let Some(p) = on_song {
                match library::trash(&p, &self.files.root) {
                    Ok(_) => {
                        self.sess_trashed(&p);
                        if self.files.file.as_ref() == Some(&p) { self.files.file = None; }
                        self.files.msg = format!("moved {} to .trash", p.file_stem().unwrap().to_string_lossy());
                        self.files.refresh();
                    }
                    Err(e) => self.files.msg = format!("can't delete: {e}"),
                }
            },
            _ => {}
        }
    }

    /// Letting go of X after editing a name renames the file.
    pub(super) fn files_rename_done(&mut self) {
        let Some((name, _)) = self.files.rename.take() else { return };
        let Some(from) = self.files.entry().map(|e| e.path.clone()) else { return };
        let new: String = name.into_iter().collect::<String>().trim().to_string();
        match library::rename(&from, &new) {
            Ok(to) => {
                self.sess_renamed(&from, &to);
                if self.files.file.as_ref() == Some(&from) { self.files.file = Some(to.clone()); }
                self.files.refresh(); self.files.select_path(&to);
                self.files.msg = format!("renamed to {new}");
            }
            Err(e) => self.files.msg = format!("can't rename to \"{new}\": {e}"),
        }
    }
}

impl App {
    /// The key that does it again on the files page, as the player is pressing them: ENTER, or the controller's A.
    fn again_key(&self) -> &'static str { if self.pad.active { "A" } else { "ENTER" } }
}
