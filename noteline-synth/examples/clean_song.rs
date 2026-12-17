//! Makes a song shareable: only the built-in sounds, nothing from this Mac.
//! `cargo run --release -p noteline-synth --example clean_song -- in.song out.song SOUND "PRESET NAME"`
//! Drops Audio Units, multisamples, locks and every SOUNDS setting, deletes drum columns and the columns with no notes in any pattern,
//! and gives every note column SOUND with the preset of that name (on each of their channels).
use noteline_core::{model::{Song, TrackKind, SOUNDS}, sound::{set_preset, Fmt}};

fn main() {
    let a: Vec<String> = std::env::args().collect();
    let (src, dst, sound, preset) = (&a[1], &a[2], a[3].as_str(), a[4].as_str());
    let mut s = Song::from_text(&std::fs::read_to_string(src).expect("song")).expect("a song");
    s.plugins.clear();
    s.multis.clear();
    s.sound_locks.clear();
    s.sound_set.clear();
    s.views.clear();
    let mut i = s.tracks.len();
    while i > 0 {
        i -= 1;
        let drums = SOUNDS.get(s.tracks[i].sound as usize) == Some(&"drums");
        let used = !drums && s.patterns.iter().any(|p| !p[i].notes.is_empty() || !p[i].points.is_empty());
        if !used { s.delete_track(i); }
    }
    let si = SOUNDS.iter().position(|x| *x == sound).expect("sound name") as u8;
    let Fmt::Pick(names) = noteline_synth::params(sound, 0)[0].fmt else { panic!("no PRESET") };
    let pi = names.iter().position(|n| *n == preset).unwrap_or_else(|| panic!("presets: {names:?}"));
    let mut chs = vec![];
    for t in s.tracks.iter_mut().filter(|t| t.kind == TrackKind::Notes) {
        t.sound = si;
        t.mute = false;
        t.solo = false;
        t.name.clear();
        if !chs.contains(&t.ch) { chs.push(t.ch); }
    }
    for ch in chs { set_preset(&mut s, ch, sound, pi); }
    std::fs::write(dst, s.to_text()).expect("write");
    println!("{dst}: {} columns", s.tracks.len());
}
