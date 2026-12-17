//! One sound's presets and articulations, played in turn: each preset on a phrase that suits the instrument, then
//! each articulation (the phrase's first notes, every note with it) on the first preset (`PRESET=n`: on that one),
//! into target/frames/preset_tour_<sound>.wav, with each one's levels:
//! `SOUND=bass cargo run --release -p noteline-synth --example preset_tour`.
//!
//! Printed per line: peak and RMS (dBFS) over the phrase, its RMS against the first preset's (presets of a sound should
//! sit within a few dB of each other), and BRIGHT, a rough brightness (the RMS of the signal's change from sample to
//! sample over its RMS: ~0.05 dark, ~0.3 bright, noise ~1.4). A line is marked "!" if it clips (peak over -0.3 dBFS) or
//! is silent.
use noteline_core::model::{Song, SOUNDS};
use noteline_core::sound::{Fmt, ARTS};
use noteline_synth::{articulations, params, Synth};

/// (time in 16ths, MIDI note, velocity, length in 16ths): the phrase each sound plays.
fn phrase(sound: &str) -> Vec<(f32, u8, u8, f32)> {
    let mut v = vec![];
    match sound {
        // a galloping riff on low E, then a held note
        "bass" | "fretless" => {
            for (i, n) in [28u8, 28, 28, 31, 28, 28, 33, 28, 34, 33, 31, 28, 26, 28, 31, 33].iter().enumerate() { v.push((i as f32, *n, if i % 4 == 0 { 115 } else { 95 }, 0.9)); }
            v.push((16.0, 28, 110, 8.0));
        }
        // chugs on E (palm-mute territory), then power chords
        "guitar" => {
            for i in 0..8 { v.push((i as f32, 40, if i % 2 == 0 { 110 } else { 90 }, 0.8)); }
            for (t, root) in [(8.0, 40u8), (10.0, 43), (12.0, 45), (14.0, 46)] { for k in [0u8, 7, 12] { v.push((t, root + k, 110, 1.8)); } }
            for k in [0u8, 7, 12] { v.push((16.0, 40 + k, 115, 8.0)); }
        }
        // a clean arpeggio and a chord
        "clean" => {
            for (i, n) in [52u8, 59, 64, 67, 71, 67, 64, 59].iter().enumerate() { v.push((i as f32 * 2.0, *n, 90, 3.0)); }
            for n in [52u8, 59, 62, 66, 69] { v.push((16.0, n, 90, 8.0)); }
        }
        // a harmonic-minor run in 16ths, then a long note (vibrato)
        "lead" | "synth" | "macro" => {
            for (i, n) in [64u8, 66, 67, 69, 71, 72, 75, 76, 75, 72, 71, 69, 67, 66, 64, 63].iter().enumerate() { v.push((i as f32, *n, 100, 0.95)); }
            v.push((16.0, 76, 110, 8.0));
        }
        // an A minor arpeggio in 16ths (chiptune), then a long note
        "chip" => {
            for (i, n) in [69u8, 72, 76, 81, 76, 72, 69, 72, 68, 71, 76, 80, 76, 71, 68, 64].iter().enumerate() { v.push((i as f32, *n, 100, 0.9)); }
            v.push((16.0, 69, 100, 8.0));
        }
        // a Bach-like broken chord in 16ths, then a chord
        "keys" => {
            for (i, n) in [48u8, 55, 60, 64, 67, 64, 60, 55, 47, 55, 62, 65, 67, 65, 62, 55].iter().enumerate() { v.push((i as f32, *n, 95, 1.0)); }
            for n in [48u8, 60, 64, 67, 72] { v.push((16.0, n, 95, 8.0)); }
        }
        // a melody, then a held chord (D minor)
        "wave" => {
            for (i, n) in [62u8, 65, 69, 67, 65, 64, 62, 61].iter().enumerate() { v.push((i as f32 * 2.0, *n, 100, 1.8)); }
            for n in [50u8, 57, 62, 65, 69] { v.push((16.0, n, 95, 10.0)); }
        }
        // a metal beat: kick 8ths with a double-kick fill, snare on 2 and 4, closed hats; a crash at the end
        _ => {
            for i in 0..16 {
                let t = i as f32;
                if i % 2 == 0 || i >= 12 { v.push((t, 36, 110, 0.5)); }
                if i % 8 == 4 { v.push((t, 38, 115, 0.5)); }
                v.push((t, 43, if i % 2 == 0 { 100 } else { 70 }, 0.5));
            }
            v.push((16.0, 36, 120, 0.5)); v.push((16.0, 47, 115, 0.5)); v.push((20.0, 38, 115, 0.5)); v.push((22.0, 40, 100, 0.5)); v.push((23.0, 40, 100, 0.5));
        }
    }
    v
}

/// What an articulation is heard on: the phrase's first eight 16ths (the drums: a snare figure; guitar chugs).
fn art_phrase(sound: &str) -> Vec<(f32, u8, u8, f32)> {
    match sound {
        "drums" => (0..8).map(|i| (i as f32 * 2.0, if i % 2 == 0 { 38 } else { 36 }, 105, 0.5)).chain((0..4).map(|i| (i as f32 * 4.0 + 1.0, 47, 100, 0.5))).collect(),
        _ => phrase(sound).into_iter().filter(|e| e.0 < 8.0).chain([(8.0, phrase(sound)[0].1 + 12, 105, 6.0)]).collect(),
    }
}

fn main() {
    let sound = std::env::var("SOUND").unwrap_or_else(|_| "lead".into());
    let Some(idx) = SOUNDS.iter().position(|s| *s == sound) else { panic!("no sound {sound}: one of {SOUNDS:?}") };
    let only: Option<usize> = std::env::var("PRESET").ok().and_then(|s| s.parse().ok());
    let sr = 48000.0f32;
    let bpm = 140.0;
    let six = 60.0 / bpm / 4.0;                                  // a 16th, seconds
    let names: Vec<&str> = match params(&sound, 0).first().map(|p| p.fmt) { Some(Fmt::Pick(n)) => n.to_vec(), _ => vec!["default"] };
    let render = |preset: usize, notes: &[(f32, u8, u8, f32)], art: u8, secs: f32| {
        let mut song = Song::demo();
        song.bpm = bpm as _;
        for t in &mut song.tracks { t.sound = 0; }
        song.tracks[0].sound = idx as u8;
        song.tracks[0].ch = 0;
        song.sound_set.clear();
        if preset > 0 { song.sound_set.insert((0, format!("{sound}.preset")), preset as f32); }
        let mut s = Synth::new(sr);
        s.follow(&song);
        let n = (secs * sr) as usize;
        let (mut a, mut b) = (vec![0.0; n], vec![0.0; n]);
        let mut ev: Vec<(usize, [u8; 3])> = vec![];
        for &(t, note, vel, len) in notes {
            let at = (t * six * sr) as usize;
            ev.push((at, [0xB0, 22, art]));
            ev.push((at, [0x90, note, vel]));
            ev.push((((t + len) * six * sr) as usize, [0x80, note, 0]));
        }
        ev.sort_by_key(|e| (e.0, e.1[0] != 0x80));                  // note-offs first, as the player sends them
        s.render_events(&mut a, &mut b, &ev);
        (a, b)
    };
    let stats = |a: &[f32], b: &[f32]| {
        let pk = a.iter().chain(b).fold(0.0f32, |x, v| x.max(v.abs()));
        let rms = (a.iter().chain(b).map(|v| v * v).sum::<f32>() / (2 * a.len()) as f32).sqrt();
        let diff = (a.windows(2).chain(b.windows(2)).map(|w| (w[1] - w[0]) * (w[1] - w[0])).sum::<f32>() / (2 * a.len()) as f32).sqrt();
        (20.0 * pk.max(1e-9).log10(), 20.0 * rms.max(1e-9).log10(), diff / rms.max(1e-9))
    };
    let (mut l, mut r) = (vec![], vec![]);
    let gap = vec![0.0f32; (sr * 0.4) as usize];
    let ph = phrase(&sound);
    let secs = ph.iter().map(|e| (e.0 + e.3) * six).fold(0.0f32, f32::max) + 1.5;
    println!("{sound}: {} presets, {} articulations", names.len(), articulations(&sound).len());
    let mut first_rms = None;
    for (p, name) in names.iter().enumerate() {
        if only.is_some_and(|o| o != p) { continue; }
        let (a, b) = render(p, &ph, 0, secs);
        let (pk, rms, br) = stats(&a, &b);
        let base = *first_rms.get_or_insert(rms);
        let warn = if pk > -0.3 || rms < -60.0 { " !" } else { "" };
        println!("  preset {p:2} {name:14} peak {pk:6.1}  rms {rms:6.1}  ({:+5.1} dB)  bright {br:4.2}{warn}", rms - base);
        l.extend(&a); r.extend(&b); l.extend(&gap); r.extend(&gap);
    }
    let ap = art_phrase(&sound);
    let secs = ap.iter().map(|e| (e.0 + e.3) * six).fold(0.0f32, f32::max) + 1.0;
    let on = only.unwrap_or(0);
    let (a, b) = render(on, &ap, 0, secs);
    let (pk, rms, br) = stats(&a, &b);
    println!("  plain (preset {on})          peak {pk:6.1}  rms {rms:6.1}            bright {br:4.2}");
    l.extend(&a); r.extend(&b); l.extend(&gap); r.extend(&gap);
    for &k in articulations(&sound) {
        let (a, b) = render(on, &ap, k + 1, secs);
        let (pk2, rms2, br2) = stats(&a, &b);
        let warn = if pk2 > -0.3 || rms2 < -60.0 { " !" } else { "" };
        println!("  art {:4} {:14}   peak {pk2:6.1}  rms {rms2:6.1}  ({:+5.1} dB)  bright {br2:4.2}{warn}", ARTS[k as usize].0, ARTS[k as usize].1, rms2 - rms);
        l.extend(&a); r.extend(&b); l.extend(&gap); r.extend(&gap);
    }
    std::fs::create_dir_all("target/frames").ok();
    let path = format!("target/frames/preset_tour_{sound}.wav");
    std::fs::write(&path, noteline_synth::wav(&l, &r, sr as u32)).unwrap();
    println!("wrote {path} ({:.1} s)", l.len() as f32 / sr);
}
