//! Standalone tracker: opens a window, reads the keyboard, and plays MIDI out of a virtual port
//! called "Noteline" that Renoise (or any MIDI app) can select as an input. No sound engine yet.
//!
//! Threads: the main thread runs the macOS window (`noteline_mac`: every key event handled and drawn
//! the moment it arrives, 60 fps otherwise); a MIDI thread wakes every millisecond, schedules ahead
//! and sends whatever is due. Both share the `App` behind a mutex. A third thread autosaves.

use std::sync::atomic::{AtomicBool, Ordering};
use std::cell::RefCell;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use noteline_core::{library, model::Song, Act, App, Key};
use noteline_core::app::{HistoryStep, Session};

#[cfg(feature = "sound")]
mod au;
#[cfg(feature = "sound")]
mod audio;
#[cfg(feature = "sound")]
mod auwin;
mod config;
mod hosttime;
mod midiout;
mod timing_check;
#[cfg(feature = "sound")]
mod devices;

/// The autosave: after every key the whole state (song, file, cursor, view) goes to a writer thread,
/// which writes only the newest one, safely (a temporary file, then renamed over the old one), to
/// `~/Documents/Noteline/.session`. Keys never wait for the disk. Opening the app comes back to it.
/// Undo / redo steps go in `.session.steps/<id>`, each written once when it appears and deleted when it
/// drops off the history, so a key costs one small write however long the history is.
/// To the writer thread. The state and the steps come as quick copies (the song shares its patterns): they become
/// text there, so a key never waits for a long song to be written out while it holds the app.
enum Save { State(Box<Session>), Step(u64, Box<HistoryStep>), Drop(u64), #[cfg(feature = "sound")] Rig(&'static str, Box<noteline_core::rig::Rig>), Quit }

fn steps_dir() -> PathBuf { session_path().with_extension("steps") }

fn write_atomic(path: &std::path::Path, text: &str) {
    let tmp = path.with_extension("tmp");
    if std::fs::write(&tmp, text).is_ok() { let _ = std::fs::rename(&tmp, path); }
}

/// On start and on quit: a copy of the song in `<library>/autosaves` ("2026-11-21 14.32.05 quit groove.song"),
/// unless the newest one there is the same song.
fn autosave(a: &App, when: &str) {
    let name = a.files.file.as_ref().and_then(|f| f.file_stem()).map(|s| s.to_string_lossy().to_string()).unwrap_or_else(|| "unsaved".into());
    match library::autosave(&a.files.root, &format!("{} {when} {name}", library::stamp_now()), &a.song) {
        Ok(Some(p)) => if std::env::var_os("NOTELINE_TRACE").is_some() { eprintln!("autosave {}", p.display()); },
        Ok(None) => {}
        Err(e) => eprintln!("autosave failed: {e}"),
    }
}

/// The rigs (what the EWI and the SL88 play: `noteline_core::rig`), each in its file beside the songs.
#[cfg(feature = "sound")]
type Rigs = [noteline_core::rig::Rig; noteline_core::rig::RIGS];
#[cfg(feature = "sound")]
fn read_rigs() -> Rigs {
    std::array::from_fn(|k| {
        let p = library::default_root().join(noteline_core::rig::KINDS[k].file);
        let Ok(t) = std::fs::read_to_string(&p) else { return Default::default() };
        noteline_core::rig::Rig::from_text(&t).unwrap_or_else(|| { set_aside(&p); Default::default() })
    })
}
/// A file this build can't read (a newer one wrote it) copied beside itself as "<name>.unread", before it is written over.
fn set_aside(p: &std::path::Path) {
    let mut to = p.as_os_str().to_owned();
    to.push(".unread");
    let _ = std::fs::copy(p, to);
}
/// The built-in sounds (the SOUNDS page), then what the EWI and the SL88 play (kept beside the songs, not in them): in that order,
/// as the EWI may play one of them and must sound before any key is pressed.
#[cfg(feature = "sound")]
fn with_sounds(a: &mut App, rigs: Rigs) {
    (a.shell.sound_params, a.shell.sound_arts, a.shell.shapes) = (noteline_synth::params, noteline_synth::articulations, noteline_synth::SHAPES);
    a.set_rigs(rigs);
}
/// Those that changed since the last time, for the writer thread (the app is locked here: no disk).
#[cfg(feature = "sound")]
fn save_rigs(a: &App, was: &mut Rigs, save: &Sender<Save>) {
    for ((rig, was), kind) in a.rigs.iter().zip(was.iter_mut()).zip(&noteline_core::rig::KINDS) {
        if rig == was { continue; }
        *was = rig.clone();
        let _ = save.send(Save::Rig(kind.file, Box::new(rig.clone())));
    }
}

fn session_path() -> PathBuf { std::env::var_os("NOTELINE_SESSION").map(PathBuf::from).unwrap_or_else(|| library::default_root().join(".session")) }

fn writer(rx: Receiver<Save>) {
    let (path, dir) = (session_path(), steps_dir());
    let _ = std::fs::create_dir_all(&dir);
    while let Ok(msg) = rx.recv() {
        let (mut text, mut quit, mut drops) = (None, false, vec![]);
        // steps first (the state names them), the newest state only, deletes last
        let mut take = |m: Save| match m {
            Save::State(t) => text = Some(t),
            Save::Step(id, t) => write_atomic(&dir.join(id.to_string()), &t.text()),
            Save::Drop(id) => drops.push(id),
            #[cfg(feature = "sound")]
            Save::Rig(file, rig) => write_atomic(&library::default_root().join(file), &rig.to_text()),
            Save::Quit => quit = true,
        };
        take(msg);
        while let Ok(m) = rx.try_recv() { take(m); }   // keys came faster than the disk: only the newest state counts
        if let Some(t) = text { write_atomic(&path, &t.text()); }
        for id in drops { let _ = std::fs::remove_file(dir.join(id.to_string())); }
        if quit { break; }
    }
}

struct Standalone { app: Arc<Mutex<App>>, clock: Instant, save: Sender<Save>, last: RefCell<Session>, written: RefCell<HashSet<u64>>,
    engine: Arc<Mutex<config::Engine>>, on_setup: std::cell::Cell<bool>,
    /// when to look for instruments plugged in or out next (app seconds)
    look_at: std::cell::Cell<f64>,
    /// the rigs as last written
    #[cfg(feature = "sound")]
    rigs: Arc<Mutex<Rigs>> }

impl Standalone {
    /// The SETUP page: fresh device and port lists when it opens; a changed choice applied once X is up
    /// (with the app unlocked: stopping the audio waits for its callback, which locks the app).
    fn setup(&self) {
        let mut a = self.app.lock().unwrap_or_else(|e| e.into_inner());
        let on = a.focus == noteline_core::app::Focus::Setup;
        if on && !self.on_setup.get() {
            if let Some(mut s) = a.setup.take() {            // (asking macOS takes a while: with the app let go)
                drop(a);
                s.keep();
                s.rows = config::Engine::rows(&s);
                a = self.app.lock().unwrap_or_else(|e| e.into_inner());
                a.setup = Some(s);
            }
        }
        self.on_setup.set(on);
        let mut engine = self.engine.lock().unwrap_or_else(|e| e.into_inner());
        if a.setup.as_ref().is_some_and(|s| s.changed) && !a.is_held(Act::Edit) {
            let mut s = a.setup.take().unwrap();
            drop(a);
            s.changed = false;
            s.keep();
            s.rows = config::Engine::rows(&s);                // another device: its rates and buffers
            // a plugin's window open: its settings into the song before the audio, and its unit, start again
            #[cfg(feature = "sound")]
            if engine.audio_restarts(&s) { let r = engine.audio.as_ref().map(|a| a.rack()); auwin::close(&self.app, r.as_ref(), true); }
            engine.apply(&mut s);
            a = self.app.lock().unwrap_or_else(|e| e.into_inner());
            a.setup = Some(s);
        }
        engine.follow_cursor(&a);
    }
}

impl Standalone {
    /// NOTELINE_NOTES=file: each note of the EWI and the SL88 as it came and as it was played, a line each: rig, came / played, ms, on / off,
    /// note, velocity, STEPS WAIT, LEAPS WAIT, WHILE MOVING.
    fn write_notes(&self) {
        let Some(path) = std::env::var_os("NOTELINE_NOTES") else { return };
        let rigs = self.app.lock().unwrap_or_else(|e| e.into_inner()).shell.rigs.clone();
        let mut text = String::new();
        for (k, e) in rigs.iter().enumerate() {
            e.keep_diary();
            for (played, t, m, [step, leap, moving]) in e.diary() {
                let on = m[0] & 0xF0 == 0x90 && m[2] > 0;
                text += &format!("{k} {} {:.2} {} {} {} {step} {leap} {moving}\n", if played { "played" } else { "came" }, t * 1000.0, if on { "on" } else { "off" }, m[1], m[2]);
            }
        }
        if text.is_empty() { return; }
        if let Ok(mut f) = std::fs::OpenOptions::new().create(true).append(true).open(path) { let _ = std::io::Write::write_all(&mut f, text.as_bytes()); }
    }
    /// An instrument plugged in plays at once, on whatever page you are (one unplugged lets its keys go), and the status
    /// line says so.
    fn instruments(&self) {
        let due = self.clock.elapsed().as_secs_f64();
        if due >= self.look_at.get() {
            self.look_at.set(due + 0.5);
            self.write_notes();
            let (news, outs) = { let mut e = self.engine.lock().unwrap_or_else(|e| e.into_inner()); (e.plugged(), e.outs_moved()) };
            // the output device or the MIDI port in use went, or the one chosen is back
            if outs {
                if let Some(s) = self.app.lock().unwrap_or_else(|e| e.into_inner()).setup.as_mut() { s.changed = true; }
                self.setup();
            }
            if let Some((came, gone)) = news {
                let mut a = self.app.lock().unwrap_or_else(|e| e.into_inner());
                let what = [(came, "plugged in"), (gone, "unplugged")].iter().filter(|(v, _)| !v.is_empty()).map(|(v, w)| format!("{} {w}", v.join(", "))).collect::<Vec<_>>().join(" · ");
                if std::env::var_os("NOTELINE_TRACE").is_some() { eprintln!("MIDI in: {what}"); }
                if !what.is_empty() { a.ms_msg = Some((a.last_key_at, what)); }    // (shown until the next key)
                if let Some(s) = a.setup.as_mut() { s.changed = true; }
                a.shell.redraw.set(true);
                drop(a);
                self.setup();
            }
        }
        let (mut a, engine) = (self.app.lock().unwrap_or_else(|e| e.into_inner()), &self.engine);
        if !a.player.cue.learning() && a.focus == noteline_core::app::Focus::Setup {
            let names = engine.lock().unwrap_or_else(|e| e.into_inner()).names.clone();
            let learnt = a.cue_learnt(&names);
            drop(a);
            if learnt { self.setup(); }
        }
    }
    #[cfg(feature = "sound")]
    fn rack(&self) -> Option<Arc<Mutex<au::Rack>>> { self.engine.lock().unwrap_or_else(|e| e.into_inner()).audio.as_ref().map(|a| a.rack()) }
    /// Send what changed since the last time: new undo steps, dropped ones, the state.
    fn autosave(&self) {
        let a = self.app.lock().unwrap_or_else(|e| e.into_inner());
        #[cfg(feature = "sound")]
        if !a.is_held(Act::Edit) { save_rigs(&a, &mut self.rigs.lock().unwrap_or_else(|e| e.into_inner()), &self.save); }     // (not at every step of a held arrow)
        let state = a.session();
        if *self.last.borrow() == state { return; }
        let (u, r) = a.history_ids();
        let now: HashSet<u64> = u.into_iter().chain(r).collect();
        let mut w = self.written.borrow_mut();
        for id in now.difference(&w) { if let Some(t) = a.history_step(*id) { let _ = self.save.send(Save::Step(*id, Box::new(t))); } }
        for id in w.difference(&now) { let _ = self.save.send(Save::Drop(*id)); }
        *w = now;
        let _ = self.save.send(Save::State(Box::new(state.clone())));
        *self.last.borrow_mut() = state;
    }
}

impl noteline_mac::Host for Standalone {
    fn can_quit(&self) -> bool { true }                    // both controller sticks pressed in: quit
    fn with_app(&self, f: &mut dyn FnMut(&mut App, f64)) {
        let mut a = self.app.lock().unwrap_or_else(|e| e.into_inner());
        f(&mut a, self.clock.elapsed().as_secs_f64());
    }
    /// Cmd+Z / Shift+Cmd+Z undo / redo, Cmd+C / V copy / paste, Cmd+S save; Cmd+Q stays the menu's.
    fn ours_with_cmd(&self, k: Key) -> bool { matches!(k, Key::Z | Key::C | Key::V | Key::S | Key::Y) }
    fn after_key(&self) {
        #[cfg(feature = "sound")]
        auwin::after_key(&self.app, self.rack());
        self.setup();
        self.autosave();
    }
    /// A plugin window closed by its button: its state is in the song now, so save. Twice a second, whether an instrument
    /// was plugged in or out; and a cue touched while SETUP was learning it.
    fn tick(&self) {
        self.instruments();
        #[cfg(feature = "sound")]
        if auwin::tick(&self.app, self.rack()) { self.autosave(); }
    }
}

fn main() {
    // the timing check never touches the real library (its .setup, songs and session)
    if std::env::var_os("NOTELINE_TIMING").is_some() {
        if std::env::var_os("NOTELINE_LIBRARY").is_none() { std::env::set_var("NOTELINE_LIBRARY", "target/test-songs/timing"); }
        if std::env::var_os("NOTELINE_SESSION").is_none() { std::env::set_var("NOTELINE_SESSION", "target/test-songs/timing/.session"); }
    }
    #[cfg(feature = "sound")]
    match std::env::var("NOTELINE_AU").as_deref() { Ok("list") => { au::print_all(); return; } Ok("mixlaw") => { au::mix_law(); return; } Ok("render") => { au::render_check(); return; } Ok("shot") => { au::shot_all(); return; } Ok("sweep") => { au::sweep(); return; } Ok("insert") => { au::insert_check(); return; } Ok("rig") => { au::rig_check(); return; } _ => {} }
    // come back to where the app was closed (the demo song the first time; with the built-in sounds, the drums demo on the drum grid)
    // the first launch (no .welcome in the library yet): the 2-5-1 loop, calm to learn on, and the tour on the status line
    let welcome = library::default_root().join(".welcome");
    let first = !welcome.exists();
    let mut a = App::new(if !cfg!(feature = "sound") { Song::demo() } else if first { Song::two_five_one() } else { Song::drum_demo() });
    if cfg!(feature = "sound") { a.show_drums(); }
    a.shell.sound_on = cfg!(feature = "sound");
    a.use_keys_file(library::default_root().join(".keys"));   // keys remapped on the help page (the plugin reads the same file)
    #[cfg(feature = "sound")]
    {
        with_sounds(&mut a, read_rigs());
        a.shell.capture = Some(au::capture_render);   // the SAMPLE page: any instrument, an Audio Unit too
        // the Audio Units on this Mac: the tracks page's SOUND (instruments) and AU FX (effects)
        a.shell.au_instruments = au::list("aumu");
        a.shell.au_effects = au::list("aufx");
        // the demos are on the files page too: "demo" is the drums demo (once over the older demo, which was the
        // showcase: that one is "showcase" now), the band showcase, the metal groove
        let root = library::default_root();
        let _ = std::fs::create_dir_all(&root);
        let marker = root.join(".demo-wave");
        if !marker.exists() { let _ = std::fs::write(root.join("demo.song"), Song::drum_demo().to_text()); let _ = std::fs::write(&marker, ""); }
        for (name, song) in [("demo.song", Song::drum_demo()), ("showcase.song", Song::showcase()), ("metal demo.song", Song::metal_demo()), ("piano demo.song", Song::piano_demo_built_in()), ("2-5-1 loop.song", Song::two_five_one())] {
            let demo = root.join(name);
            if !demo.exists() { let _ = std::fs::write(&demo, song.to_text()); }
        }
        // Bach, once: a folder of its own (left alone after, so pieces moved or deleted stay so)
        let bach = root.join("Bach");
        if !bach.exists() && std::fs::create_dir_all(&bach).is_ok() {
            for (name, text) in noteline_core::model::BACH { let _ = std::fs::write(bach.join(name), text); }
        }
    }
    // the SETUP page (Alt+8): devices and ports as they are now, on the choices saved last time
    {
        let saved = noteline_core::setup::Setup::saved(&std::fs::read_to_string(config::path()).unwrap_or_default());
        let mut s = noteline_core::setup::Setup::default();
        s.saved = saved;
        s.rows = config::Engine::rows(&s);
        a.setup = Some(s);
    }
    if let Ok(text) = std::fs::read_to_string(session_path()) {
        // the undo steps stay on disk until undo comes to them
        let there: HashSet<u64> = std::fs::read_dir(steps_dir()).into_iter().flatten().flatten().filter_map(|e| e.file_name().to_str()?.parse().ok()).collect();
        let read = |id: u64| std::fs::read_to_string(steps_dir().join(id.to_string())).ok();
        if !a.restore_session_later(&text, 0.0, &|id| there.contains(&id), Box::new(read)) { eprintln!("could not read {}; starting with the demo song", session_path().display()); set_aside(&session_path()); }
    }
    if first { a.start_tour(); let _ = std::fs::write(&welcome, ""); }
    autosave(&a, "start");
    #[cfg(feature = "sound")]
    let rigs = Arc::new(Mutex::new(a.rigs.clone()));
    let last = RefCell::new(a.session());
    // the steps on disk are the restored ones; anything else there is left over (a crash mid-write)
    let written: HashSet<u64> = { let (u, r) = a.history_ids(); u.into_iter().chain(r).collect() };
    if let Ok(rd) = std::fs::read_dir(steps_dir()) {
        for e in rd.flatten() {
            let keep = e.file_name().to_str().and_then(|n| n.parse::<u64>().ok()).is_some_and(|id| written.contains(&id));
            if !keep { let _ = std::fs::remove_file(e.path()); }
        }
    }
    let written = RefCell::new(written);
    let app = Arc::new(Mutex::new(a));
    // presets the effects keep as files (Valhalla's: ~760 small files, ~80 ms cold): read off the main thread, PRESET
    // walks them once they are in
    #[cfg(feature = "sound")]
    {
        let effects = app.lock().unwrap().shell.au_effects.clone();
        let app = app.clone();
        std::thread::spawn(move || {
            let found: Vec<_> = effects.iter().map(|(id, name)| (id.clone(), noteline_core::aufx::files::read(&noteline_core::aufx::files::roots(id, name))))
                .filter(|(_, f)| !f.is_empty()).collect();
            if std::env::var_os("NOTELINE_TRACE").is_some() { eprintln!("preset files: {:?}", found.iter().map(|(i, f)| (i.as_str(), f.len())).collect::<Vec<_>>()); }
            let mut a = app.lock().unwrap_or_else(|e| e.into_inner());
            for (id, f) in found { a.shell.au_files.insert(id, Arc::new(f)); }
            a.shell.redraw.set(true);
        });
    }
    // the multisamples in the library (`<library>/Multisamples`, the SOUNDS page's browser): listed off the main thread
    #[cfg(feature = "sound")]
    {
        let app = app.clone();
        std::thread::spawn(move || {
            let list = noteline_core::multis::scan(&noteline_core::multis::root(&noteline_core::library::default_root()));
            let mut a = app.lock().unwrap_or_else(|e| e.into_inner());
            a.shell.multis = list;
            a.shell.redraw.set(true);
        });
    }
    let (save, rx) = channel();
    let writer_thread = std::thread::spawn(move || writer(rx));
    let clock = Instant::now();

    // with the built-in sounds the audio callback runs the player and leaves the MIDI-out messages here
    let outbox: Arc<Mutex<Vec<noteline_core::MidiEvent>>> = Arc::new(Mutex::new(Vec::with_capacity(8192)));
    // ---- audio and MIDI as the SETUP page says: the MIDI out port (the virtual "Noteline" one by default),
    // MIDI in, and with the sound engine the output device ----
    let (midi_tx, midi_rx) = channel::<midiout::Out>();
    let engine = Arc::new(Mutex::new(config::Engine::new(app.clone(), clock, outbox.clone(), midi_tx)));
    {
        let mut a = app.lock().unwrap_or_else(|e| e.into_inner());
        let mut s = a.setup.take().unwrap();
        drop(a);
        let mut e = engine.lock().unwrap_or_else(|e| e.into_inner());
        e.apply(&mut s);
        let mut a = app.lock().unwrap_or_else(|e| e.into_inner());
        a.setup = Some(s);
        e.follow_cursor(&a);
    }
    println!("MIDI and audio: the SETUP page (F+8). Press / in the window for keys.");
    let (audio_on, restarting, live) = { let e = engine.lock().unwrap_or_else(|e| e.into_inner()); (e.audio_on.clone(), e.restarting.clone(), e.live.clone()) };

    let running = Arc::new(AtomicBool::new(true));
    let timing = engine.lock().unwrap_or_else(|e| e.into_inner()).timing.clone();
    let midi_thread = {
        let (app, running, outbox) = (app.clone(), running.clone(), outbox.clone());
        let timing = timing.clone();
        std::thread::spawn(move || {
            // MIDI out: each message handed to CoreMIDI with the host time it is due (+ MIDI OUT TIMING). A port
            // gets it 10 ms early and CoreMIDI sends it at that time; the virtual port gets it when it is due
            // (this thread is a real-time one: it wakes within tens of µs).
            hosttime::realtime(0.001, 0.0002);
            let trace = std::env::var_os("NOTELINE_TRACE").is_some();
            let mut traced = Instant::now();
            let mut conn: Option<midiout::Out> = None;
            let all_off: Vec<(u64, [u8; 3])> = (0..16u8).map(|ch| (0, [0xB0 | ch, 123, 0])).collect();
            // in time order, stamped never before one handed over earlier (noteline-core's `transport`)
            let mut queue = noteline_core::transport::OutQueue::default();
            // without audio this thread runs the player (the shared transport, all of it MIDI out)
            let mut tr: noteline_core::transport::Transport<()> = noteline_core::transport::Transport::new();
            tr.beside_out = true;                                        // the RHY page's chain too
            let mut batch: Vec<(u64, [u8; 3])> = vec![];
            while running.load(Ordering::Relaxed) {
                // another port chosen on the SETUP page: the old one gets its notes off first
                while let Ok(c) = midi_rx.try_recv() {
                    // what the old port still holds (handed over ahead) is dropped first, then its notes off; the new one is
                    // told the pitch-bend range again before its first bend
                    if let Some(old) = conn.replace(c) { old.flush(); old.send(&all_off); }
                    app.lock().unwrap_or_else(|e| e.into_inner()).player.new_port();
                }
                let t = clock.elapsed().as_secs_f64();
                let off = timing.midi_offset.load(Ordering::Relaxed) as f64 * 1e-6;
                let ahead = if conn.as_ref().is_some_and(|c| c.schedules()) { 0.010 } else { 0.0 };
                if audio_on.load(Ordering::Acquire) || restarting.load(Ordering::Acquire) {
                    // what the audio callback queued for MIDI out (a block or more ahead)
                    queue.extend(outbox.lock().unwrap_or_else(|e| e.into_inner()).drain(..));
                } else {
                    // no audio: this thread runs the player, a little ahead, so each message is ready at its time; the
                    // app busy this moment (a key, a frame's drawing calls): what the player had ready, on time
                    let (lead, to) = ((ahead - off).max(0.0) + 0.01, t + ahead - off + 0.002);
                    match noteline_core::transport::lock_within(&app, Duration::ZERO) {
                        Some(mut a) => tr.block(&mut a, t, to, 0.0, None, Some(lead), 0.0, |_| None),
                        None => tr.skip(t, to, 0.0, 0.0, |_| None),
                    }
                    queue.extend(tr.out.iter().copied());
                    // MIDI in, played straight out (no audio to take it; the queue keeps its room for the MIDI-in callback)
                    queue.extend(live.lock().unwrap_or_else(|e| e.into_inner()).drain(..).map(|msg| noteline_core::MidiEvent { t: t - off, msg }));
                }
                batch.clear();
                queue.take(t, off, ahead, |due, msg| {
                    timing.stats.midi(due - t);
                    batch.push((timing.host.host(due), msg));   // its exact time, even if handed over a few µs after it
                });
                batch.sort_by_key(|m| m.0);                       // (in time order over the channels: a packet list has to be)
                if !batch.is_empty() { if let Some(c) = conn.as_ref() { c.send(&batch); } }
                if trace && traced.elapsed().as_secs_f64() >= 2.0 { eprintln!("{}", timing.stats.take()); traced = Instant::now(); }
                // sleep until the next message is due (at most 1 ms: new ones may come)
                let next = queue.next_due(off).map_or(0.001, |due| due - ahead - clock.elapsed().as_secs_f64());
                std::thread::sleep(Duration::from_secs_f64(next.clamp(0.00002, 0.001)));
            }
            if let Some(c) = conn.as_ref() { c.send(&all_off); }
        })
    };

    if let Some(secs) = std::env::var("NOTELINE_TIMING").ok().and_then(|s| s.parse::<f64>().ok()) {
        if std::env::var_os("NOTELINE_TIMING_WINDOW").is_some() {
            // with the window drawing meanwhile (the app quits when done)
            let (app, timing) = (app.clone(), timing.clone());
            std::thread::spawn(move || { std::thread::sleep(Duration::from_secs(2)); timing_check::run(&app, clock, &timing, secs); std::process::exit(0); });
        } else {
        timing_check::run(&app, clock, &timing, secs);
        running.store(false, Ordering::Relaxed);
        let _ = midi_thread.join();
        #[cfg(feature = "sound")]
        if let Some(a) = engine.lock().unwrap_or_else(|e| e.into_inner()).audio.take() { a.stop(); }
        return;
        }
    }

    // closing the window or Cmd+Q: stop the MIDI thread (it sends all notes off) before exiting
    let on_quit = {
        let (running, app, save, engine) = (running.clone(), app.clone(), save.clone(), engine.clone());
        #[cfg(feature = "sound")]
        let rigs = rigs.clone();
        Box::new(move || {
            running.store(false, Ordering::Relaxed);
            #[cfg(feature = "sound")]
            {   // a plugin window still open: its state goes into the song before the units go
                let rack = engine.lock().unwrap_or_else(|e| e.into_inner()).audio.as_ref().map(|a| a.rack());
                auwin::close(&app, rack.as_ref(), true);
            }
            #[cfg(feature = "sound")]
            if let Some(a) = engine.lock().unwrap_or_else(|e| e.into_inner()).audio.take() { a.stop(); }
            #[cfg(not(feature = "sound"))]
            let _ = &engine;
            let _ = midi_thread.join();
            let state = { let mut a = app.lock().unwrap_or_else(|e| e.into_inner()); autosave(&a, "quit");
                a.sessions_keep();                 // the open song's place in its session, if it is in one
                #[cfg(feature = "sound")]
                save_rigs(&a, &mut rigs.lock().unwrap_or_else(|e| e.into_inner()), &save);
                a.session() };
            let _ = save.send(Save::State(Box::new(state)));
            let _ = save.send(Save::Quit);
            let _ = writer_thread.join();          // the last state is on disk before the app exits
        })
    };
    let host = Box::new(Standalone { app, clock, save, last, written, engine, on_setup: std::cell::Cell::new(false), look_at: std::cell::Cell::new(0.0), #[cfg(feature = "sound")] rigs });
    if let Err(e) = noteline_mac::run_app(host, "Noteline", on_quit) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

#[cfg(all(test, feature = "sound"))]
mod tests {
    use super::*;
    /// The app just opened, its session back, no key pressed yet: the EWI plays the app's own sound picked last time (it was
    /// silent until the first key).
    #[test]
    fn the_ewi_sounds_before_any_key() {
        let session = App::new(Song::demo()).session_text();
        let mut rigs = Rigs::default();
        (rigs[0].own.on, rigs[0].own.preset) = (true, 104);
        let mut a = App::new(Song::demo());
        a.shell.sound_on = true;
        with_sounds(&mut a, rigs);
        assert!(a.restore_session(&session, 0.0, &|_| None));
        let mut b = noteline_synth::Blown::new(48000.0, 512);
        let mut loud = 0.0f32;
        for i in 0..200 {
            b.follow(a.own_playing());
            let evs: &[(usize, [u8; 3])] = if i == 0 { &[(0, [0xB0, 2, 100]), (0, [0x90, 69, 100])] } else { &[] };
            loud = b.play(evs, 512).expect("its own sound plays").0.iter().fold(loud, |m, x| m.max(x.abs()));
        }
        assert!(loud > 0.05, "{loud}");
    }
}
