//! The demo songs ship as song text (`noteline-core/songs/*.song`): each loads, and saving it gives the same text back.
use noteline_core::model::Song;

fn demos() -> Vec<(&'static str, Song)> {
    vec![("demo", Song::demo()), ("metal demo", Song::metal_demo()), ("piano demo", Song::piano_demo()),
        ("drum demo", Song::drum_demo()), ("showcase", Song::showcase()), ("2-5-1 loop", Song::two_five_one())]
}

#[test]
fn every_demo_round_trips_through_its_text() {
    for (name, s) in demos() {
        let text = s.to_text();
        if let Ok(dir) = std::env::var("WRITE_DEMOS") { std::fs::write(format!("{dir}/{}.song", name.replace(' ', "_")), &text).unwrap(); }
        let back = Song::from_text(&text).unwrap_or_else(|| panic!("{name}: text does not load"));
        assert!(back == s, "{name}: text round trip");
        assert_eq!(back.to_text(), text, "{name}: saved again, the same text");
    }
}
