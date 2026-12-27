//! What STEPS WAIT / LEAPS WAIT / WHILE MOVING (`leaps`) would do to a recording of a wind controller: the notes as they came
//! (NOTELINE_NOTES=file with the app) through the real rule. A note is a real one when it lasts `REAL` ms (45).
//! `cargo run --release -p noteline-core --example waits_replay -- notes.txt [step,leap,moving …]`
use noteline_core::leaps::{Leaps, Waits};

fn main() {
    let mut args = std::env::args().skip(1);
    let text = std::fs::read_to_string(args.next().expect("a file of notes")).expect("can't read it");
    let real_ms: f64 = std::env::var("REAL").ok().and_then(|s| s.parse().ok()).unwrap_or(45.0);
    // (s, on, note)
    let came: Vec<(f64, bool, u8)> = text.lines().filter_map(|l| {
        let w: Vec<&str> = l.split(' ').collect();
        (w.len() > 5 && w[0] == "0" && w[1] == "came").then(|| Some((w[2].parse::<f64>().ok()? / 1000.0, w[3] == "on", w[4].parse().ok()?)))?
    }).collect();
    let ons: Vec<(f64, u8)> = came.iter().filter(|c| c.1).map(|c| (c.0, c.2)).collect();
    let until = |i: usize| ons.get(i + 1).map_or(f64::INFINITY, |n| n.0);
    let real: Vec<(f64, u8)> = ons.iter().enumerate().filter(|(i, n)| (until(*i) - n.0) * 1000.0 >= real_ms).map(|(_, n)| *n).collect();
    println!("{} real notes, {} half way", real.len(), ons.len() - real.len());
    let mut sets: Vec<[f64; 3]> = args.filter_map(|a| <[f64; 3]>::try_from(a.split(',').filter_map(|x| x.parse().ok()).collect::<Vec<f64>>()).ok()).collect();
    if sets.is_empty() {
        sets = [[0, 0, 0], [4, 8, 0], [8, 12, 0], [15, 15, 0], [15, 20, 0], [20, 20, 0], [0, 0, 25], [0, 15, 25], [4, 12, 25], [8, 12, 20], [8, 12, 25], [8, 15, 20], [8, 15, 25], [8, 15, 30], [10, 15, 25], [8, 20, 25], [8, 20, 30], [15, 15, 25], [15, 20, 30]].map(|s| s.map(f64::from)).to_vec();
    }
    println!("steps leaps moving | half way heard, real ones lost | ms late: half the notes, average, 95 %");
    for [step, leap, moving] in sets {
        let w = Waits { step: step / 1000.0, leap: leap / 1000.0, moving: moving / 1000.0 };
        let (mut l, mut played) = (Leaps::default(), vec![]);
        let mut out = |t: f64, m: [u8; 3]| if m[0] & 0xF0 == 0x90 && m[2] > 0 { played.push((t, m[1])); };
        for (t, on, n) in &came { l.hear(*t, [if *on { 0x90 } else { 0x80 }, *n, 127], w, &mut out); }
        l.run(1e9, w, &mut out);
        let (mut left, mut late, mut half) = (real.clone(), vec![], 0);
        for (t, n) in &played {
            match left.iter().position(|r| r.1 == *n && *t >= r.0 - 1e-4 && *t < r.0 + 0.11) { Some(i) => late.push((t - left.remove(i).0) * 1000.0), None => half += 1 }
        }
        late.sort_by(f64::total_cmp);
        let at = |p: f64| late.get((late.len() as f64 * p) as usize).copied().unwrap_or(0.0);
        println!("{step:5} {leap:5} {moving:6} | {half:3} {:3} | {:4.1} {:4.1} {:4.1}", left.len(), at(0.5), late.iter().sum::<f64>() / late.len().max(1) as f64, at(0.95));
    }
}
