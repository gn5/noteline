//! The first launch's tour: each step is done by doing it on the pad, and it ends on the help page.
use noteline_core::{app::{Area, Focus}, model::Song, pad::Button::{self, *}, App};

fn app() -> App {
    let mut a = App::new(Song::two_five_one());
    a.shell.sound_on = true;
    a.shell.sound_params = noteline_synth::params; a.shell.sound_arts = noteline_synth::articulations; a.shell.shapes = noteline_synth::SHAPES;
    a.go_to(Area::Pattern);
    a
}
fn tap(a: &mut App, b: Button, now: &mut f64) { *now += 0.1; a.pad_down(b, *now); *now += 0.05; a.pad_up(b, *now); }

#[test]
fn the_tour_goes_step_by_step_and_ends_on_help() {
    let (mut a, mut now) = (app(), 1.0);
    a.start_tour();
    let step = |a: &App| a.tour.as_ref().map(|t| t.step);
    tap(&mut a, Menu, &mut now);
    assert_eq!(step(&a), Some(1), "{:?}", a.tour_text());
    tap(&mut a, R3, &mut now);
    assert_eq!(step(&a), Some(2));
    tap(&mut a, RB, &mut now);
    assert_eq!(step(&a), Some(3));
    tap(&mut a, Menu, &mut now);                                   // stop, to write
    now += 0.1; a.pad_down(A, now); now += 0.1; a.pad_down(LDown, now); now += 0.1; a.pad_up(LDown, now); now += 0.1; a.pad_up(A, now);
    assert_eq!(step(&a), Some(4), "a note written");
    now += 0.1; a.pad_down(LB, now); tap(&mut a, Up, &mut now); now += 0.1; a.pad_up(LB, now);
    assert_eq!(a.focus, Focus::Sounds);
    assert_eq!(step(&a), Some(5));
    assert!(a.tour_text().unwrap().contains("VIEW"), "the pad's words while the pad is used");
    tap(&mut a, View, &mut now);
    assert!(a.help.open);
    assert!(a.tour.is_none(), "done");
}

#[test]
fn no_tour_unless_started() {
    let (mut a, mut now) = (app(), 1.0);
    tap(&mut a, Menu, &mut now);
    assert!(a.tour.is_none() && a.tour_text().is_none());
}
