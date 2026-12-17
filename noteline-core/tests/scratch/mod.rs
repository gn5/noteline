//! A songs folder for a test that saves (random keys reach the files page): inside target/, empty the first time the
//! test program asks for it, so nothing piles up from run to run (2026-12-15: one such folder held 1,500 files and its
//! test took three and a half minutes instead of a second) and a seed finds the same files every time.
use std::collections::BTreeSet;
use std::path::PathBuf;
use std::sync::Mutex;

static EMPTIED: Mutex<BTreeSet<String>> = Mutex::new(BTreeSet::new());

pub fn scratch(name: &str) -> PathBuf {
    let dir = PathBuf::from(env!("CARGO_TARGET_TMPDIR")).join(name);
    // (a test that failed while holding the lock: the set is still good)
    let mut emptied = EMPTIED.lock().unwrap_or_else(|e| e.into_inner());
    if emptied.insert(name.to_string()) { let _ = std::fs::remove_dir_all(&dir); }
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
