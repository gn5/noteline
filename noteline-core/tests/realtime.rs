//! The audio thread's work allocates nothing (an allocation there can wait on a lock inside the allocator: a
//! dropout), and a key costs the same in a long song as in a short one (the audio thread waits for the app's lock
//! at most a third of a block). Allocations are counted on this thread only, while `COUNT` is on.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use noteline_core::model::*;
use noteline_core::transport::{HostPos, Transport};
use noteline_core::{App, Key, Mods};

struct Counting;
thread_local! {
    static COUNT: Cell<bool> = const { Cell::new(false) };
    static ALLOCS: Cell<usize> = const { Cell::new(0) };
}
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { note(); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { note(); System.realloc(p, l, n) }
}
fn note() { let _ = COUNT.try_with(|c| if c.get() { ALLOCS.with(|a| a.set(a.get() + 1)) }); }
#[global_allocator]
static A: Counting = Counting;

/// Allocations made by `f` on this thread.
fn allocs(f: impl FnOnce()) -> usize {
    ALLOCS.with(|a| a.set(0));
    COUNT.with(|c| c.set(true));
    f();
    COUNT.with(|c| c.set(false));
    ALLOCS.with(|a| a.get())
}

/// The showcase with every kind of fx on its notes: hits, rolls, bends, glides, chance, palm mute, dead notes.
fn busy_song() -> Song {
    let mut s = Song::showcase();
    let kinds = [(FxKind::Ret, 3), (FxKind::Rol, 2), (FxKind::Bnd, 2), (FxKind::Gls, -3), (FxKind::Cha, 60), (FxKind::Pm, 50), (FxKind::Ded, 1)];
    let mut i = 0;
    for pat in s.patterns.iter_mut() {
        for v in pat.iter_mut() {
            for n in v.notes.values_mut() {
                if n.fx.is_empty() && i % 3 == 0 { let (kind, val) = kinds[(i / 3) % kinds.len()]; n.fx.push(Fx { kind, val }); }
                i += 1;
            }
        }
    }
    s
}

/// Blocks of 256 frames at 48 kHz through the shared transport, as the shells run it.
fn run(app: &mut App, tr: &mut Transport<()>, t: &mut f64, blocks: usize, host: Option<&HostPos>) {
    let dur = 256.0 / 48000.0;
    for _ in 0..blocks {
        tr.block(app, *t, *t + dur, 0.5 / 48000.0, host, Some(0.01), 0.0, |e| (e.msg[0] & 15 == 3).then_some(()));
        *t += dur;
    }
}

#[test]
fn playing_allocates_nothing() {
    let mut app = App::new(busy_song());
    app.shell.sound_on = true;
    app.player.built_in_sounds = true;
    let mut tr: Transport<()> = Transport::new();
    let mut t = 1.0;
    app.toggle_rhythm(t);                                   // the RHY page's chain beside it
    app.toggle_play(t);
    // once round the song: the player's lists grow to what the song needs
    let warm = (app.song.seq.len() as f64 * app.song.step_dur() * 16.0 / (256.0 / 48000.0)) as usize + 50;
    run(&mut app, &mut tr, &mut t, warm, None);
    // round again: nothing allocated, a tempo change in the middle too
    let n = allocs(|| {
        run(&mut app, &mut tr, &mut t, warm / 2, None);
        app.song.bpm += 7.0;
        run(&mut app, &mut tr, &mut t, warm / 2, None);
    });
    assert_eq!(n, 0, "allocations while playing");
    // blocks the app was busy for, Space pressed meanwhile
    let dur = 256.0 / 48000.0;
    let n = allocs(|| for i in 0..200 {
        if i % 50 == 49 { app.toggle_play(t); }
        if i % 4 == 0 { run(&mut app, &mut tr, &mut t, 1, None); }
        else { tr.skip(t, t + dur, 0.5 / 48000.0, 0.0, |e| (e.msg[0] & 15 == 3).then_some(())); t += dur; }
    });
    assert_eq!(n, 0, "allocations in blocks without the app");
    // cues cutting bars short, HOLD on and off
    app.player.cue.set_on(true);
    let n = allocs(|| for i in 0..60 {
        app.player.hold = i % 7 < 4;
        app.player.cue.fire();
        run(&mut app, &mut tr, &mut t, 11 + i * 7 % 90, None);
    });
    assert_eq!(n, 0, "allocations at a cue");
}

#[test]
fn following_a_host_allocates_nothing() {
    let mut app = App::new(busy_song());
    let mut tr: Transport<()> = Transport::new();
    let mut t = 1.0;
    app.toggle_rhythm(t);
    let beats = app.song.seq.len() as f64 * app.song.beats_per_bar as f64;
    let mut host = HostPos { playing: true, ppq: Some(0.0), tempo: Some(120.0), cycle: Some((0.0, beats)) };
    let dur = 256.0 / 48000.0;
    let go = |app: &mut App, tr: &mut Transport<()>, t: &mut f64, host: &mut HostPos, blocks: usize| {
        for _ in 0..blocks {
            run(app, tr, t, 1, Some(host));
            let q = host.ppq.unwrap() + dur * host.tempo.unwrap() / 60.0;
            host.ppq = Some(if q >= beats { q - beats } else { q });
        }
    };
    let warm = (beats * 0.5 / dur) as usize + 50;
    go(&mut app, &mut tr, &mut t, &mut host, warm);
    let n = allocs(|| {
        go(&mut app, &mut tr, &mut t, &mut host, warm / 2);
        host.ppq = Some(beats / 2.0);                       // the host jumps
        host.tempo = Some(133.0);                           // and changes tempo
        go(&mut app, &mut tr, &mut t, &mut host, warm / 2);
    });
    assert_eq!(n, 0, "allocations while following the host");
}

/// A song of `cols` columns × `pats` patterns, a note every `every` 16ths, columns 2–4 chained to the first.
fn big_song(cols: usize, pats: usize, every: usize) -> Song {
    let mut s = format!("tracker 1\n{TK_LINE}\nbpm 120\nloop -\nseq");
    for i in 0..pats { s += &format!(" {i}"); }
    s += "\n";
    for c in 0..cols { s += &format!("track 0 0 {}\n", c % 16); }
    for _ in 0..pats {
        s += "pattern\n";
        for c in 0..cols {
            s += "voice\nrows 0 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15\n";
            if (1..4).contains(&c) { s += "link 0 16\n"; }
            for t in (0..16).step_by(every) { s += &format!("note {t} {} 80 6.25 0\n", 48 + (c + t) % 24); }
        }
    }
    Song::from_text(&s).unwrap()
}

/// What a key copies: an edit copies the pattern it changes and nothing else (the others stay shared with the undo
/// step, the saved song and the autosave); a cursor move copies none.
#[test]
fn a_key_copies_only_the_pattern_it_changes() {
    let mut app = App::new(big_song(16, 40, 2));
    let before = app.song.clone();
    let shared = |a: &Song, b: &Song| a.patterns.iter().zip(&b.patterns).filter(|(x, y)| x.same(y)).count();
    app.key_down(Key::Down, Mods::default(), false, 1.0); app.key_up(Key::Down);
    assert_eq!(shared(&before, &app.song), 40, "a cursor move copies no pattern");
    app.key_down(Key::Digit(3), Mods::default(), false, 1.1); app.key_up(Key::Digit(3));
    assert_eq!(shared(&before, &app.song), 39, "a note typed copies its own pattern only");
    assert!(app.files.dirty);
    let cmd = Mods { cmd: true, ..Mods::default() };
    app.key_down(Key::Z, cmd, false, 1.2); app.key_up(Key::Z);
    assert!(!app.files.dirty, "undone: as saved again");
    assert_eq!(app.song, before);
    let session = app.session();
    assert!(App::new(Song::demo()).restore_session(&session.text(), 1.0, &|_| None));
}

/// A key on a song of 64 columns × 99 patterns costs about what it costs on a short one (in a debug build too).
#[test]
fn a_key_costs_the_same_in_a_long_song() {
    let time = |song: Song| {
        let mut app = App::new(song);
        let mut now = 1.0;
        let t = std::time::Instant::now();
        for i in 0..40 {
            let k = if i % 2 == 0 { Key::Down } else { Key::Digit(3) };
            app.key_down(k, Mods::default(), false, now); app.key_up(k);
            let _ = app.session();
            now += 0.05;
        }
        t.elapsed().as_secs_f64() / 40.0
    };
    let (short, long) = (time(big_song(8, 2, 4)), time(big_song(64, 99, 1)));
    assert!(long < short * 6.0 + 0.0005, "a key: {:.3} ms in the long song, {:.3} ms in the short one", long * 1e3, short * 1e3);
}

#[test]
fn a_rigs_messages_allocate_nothing_once_made() {
    use noteline_core::rig::{Rig, RigIn};
    let rig = Rig { transpose: -12, main: true, ..Rig::default() };
    let waits = Rig { wait: 8.0, step_wait: 4.0, move_wait: 25.0, ..rig.clone() };
    let e = RigIn::new(&rig);
    let mut out = Vec::with_capacity(2048);
    let n = allocs(|| for i in 0..2000u32 {
        for m in [[0x90, 40 + (i % 40) as u8, 90], [0xB0, 2, (i % 128) as u8], [0x80, 40 + (i % 40) as u8, 0]] { e.heard(&m); e.play(m); }
        if i % 8 == 0 { e.follow(&rig); out.clear(); assert!(e.take(&mut out)); let _ = e.gains(); }
        // (leaps waiting, by the block)
        if i % 8 == 4 { e.follow(&waits); out.clear(); assert!(e.take_block(&mut out, 128, 48000.0)); }
    });
    assert_eq!(n, 0);
}
