//! The key layer: keys become jobs (`Act`), and every page handles the jobs. An old letter (the tests', the pad's
//! combos') names the same job.

use noteline_core::model::Song;
use noteline_core::{Act, App, Key, Mods};

#[test]
fn every_letter_names_one_job_and_back() {
    use Key::*;
    let keys = [Up, Down, Left, Right, X, Z, C, V, S, N, B, D, L, F, H, A, K, I, O, G, P, M, J, Tab, Q, W, E, R, T, Y, U,
        Minus, Plus, Semicolon, Comma, Period, Slash, Space, Enter, Escape, Backspace, Digit(0), Digit(5), Digit(9)];
    for k in keys { assert_eq!(Act::of(k).key(), k, "{k:?}"); }
}

#[test]
fn the_f_layer_does_what_the_old_alt_letters_did() {
    let alt = Mods { alt: true, ..Mods::default() };
    for (layer, old) in [(Key::N, Key::S), (Key::M, Key::M), (Key::Comma, Key::Digit(0)), (Key::Period, Key::Period), (Key::Digit(4), Key::Digit(4))] {
        let mut a = App::new(Song::showcase());
        a.key_down(Key::F, Mods::default(), false, 1.0);
        a.key_down(layer, Mods::default(), false, 1.0); a.key_up(layer);
        a.key_up(Key::F);
        let mut b = App::new(Song::showcase());
        b.act_down(old, alt, false, 1.0); b.act_up(old);
        assert_eq!(a.song, b.song, "F + {layer:?}");
        assert_eq!(a.area(), b.area(), "F + {layer:?}");
    }
}
