//! The standard stress test (2026-12-28; `hard/mod.rs` has the conditions and the songs): every song under a tempo ramp, high
//! latency, a busy app, an audio restart, a very long song and a host, each alone and all of them together. Every note has to
//! be heard once, on time and for its length, the playhead and the page show what is heard, nothing hangs, and the audio
//! thread never goes to the heap.
//!
//! `SEEDS=50 cargo test --release -p noteline-core --test stress_play` for a long run (each seed plays all 64 combinations);
//! `HARD=5 SEED=3 …` for one of them, `TRACE=1` with it (and `-- --nocapture`) prints what each block handed out, `KEY="3 36"` one key's notes, wanted and got.
mod hard;
use hard::*;

fn one(bits: usize, seed: u64, secs: f64) -> (f64, Vec<String>) {
    let h = Hard::of(bits);
    let mut run = Run::new(Piece::new(seed, h, secs), seed * 64 + bits as u64);
    run.play(secs, |_| {});
    run.check();
    (run.most_late, run.problems)
}

#[test]
fn every_song_under_every_condition() {
    let get = |k: &str| std::env::var(k).ok().and_then(|s| s.parse::<u64>().ok());
    let seeds = match get("SEED") { Some(s) => s..s + 1, None => 0..get("SEEDS").unwrap_or(2) };
    let all = match get("HARD") { Some(b) => b as usize..b as usize + 1, None => 0..Hard::ALL };
    let secs = get("SECS").unwrap_or(9) as f64;
    let (mut bad, mut runs, mut off) = (vec![], 0, 0.0f64);
    for seed in seeds {
        for bits in all.clone() {
            let (late, p) = one(bits, seed, secs);
            runs += 1; off = off.max(late);
            if !p.is_empty() { bad.push(format!("HARD={bits} SEED={seed} ({}): {} problems\n  {}", Hard::of(bits).name(), p.len(), p[..p.len().min(get("SHOW").unwrap_or(6) as usize)].join("\n  "))); }
        }
    }
    println!("{runs} runs, the furthest off {:.3} ms", off * 1000.0);
    assert!(bad.is_empty(), "{} of {runs} went wrong:\n{}", bad.len(), bad[..bad.len().min(get("LIST").unwrap_or(12) as usize)].join("\n"));
}
