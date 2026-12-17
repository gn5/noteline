//! Multisamples (2026-11-28): Elektron Tonverk `.elmulti` instruments kept under `<library>/Multisamples`, one folder per
//! pack (any depth below it). The core lists them (`scan`) for the SOUNDS page's browser and keeps the song's choice as a
//! path relative to that folder (`Song.multis`); the engine (noteline-synth `multi`) reads and plays them and tells the
//! screen what it loaded (`Shapes.multi` → `State`).

use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The library's multisample folder.
pub const DIR: &str = "Multisamples";

pub fn root(library: &Path) -> PathBuf { library.join(DIR) }

/// One instrument on disk: its pack (the first folder under `DIR`), its name (the file's, without `.elmulti`) and its
/// path relative to `DIR` (what the song keeps).
#[derive(Clone, Debug, PartialEq)]
pub struct Entry { pub pack: String, pub name: String, pub rel: String }

/// Every `.elmulti` under `root`, by pack then name (natural order); hidden folders skipped.
pub fn scan(root: &Path) -> Vec<Entry> {
    fn walk(dir: &Path, rel: &str, out: &mut Vec<Entry>, depth: usize) {
        let Ok(rd) = std::fs::read_dir(dir) else { return };
        for e in rd.flatten() {
            let name = e.file_name().to_string_lossy().into_owned();
            if name.starts_with('.') { continue; }
            let r = if rel.is_empty() { name.clone() } else { format!("{rel}/{name}") };
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_dir() && depth < 6 { walk(&e.path(), &r, out, depth + 1); }
            else if ft.is_file() && name.to_ascii_lowercase().ends_with(".elmulti") {
                let pack = if r.contains('/') { r.split('/').next().unwrap_or("").to_string() } else { "loose".to_string() };
                out.push(Entry { pack, name: name[..name.len() - 8].to_string(), rel: r });
            }
        }
    }
    let (old, new) = (root.join(OLD_TRASH), root.join(TRASH));
    if old.is_dir() && !new.exists() { let _ = std::fs::rename(&old, &new); }
    let mut out = vec![];
    walk(root, "", &mut out, 0);
    // your own first: Captured, then the Trash under it, then the packs A–Z
    let rank = |p: &str| match p { crate::capture::DIR => 0, TRASH => 1, _ => 2 };
    out.sort_by(|a, b| rank(&a.pack).cmp(&rank(&b.pack)).then_with(|| crate::library::natural_cmp(&a.pack, &b.pack)).then_with(|| crate::library::natural_cmp(&a.name, &b.name)));
    out
}

/// The packs in `list`'s order, each with the index of its first instrument.
pub fn packs(list: &[Entry]) -> Vec<(&str, usize)> {
    let mut out: Vec<(&str, usize)> = vec![];
    for (i, e) in list.iter().enumerate() { if out.last().is_none_or(|(p, _)| *p != e.pack) { out.push((&e.pack, i)); } }
    out
}

/// One key zone as the screen draws it: its keys (`lo..=hi`), the key its samples were recorded at, and per velocity
/// layer its velocity (0..1), how many samples take turns and whether they loop.
#[derive(Clone, Debug, PartialEq)]
pub struct ZoneView { pub lo: u8, pub hi: u8, pub center: f32, pub layers: Vec<(f32, usize, bool)> }

/// One sample's outline for the waveform drawing: `peaks` min / max pairs across it, its length (s), the loop as
/// fractions of it.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct WaveView { pub peaks: Vec<(f32, f32)>, pub secs: f32, pub looped: Option<(f32, f32)>, pub stereo: bool, pub rate: u32,
    /// its length in frames, and the file's loop (start, end, crossfade; frames)
    pub frames: usize, pub file_loop: Option<(usize, usize, usize)> }

/// What the engine loaded: the name in the file, its zones, each zone's loudest layer's first sample outlined (by zone),
/// how many samples and how much memory.
#[derive(Clone, Debug, PartialEq)]
pub struct View { pub name: String, pub zones: Vec<ZoneView>, pub waves: Vec<WaveView>, pub samples: usize, pub bytes: usize }

/// LOOP's choices (`SMP_LOOPS` in the engine): as the file says, never, the file's and on past the release, always.
pub const LOOP_FILE: u8 = 0;
pub const LOOP_OFF: u8 = 1;
pub const LOOP_HOLD: u8 = 2;
pub const LOOP_ON: u8 = 3;

/// What SAMPLE / LOOP / PLAY set of a sample's part and loop (fractions: start, end of its length; mov, len of the
/// loop's length, xfade of its crossfade).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PartSet { pub start: f32, pub end: f32, pub looping: u8, pub mov: f32, pub len: f32, pub xfade: f32, pub reverse: bool }
pub const PART_PLAIN: PartSet = PartSet { start: 0.0, end: 1.0, looping: LOOP_FILE, mov: 0.0, len: 1.0, xfade: 1.0, reverse: false };

/// A sample's part [begin, stop) and loop [ls, le) with its crossfade `xf` (frames; `loops` false: none).
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Part { pub begin: f64, pub stop: f64, pub ls: f64, pub le: f64, pub xf: f64, pub loops: bool }

/// XFADE up to here is times the file's crossfade; from here to `XFADE_MAX` on to half the loop.
pub const XFADE_OWN: f64 = 4.0;
pub const XFADE_MAX: f64 = 10.0;

/// The part and loop of a sample `frames` long at `rate`, its file's loop `file` (start, end, crossfade), under `s`.
/// `snap(at, moved)` may move a point the settings moved (the engine: onto a zero crossing; the screen: nowhere). The
/// loop: the file's (a file without one, LOOP on: the part's second half) moved by `mov`, `len` times as long, inside
/// the part and at least 2 ms; the crossfade `xfade` × the file's (none: 5 % of the loop), reading before the loop's
/// start (reverse: past its end) and at most half the loop; past `XFADE_OWN` it goes on from there to half the loop at
/// `XFADE_MAX`, whatever the file's (a pad held for minutes: 2026-12-16). One rule for the engine and the drawings.
pub fn part(frames: f64, rate: u32, file: Option<(f64, f64, f64)>, s: &PartSet, snap: &mut dyn FnMut(f64, bool) -> f64) -> Part {
    let frames = frames.max(2.0);
    let (a, e) = (s.start.clamp(0.0, 0.99) as f64, s.end.clamp(0.01, 1.0) as f64);
    let e = if e > a + 0.005 { e } else { (a + 0.01).min(1.0) };
    let begin = snap(a * frames, a > 0.0).clamp(0.0, frames - 1.0);
    let stop = snap(e * frames, e < 1.0).clamp(begin + 1.0, frames);
    let file = file.filter(|f| f.1 > f.0);
    let loops = match s.looping { LOOP_OFF => false, LOOP_ON => true, _ => file.is_some() };
    if !loops { return Part { begin, stop, ..Part::default() }; }
    let (fs, fe, fx) = file.unwrap_or(((begin + stop) / 2.0, stop, 0.0));
    let moved = s.mov != 0.0 || s.len != 1.0;
    let ln = (fe - fs).max(2.0);
    let min = (rate as f64 * 0.002).max(2.0);
    let ls = (fs + s.mov as f64 * ln).clamp(begin, (stop - min).max(begin));
    let le = (ls + ln * s.len as f64).clamp(ls + min, stop);
    let (ls, le) = (snap(ls, moved).max(begin), snap(le, moved).min(stop));
    let le = if le - ls < min { (ls + min).min(stop) } else { le };
    let base = if fx > 0.0 { fx } else { 0.05 * ln };
    let room = if s.reverse { stop - le } else { ls - begin };
    let (x, half) = (s.xfade as f64, (le - ls) / 2.0);
    let own = base * x.min(XFADE_OWN);
    let want = if x > XFADE_OWN { let a = own.min(half); a + (half - a) * ((x - XFADE_OWN) / (XFADE_MAX - XFADE_OWN)).min(1.0) } else { own };
    let xf = want.min(room).min(half).max(0.0);
    Part { begin, stop, ls, le, xf, loops: true }
}

/// Where a multisample stands in the engine.
#[derive(Clone, Debug, PartialEq)]
pub enum State { None, Loading, Failed(String), Ready(Arc<View>) }

/// The name a path shows: the file's, without its folders and `.elmulti`.
pub fn short_name(rel: &str) -> &str {
    let f = rel.rsplit('/').next().unwrap_or(rel);
    f.strip_suffix(".elmulti").unwrap_or(f)
}

/// Where instruments taken out of the library go, beside the packs (listed as a pack, under Captured): nothing is ever
/// deleted. `OLD_TRASH`: its first name (2026-11-28, hidden), moved to it by `scan`.
pub const TRASH: &str = "Trash";
const OLD_TRASH: &str = ".trash";

/// Is instrument `rel` in the trash?
pub fn in_trash(rel: &str) -> bool { rel.split('/').next() == Some(TRASH) }

/// What moving instrument `rel` to the trash takes: its folder when the `.elmulti` is alone in it (with its samples; not a
/// pack's own top folder holding others), else the `.elmulti` file only.
pub fn trash_target(root: &Path, rel: &str) -> PathBuf {
    let file = root.join(rel);
    let Some(dir) = file.parent().filter(|d| *d != root) else { return file };
    let others = std::fs::read_dir(dir).map(|rd| rd.flatten().filter(|e| {
        let n = e.file_name().to_string_lossy().to_ascii_lowercase();
        e.path() != file && (n.ends_with(".elmulti") || e.file_type().is_ok_and(|t| t.is_dir()) && !n.starts_with('.'))
    }).count()).unwrap_or(1);
    if others == 0 { dir.to_path_buf() } else { file }
}

/// Move instrument `rel` (its folder, or its file: `trash_target`) into `<root>/.trash`, keeping where it was under it
/// ("Captured/LEAD saw lead" → ".trash/Captured/LEAD saw lead"; "… 2" when that is taken). Never deletes anything.
pub fn trash(root: &Path, rel: &str) -> std::io::Result<PathBuf> {
    if in_trash(rel) { return Err(std::io::Error::other("already in the trash")); }
    let from = trash_target(root, rel);
    let inner = from.strip_prefix(root).map_err(|_| std::io::Error::other("not in the library"))?;
    let bin = root.join(TRASH);
    let mut to = bin.join(inner);
    if let Some(p) = to.parent() { std::fs::create_dir_all(p)?; }
    to = free(to);
    std::fs::rename(&from, &to)?;
    Ok(to)
}


/// Is there a sample (WAV, FLAC) in `dir`, at any depth? (A trashed folder holding its samples, not just a map.)
fn has_audio(dir: &Path) -> bool {
    std::fs::read_dir(dir).map(|rd| rd.flatten().any(|e| {
        let n = e.file_name().to_string_lossy().to_ascii_lowercase();
        n.ends_with(".wav") || n.ends_with(".flac") || e.file_type().is_ok_and(|t| t.is_dir()) && has_audio(&e.path())
    })).unwrap_or(false)
}

/// Where restoring trashed instrument `rel` takes what: its folder (with its samples) into the top level of Captured
/// ("Trash/Captured/Bad take" → "Captured/Bad take", "… 2" when taken); a map trashed alone (its samples stayed where
/// they were) back to where it was, else into Captured. (from, to); None if `rel` isn't in the trash.
pub fn restore_target(root: &Path, rel: &str) -> Option<(PathBuf, PathBuf)> {
    if !in_trash(rel) { return None; }
    let from = trash_target(root, rel);
    let name = from.file_name()?.to_string_lossy().into_owned();
    let captured = root.join(crate::capture::DIR);
    let to = if from.is_dir() && has_audio(&from) { captured.join(&name) } else {
        let file = root.join(rel);
        let back = root.join(rel.split_once('/')?.1);
        let from_file = file.clone();
        return Some((from_file, if back.parent().is_some_and(|p| p.is_dir()) { free(back) } else { free(captured.join(file.file_name()?)) }));
    };
    Some((from, free(to)))
}

/// `p`, or "name 2", "name 3" … beside it when it is taken.
fn free(p: PathBuf) -> PathBuf {
    let (stem, ext) = (p.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default(),
                       p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default());
    let mut to = p.clone();
    let mut i = 2;
    while to.exists() { to.set_file_name(format!("{stem} {i}{ext}")); i += 1; }
    to
}

/// Take trashed instrument `rel` out of the trash (`restore_target`); the path it is at now (relative to `root`).
pub fn restore(root: &Path, rel: &str) -> std::io::Result<String> {
    let (from, to) = restore_target(root, rel).ok_or_else(|| std::io::Error::other("not in the trash"))?;
    if let Some(p) = to.parent() { std::fs::create_dir_all(p)?; }
    let folder = from.is_dir();
    std::fs::rename(&from, &to)?;
    // the instrument's map where it is now
    let file = root.join(rel);
    let now = if folder { to.join(file.strip_prefix(&from).unwrap_or(file.as_path())) } else { to };
    Ok(now.strip_prefix(root).map_or(String::new(), |p| p.to_string_lossy().into_owned()))
}

#[cfg(test)]
mod tests {
    #[test]
    fn scans_packs_and_names_in_order() {
        let root = std::env::temp_dir().join(format!("tracker-multis-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for p in ["B pack/Inst 10/x.elmulti", "B pack/Inst 2/y.elmulti", "A pack/deep/er/z.elmulti", ".hidden/h.elmulti", "B pack/not.wav"] {
            let f = root.join(p);
            std::fs::create_dir_all(f.parent().unwrap()).unwrap();
            std::fs::write(f, "").unwrap();
        }
        let l = super::scan(&root);
        let names: Vec<_> = l.iter().map(|e| (e.pack.as_str(), e.name.as_str())).collect();
        assert_eq!(names, [("A pack", "z"), ("B pack", "x"), ("B pack", "y")]);
        assert_eq!(l[0].rel, "A pack/deep/er/z.elmulti");
        assert_eq!(super::packs(&l), [("A pack", 0), ("B pack", 1)]);
        assert_eq!(super::short_name(&l[0].rel), "z");
        std::fs::remove_dir_all(&root).unwrap();
    }
}
