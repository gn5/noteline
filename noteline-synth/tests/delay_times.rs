//! The delay's times (2026-11-27: faster ones, and out of time): TIME has 1/64 … dot 1/16, 1/32 t, 1/16 t,
//! 1/2 t and "free" (FREE in ms), shown shortest first in subgroups (straight, dotted, triplet, free); songs keep the
//! old numbers. BBD sits beside DELAY on the first page.

use noteline_core::model::{Song, SOUNDS};
use noteline_core::sound::{groups, sound_pages, Fmt, Slot};
use noteline_synth::Synth;

fn song_on(sound: &str, set: &[(&str, f32)]) -> Song {
    let mut s = Song::metal_demo();
    for t in &mut s.tracks { t.sound = 0; }
    s.tracks[0].sound = SOUNDS.iter().position(|x| *x == sound).unwrap() as u8;
    s.tracks[0].ch = 0;
    s.bpm = 120 as _;
    s.sound_set.clear();
    for (k, v) in set { s.sound_set.insert((0, format!("{sound}.{k}")), *v); }
    s
}
/// When the first echo of a short note comes, in ms (what the delay adds to the dry sound, first above -60 dB).
fn first_echo_ms(set: &[(&str, f32)]) -> f32 {
    let sr = 48000.0;
    let pluck = [("attack", 0.0), ("decay", 5.0), ("sustain", 0.0), ("release", 5.0), ("ch_mix", 0.0), ("reverb", 0.0), ("comp", 0.0),
                 ("d_mode", 2.0), ("d_fb", 0.0)];
    let run = |mix: f32| {
        let mut all: Vec<(&str, f32)> = pluck.to_vec();
        all.extend_from_slice(set);
        all.push(("d_mix", mix));
        let mut s = Synth::new(sr);
        s.follow(&song_on("lead", &all));
        let n = (1.2 * sr) as usize;
        let (mut l, mut r) = (vec![0.0; n], vec![0.0; n]);
        s.render_events(&mut l, &mut r, &[(0, [0x90, 60, 110]), ((0.01 * sr) as usize, [0x80, 60, 0])]);
        l
    };
    let (dry, wet) = (run(0.0), run(100.0));
    let at = dry.iter().zip(&wet).position(|(a, b)| (b - a).abs() > 1e-3).expect("an echo");
    at as f32 / sr * 1000.0
}

#[test]
fn the_times_list_shortest_first_in_subgroups_and_old_numbers_stay() {
    let ps = noteline_synth::params("lead", 0);
    let p = ps.iter().find(|p| p.key == "d_time").unwrap();
    let Fmt::Pick(names) = p.fmt else { panic!() };
    let shown: Vec<&str> = p.pick_order().iter().map(|i| names[*i]).collect();
    assert_eq!(shown, ["1/64", "1/32", "1/16", "1/8", "1/4", "1/2", "dot 1/32", "dot 1/16", "dot 1/8", "dot 1/4",
                       "1/32 t", "1/16 t", "1/8 t", "1/4 t", "1/2 t", "free"]);
    assert_eq!(p.subs(), ["straight", "dotted", "triplet", "free"]);
    // the popup's tabs; D + ←→ the next subgroup's first, D + ↑↓ the next in the shown order
    assert_eq!(names[p.sub_jump(3, 1)], "dot 1/32");
    assert_eq!(names[p.pick_step(5, 1)], "dot 1/32");
    assert_eq!(names[p.pick_step(0, -1)], "1/32");
    // songs saved before keep their times: 3 is still 1/4, 6 still 1/8 t
    assert_eq!((names[3], names[6]), ("1/4", "1/8 t"));
    // the kit's D TIME has them too
    let kit = noteline_synth::params("drums", 0);
    assert!(kit.iter().any(|p| p.key == "d_time" && p.order.len() == 16) && kit.iter().any(|p| p.key == "d_ms"));
}

#[test]
fn faster_times_and_a_free_time_are_heard() {
    // at 120 bpm a beat is 500 ms: 1/4 = 500, 1/64 = 31.25, 1/32 t = 41.7; free = FREE's ms whatever the tempo
    for (set, want) in [(vec![("d_time", 3.0)], 500.0), (vec![("d_time", 8.0)], 31.25), (vec![("d_time", 12.0)], 41.67),
                        (vec![("d_time", 15.0), ("d_ms", 12.0)], 12.0), (vec![("d_time", 15.0), ("d_ms", 700.0)], 700.0)] {
        let got = first_echo_ms(&set);
        println!("{set:?}: first echo at {got:.2} ms (want {want})");
        assert!((got - want).abs() < 1.0, "{set:?}: {got} ms, not {want}");
    }
}

#[test]
fn bbd_is_beside_delay_and_the_pages_keep_their_shape() {
    for sound in ["lead", "guitar", "bass", "synth"] {
        let ps = noteline_synth::params(sound, 0);
        let gs = groups(ps);
        let (lines, pages, _) = sound_pages(ps, None);
        let name = |s: &Slot| match s { Slot::Group(g) => gs[*g].0, Slot::Target(_) => "→" };
        let line_of = |g: &str| lines.iter().position(|l| l.slots.iter().any(|s| name(s) == g)).unwrap();
        let delay = &lines[line_of("DELAY")];
        let at = delay.slots.iter().position(|s| name(s) == "DELAY").unwrap();
        assert_eq!(name(&delay.slots[at + 1]), "BBD", "{sound}: BBD right of DELAY");
        assert_eq!(pages[line_of("DELAY")], 0, "{sound}: on the first page");
        // the LFOs and the envelopes still share the last settings page, the groups before them the one before
        assert_eq!(pages[line_of("LFO 1")], pages[line_of("ENV 1")]);
        assert_eq!(pages[line_of("BREATH")] + 1, pages[line_of("LFO 1")], "{sound}");
        assert_eq!(*pages.last().unwrap(), 2, "{sound}: three pages of settings");
    }
}
