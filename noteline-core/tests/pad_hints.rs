//! Hints name the keys of the device in use (2026-11-27): a controller button pressed and every message on screen
//! names buttons ("A+arrows", "VIEW help"); a key on the keyboard and they name keys again. Frames 202–203.

use noteline_core::help::hint;
use noteline_core::keys::KeyMap;
use noteline_core::model::Song;
use noteline_core::pad::Button;
use noteline_core::{view, App, Canvas, Key, Mods};

#[test]
fn hint_names_keys_or_buttons() {
    let k = KeyMap::default();
    let s = "{D}+arrows change it · {U} its settings · {TAB} area · {/} help";
    assert_eq!(hint(s, &k, false), "D+arrows change it · U its settings · TAB area · / help");
    assert_eq!(hint(s, &k, true), "A+arrows change it · L-stick ← its settings · LB+D-pad area · VIEW help");
    // pairs that are one control on the pad, plain words, a page by number
    assert_eq!(hint("{F}+{M} mute · {X}+{D} delete", &k, true), "R-stick ← mute · B+A delete");
    assert_eq!(hint("BKSP default · ENTER test note · ESC back", &k, true), "B+A default · LT test note · LB+D-pad back");
    assert_eq!(hint("{TAB} or {ESC}: back to the pattern", &k, true), "LB+D-pad: back to the pattern");
    assert_eq!(hint("the tracks page ({F}+4)", &k, true), "the tracks page (LB+D-pad)");
    // a brace that names nothing stays; the keyboard keeps the words as they are
    assert_eq!(hint("{weird} BKSP", &k, false), "{weird} BKSP");
    assert_eq!(hint("{weird}", &k, true), "{weird}");
}

#[test]
fn hints_follow_the_last_device_used() {
    let mut app = App::new(Song::metal_demo());
    assert_eq!(app.hint("{D} · {/} help"), "D · / help", "the keyboard to start with");
    app.pad_down(Button::LT, 1.0); app.pad_up(Button::LT, 1.0);
    assert_eq!(app.hint("{D} · {/} help"), "A · VIEW help");
    let mut c = Canvas::new(view::W, view::H, 2.0);
    app.update(1.0); view::draw(&mut c, &app, 1.0);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write("../target/frames/202_hints_pad.png", c.to_png()).unwrap();
    app.key_down(Key::H, Mods::default(), false, 2.0); app.key_up(Key::H);
    assert_eq!(app.hint("{D} · {/} help"), "D · / help", "back to the keyboard");
    let mut c = Canvas::new(view::W, view::H, 2.0);
    app.update(2.0); view::draw(&mut c, &app, 2.0);
    std::fs::write("../target/frames/203_hints_keys.png", c.to_png()).unwrap();
}
