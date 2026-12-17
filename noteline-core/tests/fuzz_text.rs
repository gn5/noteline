mod scratch;
use noteline_core::model::*;
use noteline_core::{view, App, Canvas, Key, Mods};
use std::panic::{catch_unwind, AssertUnwindSafe};
static LOC: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

struct Rng(u64);
impl Rng { fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 } fn r(&mut self, n: usize) -> usize { (self.next() % n as u64) as usize } }

const WEIRD: [&str; 16] = ["NaN", "inf", "-inf", "-1", "1e300", "99999999999", "-0", "0", "16", "17", "100", "-5", "3.5", "x", "cc", "255"];

fn mutate(text: &str, rng: &mut Rng) -> String {
    let mut lines: Vec<String> = text.lines().map(String::from).collect();
    for _ in 0..1 + rng.r(3) {
        if lines.len() < 2 { break; }
        let i = 1 + rng.r(lines.len() - 1);
        match rng.r(5) {
            0 => { lines.remove(i); }
            1 => { let l = lines[i].clone(); lines.insert(i, l); }
            _ => {
                let mut w: Vec<String> = lines[i].split_whitespace().map(String::from).collect();
                if w.len() > 1 { let j = 1 + rng.r(w.len() - 1); match rng.r(3) { 0 => { w.remove(j); } 1 => { w.insert(j, WEIRD[rng.r(16)].into()); } _ => w[j] = WEIRD[rng.r(16)].into() } }
                lines[i] = w.join(" ");
            }
        }
    }
    lines.join("\n")
}

pub fn exercise(song: Song) {
    let mut app = App::new(Song::demo()); app.load_song(song, 0.5);
    app.set_library(scratch::scratch("fuzz_text_lib"));
    let mut now = 1.0;
    let mut c = Canvas::new(view::W, view::H, 1.0);
    app.update(now); view::draw(&mut c, &app, now);
    let keys = [Key::Down, Key::Down, Key::Right, Key::Enter, Key::Down, Key::Right, Key::Right, Key::Up];
    for k in keys { app.act_down(k, Mods::default(), false, now); app.act_up(k); app.update(now); view::draw(&mut c, &app, now); }
    app.act_down(Key::Space, Mods::default(), false, now); app.act_up(Key::Space);
    for _ in 0..150 { now += 0.02; app.update(now); app.player.drain(now); }
    view::draw(&mut c, &app, now);
    app.act_down(Key::Space, Mods::default(), false, now); app.act_up(Key::Space);
    let (sh, al, cm) = (Mods { shift: true, ..Mods::default() }, Mods { alt: true, ..Mods::default() }, Mods { cmd: true, ..Mods::default() });
    let d = Mods::default();
    let script: Vec<(Option<Key>, Key, Mods)> = vec![
        (None, Key::Up, d), (None, Key::Down, sh), (None, Key::Down, sh), (Some(Key::D), Key::Digit(3), d), (None, Key::Escape, d),
        (None, Key::X, d), (Some(Key::X), Key::Up, d), (Some(Key::C), Key::Right, d), (Some(Key::N), Key::Right, d), (Some(Key::Z), Key::Left, d),
        (None, Key::Right, al), (Some(Key::X), Key::Up, d), (None, Key::Left, d), (None, Key::Q, d), (None, Key::Down, d), (None, Key::W, d),
        (None, Key::Down, sh), (None, Key::Right, sh), (None, Key::C, cm), (None, Key::Down, d), (None, Key::V, cm), (None, Key::L, d),
        (Some(Key::D), Key::Digit(0), d), (None, Key::Backspace, d), (None, Key::Z, cm), (None, Key::Z, cm), (None, Key::G, d), (None, Key::Down, d),
        (None, Key::Down, d), (None, Key::Down, d), (None, Key::Down, d), (None, Key::Down, d), (None, Key::Down, d), (None, Key::Down, d), (None, Key::Down, d), (None, Key::Down, d),
        (None, Key::Up, al), (None, Key::Down, al), (None, Key::Enter, sh), (None, Key::K, d), (None, Key::Enter, d), (None, Key::I, d), (None, Key::Space, d),
        (Some(Key::M), Key::Right, d), (None, Key::Tab, d), (None, Key::D, d), (None, Key::Down, d), (None, Key::Tab, d), (None, Key::Right, d), (None, Key::Tab, d), (None, Key::Down, d), (Some(Key::X), Key::Right, d), (None, Key::Tab, d),
    ];
    for (h, k, m) in script {
        if let Some(h) = h { app.act_down(h, d, false, now); }
        app.act_down(k, m, false, now); app.act_up(k);
        if let Some(h) = h { app.act_up(h); }
        now += 0.01; app.update(now); app.player.drain(now); view::draw(&mut c, &app, now);
    }
    for l in [noteline_core::Layout::Bars, noteline_core::Layout::Overview] { app.layout = l; view::draw(&mut c, &app, now); }
    let _ = noteline_core::library::export_midi(&app.song);
    let _ = Song::from_text(&app.song.to_text()).expect("re-load of own text");
}

fn one_voice(rows: &str, extra: &str) -> String {
    format!("tracker 1\nbpm 120\nloop -\nseq 0\ntrack 0 0 0\npattern\nvoice\nrows {rows}\n{extra}\n")
}

#[test]
fn hostile_cases() {
    std::panic::set_hook(Box::new(|i| { *LOC.lock().unwrap() = i.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default(); }));
    let grid = "0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15";
    let cases: Vec<(&str, String)> = vec![
        ("len NaN", one_voice(grid, "note 0 60 80 NaN 0")),
        ("off NaN", one_voice(grid, "note 0 60 80 10 NaN")),
        ("time NaN", one_voice(grid, "note NaN 60 80 10 0")),
        ("time 1e300", one_voice(grid, "note 1e300 60 80 10 0")),
        ("time -5", one_voice(grid, "note -5 60 80 10 0")),
        ("rows NaN", one_voice("0 NaN", "")),
        ("rows NaN first", one_voice("NaN 1 2", "")),
        ("rows single 0", one_voice("0", "note 0 60 80 10 0")),
        ("rows start 5", one_voice("5 6", "note 5 60 80 10 0")),
        ("rows beyond 16", one_voice("0 8 20 40", "note 20 60 80 10 0")),
        ("rows negative", one_voice("-4 0 8", "note -4 60 80 10 0")),
        ("rows inf", one_voice("0 inf", "")),
        ("rows 1e300", one_voice("0 1e300", "")),
        ("rows dense", one_voice(&(0..2000).map(|i| format!("{}", i as f64 * 0.008)).collect::<Vec<_>>().join(" "), "")),
        ("split n0", one_voice(grid, "split 0 4 0")),
        ("split NaN", one_voice(grid, "split NaN NaN NaN")),
        ("split huge n", one_voice(grid, "split 0 16 1e12")),
        ("link NaN", one_voice(grid, "link NaN 4")),
        ("link inf", one_voice(grid, "link -inf inf")),
        ("point NaN", "tracker 1\nseq 0\ntrack 0 0 0 cc 1\npattern\nvoice\nrows 0 4\npoint NaN 1 1\npoint 0 2 2".into()),
        ("cc point beyond", "tracker 1\nseq 0\ntrack 0 0 0 cc 1\npattern\nvoice\nrows 0 4\npoint 40 1 1\npoint 0 127 50".into()),
        ("fx T huge", one_voice(grid, "note 0 60 80 10 0 T 99999 R 99999 C -5 S 99 K -3")),
        ("loop huge", "tracker 1\nloop 0 18446744073709551615\nseq 0\ntrack 0 0 0\npattern\nvoice\nrows 0".into()),
        ("bpm NaN", "tracker 1\nbpm NaN\nseq 0\ntrack 0 0 0\npattern\nvoice\nrows 0".into()),
        ("seq long", format!("tracker 1\nseq {}\ntrack 0 0 0\npattern\nvoice\nrows 0", vec!["0"; 5000].join(" "))),
        ("200 patterns", format!("tracker 1\nseq 150\ntrack 0 0 0\n{}", "pattern\nvoice\nrows 0\n".repeat(200))),
        ("17 tracks", format!("tracker 1\nseq 0\n{}pattern\n{}", "track 0 0 0\n".repeat(17), "voice\nrows 0\n".repeat(17))),
        ("16 tracks", format!("tracker 1\nseq 0\n{}pattern\n{}", "track 0 0 0\n".repeat(16), "voice\nrows 0\n".repeat(16))),
        ("note midi huge", one_voice(grid, "note 0 1e300 1e300 1e300 1e300")),
        ("cc 300", "tracker 1\nseq 0\ntrack 0 0 0 cc 300\npattern\nvoice\nrows 0".into()),
        ("track root huge", "tracker 1\nseq 0\ntrack 0 99999999999999 0\npattern\nvoice\nrows 0".into()),
        ("many same time", one_voice("0 0.00001 0.00002", "note 0 60 80 10 0\nnote 0.00001 60 80 10 0")),
    ];
    let mut panics = vec![];
    for (name, t) in cases {
        let r = catch_unwind(AssertUnwindSafe(|| match Song::from_text(&t) { Some(s) => { exercise(s); "loaded" } None => "rejected" }));
        match r { Ok(m) => eprintln!("{name}: ok ({m})"), Err(e) => panics.push(format!("{name}: PANIC {} {}", LOC.lock().unwrap(), e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default())) }
    }
    let _ = std::panic::take_hook();
    // (2026-11-26: it only printed them, so a case that panicked passed)
    assert!(panics.is_empty(), "hostile song text panics: {panics:#?}");
}

#[test]
fn fuzz_from_text() {
    std::panic::set_hook(Box::new(|i| { *LOC.lock().unwrap() = i.location().map(|l| format!("{}:{}", l.file(), l.line())).unwrap_or_default(); }));
    let base = Song::demo().to_text();
    let mut rng = Rng(0x1234_5678_9abc_def1);
    let mut fails: Vec<(String, String)> = vec![];
    let n: usize = std::env::var("FUZZ_N").ok().and_then(|s| s.parse().ok()).unwrap_or(200);   // FUZZ_N=5000 for a long run
    for _ in 0..n {
        let t = mutate(&base, &mut rng);
        let r = catch_unwind(AssertUnwindSafe(|| { if let Some(s) = Song::from_text(&t) { exercise(s); } }));
        if let Err(e) = r {
            let msg = LOC.lock().unwrap().clone() + " " + &e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default();
            let diff: Vec<&str> = t.lines().filter(|l| !base.lines().any(|b| b == *l)).collect();
            fails.push((msg, diff.join(" | ")));
        }
    }
    let _ = std::panic::take_hook();
    let mut seen = std::collections::BTreeMap::new();
    for (m, d) in &fails { seen.entry(m.chars().take(160).collect::<String>()).or_insert(d.clone()); }
    for (m, d) in &seen { eprintln!("PANIC: {m}\n   diff: {}", d.chars().take(300).collect::<String>()); }
    eprintln!("{} failures", fails.len());
}
