//! Where a rig's sound goes in the master (2026-12-15): through the main mixer (its reverb, the master's Audio Unit effects)
//! or past both, and nothing changed without one.
use noteline_core::model::*;
use noteline_synth::{Inserts, Rigs, Synth};

const N: usize = 4800;
/// A master effect that silences what goes through it.
struct Mute;
impl Inserts for Mute {
    fn mask(&self) -> u32 { 1 << MASTER_CH }
    fn run(&mut self, _: usize, l: &mut [f32], r: &mut [f32]) { l.fill(0.0); r.fill(0.0); }
}
fn synth() -> Synth {
    let mut s = Synth::new(48000.0);
    s.follow(&Song::metal_demo());
    s
}
fn burst() -> Vec<f32> { (0..N).map(|i| if i < 480 { 0.3 * (i as f32 * 0.1).sin() } else { 0.0 }).collect() }
fn level(x: &[f32]) -> f32 { x.iter().fold(0.0, |a: f32, v| a.max(v.abs())) }
/// The burst into the buses: (left, the first 10 ms's level, the level 20 ms on and later).
fn play(send: bool, past: bool, mut fx: Option<&mut Mute>) -> (Vec<f32>, f32, f32) {
    let (b, z) = (burst(), vec![0.0f32; N]);
    let (mut l, mut r) = (vec![0.0; N], vec![0.0; N]);
    let (s, p) = (if send { &b } else { &z }, if past { &b } else { &z });
    synth().render_events_rigs(&mut l, &mut r, &[], None, fx.take().map(|f| f as &mut (dyn Inserts + 'static)), Some(Rigs { send: [s, s], past: [p, p] }));
    let (a, t) = (level(&l[..480]), level(&l[960..]));
    (l, a, t)
}

#[test]
fn past_the_main_reverb_is_dry_and_into_it_has_a_tail() {
    let (dry, a, tail) = play(false, true, None);
    assert!(a > 0.15 && tail < 1e-4, "past it: heard, no reverb ({a} {tail})");
    let (_, _, tail) = play(true, false, None);
    assert!(tail > 1e-3, "into it: a tail ({tail})");
    // the master's effects: what goes past them isn't touched, the rest is
    let (through, a, _) = play(false, true, Some(&mut Mute));
    assert!(a > 0.15);
    assert_eq!(through, dry, "the same sound with effects on the master");
    assert!(play(true, false, Some(&mut Mute)).1 < 1e-6, "the reverb goes through them");
}

#[test]
fn no_rig_is_the_sound_as_before() {
    let z = vec![0.0f32; N];
    let ev = [(0, [0x90u8, 40, 100]), (700, [0x91, 64, 90])];
    let run = |rigs: Option<Rigs>| { let (mut l, mut r) = (vec![0.0; N], vec![0.0; N]); synth().render_events_rigs(&mut l, &mut r, &ev, None, None, rigs); (l, r) };
    let a = run(None);
    assert!(level(&a.0) > 0.01);
    assert_eq!(a, run(Some(Rigs { send: [&z, &z], past: [&z, &z] })));
}
