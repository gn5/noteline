//! A wind controller blown softly, and over its whole range (2026-12-23, Guillaume: "hard to get smooth sound at low volume",
//! "too dark, i want a piano like quality across the whole octave range").
use noteline_core::model::{Song, SOUNDS};
use noteline_core::sound::Fmt;
use noteline_synth::{params, Synth};

const SR: f32 = 48000.0;
fn names() -> &'static [&'static str] { let Fmt::Pick(n) = params("wind", 0)[0].fmt else { panic!() }; n }
fn synth(p: usize) -> Synth {
    let mut song = Song::demo();
    for t in &mut song.tracks { t.sound = 0; }
    (song.tracks[0].sound, song.tracks[0].ch) = (SOUNDS.iter().position(|s| *s == "wind").unwrap() as u8, 0);
    song.sound_set.clear();
    if p > 0 { song.sound_set.insert((0, "wind.preset".into()), p as f32); }
    let mut s = Synth::new(SR);
    s.follow(&song);
    s
}
fn play(s: &mut Synth, secs: f32) -> Vec<f32> {
    let n = (secs * SR) as usize;
    let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
    s.render(&mut l, &mut r);
    l.iter().zip(&r).map(|(a, b)| (a + b) / 2.0).collect()
}
fn db(x: &[f32]) -> f32 { 10.0 * (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).max(1e-12).log10() }
/// The level of `f` in `x`, dB.
fn at(x: &[f32], f: f32) -> f32 {
    let (mut a, mut b) = (0.0f64, 0.0f64);
    for (i, v) in x.iter().enumerate() { let (h, w) = (0.5 - 0.5 * (std::f64::consts::TAU * i as f64 / x.len() as f64).cos(), std::f64::consts::TAU * i as f64 * (f / SR) as f64); a += *v as f64 * h * w.cos(); b += *v as f64 * h * w.sin(); }
    10.0 * ((a * a + b * b) as f32).max(1e-12).log10()
}

/// A quiet breath trembles by a step or two: that isn't heard as a flutter in the tone.
#[test]
fn a_trembling_soft_breath_stays_smooth() {
    let mut s = synth(0);
    s.midi([0xB0, 2, 24]);
    s.midi([0x90, 57, 127]);
    play(&mut s, 0.3);
    let mut x = vec![];
    let mut seed = 7u32;
    for _ in 0..200 {       // 2 s, a new value every 10 ms
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        s.midi([0xB0, 2, 22 + (seed >> 24) as u8 % 5]);
        x.extend(play(&mut s, 0.01));
    }
    // the sixth harmonic, 40 ms at a time: how much it wanders
    let h: Vec<f32> = x.as_chunks::<1920>().0.iter().map(|w| at(w, 220.0 * 6.0)).collect();
    let mean = h.iter().sum::<f32>() / h.len() as f32;
    let off = (h.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / h.len() as f32).sqrt();
    println!("the sixth harmonic wanders by {off:.2} dB");
    assert!(off < 0.35, "{off}");
}

/// From a soft breath to a middling one the tone opens a little at a time: most of it isn't in the first third.
#[test]
fn the_soft_third_doesnt_change_the_tone_more_than_the_rest() {
    let mut s = synth(0);
    s.midi([0xB0, 2, 16]);
    s.midi([0x90, 69, 127]);
    let mut of = |cc: u8| { s.midi([0xB0, 2, cc]); let x = play(&mut s, 0.5); let w = &x[14400..]; at(w, 440.0 * 5.0) - at(w, 440.0) };
    let (a, b, c) = (of(16), of(48), of(112));
    println!("fifth harmonic under the first: {a:.1} {b:.1} {c:.1} dB");
    assert!(b - a < 6.0 && c > a, "{a} {b} {c}");
}

/// A soft note comes from nothing, and a big breath is still there at once.
#[test]
fn soft_notes_start_from_nothing_and_loud_ones_at_once() {
    let mut s = synth(0);
    s.midi([0xB0, 2, 2]);
    s.midi([0x90, 57, 127]);
    let first = db(&play(&mut s, 0.1)[2400..]);
    s.midi([0xB0, 2, 30]);
    let held = db(&play(&mut s, 0.4)[9600..]);
    println!("starts {:.1} dB under a soft note held", held - first);
    assert!(held - first > 14.0, "{first} {held}");
    let mut s = synth(0);
    s.midi([0xB0, 2, 2]);
    s.midi([0x90, 57, 127]);
    s.midi([0xB0, 2, 110]);
    let x = play(&mut s, 0.5);
    let (early, late) = (db(&x[960..1920]), db(&x[14400..]));
    println!("20 to 40 ms after a hard breath: {:.1} dB under what it comes to", late - early);
    assert!(late - early < 2.0, "{early} {late}");
}

/// Every sound, blown softly and hard, from A2 to A6: none of the high notes sinks away, as they did (30 dB and more).
#[test]
fn every_sound_holds_its_level_over_the_range() {
    let all: Vec<usize> = (0..names().len()).collect();
    let bad: Vec<String> = std::thread::scope(|t| all.chunks(all.len().div_ceil(4)).map(|part| t.spawn(move || {
        let mut bad = vec![];
        for p in part { for cc in [40u8, 100] {
            let lv: Vec<f32> = [45u8, 57, 69, 81, 93].iter().map(|k| { let mut s = synth(*p); s.midi([0xB0, 2, cc]); s.midi([0x90, *k, 127]); db(&play(&mut s, 0.6)[14400..]) }).collect();
            let (lo, hi) = (lv.iter().fold(99.0f32, |a, b| a.min(*b)), lv.iter().fold(-99.0f32, |a, b| a.max(*b)));
            if hi - lo > 15.0 { bad.push(format!("{} at {cc}: {lv:.0?}", names()[*p])); }
        } }
        bad
    })).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().unwrap()).collect());
    assert!(bad.is_empty(), "{} of them:\n{}", bad.len(), bad.join("\n"));
}

/// The harmonics of a held note under its first, dB (the left and the right summed), at a breath of `cc`.
fn harmonics(name: &str, key: u8, cc: u8, n: usize) -> Vec<f32> {
    let mut s = synth(names().iter().position(|x| *x == name).unwrap());
    s.midi([0xB0, 2, cc]);
    s.midi([0x90, key, 127]);
    let x = play(&mut s, 1.2);
    let (w, f) = (&x[24000..], 440.0 * 2f32.powf((key as f32 - 69.0) / 12.0));
    let h: Vec<f32> = (1..=n).map(|k| at(w, f * k as f32)).collect();
    h.iter().map(|v| v - h[0]).collect()
}

/// "hollow lead" against the guitar of the recording it is made after (measured note by note, 2026-12-23): rich under 1.2 kHz,
/// then 12 dB and more less, so a high note is nearly pure; the same at a soft breath as at a full one.
#[test]
fn hollow_lead_has_the_recorded_guitars_harmonics() {
    // what the recording has at the notes nearest to these: C4, A4, C#5, F#5
    let of: [(u8, &[f32]); 4] = [(60, &[0.0, -7.0, -5.0, -6.0, -21.0, -23.0, -27.0, -28.0]), (69, &[0.0, 0.0, -16.0, -21.0, -22.0, -26.0, -28.0, -33.0]),
        (73, &[0.0, -14.0, -24.0, -24.0, -27.0, -32.0]), (78, &[0.0, -21.0, -28.0, -29.0, -37.0])];
    for (key, want) in of { for cc in [40, 100] {
        let got = harmonics("hollow lead", key, cc, want.len());
        let off = (got.iter().zip(want).skip(1).map(|(a, b)| (a - b).powi(2)).sum::<f32>() / (want.len() - 1) as f32).sqrt();
        println!("{key} at {cc}: {got:.0?} for {want:.0?}: {off:.1} dB off");
        assert!(off < 6.5, "{key} at {cc}: {got:.0?} for {want:.0?}");
        if cc < 100 { continue; }
        // a plain saw is much further from it
        let saw = harmonics("breath saw", key, cc, want.len());
        let saw_off = (saw.iter().zip(want).skip(1).map(|(a, b)| (a - b).powi(2)).sum::<f32>() / (want.len() - 1) as f32).sqrt();
        assert!(off < saw_off, "{key} at {cc}: {off} {saw_off}");
    } }
}

/// "pure saw" against his guitar synth: a strong first harmonic, the others a quiet even shimmer, alike on every note.
#[test]
fn pure_saw_has_the_recorded_synths_harmonics() {
    let want = [0.0f32, -11.0, -16.0, -18.0, -21.0, -25.0, -28.0, -31.0];
    for key in [57u8, 64, 71, 78, 83] {
        let got = harmonics("pure saw", key, 100, want.len());
        println!("{key}: {got:.0?}");
        assert!(got.iter().zip(want).all(|(a, b)| (a - b).abs() < 5.0), "{key}: {got:.0?}");
    }
}

/// BODY's top follows a note that goes past it: slurred two octaves up, a note is there at once and no click with it.
#[test]
fn body_lets_the_highest_notes_through() {
    let p = names().iter().position(|x| *x == "hollow saw").unwrap();
    let mut s = synth(p);
    s.midi([0xB0, 2, 100]);
    s.midi([0x90, 69, 127]);
    let low = play(&mut s, 0.6);
    s.midi([0x90, 93, 127]);
    let high = play(&mut s, 0.6);
    let (a, b) = (db(&low[14400..]), db(&high[14400..]));
    assert!((a - b).abs() < 6.0, "{a} {b}");
    let peak = |x: &[f32]| x.iter().fold(0.0f32, |m, v| m.max(v.abs()));
    assert!(peak(&high[..4800]) < 1.6 * peak(&high[14400..]).max(peak(&low[14400..])), "a click as it moves");
}

/// The level of `f` Hz over `x` in dB (a Hann window: `at`'s squared, against nothing).
fn tone(x: &[f32], f: f32) -> f32 {
    let w = std::f32::consts::TAU * f / SR;
    let (mut re, mut im) = (0.0f32, 0.0f32);
    for (i, v) in x.iter().enumerate() { let h = 0.5 - 0.5 * (std::f32::consts::TAU * i as f32 / x.len() as f32).cos(); let (s, c) = (w * i as f32).sin_cos(); re += v * h * c; im += v * h * s; }
    10.0 * (re * re + im * im).max(1e-12).log10()
}
/// Two notes a tritone apart in turn, slurred, three a second: how far the one left behind lies under the one playing (dB).
fn apart(s: &mut Synth, low: u8) -> f32 {
    s.midi([0xB0, 2, 90]);
    let hz = |k: u8| 440.0 * 2f32.powf((k as f32 - 69.0) / 12.0);
    let (mut sum, mut n) = (0.0, 0.0);
    for k in 0..10u8 {
        let (key, last) = (low + 6 * (k % 2), low + 6 * (1 - k % 2));
        s.midi([0x90, key, 127]);
        if k > 0 { s.midi([0x80, last, 0]); }
        let x = play(s, 0.32);
        if k >= 6 { let x = &x[(0.07 * SR) as usize..][..8192]; sum += tone(x, hz(key)) - tone(x, hz(last)); n += 1.0; }
    }
    sum / n
}

#[test]
fn each_note_stands_clear_of_the_one_before_in_every_octave() {
    // (an octave or a fifth under the note, or beside it, is part of the sound: those share harmonics)
    let mixed = ["octave", "fifth", "fourth", "third", "ninth", "tone apart", "outside", "sub", "bass clarinet", "round solo", "rotary", "three osc", "ladder"];
    let all: Vec<usize> = (0..names().len()).filter(|p| !mixed.iter().any(|m| names()[*p].contains(m))).collect();
    let bad: Vec<String> = std::thread::scope(|t| all.chunks(all.len().div_ceil(6)).map(|part| t.spawn(move || part.iter().flat_map(|p| [45u8, 57, 69].into_iter().filter_map(move |low| {
        let d = apart(&mut synth(*p), low);
        (d < 18.0).then(|| format!("{} at {low}: {d:.1} dB", names()[*p]))
    })).collect::<Vec<_>>())).collect::<Vec<_>>().into_iter().flat_map(|h| h.join().unwrap()).collect());
    assert!(bad.is_empty(), "{bad:?}");
}

#[test]
fn echoes_step_back_while_notes_follow_each_other_and_come_back_on_a_held_one() {
    let p = names().iter().position(|n| *n == "legato lead").unwrap();
    let with = |duck: f32| {
        let mut song = noteline_core::model::Song::demo();
        for t in &mut song.tracks { t.sound = 0; }
        (song.tracks[0].sound, song.tracks[0].ch) = (noteline_core::model::SOUNDS.iter().position(|s| *s == "wind").unwrap() as u8, 0);
        song.sound_set.clear();
        song.sound_set.insert((0, "wind.preset".into()), p as f32);
        song.sound_set.insert((0, "wind.d_duck".into()), duck);
        let mut s = Synth::new(SR);
        s.follow(&song);
        s
    };
    let (mut plain, mut back) = (with(0.0), with(85.0));
    let (a, b) = (apart(&mut plain, 57), apart(&mut back, 57));
    assert!(b > a + 10.0, "{a:.1} dB without, {b:.1} with");
    // the note stops: the echoes are there, as loud as they would have been
    for s in [&mut plain, &mut back] { s.midi([0x80, 63, 0]); play(s, 0.45); }
    let (x, y) = (db(&play(&mut plain, 0.4)), db(&play(&mut back, 0.4)));
    assert!(x > -60.0 && (x - y).abs() < 1.5, "{x:.1} dB without, {y:.1} with");
}

#[test]
fn a_slur_is_marked_softly() {
    let p = names().iter().position(|n| *n == "warm saw").unwrap();
    let mut s = synth(p);
    s.midi([0xB0, 2, 80]);
    s.midi([0x90, 69, 127]);
    play(&mut s, 0.6);
    s.midi([0x90, 71, 127]); s.midi([0x80, 69, 0]);
    let x = play(&mut s, 0.6);
    let at = |a: f32, b: f32| db(&x[(a * SR) as usize..(b * SR) as usize]);
    let (start, later) = (at(0.005, 0.03), at(0.4, 0.55));
    assert!(start - later > 0.3 && start - later < 3.0, "the start {start:.1} dB, held {later:.1}");
    let jump = x.windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    let steady = x[(0.4 * SR) as usize..].windows(2).map(|w| (w[1] - w[0]).abs()).fold(0.0f32, f32::max);
    assert!(jump < steady * 2.0, "no click: {jump} against {steady}");
}

/// What is above `hz` in `x`, power by the millisecond.
fn above(x: &[f32], hz: f32) -> Vec<f32> {
    let mut y = x.to_vec();
    for q in [0.54f32, 1.31] {
        let w = std::f32::consts::TAU * hz / SR;
        let (c, a) = (w.cos(), w.sin() / (2.0 * q));
        let (b0, b1, a1, a2) = ((1.0 + c) / 2.0 / (1.0 + a), -(1.0 + c) / (1.0 + a), -2.0 * c / (1.0 + a), (1.0 - a) / (1.0 + a));
        let (mut z1, mut z2) = (0.0, 0.0);
        for v in &mut y { let x = *v; *v = b0 * x + z1; z1 = b1 * x - a1 * *v + z2; z2 = b0 * x - a2 * *v; }
    }
    y.as_chunks::<48>().0.iter().map(|w| w.iter().map(|v| v * v).sum::<f32>() / 48.0).collect()
}

/// Notes changed quickly, as an EWI with no key delay sends them (a fingering half way for 6 ms before each): nothing is heard at
/// a change but the notes themselves. (2026-12-23, Guillaume: "weird transients when switching notes too fast": the level by the
/// note, the filter's KEY and the bowed strings' length went over in one sample, SLUR EDGE began again from nothing each time.)
#[test]
fn quick_changes_of_note_make_no_clicks() {
    let tune = [57u8, 64, 62, 69, 60, 72, 67, 74, 55, 62];
    let run = |name: &str, edge: f32, off_first: bool| {
        let p = names().iter().position(|n| *n == name).unwrap();
        let with = || {
            let mut song = Song::demo();
            for t in &mut song.tracks { t.sound = 0; }
            (song.tracks[0].sound, song.tracks[0].ch) = (SOUNDS.iter().position(|s| *s == "wind").unwrap() as u8, 0);
            song.sound_set.clear();
            for (k, v) in [("preset", p as f32), ("d_mix", 0.0), ("wi_edge", edge)] { song.sound_set.insert((0, format!("wind.{k}")), v); }
            let mut s = Synth::new(SR);
            s.follow(&song);
            s.midi([0xB0, 2, 90]);
            s
        };
        // the notes held: how much there is above 3 kHz at most, and how loud the sound is
        let held: Vec<(u8, f32, f32)> = tune.iter().flat_map(|n| [*n, n + 5]).map(|n| {
            let mut s = with();
            s.midi([0x90, n, 127]);
            let x = &play(&mut s, 0.4)[9600..];
            (n, above(x, 3000.0)[10..].iter().cloned().fold(0.0, f32::max), x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32)
        }).collect();
        let loud = held.iter().map(|h| h.2).fold(0.0, f32::max);
        let of = |n: u8| held.iter().find(|h| h.0 == n).unwrap().1;
        let (mut s, mut x, mut at, mut was) = (with(), vec![], vec![], tune[0]);
        s.midi([0x90, was, 127]);
        x.extend(play(&mut s, 0.3));
        for k in 1..30 {
            for (n, ms) in [(tune[k % 10] + 5, 6.0), (tune[k % 10], 60.0 + (k % 7) as f32 * 0.37)] {
                if off_first { s.midi([0x80, was, 0]); s.midi([0x90, n, 127]); } else { s.midi([0x90, n, 127]); s.midi([0x80, was, 0]); }
                at.push((x.len() / 48, was, n));
                was = n;
                x.extend(play(&mut s, ms / 1000.0));
            }
        }
        let a = above(&x, 3000.0);
        let mut over: Vec<f32> = at.iter().map(|(i, w, n)| {
            let most = a[*i..(*i + 6).min(a.len())].iter().cloned().fold(0.0, f32::max);
            10.0 * (most / of(*w).max(of(*n)).max(loud * 1e-6)).log10()
        }).collect();
        over.sort_by(f32::total_cmp);
        over[over.len() * 9 / 10]
    };
    // (before: sine lead 5.3 dB, triangle lead 5.8, folded sine 4.3 with no edge at all; 9.2, 8.1 with it)
    for name in ["sine lead", "triangle lead", "folded sine", "warm saw", "hot saw", "suite cello", "oboe"] {
        for off_first in [false, true] {
            let (none, some) = (run(name, 0.0, off_first), run(name, 35.0, off_first));
            println!("{name}: {none:.1} dB, with SLUR EDGE {some:.1}");
            assert!(none < 2.0 && some < 4.5, "{name}: {none:.1} dB, with SLUR EDGE {some:.1}");
        }
    }
}

/// None of that makes a slur late: the new pitch is there with the note.
#[test]
fn a_slur_is_at_its_new_pitch_at_once() {
    for name in ["warm saw", "hot saw", "suite cello"] {
        let p = names().iter().position(|n| *n == name).unwrap();
        let mut s = synth(p);
        s.midi([0xB0, 2, 90]);
        s.midi([0x90, 57, 127]);
        play(&mut s, 0.5);
        s.midi([0x90, 69, 127]); s.midi([0x80, 57, 0]);
        let x = play(&mut s, 0.04);
        // from 12 ms on, 24 ms: the new note against the odd harmonics only the old one had
        let w = &x[(0.012 * SR) as usize..(0.036 * SR) as usize];
        let (new, old) = (at(w, 440.0), at(w, 220.0).max(at(w, 660.0)));
        println!("{name}: {:.1} dB over the note before", new - old);
        assert!(new - old > 9.0, "{name}: {:.1}", new - old);
    }
}
