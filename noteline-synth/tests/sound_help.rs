//! Each built-in sound's own page (F on its SOUNDS page, pad: Y): its articulations in plain words, opened and
//! closed from SOUNDS, outside the help's round of pages. Frames go to target/frames.

use noteline_core::app::{Area, HELP_PAGES, SOUND_PAGE};
use noteline_core::model::{Song, SOUNDS};
use noteline_core::pad::Button;
use noteline_core::sound::art;
use noteline_core::{view, App, Canvas, Key, Mods};
use noteline_synth::{articulations, params};

fn app() -> App {
    let mut a = App::new(Song::metal_demo());
    a.shell.sound_on = true;
    a.shell.sound_params = params;
    a.shell.sound_arts = articulations;
    a
}
fn tap_f(a: &mut App) { a.key_down(Key::F, Mods::default(), false, 1.0); a.key_up(Key::F); }
fn frame(a: &mut App, name: &str) {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    a.update(1.0);
    view::draw(&mut c, a, 1.0);   // debug asserts: every line fits its column, every column the screen
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
}

#[test]
fn every_articulation_of_every_sound_is_explained() {
    for s in SOUNDS.iter().filter(|s| !articulations(s).is_empty()) {
        let h = noteline_core::help::sound_help(s).unwrap_or_else(|| panic!("{s}: no page"));
        let own: Vec<&str> = articulations(s).iter().map(|a| art(*a as i32).1).collect();
        let told: Vec<&str> = h.arts.iter().map(|(n, _)| *n).collect();
        assert_eq!(told, own, "{s}: the page tells its articulations, in the same order");
        assert!(h.arts.iter().all(|(_, t)| !t.is_empty()) && !h.about.is_empty(), "{s}");
    }
}

#[test]
fn f_on_a_sound_opens_its_page_and_f_again_goes_back() {
    let mut a = app();
    a.go_to(Area::Sounds);
    while a.snd_current().1 != "bass" { a.act_down(Key::Down, Mods::default(), false, 1.0); a.act_up(Key::Down); }
    assert_eq!(a.sound_help_here(), Some("bass"));
    frame(&mut a, "154_sounds_articulations_hint");
    tap_f(&mut a);
    assert!(a.help.open && a.help.page == SOUND_PAGE && a.help.sound == "bass");
    frame(&mut a, "155_bass_articulations");
    // not in the help's round: TAB and ←→ stay here
    a.act_down(Key::Tab, Mods::default(), false, 1.0); a.act_up(Key::Tab);
    a.act_down(Key::Right, Mods::default(), false, 1.0); a.act_up(Key::Right);
    assert_eq!(a.help.page, SOUND_PAGE);
    assert!(SOUND_PAGE >= HELP_PAGES.len());
    tap_f(&mut a);
    assert!(!a.help.open && a.area() == Area::Sounds && a.snd_current().1 == "bass", "F again: back on SOUNDS");
    // the controller: Y tapped opens it, Y again (or VIEW) closes it
    a.pad_down(Button::Y, 1.0); a.pad_up(Button::Y, 1.0);
    assert!(a.help.open && a.help.page == SOUND_PAGE);
    a.pad_down(Button::View, 1.0); a.pad_up(Button::View, 1.0);
    assert!(!a.help.open && a.area() == Area::Sounds);
    a.pad_down(Button::Y, 1.0); a.pad_up(Button::Y, 1.0);
    a.pad_down(Button::Y, 1.0); a.pad_up(Button::Y, 1.0);
    assert!(!a.help.open && a.area() == Area::Sounds);
    // ESC too
    tap_f(&mut a);
    a.act_down(Key::Escape, Mods::default(), false, 1.0); a.act_up(Key::Escape);
    assert!(!a.help.open && a.area() == Area::Sounds);
    // the master has none
    while a.snd_current().1 != "master" { a.act_down(Key::Down, Mods::default(), false, 1.0); a.act_up(Key::Down); }
    assert_eq!(a.sound_help_here(), None);
    tap_f(&mut a);
    assert!(!a.help.open);
}

#[test]
fn every_sounds_page_fits_the_screen() {
    for s in SOUNDS.iter().filter(|s| !articulations(s).is_empty()) {
        let mut a = app();
        a.open_sound_help(s);
        frame(&mut a, &format!("156_articulations_{s}"));
    }
}
