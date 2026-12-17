//! The PLAY line shows what the copy buffer holds, rows × columns, in cyan ("copy 1×1" for one note).

use noteline_core::model::*;
use noteline_core::{view, App, Canvas, Key, Mods};

fn press(a: &mut App, k: Key) { a.act_down(k, Mods::default(), false, 1.0); a.act_up(k); }
fn cmd(a: &mut App, k: Key) { a.act_down(k, Mods { cmd: true, ..Mods::default() }, false, 1.0); a.act_up(k); }
fn frame(a: &mut App, name: &str) -> Canvas {
    let mut c = Canvas::new(view::W, view::H, 2.0);
    a.update(1.0);
    view::draw(&mut c, a, 1.0);
    std::fs::create_dir_all("../target/frames").unwrap();
    std::fs::write(format!("../target/frames/{name}.png"), c.to_png()).unwrap();
    c
}

#[test]
fn the_copy_buffer_shows_its_size() {
    let mut a = App::new(Song::demo());
    a.cur_v = 0; a.set_row(0);
    assert!(a.clip.is_none());
    cmd(&mut a, Key::C);                                       // one note
    let cl = a.clip.as_ref().unwrap();
    assert_eq!((cl.rows, cl.voices.len()), (1, 1));
    frame(&mut a, "155_copy_1x1");
    // shift-select (old S job = Shift+arrows) 4 rows × 2 columns
    let sh = Mods { shift: true, ..Mods::default() };
    for k in [Key::Down, Key::Down, Key::Down, Key::Right] { a.act_down(k, sh, false, 1.0); a.act_up(k); }
    cmd(&mut a, Key::C);
    let cl = a.clip.as_ref().unwrap();
    assert_eq!((cl.rows, cl.voices.len()), (4, 2));
    press(&mut a, Key::Escape);
    frame(&mut a, "156_copy_4x2");
}
