//! The multisamples in memory, shared by every `Synth` (the app has one, the plugin one per instance): a loader thread
//! reads what the songs ask for; the audio thread only borrows what is loaded (`get`: `try_lock`, no allocation, never
//! the last owner of a `Multi`, so it frees nothing). One unused for `KEEP_UNUSED` is let go, by the loader.

use super::Multi;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use noteline_core::multis::{State, View, WaveView, ZoneView};

/// A path the audio thread asks for, copied into a fixed buffer (no allocation there).
const PATH_MAX: usize = 1024;
const WANTS: usize = 17;
/// How long a multisample no channel plays stays loaded (s): stepping through the browser and back is instant.
const KEEP_UNUSED: f64 = 60.0;

struct Loaded { path: String, multi: Arc<Multi>, view: Arc<View>, idle_since: Option<std::time::Instant> }

struct Inner {
    root: PathBuf,
    loaded: Vec<Loaded>,
    /// asked for, not yet loaded (fixed buffers the audio thread writes into)
    wants: [(usize, [u8; PATH_MAX]); WANTS],
    loading: Option<String>,
    failed: Vec<Failed>,
}

fn bank() -> &'static Mutex<Inner> {
    static BANK: OnceLock<Mutex<Inner>> = OnceLock::new();
    BANK.get_or_init(|| Mutex::new(Inner {
        root: noteline_core::multis::root(&noteline_core::library::default_root()),
        loaded: vec![], wants: [(0, [0; PATH_MAX]); WANTS], loading: None, failed: vec![],
    }))
}

/// The folder the songs' paths are under (the shells: `<library>/Multisamples`).
pub fn set_root(root: PathBuf) {
    let mut b = bank().lock().unwrap_or_else(|e| e.into_inner());
    if b.root != root { b.root = root; b.failed.clear(); }
}

/// Start the loader (once; `Synth::new` calls it, before any audio).
pub fn start() {
    static STARTED: OnceLock<()> = OnceLock::new();
    STARTED.get_or_init(|| { let _ = std::thread::Builder::new().name("multisamples".into()).spawn(run); });
}

/// The audio thread: `path` if loaded; else it is asked for (and None). Allocates nothing; skips when the loader holds
/// the bank (the next block asks again).
pub fn get(path: &str) -> Option<Arc<Multi>> {
    let mut b = bank().try_lock().ok()?;
    if let Some(l) = b.loaded.iter().find(|l| l.path == path) { return Some(l.multi.clone()); }
    if b.failed.iter().any(|f| f.path == path) || b.loading.as_deref() == Some(path) || path.len() > PATH_MAX { return None; }
    if b.wants.iter().any(|(n, buf)| &buf[..*n] == path.as_bytes()) { return None; }
    if let Some(w) = b.wants.iter_mut().find(|(n, _)| *n == 0) { w.1[..path.len()].copy_from_slice(path.as_bytes()); w.0 = path.len(); }
    None
}

/// What the screen may know of `path` (the UI thread: waits for the bank).
pub fn state(path: &str) -> State {
    let b = bank().lock().unwrap_or_else(|e| e.into_inner());
    if let Some(l) = b.loaded.iter().find(|l| l.path == path) { return State::Ready(l.view.clone()); }
    if let Some(f) = b.failed.iter().find(|f| f.path == path) { return State::Failed(f.why.clone()); }
    if b.loading.as_deref() == Some(path) || b.wants.iter().any(|(n, buf)| &buf[..*n] == path.as_bytes()) { return State::Loading; }
    State::None
}

/// Load `path` now, on this thread (tests, examples, renders): it is then there for `get`.
pub fn load_now(path: &str) -> Result<Arc<Multi>, String> {
    let root = bank().lock().unwrap_or_else(|e| e.into_inner()).root.clone();
    if let Some(m) = bank().lock().unwrap_or_else(|e| e.into_inner()).loaded.iter().find(|l| l.path == path).map(|l| l.multi.clone()) { return Ok(m); }
    let m = Arc::new(super::load(&root.join(path))?);
    let view = Arc::new(view_of(&m));
    bank().lock().unwrap_or_else(|e| e.into_inner()).loaded.push(Loaded { path: path.to_string(), multi: m.clone(), view, idle_since: None });
    Ok(m)
}

/// One that couldn't be loaded, why, and its file and folder as they were then: once either changed (the pack was copied in, or
/// came back from the trash) it is tried again.
struct Failed { path: String, why: String, seen: Stamps }
type Stamps = [Option<std::time::SystemTime>; 2];
fn stamps(p: &std::path::Path) -> Stamps {
    let at = |p: &std::path::Path| std::fs::metadata(p).and_then(|m| m.modified()).ok();
    [at(p), p.parent().and_then(at)]
}

fn run() {
    let mut looked = std::time::Instant::now();
    loop {
        std::thread::sleep(std::time::Duration::from_millis(15));
        if looked.elapsed().as_secs_f64() > 0.5 {
            looked = std::time::Instant::now();
            let lock = || bank().lock().unwrap_or_else(|e| e.into_inner());
            let (root, failed): (_, Vec<(String, Stamps)>) = { let b = lock(); (b.root.clone(), b.failed.iter().map(|f| (f.path.clone(), f.seen)).collect()) };
            // (the disk asked with the bank free)
            let again: Vec<String> = failed.into_iter().filter(|(p, seen)| stamps(&root.join(p)) != *seen).map(|f| f.0).collect();
            if !again.is_empty() { lock().failed.retain(|f| !again.contains(&f.path)); }
        }
        let (want, root) = {
            let mut b = bank().lock().unwrap_or_else(|e| e.into_inner());
            // let go of what nothing has played for a while (the bank the last owner: dropped here, not on the audio thread)
            let now = std::time::Instant::now();
            for l in &mut b.loaded {
                if Arc::strong_count(&l.multi) > 1 { l.idle_since = None; } else if l.idle_since.is_none() { l.idle_since = Some(now); }
            }
            b.loaded.retain(|l| l.idle_since.is_none_or(|t| now.duration_since(t).as_secs_f64() < KEEP_UNUSED));
            let Some(i) = b.wants.iter().position(|(n, _)| *n > 0) else { continue };
            let (n, buf) = b.wants[i];
            b.wants[i].0 = 0;
            let p = String::from_utf8_lossy(&buf[..n]).into_owned();
            if b.loaded.iter().any(|l| l.path == p) { continue; }
            b.loading = Some(p.clone());
            (p, b.root.clone())
        };
        let seen = stamps(&root.join(&want));
        let got = super::load(&root.join(&want)).map(|m| { let v = view_of(&m); (Arc::new(m), Arc::new(v)) });
        let mut b = bank().lock().unwrap_or_else(|e| e.into_inner());
        b.loading = None;
        match got {
            Ok((multi, view)) => b.loaded.push(Loaded { path: want, multi, view, idle_since: None }),
            Err(e) => b.failed.push(Failed { path: want, why: e, seen }),
        }
    }
}

/// Peaks across a sample for its drawing.
const PEAKS: usize = 160;

/// The sample a zone draws (its loudest layer's first).
fn drawn(m: &Multi, z: usize) -> Option<&super::Slot> {
    m.zones.get(z)?.layers.iter().max_by(|a, b| a.vel.total_cmp(&b.vel))?.slots.first()
}

/// `n` (min, max) peaks of a sample (`take`) over frames [from, to) (each the mid of left and right), for the
/// screen's close-ups; not loaded: none. Off the audio thread.
pub fn peaks(path: &str, take: noteline_core::sound::Take, from: f64, to: f64, n: usize) -> Vec<(f32, f32)> {
    let m = { let b = bank().lock().unwrap_or_else(|e| e.into_inner()); b.loaded.iter().find(|l| l.path == path).map(|l| l.multi.clone()) };
    let Some(m) = m else { return vec![] };
    let s = match take.layer {
        None => drawn(&m, take.zone),
        Some(l) => m.zones.get(take.zone).and_then(|z| z.layers.get(l)).and_then(|l| l.slots.get(take.slot)),
    };
    let Some(s) = s else { return vec![] };
    let a = &s.audio;
    let to = to.min(a.frames() as f64);
    let w = ((to - from) / n.max(1) as f64).max(1e-9);
    (0..n).map(|k| {
        let (f0, f1) = (from + k as f64 * w, from + (k + 1) as f64 * w);
        let (i0, i1) = (f0.floor() as isize, (f1.ceil() as isize).max(f0.floor() as isize + 1));
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        for i in (i0..i1).step_by(((i1 - i0) / 256).max(1) as usize) { let (x, y) = a.at(i); let v = 0.5 * (x + y); lo = lo.min(v); hi = hi.max(v); }
        // fewer frames than peaks: between two frames
        if i1 - i0 <= 1 { let v = { let (x, y) = a.at(i0); let (p, q) = a.at(i0 + 1); let t = (f0 - i0 as f64) as f32; 0.5 * (x + y) * (1.0 - t) + 0.5 * (p + q) * t }; (lo, hi) = (v, v); }
        (lo, hi)
    }).collect()
}

/// The screen's picture of a multisample.
pub fn view_of(m: &Multi) -> View {
    let n = m.zones.len();
    let zones = m.zones.iter().enumerate().map(|(i, z)| ZoneView {
        lo: if i == 0 { 0 } else { z.pitch },
        hi: if i + 1 < n { m.zones[i + 1].pitch.saturating_sub(1) } else { 127 },
        center: z.center,
        layers: z.layers.iter().map(|l| (l.vel, l.slots.len(), l.slots.iter().any(|s| s.looping != super::LoopMode::Off))).collect(),
    }).collect();
    let waves = m.zones.iter().map(|z| {
        // the loudest layer: the highest velocity
        let Some(l) = z.layers.iter().max_by(|a, b| a.vel.total_cmp(&b.vel)) else { return WaveView::default() };
        let s = &l.slots[0];
        let a = &s.audio;
        let frames = a.frames().max(1);
        let peaks = (0..PEAKS).map(|k| {
            let (from, to) = (k * frames / PEAKS, ((k + 1) * frames / PEAKS).max(k * frames / PEAKS + 1));
            let (mut lo, mut hi) = (0.0f32, 0.0f32);
            for f in (from..to.min(frames)).step_by(((to - from) / 64).max(1)) { let (x, y) = a.at(f as isize); let v = 0.5 * (x + y); lo = lo.min(v); hi = hi.max(v); }
            (lo, hi)
        }).collect();
        let looped = (s.looping != super::LoopMode::Off).then(|| (s.loop_start as f32 / frames as f32, s.loop_end as f32 / frames as f32));
        let file_loop = (s.looping != super::LoopMode::Off).then_some((s.loop_start, s.loop_end, s.xfade));
        WaveView { peaks, secs: frames as f32 / a.rate as f32, looped, stereo: a.chans == 2, rate: a.rate, frames, file_loop }
    }).collect();
    View { name: m.name.clone(), zones, waves, samples: m.samples(), bytes: m.bytes }
}
