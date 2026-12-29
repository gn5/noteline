//! Songs on disk, the M8 way: a folder of `.song` files (the same text the plugin keeps inside a host
//! project), listed folders first then songs newest first (or A–Z, with numbers in number order),
//! plus a MIDI file export. Only std.

use crate::model::*;
use crate::player::Player;
use std::cmp::Ordering;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

pub const EXT: &str = "song";
/// Characters a name can be edited to (X+↑↓ on the files page), in order.
pub const NAME_CHARS: &str = " abcdefghijklmnopqrstuvwxyz0123456789-_";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort { Recent, Name }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EntryKind { Up, Folder, Song }

/// Edit held + arrows on a name, M8 style: ←→ the letter (past the last: a new one, up to `max`), ↑↓ the next / previous in `NAME_CHARS`.
pub fn edit_name(name: &mut Vec<char>, pos: &mut usize, dx: i32, dy: i32, max: usize) {
    if dx != 0 {
        *pos = (*pos as i32 + dx).clamp(0, name.len() as i32) as usize;
        if *pos >= max { *pos = max - 1; }
        if *pos == name.len() { name.push(' '); }
        return;
    }
    let set: Vec<char> = NAME_CHARS.chars().collect();
    let i = set.iter().position(|c| *c == name[*pos].to_ascii_lowercase()).unwrap_or(0) as i32;
    name[*pos] = set[(i - dy).rem_euclid(set.len() as i32) as usize];
}

/// What the list shows about a song file (None if it can't be read as a song).
#[derive(Clone, Debug, PartialEq)]
pub struct SongInfo { pub bpm: f64, pub slots: usize, pub patterns: usize, pub columns: usize }

#[derive(Clone, Debug)]
pub struct Entry { pub kind: EntryKind, pub name: String, pub path: PathBuf, pub modified: Option<SystemTime>, pub info: Option<SongInfo>,
    /// Its file was read (a big folder's songs come in while it is on screen: `Reading`); `info` None then: not a song.
    pub read: bool }

/// `~/Documents/Noteline`.
pub fn default_root() -> PathBuf {
    // NOTELINE_LIBRARY: another folder (the workspace's .cargo/config.toml sets one for everything cargo runs,
    // so tests and fuzzers never touch the real songs)
    if let Some(p) = std::env::var_os("NOTELINE_LIBRARY").filter(|p| !p.is_empty()) { return PathBuf::from(p); }
    let home = std::env::var_os("HOME").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."));
    let docs = home.join("Documents");
    let root = docs.join("Noteline");
    move_old_library(&docs.join("Tracker"), &root);
    root
}

/// The app was called Tracker until 2026-12-17: its folder becomes ~/Documents/Noteline, once, and a link is left
/// at the old name so paths saved before (sessions, autosaves, plugin states in host projects) still lead there.
pub fn move_old_library(old: &Path, new: &Path) {
    if new.exists() || !old.is_dir() || old.is_symlink() { return; }
    if std::fs::rename(old, new).is_ok() {
        #[cfg(unix)]
        let _ = std::os::unix::fs::symlink(new, old);
    }
}

/// "song 2" < "song 10": runs of digits compare as numbers, the rest ignoring case.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    fn parts(s: &str) -> Vec<(bool, String)> {
        let mut out: Vec<(bool, String)> = vec![];
        for ch in s.to_lowercase().chars() {
            let d = ch.is_ascii_digit();
            match out.last_mut() { Some((pd, t)) if *pd == d => t.push(ch), _ => out.push((d, ch.to_string())) }
        }
        out
    }
    let (pa, pb) = (parts(a), parts(b));
    for (x, y) in pa.iter().zip(&pb) {
        let o = match (x.0, y.0) {
            (true, true) => {
                let (tx, ty) = (x.1.trim_start_matches('0'), y.1.trim_start_matches('0'));
                tx.len().cmp(&ty.len()).then(tx.cmp(ty))
            }
            _ => x.1.cmp(&y.1),
        };
        if o != Ordering::Equal { return o; }
    }
    pa.len().cmp(&pb.len())
}

fn info_of(path: &Path) -> Option<SongInfo> {
    let s = Song::from_text(&std::fs::read_to_string(path).ok()?)?;
    Some(SongInfo { bpm: s.bpm, slots: s.seq.len(), patterns: s.patterns.len(), columns: s.tracks.len() })
}

/// What was read of each song file, with its date and size then: it is read again only once they change.
pub type Infos = std::collections::HashMap<PathBuf, Known>;
type Known = (Option<SystemTime>, u64, Option<SongInfo>);

/// How much of a folder's songs is read before it shows (a few ms: 30 or so usual songs); the rest while it is on screen.
const READ_FIRST: u64 = 400_000;

/// Songs being read by a thread, in the order they are listed: `take` what is in so far. Dropped (another folder): it stops.
pub struct Reading(std::sync::mpsc::Receiver<(PathBuf, Known)>);
impl Reading {
    /// The songs not read yet in `entries` (None: all are).
    pub fn start(entries: &[Entry]) -> Option<Reading> {
        let left: Vec<PathBuf> = entries.iter().filter(|e| !e.read).map(|e| e.path.clone()).collect();
        if left.is_empty() { return None; }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || for p in left {
            let k = std::panic::catch_unwind(|| read(&p)).unwrap_or((None, 0, None));
            if tx.send((p, k)).is_err() { return; }
        });
        Some(Reading(rx))
    }
    /// What came in since, into `entries` and `known`: whether anything did, and whether there may be more.
    pub fn take(&self, entries: &mut [Entry], known: &mut Infos) -> (bool, bool) {
        let mut any = false;
        loop {
            match self.0.try_recv() {
                Ok((p, k)) => {
                    if let Some(e) = entries.iter_mut().find(|e| e.path == p) { (e.info, e.read) = (k.2.clone(), true); }
                    known.insert(p, k);
                    any = true;
                }
                Err(e) => return (any, e == std::sync::mpsc::TryRecvError::Empty),
            }
        }
    }
}
fn stamp(path: &Path) -> (Option<SystemTime>, u64) { std::fs::metadata(path).map_or((None, 0), |m| (m.modified().ok(), m.len())) }
/// A song file as it is now (its date first: changed while it is read, it is read again next time).
fn read(path: &Path) -> Known { let (d, s) = stamp(path); (d, s, info_of(path)) }

/// The folders and songs in `dir` (hidden ones left out), ".." first when below `root`. `known`: the songs read before (each
/// visit, sort or copy read the whole folder again, the app waiting: a quarter of a second for 200 big songs). The first
/// songs listed are read here, the others left for `Reading`.
pub fn list(dir: &Path, root: &Path, sort: Sort, known: &mut Infos) -> Vec<Entry> {
    let (mut folders, mut songs) = (vec![], vec![]);
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let path = e.path();
            let name = e.file_name().to_string_lossy().to_string();
            if name.starts_with('.') && !(name == TRASH && dir == root) { continue; }   // the trash shows, to get songs back
            let meta = e.metadata().ok();
            let modified = meta.as_ref().and_then(|m| m.modified().ok());
            if path.is_dir() {
                let name = if name == TRASH { "trash".to_string() } else { name };
                folders.push(Entry { kind: EntryKind::Folder, name, path, modified, info: None, read: true });
            } else if path.extension().is_some_and(|x| x == EXT) {
                let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or(name);
                let size = meta.map_or(0, |m| m.len());
                let info = known.get(&path).filter(|(d, s, _)| d.is_some() && *d == modified && *s == size).map(|k| k.2.clone());
                let read = info.is_some();
                songs.push(Entry { kind: EntryKind::Song, name: stem, path, modified, info: info.flatten(), read });
            }
        }
    }
    folders.sort_by(|a, b| natural_cmp(&a.name, &b.name));
    match sort {
        Sort::Name => songs.sort_by(|a, b| natural_cmp(&a.name, &b.name)),
        Sort::Recent => songs.sort_by(|a, b| b.modified.cmp(&a.modified).then(natural_cmp(&a.name, &b.name))),
    }
    let mut left = READ_FIRST;
    for e in songs.iter_mut().filter(|e| !e.read) {
        let size = stamp(&e.path).1.max(4000);
        if size > left { break; }
        left -= size;
        let k = read(&e.path);
        (e.info, e.read) = (k.2.clone(), true);
        known.insert(e.path.clone(), k);
    }
    let mut out = vec![];
    if dir != root {
        if let Some(up) = dir.parent() { out.push(Entry { kind: EntryKind::Up, name: "..".into(), path: up.to_path_buf(), modified: None, info: None, read: true }); }
    }
    out.extend(folders);
    out.extend(songs);
    out
}

/// Write a song (to a temporary file first, then moved into place, so a crash never leaves half a file).
pub fn save(path: &Path, song: &Song) -> io::Result<()> {
    if let Some(d) = path.parent() { std::fs::create_dir_all(d)?; }
    // (a short name of its own: the song's may be as long as names go)
    static N: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let tmp = path.with_file_name(format!(".save-tmp-{}-{}", std::process::id(), N.fetch_add(1, std::sync::atomic::Ordering::Relaxed)));
    let done = std::fs::write(&tmp, song.to_text()).and_then(|_| std::fs::rename(&tmp, path));
    if done.is_err() { let _ = std::fs::remove_file(&tmp); }
    done
}

pub fn load(path: &Path) -> Option<Song> { Song::from_text(&std::fs::read_to_string(path).ok()?) }

/// A free name in `dir` based on `base`: "groove" → "groove 2", "song 7" → "song 8", … ("song 1" for none).
pub fn next_name(dir: &Path, base: &str) -> String {
    let base = base.trim();
    let (stem, mut n) = match base.rsplit_once(' ') {
        Some((s, d)) if !d.is_empty() && d.len() < 18 && d.chars().all(|c| c.is_ascii_digit()) => (s.to_string(), d.parse::<u64>().unwrap_or(1)),
        _ if base.is_empty() => ("song".to_string(), 0),
        _ => (base.to_string(), 1),
    };
    loop {
        n += 1;
        let name = format!("{stem} {n}");
        if !dir.join(format!("{name}.{EXT}")).exists() { return name; }
    }
}

/// Rename a song file (in its folder); fails if the name is taken or empty.
pub fn rename(from: &Path, new_name: &str) -> io::Result<PathBuf> {
    let name = new_name.trim();
    if name.is_empty() { return Err(io::Error::new(io::ErrorKind::InvalidInput, "empty name")); }
    let to = from.with_file_name(format!("{name}.{EXT}"));
    if to == from { return Ok(to); }
    // the same file under another case (macOS file systems ignore case): just a rename
    let same = |a: &Path, b: &Path| matches!((a.canonicalize(), b.canonicalize()), (Ok(x), Ok(y)) if x == y);
    if to.exists() && !same(&to, from) { return Err(io::Error::new(io::ErrorKind::AlreadyExists, "name taken")); }
    std::fs::rename(from, &to)?;
    Ok(to)
}

/// The folder (in the library, so the files page shows it) where the app leaves a copy of the song each time it
/// starts and quits, on top of the session it keeps after every key.
pub const AUTOSAVES: &str = "autosaves";
/// How many copies stay in it; the oldest go first.
pub const KEEP_AUTOSAVES: usize = 200;

/// A copy of `song` in `<root>/autosaves` as `<stem>.song` (stem = "2026-11-21 14.32.05 start demo": the time first,
/// so A–Z is oldest to newest). Nothing is written when the newest copy there is already this song (`Ok(None)`);
/// past `KEEP_AUTOSAVES` copies the oldest are deleted.
pub fn autosave(root: &Path, stem: &str, song: &Song) -> io::Result<Option<PathBuf>> {
    let dir = root.join(AUTOSAVES);
    std::fs::create_dir_all(&dir)?;
    // room for " 2" and the ending: a file's name is 255 bytes at most, and a song's own may be nearly that
    let stem = &stem[..(0..=stem.len().min(200)).rev().find(|i| stem.is_char_boundary(*i)).unwrap_or(0)];
    let copies = || {
        let mut v: Vec<PathBuf> = std::fs::read_dir(&dir).map(|rd| rd.flatten().map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == EXT))
            .filter(|p| p.file_stem().is_some_and(|s| is_autosave_name(&s.to_string_lossy()))).collect()).unwrap_or_default();
        v.sort_by(|a, b| natural_cmp(&a.to_string_lossy(), &b.to_string_lossy()));
        v
    };
    let text = song.to_text();
    if copies().last().is_some_and(|p| std::fs::read_to_string(p).is_ok_and(|t| t == text)) { return Ok(None); }
    let mut path = dir.join(format!("{stem}.{EXT}"));
    let mut i = 2;
    while path.exists() { path = dir.join(format!("{stem} {i}.{EXT}")); i += 1; }
    let tmp = dir.join(format!(".autosave-tmp-{}", std::process::id()));
    std::fs::write(&tmp, &text)?;
    std::fs::rename(&tmp, &path)?;
    let all = copies();
    for old in all.iter().take(all.len().saturating_sub(KEEP_AUTOSAVES)) { let _ = std::fs::remove_file(old); }
    Ok(Some(path))
}

/// A copy next to it, under the next free name.
pub fn duplicate(path: &Path) -> io::Result<PathBuf> {
    let dir = path.parent().unwrap_or(Path::new("."));
    let stem = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let to = dir.join(format!("{}.{EXT}", next_name(dir, &stem)));
    std::fs::copy(path, &to)?;
    Ok(to)
}

/// Where trashed songs go (listed as "trash", last of the folders at the top of the library).
pub const TRASH: &str = ".trash";

/// The app's own folders (autosaves, trash): saving a song loaded from one writes it to the library instead.
pub fn is_kept_folder(dir: &Path, root: &Path) -> bool { dir == root.join(AUTOSAVES) || dir == root.join(TRASH) }

/// The local time as "2026-11-21 14.32.05" (autosave names; the seconds since 1970 where it can't be had).
pub fn stamp_now() -> String {
    let now = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0);
    #[cfg(unix)] {
        #[repr(C)]
        struct Tm { sec: i32, min: i32, hour: i32, mday: i32, mon: i32, year: i32, wday: i32, yday: i32, isdst: i32, gmtoff: std::ffi::c_long, zone: *const std::ffi::c_char }
        extern "C" { fn localtime_r(t: *const i64, out: *mut Tm) -> *mut Tm; }
        let mut tm = Tm { sec: 0, min: 0, hour: 0, mday: 0, mon: 0, year: 0, wday: 0, yday: 0, isdst: 0, gmtoff: 0, zone: std::ptr::null() };
        if !unsafe { localtime_r(&now, &mut tm) }.is_null() {
            return format!("{}-{:02}-{:02} {:02}.{:02}.{:02}", tm.year + 1900, tm.mon + 1, tm.mday, tm.hour, tm.min, tm.sec);
        }
    }
    format!("{now}")
}

/// Is this an autosave copy's name ("2026-11-21 14.32.05 …")? Only those are ever pruned.
pub fn is_autosave_name(stem: &str) -> bool {
    let b = stem.as_bytes();
    b.len() >= 20 && b[19] == b' ' && b.iter().take(19).enumerate().all(|(i, c)| match i {
        4 | 7 => *c == b'-', 10 => *c == b' ', 13 | 16 => *c == b'.', _ => c.is_ascii_digit() })
}

/// Not deleted: moved into `<root>/.trash` (the "trash" folder on the files page), so nothing is lost by a slip.
pub fn trash(path: &Path, root: &Path) -> io::Result<PathBuf> {
    let bin = root.join(TRASH);
    std::fs::create_dir_all(&bin)?;
    let name = path.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    let mut to = bin.join(&name);
    let mut i = 2;
    while to.exists() { to = bin.join(format!("{i} {name}")); i += 1; }
    std::fs::rename(path, &to)?;
    Ok(to)
}

/// How long ago, without needing the time zone: "just now", "5 min ago", "3 h ago", "2 days ago", …
pub fn age(modified: Option<SystemTime>, now: SystemTime) -> String {
    let Some(m) = modified else { return String::new() };
    let s = now.duration_since(m).map(|d| d.as_secs()).unwrap_or(0);
    match s {
        0..=59 => "just now".into(),
        60..=3599 => format!("{} min ago", s / 60),
        3600..=86_399 => format!("{} h ago", s / 3600),
        86_400..=172_799 => "yesterday".into(),
        172_800..=1_209_599 => format!("{} days ago", s / 86_400),
        1_209_600..=5_183_999 => format!("{} weeks ago", s / 604_800),
        5_184_000..=63_071_999 => format!("{} months ago", s / 2_592_000),
        _ => format!("{} years ago", s / 31_536_000),
    }
}

/// The song as a standard MIDI file (type 0, 480 ticks per beat): the sequence played once from the
/// top, the way the player plays it (retriggers, chance, CC curves, mute / solo), tempo and meter set.
pub fn export_midi(song: &Song) -> Vec<u8> {
    let mut s = song.clone();
    s.loop_range = None;
    let t0 = 1.0;
    // the song once, from the start, its tempo column playing; the end is a position (a tempo column moves its time)
    let end_x = time_of(s.route_tk());
    let mut p = Player::default();
    p.until_x = Some(end_x);                                // once: nothing of a bar past the end
    p.keep_segs = true;                                     // every event's time goes back to its position below
    p.start_at_with(&s, s.first_slot(), 0.0, t0, true);     // (slot 0 unless it is an ending for a later pass)
    let mut t = t0;
    while p.pos_at(t) < end_x + 1.0 { t += 0.01; p.schedule(&s, t); }
    let all = p.drain(f64::MAX);
    // times → positions (16ths from the start) → ticks: 480 a quarter, 120 a 16th
    let pos = |t: f64| p.pos_at(t);
    let in_song = |e: &crate::MidiEvent| pos(e.t) < end_x - 1e-6;
    // keep what starts inside the song, and the note-offs of those notes (even past the end). Each off
    // pairs with the oldest open on of its key, kept or not, so an off of a note past the end (the
    // player went on into the next bar) never ends a kept note early
    let mut on: Vec<((u8, u8), bool)> = vec![];
    let mut evs = vec![];
    for e in all {
        let k = (e.msg[0] & 15, e.msg[1]);
        if e.is_on() { let keep = in_song(&e); on.push((k, keep)); if keep { evs.push(e); } }
        else if e.is_note() { if let Some(i) = on.iter().position(|x| x.0 == k) { if on.remove(i).1 { evs.push(e); } } }
        else if in_song(&e) || (e.msg[0] & 0xF0 == 0xE0 && e.msg[1] == 0 && e.msg[2] == 64) { evs.push(e); }   // a bend back to the centre: always
    }
    fn vlq(out: &mut Vec<u8>, mut v: u32) {
        let mut b = vec![(v & 0x7f) as u8];
        v >>= 7;
        while v > 0 { b.push((v & 0x7f) as u8 | 0x80); v >>= 7; }
        out.extend(b.iter().rev());
    }
    let mut trk = vec![];
    // the tempo at the start, then each change (a tempo column's holds and ramps) as a tempo event, merged by tick
    let tempo = |bpm: f64| { let us = (60_000_000.0 / bpm.max(1.0)).round() as u32; [0xFF, 0x51, 0x03, (us >> 16) as u8, (us >> 8) as u8, us as u8] };
    let mut tempos: Vec<(u32, f64)> = vec![];      // (a bpm < 0: a new meter there, -beats)
    for (x, bpm) in p.tempo_changes() {
        if x >= end_x - 1e-6 { break; }
        let tick = (x.max(0.0) * 120.0).round() as u32;
        if tempos.last().is_some_and(|l| (l.1 - bpm).abs() < 1e-6) { continue; }
        if tempos.last().is_some_and(|l| l.0 == tick) { tempos.pop(); }
        tempos.push((tick, bpm));
    }
    if tempos.first().is_none_or(|f| f.0 > 0) { tempos.insert(0, (0, s.tempo_entering(0).bpm)); }
    trk.push(0x00); trk.extend(tempo(tempos[0].1));                                    // the tempo first
    // the meter at the start (4/4, 3/4 …), then each bar whose meter is another (2026-12-18, a meter per bar)
    let played = s.played();
    let first = played.first().map_or(s.beats_per_bar, |b| s.slot_beats(*b));
    trk.extend([0x00, 0xFF, 0x58, 0x04, first as u8, 0x02, 0x18, 0x08]);
    let (mut x, mut was) = (0, first);
    for b in played {
        let n = s.slot_beats(b);
        if n != was { tempos.push(((time_of(x) * 120.0).round() as u32, -(n as f64))); was = n; }
        x += s.slot_end(b);
    }
    tempos[1..].sort_by_key(|t| t.0);
    let tempo = |v: f64| -> Vec<u8> { if v < 0.0 { vec![0xFF, 0x58, 0x04, (-v) as u8, 0x02, 0x18, 0x08] } else { tempo(v).to_vec() } };
    let mut last = 0u32;
    let mut ti = tempos[1..].iter().peekable();
    for e in &evs {
        let tick = (pos(e.t).max(0.0) * 120.0).round() as u32;
        while let Some((tt, bpm)) = ti.next_if(|(tt, _)| *tt <= tick) {
            vlq(&mut trk, tt - last.min(*tt)); last = last.max(*tt); trk.extend(tempo(*bpm));
        }
        vlq(&mut trk, tick - last.min(tick));
        last = last.max(tick);
        trk.extend(e.msg);
    }
    for (tt, bpm) in ti { vlq(&mut trk, tt - last.min(*tt)); last = last.max(*tt); trk.extend(tempo(*bpm)); }
    trk.extend([0x00, 0xFF, 0x2F, 0x00]);
    let mut out = b"MThd".to_vec();
    out.extend([0, 0, 0, 6, 0, 0, 0, 1, 0x01, 0xE0]);
    out.extend(b"MTrk");
    out.extend((trk.len() as u32).to_be_bytes());
    out.extend(trk);
    out
}
