//! Reads every multisample under the library's Multisamples folder (or ROOT=dir) and says what it found: zones, layers,
//! samples, loops, memory, how long it took; CHECK_FLAC=1 also decodes each FLAC with macOS's `afconvert` and compares
//! the samples with this crate's decoder.
//!
//!     cargo run --release -p noteline-synth --example multi_check

use std::path::PathBuf;

fn main() {
    let root = std::env::var_os("ROOT").map(PathBuf::from).unwrap_or_else(|| noteline_core::multis::root(&home_library()));
    let list = noteline_core::multis::scan(&root);
    println!("{} instruments under {}", list.len(), root.display());
    let (mut ok, mut bad, mut bytes) = (0, 0, 0usize);
    let t0 = std::time::Instant::now();
    for e in &list {
        let t = std::time::Instant::now();
        match noteline_synth::multi::load(&root.join(&e.rel)) {
            Ok(m) => {
                ok += 1;
                bytes += m.bytes;
                let layers: usize = m.zones.iter().map(|z| z.layers.len()).sum();
                let loops = m.zones.iter().flat_map(|z| &z.layers).flat_map(|l| &l.slots).filter(|s| s.looping != noteline_synth::multi::LoopMode::Off).count();
                println!("  {:<28} {:<26} {:>3} zones {:>3} layers {:>4} samples {:>4} looped {:>6.1} MB {:>5} ms",
                    e.pack, e.name, m.zones.len(), layers, m.samples(), loops, m.bytes as f64 / 1e6, t.elapsed().as_millis());
            }
            Err(err) => { bad += 1; println!("  {} / {}: {err}", e.pack, e.name); }
        }
    }
    println!("{ok} read, {bad} not, {:.0} MB in memory, {:.1} s", bytes as f64 / 1e6, t0.elapsed().as_secs_f64());
    if std::env::var_os("CHECK_FLAC").is_some() { check_flac(&root); }
}

/// The real library (cargo sets NOTELINE_LIBRARY to a test folder for everything it runs).
fn home_library() -> PathBuf { PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join("Documents").join("Noteline") }

fn check_flac(root: &std::path::Path) {
    let mut files = vec![];
    fn walk(d: &std::path::Path, out: &mut Vec<PathBuf>) {
        for e in std::fs::read_dir(d).into_iter().flatten().flatten() {
            let p = e.path();
            if p.is_dir() { walk(&p, out) } else if p.extension().is_some_and(|x| x == "flac") { out.push(p) }
        }
    }
    walk(root, &mut files);
    let tmp = std::env::temp_dir().join("tracker-flac-check.wav");
    let (mut same, mut worst) = (0, 0f32);
    for f in &files {
        let ours = noteline_synth::multi::read_audio(f).expect("ours");
        let st = std::process::Command::new("afconvert").args(["-f", "WAVE", "-d", "LEF32"]).arg(f).arg(&tmp).status().expect("afconvert");
        assert!(st.success());
        let theirs = noteline_synth::multi::read_audio(&tmp).expect("theirs");
        assert_eq!((ours.chans, ours.rate), (theirs.chans, theirs.rate), "{}", f.display());
        assert_eq!(ours.frames(), theirs.frames(), "{}", f.display());
        let d = ours.data.iter().zip(&theirs.data).map(|(a, b)| (a - b).abs()).fold(0.0, f32::max);
        worst = worst.max(d);
        if d < 1e-6 { same += 1; } else { println!("  differs by {d}: {}", f.display()); }
    }
    let _ = std::fs::remove_file(&tmp);
    println!("FLAC: {same} of {} decoded the same as afconvert (worst difference {worst})", files.len());
}
