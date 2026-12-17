//! The songs the app writes into a new library play on the built-in sounds alone: no Audio Unit, no multisample.
use noteline_core::{model::{Song, BACH, PIANO_PRESET}, sound::Fmt};

fn built_in_only(name: &str, s: &Song) {
    assert!(s.plugins.is_empty(), "{name}: an Audio Unit");
    assert!(s.multis.is_empty(), "{name}: a multisample");
}

#[test]
fn every_shipped_song_uses_only_the_built_in_sounds() {
    for (name, s) in [("demo", Song::drum_demo()), ("showcase", Song::showcase()), ("metal", Song::metal_demo()),
                      ("piano", Song::piano_demo_built_in()), ("2-5-1", Song::two_five_one())] { built_in_only(name, &s); }
    assert_eq!(BACH.len(), 59);
    for (name, text) in BACH {
        let s = Song::from_text(text).unwrap_or_else(|| panic!("{name} does not load"));
        built_in_only(name, &s);
        assert!(s.tracks.iter().all(|t| t.sound != 0), "{name}: a column with no sound");
    }
}

#[test]
fn the_piano_preset_is_the_piano() {
    let Fmt::Pick(names) = noteline_synth::params("keys", 0)[0].fmt else { panic!() };
    assert_eq!(names[PIANO_PRESET as usize], "piano");
}
