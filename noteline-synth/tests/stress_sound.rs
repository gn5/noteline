//! The standard stress test through the built-in sounds (2026-12-28; `noteline-core/tests/hard/mod.rs`: tempo ramps, high latency,
//! a busy app, an audio restart, a very long song, a host): what comes out are numbers, never far past full scale, the audio
//! thread never goes to the heap, and once the song is stopped it all dies away: no voice hangs.
//!
//! `SEEDS=20 cargo test --release -p noteline-synth --test stress_sound` for a long run (each seed: all 64 combinations).
#[path = "../../noteline-core/tests/hard/mod.rs"]
mod hard;
use hard::*;
use noteline_synth::{Beside, Synth};

const MAX: usize = 1024;

fn one(bits: usize, seed: u64, secs: f64) -> Vec<String> {
    let mut piece = Piece::new(seed, Hard::of(bits), secs);
    // each channel a sound of its own (every one but the multisamples), a few plain MIDI
    let mut r = Rng::new(seed * 64 + bits as u64 + 5);
    let sounds: Vec<u8> = (0..16).map(|_| r.one(&[0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 13])).collect();
    for t in &mut piece.song.tracks { t.sound = sounds[t.ch as usize & 15]; }
    let mut run = Run::new(piece, seed * 64 + bits as u64);
    (run.app.shell.sound_on, run.app.shell.sound_params) = (true, noteline_synth::params);
    let (mut synth, mut beside) = (Synth::new(SR as f32), Beside::new(SR as f32, MAX));
    let (mut l, mut r, mut evs) = (vec![0.0f32; MAX], vec![0.0f32; MAX], Vec::with_capacity(8192));
    let (mut bad, mut n, mut loud) = (vec![], 0, 0.0f32);
    run.play(secs, |b| {
        if b.fresh && n > 0 { (synth, beside) = (Synth::new(SR as f32), Beside::new(SR as f32, MAX)); }
        n += 1;
        let at = |t: f64| (((t - b.t0) * SR).round().max(0.0) as usize).min(b.n - 1);
        // (as the shells do it: a busy app leaves the sounds on what they followed last)
        let went = heap(|| {
            if let Some(a) = b.app { let bpm = a.player.bpm_at(&a.song, b.t0); synth.follow_at(&a.song, bpm); beside.follow(a.rhythm_song(), bpm); }
            evs.clear();
            for (e, _) in b.here { evs.push((at(e.t), e.msg)); }
            beside.take(b.rhythm.iter(), b.t0, b.n);
            synth.render_events_rigs(&mut l[..b.n], &mut r[..b.n], &evs, None, None, beside.play(b.n));
        });
        if went > 0 && n > 60 { bad.push(format!("{went} trips to the heap in block {n}")); }
        let peak = l[..b.n].iter().chain(&r[..b.n]).fold(0.0f32, |a, x| if x.is_finite() { a.max(x.abs()) } else { f32::INFINITY });
        if peak > 4.0 { bad.push(format!("block {n} peaks at {peak}")); }
        loud = loud.max(peak);
    });
    if loud < 0.01 && sounds.iter().any(|s| *s != 0) { bad.push(format!("nothing heard ({loud})")); }
    let mut left = 30.0;
    while synth.busy() && left > 0.0 { synth.render(&mut l, &mut r); left -= MAX as f64 / SR; }
    if left <= 0.0 { bad.push("still sounding 30 s after it stopped".into()); }
    bad
}

#[test]
fn the_sounds_under_every_condition() {
    let get = |k: &str| std::env::var(k).ok().and_then(|s| s.parse::<u64>().ok());
    // (the normal run: each condition alone, all of them together with and without a host)
    let few: Vec<usize> = vec![0, 1, 2, 4, 8, 16, 32, 31, 63];
    let all: Vec<usize> = match get("HARD") { Some(b) => vec![b as usize], None if get("SEEDS").is_some() => (0..Hard::ALL).collect(), None => few };
    let seeds = match get("SEED") { Some(s) => s..s + 1, None => 0..get("SEEDS").unwrap_or(1) };
    let secs = get("SECS").unwrap_or(5) as f64;
    // (four at a time: a synth plays 15 channels in each)
    let runs: Vec<(usize, u64)> = seeds.flat_map(|s| all.iter().map(move |b| (*b, s))).collect();
    let bad: Vec<String> = std::thread::scope(|sc| {
        let hs: Vec<_> = (0..4).map(|k| { let runs = &runs; sc.spawn(move || runs.iter().skip(k).step_by(4).filter_map(|(b, s)| {
            let p = one(*b, *s, secs);
            (!p.is_empty()).then(|| format!("HARD={b} SEED={s} ({}): {}", Hard::of(*b).name(), p[..p.len().min(4)].join("; ")))
        }).collect::<Vec<_>>()) }).collect();
        hs.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    assert!(bad.is_empty(), "{} of {} went wrong:\n{}", bad.len(), runs.len(), bad[..bad.len().min(12)].join("\n"));
}
