//! The sessions (2026-12-16: piano, EWI, improvising, composing, every day; finding which song he was in took too
//! long): eight pages of eight, each with its songs and where he was in each. On disk in `<library>/.sessions`: `list` (the
//! names, which songs are in which session) and `<id>.state` for each song, the text `App::place_text` makes. The list is read
//! again before each change, as the app and the plugin share it. Only std.

use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};

pub const PAGES: usize = 8;
pub const PER_PAGE: usize = 8;
pub const SLOTS: usize = PAGES * PER_PAGE;
/// Where they are kept, in the library (hidden: the files page doesn't list it).
pub const DIR: &str = ".sessions";
/// The longest name.
pub const NAME_MAX: usize = 28;

/// A song in a session, with what the list shows of it (as it was when last kept).
#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    /// its state's file (never used twice)
    pub id: u64,
    /// from the library's folder ("Bach inventions/invention 4.song"), or whole when it is outside it
    pub path: PathBuf,
    /// when it was last kept, seconds since 1970 (what tells another copy of the app kept it since)
    pub when: u64,
    pub bpm: f64,
    /// the slot the cursor was in, and whether it had changes not in its file
    pub slot: usize,
    pub dirty: bool,
}
impl Held {
    pub fn name(&self) -> String { self.path.file_stem().map_or(String::new(), |s| s.to_string_lossy().to_string()) }
}

/// One session: its name (empty: its last song's), its songs, the one it was left in.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Slot { pub name: String, pub songs: Vec<Held>, pub last: u64 }
impl Slot {
    pub fn is_empty(&self) -> bool { self.songs.is_empty() }
    /// The song it opens on.
    pub fn last(&self) -> Option<&Held> { self.songs.iter().find(|h| h.id == self.last).or(self.songs.first()) }
    /// Its name, else its song's, else nothing.
    pub fn shown(&self) -> String { if self.name.is_empty() { self.last().map_or(String::new(), |h| h.name()) } else { self.name.clone() } }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Book { pub pages: Vec<String>, pub slots: Vec<Slot>, next: u64 }
impl Default for Book {
    fn default() -> Book { Book { pages: vec![String::new(); PAGES], slots: vec![Slot::default(); SLOTS], next: 1 } }
}

/// A name as it is kept: one line, no spaces round it, not too long.
pub fn clean(name: &str) -> String { name.replace(['\n', '\r'], " ").trim().chars().take(NAME_MAX).collect::<String>().trim_end().to_string() }

pub fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }

/// How long ago, in a word or two.
pub fn ago(when: u64, now: u64) -> String {
    let s = now.saturating_sub(when);
    match s {
        0..=89 => "now".into(),
        90..=3599 => format!("{} min ago", (s + 30) / 60),
        3600..=86399 => format!("{} h ago", s / 3600),
        86400..=172799 => "yesterday".into(),
        _ => format!("{} days ago", s / 86400),
    }
}

impl Book {
    fn list(root: &Path) -> PathBuf { root.join(DIR).join("list") }
    fn state(root: &Path, id: u64) -> PathBuf { root.join(DIR).join(format!("{id}.state")) }

    /// As it is on disk (nothing there: 64 empty sessions). An error: there is one, but it can't be read.
    pub fn load(root: &Path) -> io::Result<Book> {
        match std::fs::read_to_string(Book::list(root)) {
            Ok(t) => Ok(Book::from_text(&t)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Book::default()),
            Err(e) => Err(e),
        }
    }
    pub fn save(&self, root: &Path) -> io::Result<()> { write(&Book::list(root), &self.to_text()) }
    pub fn read_state(root: &Path, id: u64) -> Option<String> { std::fs::read_to_string(Book::state(root, id)).ok() }
    pub fn write_state(root: &Path, id: u64, text: &str) -> io::Result<()> { write(&Book::state(root, id), text) }
    pub fn drop_state(root: &Path, id: u64) { let _ = std::fs::remove_file(Book::state(root, id)); }

    pub fn to_text(&self) -> String {
        let mut s = format!("tracker-sessions 1\nnext {}\n", self.next);
        for (i, n) in self.pages.iter().enumerate().filter(|p| !p.1.is_empty()) { s += &format!("page {i} {n}\n"); }
        for (i, sl) in self.slots.iter().enumerate() {
            if !sl.name.is_empty() { s += &format!("name {i} {}\n", sl.name); }
            if !sl.is_empty() { s += &format!("last {i} {}\n", sl.last); }
            for h in &sl.songs { s += &format!("song {i} {} {} {} {} {} {}\n", h.id, h.when, h.bpm, h.slot, h.dirty as u8, h.path.display()); }
        }
        s
    }
    /// Lines that can't be read are skipped; a song or an id a second time too (a song is in one session).
    pub fn from_text(t: &str) -> Book {
        let mut b = Book::default();
        let mut top = 0;
        for l in t.lines() {
            let Some((k, v)) = l.split_once(' ') else { continue };
            if k == "next" { b.next = v.trim().parse().unwrap_or(1); continue; }
            let Some((i, v)) = v.split_once(' ') else { continue };
            let Ok(i) = i.parse::<usize>() else { continue };
            match k {
                "page" if i < PAGES => b.pages[i] = clean(v),
                "name" if i < SLOTS => b.slots[i].name = clean(v),
                "last" if i < SLOTS => b.slots[i].last = v.trim().parse().unwrap_or(0),
                "song" if i < SLOTS => {
                    let w: Vec<&str> = v.splitn(6, ' ').collect();
                    let [id, when, bpm, slot, dirty, path] = w[..] else { continue };
                    let Ok(id) = id.parse::<u64>() else { continue };
                    let path = PathBuf::from(path);
                    top = top.max(id);
                    if path.as_os_str().is_empty() || b.find(&path).is_some() || b.by_id(id).is_some() { continue; }
                    b.slots[i].songs.push(Held { id, path, when: when.parse().unwrap_or(0), bpm: bpm.parse::<f64>().ok().filter(|x| x.is_finite()).unwrap_or(120.0), slot: slot.parse().unwrap_or(0), dirty: dirty == "1" });
                }
                _ => {}
            }
        }
        b.next = b.next.max(top.saturating_add(1));
        b
    }

    /// The session a song is in: (session, its place there).
    pub fn find(&self, path: &Path) -> Option<(usize, usize)> { self.slots.iter().enumerate().find_map(|(i, s)| s.songs.iter().position(|h| h.path == path).map(|k| (i, k))) }
    pub fn by_id(&self, id: u64) -> Option<(usize, usize)> { self.slots.iter().enumerate().find_map(|(i, s)| s.songs.iter().position(|h| h.id == id).map(|k| (i, k))) }

    /// The song into session `to` (out of the one it was in, its state with it); its id.
    pub fn put(&mut self, to: usize, path: &Path) -> u64 {
        let held = match self.find(path) {
            Some((i, k)) if i == to => return self.slots[to].songs[k].id,
            Some((i, k)) => self.slots[i].songs.remove(k),
            None => { let id = self.next; self.next += 1; Held { id, path: path.to_path_buf(), when: 0, bpm: 120.0, slot: 0, dirty: false } }
        };
        let id = held.id;
        self.slots[to].songs.push(held);
        self.slots[to].last = id;
        id
    }
}

/// Written beside, then moved into place: a crash never leaves half a file.
fn write(path: &Path, text: &str) -> io::Result<()> {
    if let Some(d) = path.parent() { std::fs::create_dir_all(d)?; }
    let tmp = path.with_extension(format!("tmp{}", std::process::id()));
    std::fs::write(&tmp, text)?;
    std::fs::rename(&tmp, path)
}

/// What this app last knew of each song's `when` (another copy of the app may have kept it since).
pub type Seen = BTreeMap<u64, u64>;
