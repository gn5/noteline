//! The score view of a song, for checking its engraving against printed scores: `SONG=path.song BARS=0,4,8
//! [SCALE=3] cargo run --release -p noteline-core --example score_shot` writes target/frames/score_<name>_<bar>.png, the
//! screen with SCORE on and the cursor in each bar, and target/frames/score_<name>_<bar>_panel.png (the score alone).
use noteline_core::model::Song;
use noteline_core::{view, App, Canvas};

fn main() {
    let path = std::env::var("SONG").expect("SONG=path to a .song");
    let text = std::fs::read_to_string(&path).expect("the song");
    let song = Song::from_text(&text).expect("song text");
    let name: String = std::path::Path::new(&path).file_stem().unwrap().to_string_lossy().chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    let scale: f32 = std::env::var("SCALE").ok().and_then(|s| s.parse().ok()).unwrap_or(2.0);
    let bars: Vec<usize> = std::env::var("BARS").unwrap_or("0".into()).split(',').filter_map(|s| s.trim().parse().ok()).collect();
    let mut app = App::new(song);
    app.score = true;
    std::fs::create_dir_all("target/frames").unwrap();
    let t0 = std::time::Instant::now();
    let s = noteline_core::score::Score::of(&app.song);
    println!("score: {} bars, key {:?}, meter {}/{}, {:.2} ms", s.bars.len(), s.key, s.meter.num, s.meter.den, t0.elapsed().as_secs_f64() * 1e3);
    let t0 = std::time::Instant::now();
    let plan = noteline_core::score::Score::plan_of(&app.song, true);
    println!("staves {:?} {:.3} ms, octave lines in bars {:?}", plan.clefs, t0.elapsed().as_secs_f64() * 1e3,
        s.bars.iter().filter(|b| b.staves.iter().any(|x| x.ott != 0)).map(|b| b.slot + 1).collect::<Vec<_>>());
    // every bar as engraved, one line an event, to compare with a printed edition's source
    if let Ok(f) = std::env::var("DUMP_ALL") {
        let m = |t: i64| t as f64 / noteline_core::model::TK as f64 / 4.0;   // quarters
        let mut o = format!("score {} {} key {} {}\n", s.meter.num, s.meter.den, s.key.fifths, s.key.minor);
        for (bi, b) in s.bars.iter().enumerate() {
            for (st, sb) in b.staves.iter().enumerate() {
                o += &format!("staff {bi} {} {st} {:?} {}\n", b.slot, sb.clef, sb.ott);
                for (li, l) in sb.layers.iter().enumerate() {
                    for (ei, e) in l.evs.iter().enumerate() {
                        let tup = e.tuplet.map_or(0, |t| l.tuplets.get(t as usize).map_or(99, |t| t.num));
                        o += &format!("ev {li} {} {} {} {} {} {} {} {} |", m(e.at), m(e.span), e.value, e.dots, e.rest as u8, e.beam.map_or(-1, |b| b as i64), tup, l.sparse as u8);
                        for h in &e.heads { o += &format!(" {},{},{},{},{}", h.midi, h.step, h.alter, h.acc.unwrap_or(9), h.tie as u8); }
                        o += "\n"; let _ = ei;
                    }
                }
            }
        }
        std::fs::write(&f, o).unwrap();
    }
    if let Some(d) = std::env::var("DUMP").ok().and_then(|d| d.parse::<usize>().ok()) {
        for (st, sb) in s.bars[d].staves.iter().enumerate() {
            for (li, l) in sb.layers.iter().enumerate() {
                println!("staff {st} layer {li} up {:?} sparse {}", l.up, l.sparse);
                for e in &l.evs { println!("  at {} value {} dots {} rest {} beam {:?} heads {:?}", e.at, e.value, e.dots, e.rest, e.beam, e.heads.iter().map(|h| h.midi).collect::<Vec<_>>()); }
            }
        }
    }
    for b in bars {
        app.seq_cur = b.min(app.song.seq.len() - 1);
        app.update(0.0);
        if std::env::var("ROWS").is_ok() {
            let (v, org) = view::shown(&app, app.cur_v);
            println!("cur_t {} half {:?} rows {:?} org {:?}", noteline_core::model::time_of(app.cur_t), view::half_page(&app).map(|h| (noteline_core::model::time_of(h.0), noteline_core::model::time_of(h.1))), v.rows.iter().map(|t| noteline_core::model::time_of(*t)).collect::<Vec<_>>(), org);
        }
        let mut c = Canvas::new(view::W, view::H, scale);
        let t = std::time::Instant::now();
        view::draw(&mut c, &app, 0.0);
        println!("bar {b}: drawn in {:.2} ms", t.elapsed().as_secs_f64() * 1e3);
        let f = format!("target/frames/score_{name}_{b}.png");
        std::fs::write(&f, c.to_png()).unwrap();
        // the panel alone
        let (y0, y1) = ((292.0 * scale) as usize, ((view::PLAY_Y - 12.0) * scale) as usize);
        let (x0, x1) = ((130.0 * scale) as usize, c.w);
        let mut p = Canvas::new(view::W, view::H, scale);
        p.w = x1 - x0; p.h = y1 - y0;
        p.buf = (y0..y1).flat_map(|y| c.buf[y * c.w + x0..y * c.w + x1].to_vec()).collect();
        std::fs::write(format!("target/frames/score_{name}_{b}_panel.png"), p.to_png()).unwrap();
        println!("{f}");
    }
}
