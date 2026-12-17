//! `NOTELINE_TIMING=8 tracker`: plays a 16th-note pulse (MIDI channel 1, no built-in sound) for that many
//! seconds with no window, listens to its own MIDI out (the virtual "Noteline" port) and prints how exactly
//! the notes keep time: each note-on's time stamp against the 16th grid, and when it really arrived.
//! Then the audio side (NOTELINE_TRACE's line: blocks, late events, busy blocks, resyncs). It uses
//! target/test-songs/timing unless NOTELINE_LIBRARY / NOTELINE_SESSION say otherwise: the real library stays untouched. NOTELINE_TIMING_WINDOW=1:
//! with the window open and drawing the playback meanwhile. NOTELINE_TIMING_BUSY=20: with the app busy that many ms now and then.

use crate::hosttime::{HostClock, Timing};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use noteline_core::{model::Song, App};

const PULSE: &str = "tracker 1\nbpm 120\nseq 0\ntrack 0 1 0 name PULSE\npattern\nvoice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n";

pub fn run(app: &Arc<Mutex<App>>, clock: Instant, timing: &Timing, secs: f64) {
    let mut text = PULSE.to_string();
    for i in 0..16 { text += &format!("note {i} {} 100 6 0\n", if i % 4 == 0 { 60 } else { 64 }); }
    let song = Song::from_text(&text).expect("the pulse song");
    let step = song.step_dur();
    // NOTELINE_TIMING_BUSY=20: the app taken for that many ms six times a second, as listing a folder or loading a song does
    if let Some(ms) = std::env::var("NOTELINE_TIMING_BUSY").ok().and_then(|s| s.parse().ok()) {
        let app = app.clone();
        std::thread::spawn(move || loop {
            std::thread::sleep(Duration::from_millis(167));
            let _held = app.lock().unwrap_or_else(|e| e.into_inner());
            std::thread::sleep(Duration::from_millis(ms));
        });
    }
    // listen to the app's own port
    let got: Arc<Mutex<Vec<(f64, f64)>>> = Arc::default();       // (stamp, arrived) in app seconds
    let input = {
        let m = midir::MidiInput::new("Noteline timing").expect("CoreMIDI");
        let port = m.ports().into_iter().find(|p| m.port_name(p).ok().as_deref() == Some("Noteline")).expect("the virtual Noteline port");
        let (got, host) = (got.clone(), timing.host);
        m.connect(&port, "timing", move |us, msg, _| {
            let arrived = host.secs(HostClock::now_host());
            if msg.len() == 3 && msg[0] & 0xF0 == 0x90 && msg[2] > 0 { got.lock().unwrap().push((host.secs_ns(us as f64 * 1000.0), arrived)); }
        }, ()).expect("connect to Noteline")
    };
    std::thread::sleep(Duration::from_millis(300));
    let _ = timing.stats.take();
    {
        let mut a = app.lock().unwrap();
        let now = clock.elapsed().as_secs_f64();
        a.load_song(song, now);
        a.player.lock_start = None; a.player.lock_end = None;
        let lead = a.player.lead;
        let s = a.song.clone();
        a.player.start(&s, 0, 0, noteline_core::player::PlayMode::BarStart, 0, now);
        println!("playing a 16th pulse at 120 bpm for {secs} s (start lead {:.1} ms)", lead * 1e3);
    }
    let started = Instant::now();
    let mut lines = vec![];
    while started.elapsed().as_secs_f64() < secs {
        std::thread::sleep(Duration::from_secs(2));
        lines.push(timing.stats.take());
    }
    { let mut a = app.lock().unwrap(); let now = clock.elapsed().as_secs_f64(); a.player.stop(now); }
    std::thread::sleep(Duration::from_millis(200));
    drop(input);
    let notes = got.lock().unwrap().clone();
    for l in &lines { println!("{l}"); }
    if notes.len() < 3 { println!("MIDI: {} note-ons came back: is MIDI OUT the virtual port?", notes.len()); return; }
    // the grid: the first note, then every 16th
    let t0 = notes[0].0;
    let dev: Vec<f64> = notes.iter().map(|(s, _)| { let k = ((s - t0) / step).round(); s - (t0 + k * step) }).collect();
    let arr: Vec<f64> = notes.iter().map(|(s, a)| a - s).collect();
    let stat = |v: &[f64]| {
        let mut w = v.to_vec(); w.sort_by(|a, b| a.partial_cmp(b).unwrap());
        (w[0] * 1e3, w[w.len() / 2] * 1e3, w[(w.len() * 99 / 100).min(w.len() - 1)] * 1e3, w[w.len() - 1] * 1e3)
    };
    let (a, b, c, d) = stat(&dev);
    println!("MIDI: {} note-ons; time stamp off the 16th grid: min {a:+.3} median {b:+.3} 99 % {c:+.3} max {d:+.3} ms", notes.len());
    let (a, b, c, d) = stat(&arr);
    println!("      arrived after its time stamp:          min {a:+.3} median {b:+.3} 99 % {c:+.3} max {d:+.3} ms");
}
