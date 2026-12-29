//! The standard stress test's harness (2026-12-28; `stress_play.rs` here, `stress_sound.rs` in noteline-synth): random songs
//! played through the shared transport under hard conditions, alone and combined:
//!
//! - ramps: a tempo column gliding, the bpm turned by hand while it plays, a host's automation;
//! - latency: the sound comes out 0.25 s after the clock on the wall (Bluetooth);
//! - busy: the app can't be had for a block, for a tenth of a second, for half a second;
//! - restart: the audio stops and starts again in the middle of the song (another BUFFER; a host that suspends the plugin);
//! - long: 64 columns, 99 patterns, a sequence of 480 bars, started far into it;
//! - host: a host's transport drives it, as in the plugin.
//!
//! `Piece` knows what the song has to sound like without asking the player: its own play order, its own tempo integral.
//! A NEW FEATURE THAT PLAYS OR TIMES ANYTHING GOES IN HERE: into the song (`Piece::new`) with what it should sound like
//! (`Want`), or into what is done meanwhile (`Run::hands`).
#![allow(dead_code)]

use noteline_core::model::*;
use noteline_core::transport::{HostPos, Transport};
use noteline_core::{App, Key, MidiEvent, Mods};
use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::collections::BTreeMap;

struct Counting;
thread_local! { static COUNT: Cell<bool> = const { Cell::new(false) }; static ALLOCS: Cell<usize> = const { Cell::new(0) }; }
fn note() { let _ = COUNT.try_with(|c| if c.get() { ALLOCS.with(|a| a.set(a.get() + 1)) }); }
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { note(); System.alloc(l) }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) { note(); System.dealloc(p, l) }
    unsafe fn realloc(&self, p: *mut u8, l: Layout, n: usize) -> *mut u8 { note(); System.realloc(p, l, n) }
}
#[global_allocator]
static A: Counting = Counting;
/// How often `f` went to the heap (to take or to give back) on this thread.
pub fn heap(f: impl FnOnce()) -> usize { ALLOCS.with(|a| a.set(0)); COUNT.with(|c| c.set(true)); f(); COUNT.with(|c| c.set(false)); ALLOCS.with(|a| a.get()) }

pub struct Rng(pub u64);
impl Rng {
    pub fn new(seed: u64) -> Rng { Rng(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1) }
    pub fn n(&mut self, m: i64) -> i64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 12) as i64 % m }
    pub fn one<T: Copy>(&mut self, of: &[T]) -> T { of[self.n(of.len() as i64) as usize] }
    pub fn f(&mut self, a: f64, b: f64) -> f64 { a + (b - a) * self.n(10_000) as f64 / 10_000.0 }
}

pub const SR: f64 = 48000.0;
const HALF: f64 = 0.5 / SR;

/// Which conditions are on.
#[derive(Clone, Copy, Default, PartialEq)]
pub struct Hard { pub ramps: bool, pub latency: bool, pub busy: bool, pub restart: bool, pub long: bool, pub host: bool }
impl Hard {
    pub const ALL: usize = 64;
    pub fn of(bits: usize) -> Hard { let b = |i: usize| bits >> i & 1 == 1; Hard { ramps: b(0), latency: b(1), busy: b(2), restart: b(3), long: b(4), host: b(5) } }
    pub fn name(&self) -> String {
        let v: Vec<&str> = [(self.ramps, "ramps"), (self.latency, "latency"), (self.busy, "busy"), (self.restart, "restart"), (self.long, "long"), (self.host, "host")].iter().filter(|x| x.0).map(|x| x.1).collect();
        if v.is_empty() { "calm".into() } else { v.join(" + ") }
    }
}

/// The tempo, worked out here: from `x` on (16ths from the run's start) it is `b` bpm and changes by `m` bpm a 16th.
#[derive(Clone, Copy, Debug)]
struct Leg { t: f64, x: f64, b: f64, m: f64 }
#[derive(Clone, Debug)]
pub struct Clock(Vec<Leg>);
impl Clock {
    pub fn steady(b: f64) -> Clock { Clock(vec![Leg { t: 0.0, x: 0.0, b, m: 0.0 }]) }
    /// From `x` on: `b` bpm, changing by `m` a 16th.
    pub fn leg(&mut self, x: f64, b: f64, m: f64) {
        let t = self.time(x);
        while self.0.len() > 1 && self.0.last().unwrap().x >= x - 1e-12 { self.0.pop(); }
        if x <= 1e-12 { self.0.clear(); }
        self.0.push(Leg { t, x, b, m });
    }
    /// Seconds from the run's start to `x`.
    pub fn time(&self, x: f64) -> f64 {
        let l = &self.0[self.0.partition_point(|l| l.x <= x).max(1) - 1];
        let d = x - l.x;
        l.t + if l.m == 0.0 { d * 15.0 / l.b } else { 15.0 / l.m * (1.0 + l.m * d / l.b).ln() }
    }
    /// Where the run is `t` seconds after its start.
    pub fn at(&self, t: f64) -> f64 {
        let l = &self.0[self.0.partition_point(|l| l.t <= t).max(1) - 1];
        let d = t - l.t;
        l.x + if l.m == 0.0 { d * l.b / 15.0 } else { l.b / l.m * ((l.m * d / 15.0).exp() - 1.0) }
    }
    pub fn bpm(&self, t: f64) -> f64 { let l = &self.0[self.0.partition_point(|l| l.t <= t).max(1) - 1]; l.b + l.m * (self.at(t) - l.x) }
}

/// A key the song has to strike: at `x` (16ths from the run's start) + `late` seconds, held to `end`.
#[derive(Clone, Copy, Debug)]
pub struct Want { pub ch: u8, pub key: u8, pub x: f64, pub end: f64, pub late: f64, /** the row it is written on (nudged off it) */ pub row: f64, /** the note it is a hit of */ pub of: f64, pub hit: usize, pub hits: usize }

pub struct Piece {
    pub song: Song, pub hard: Hard,
    /// The slot it starts on, and the quarter note a host is at there.
    pub start: usize, pub ppq: f64,
    /// The bars as they are played from there: (slot, where on the run it starts).
    pub bars: Vec<(usize, f64)>,
    pub wants: Vec<Want>,
    pub clock: Clock,
    /// The bpm is turned by hand while it plays (no tempo column).
    pub by_hand: bool,
}

/// The column played by hand, and its channel: what it sounds like isn't the song's.
pub const HAND: usize = 0;
pub const HAND_CH: u8 = 15;

impl Piece {
    /// A random song for these conditions, `secs` of it worked out.
    pub fn new(seed: u64, hard: Hard, secs: f64) -> Piece {
        let mut r = Rng::new(seed * 64 + 7);
        let (cols, pats, slots) = if hard.long { (64, 99, 480) } else { (7, 8, 10) };
        let by_hand = hard.ramps && !hard.host && r.n(2) == 0;
        let column = hard.ramps && !by_hand;
        let mut s = Song::from_text(&Song::demo().to_text()).unwrap();
        let track = Track { root: 0, vel: 80, ..s.tracks[0].clone() };
        s.tracks = (0..cols).map(|i| { let ch = if i == HAND { HAND_CH } else { (i % 15) as u8 }; Track { ch, root: ch as i32 % 12, name: String::new(), ..track.clone() } }).collect();
        if column { s.tracks[cols - 1].kind = TrackKind::Tempo; }
        (s.beats_per_bar, s.ticks, s.loop_range, s.bpm, s.transpose) = (4, 4, None, r.f(70.0, 190.0).round(), r.n(5) as i32 - 2);
        s.views.clear(); s.sections.clear(); s.marks.clear();
        // its patterns: some of them in another meter
        s.patterns = vec![];
        for p in 0..pats {
            s.patterns.push(s.empty_pattern());
            if r.n(4) == 0 { s.set_pat_meter(p, r.one(&[3, 5, 2])); }
            let end = s.pat_end(p);
            let pat = &mut s.patterns[p];
            for v in 1..cols - column as usize {
                // columns 2 and 3 are chained to 1: a chord group
                let chord = (1..=3).contains(&v);
                if v == 2 || v == 3 {
                    pat[v].links = vec![(0, end)];
                    pat[v].rows = pat[1].rows.clone();
                    let base = 24 + r.n(12) as i32;
                    let notes: Vec<(Tk, Note)> = pat[1].notes.iter().map(|(k, n)| (*k, Note { midi: base.clamp(24, 35), len: n.len, ..n.clone() })).collect();
                    pat[v].notes.extend(notes);
                    continue;
                }
                for _ in 0..if hard.long { r.n(4) } else { 1 + r.n(7) } {
                    // on a 16th, an 8th triplet, or anywhere
                    let k = match r.n(5) { 0 => r.n(end / (WHOLE / 12)) * (WHOLE / 12), 1 => r.n(end), _ => r.n(end / TK) * TK };
                    // mostly up to a beat or two, some past the bar
                    let len = if r.n(5) == 0 { TK + r.n(2 * WHOLE) } else { TK / 4 + r.n(WHOLE / 2) };
                    let fx = match r.n(8) {
                        0 => vec![Fx { kind: FxKind::Ret, val: 2 + r.n(5) as i32 }],
                        1 if chord => vec![Fx { kind: FxKind::Arp, val: r.one(&[15, 30, -20]) }],
                        2 if !chord => vec![Fx { kind: FxKind::Bnd, val: r.n(9) as i32 - 4 }],
                        _ => vec![],
                    };
                    let off = if fx.is_empty() && k > TK && k < end - TK && r.n(4) == 0 { r.n(TK) - TK / 2 } else { 0 };
                    let midi = 24 + 12 * (v as i32 / 15) + r.n(12) as i32;
                    pat[v].rows.push(k);
                    pat[v].notes.insert(k, Note { midi, vel: 40 + r.n(60) as i32, len, off, fx });
                }
                pat[v].rows.sort(); pat[v].rows.dedup();
            }
            if column {
                let v = &mut pat[cols - 1];
                v.points.insert(0, Point { val: 60 + r.n(180) as i32, smooth: r.one(&[0, 50, 100, 100]) });
                if end > 8 * TK && r.n(2) == 0 { v.points.insert(8 * TK, Point { val: 60 + r.n(180) as i32, smooth: r.one(&[0, 30, 100]) }); }
            }
        }
        s.seq = (0..slots).map(|_| r.n(pats as i64) as usize).collect();
        // repeats: one every ten bars, two bars long
        let mut again = vec![];
        for a in (3..slots - 2).step_by(10) { s.mark_mut(a).start = true; s.mark_mut(a + 1).end = 2; again.push(a); }
        let s = Song::from_text(&s.to_text()).expect("the song reads back");      // (as a load settles it)
        let start = if hard.long { 400 + r.n(3) as usize } else { r.n(3) as usize };

        // as it is played: from the first bar for a host (which counts from there), then from `start` on
        let mut order = vec![];
        let mut a = 0;
        while a < slots { if again.contains(&a) { order.extend([a, a + 1, a, a + 1]); a += 2; } else { order.push(a); a += 1; } }
        let first = order.iter().position(|a| *a == start).unwrap();
        let ppq = order[..first].iter().map(|a| s.slot_beats(*a) as f64).sum();
        // a round from the top again after the last bar
        let far = secs * 300.0 / 15.0 + 64.0;
        let (mut bars, mut x, mut i) = (vec![], 0.0, first);
        while x < far { let a = order[i % order.len()]; bars.push((a, x)); x += time_of(s.slot_end(a)); i += 1; }

        // its tempo
        let mut clock = Clock::steady(s.bpm);
        if hard.host && hard.ramps {
            // the host's automation: up and down for ever
            let (lo, hi, len) = (r.f(60.0, 110.0), r.f(120.0, 220.0), r.one(&[16.0, 32.0, 64.0]));
            clock = Clock::steady(lo);
            let (mut a, mut up) = (0.0, true);
            while a < far { clock.leg(a, if up { lo } else { hi }, if up { hi - lo } else { lo - hi } / len); a += len; up = !up; }
            clock.leg(a, if up { lo } else { hi }, 0.0);
        } else if column {
            let pts: Vec<(f64, f64, f64)> = bars.iter().flat_map(|(a, at)| s.patterns[s.seq[*a]][cols - 1].points.iter().map(move |(k, p)| (at + time_of(*k), p.val as f64, p.smooth as f64 / 100.0))).collect();
            for w in pts.windows(2) {
                let (x0, b0, smooth) = w[0];
                let (x1, b1, _) = w[1];
                let from = x0 + (x1 - x0) * (1.0 - smooth);
                if from > x0 { clock.leg(x0, b0, 0.0); }
                if smooth > 0.0 { clock.leg(from, b0, (b1 - b0) / (x1 - from)); }
            }
            let last = pts[pts.len() - 1];
            clock.leg(last.0, last.1, 0.0);
        }

        // every key it strikes
        let mut wants = vec![];
        for (a, at) in &bars {
            let pat = &s.patterns[s.seq[*a]];
            for (v, voice) in pat.iter().enumerate() {
                let t = &s.tracks[v];
                if v == HAND || t.points() { continue; }
                let key = |v: usize, n: &Note| n.midi + s.tracks[v].root + if s.tracks[v].ch == 9 { 0 } else { s.transpose };
                for (k, n) in &voice.notes {
                    let (x, end) = (at + time_of(*k + n.off), at + time_of(*k + n.off + n.len));
                    let has = |kind: FxKind| n.fx.iter().find(|f| f.kind == kind).map(|f| f.val);
                    let mut late = 0.0;
                    if let Some(ms) = has(FxKind::Arp) {
                        let mut group: Vec<(i32, usize)> = (1..=3).filter_map(|c| pat[c].notes.get(k).map(|n| (key(c, n), c))).collect();
                        group.sort();
                        let i = group.iter().position(|g| g.1 == v).unwrap();
                        late = (if ms > 0 { i } else { group.len() - 1 - i }) as f64 * ms.abs() as f64 / 1000.0;
                    }
                    let hits = has(FxKind::Ret).unwrap_or(1) as usize;
                    for hit in 0..hits {
                        wants.push(Want { ch: t.ch, key: key(v, n) as u8, x: x + (end - x) * hit as f64 / hits as f64, end, late, row: at + time_of(*k), of: x, hit, hits });
                    }
                }
            }
        }
        Piece { song: s, hard, start, ppq, bars, wants, clock, by_hand }
    }
    /// The slot played at `x` and how far into its bar.
    fn slot(&self, x: f64) -> (usize, f64) { let (a, at) = self.bars[self.bars.partition_point(|b| b.1 <= x + 1e-9).max(1) - 1]; (a, x - at) }
}

/// What went out: when it is heard (never before the block it came with), and as it was stamped.
#[derive(Clone, Copy, Debug)]
pub struct Got { pub heard: f64, pub e: MidiEvent }

/// The app was busy: what is due up to `known` was there, the rest could only come from `end` on.
#[derive(Clone, Copy, Debug)]
struct Busy { known: f64, end: f64 }
/// Nothing asked for blocks: what was still to come at `from` goes on `by` later.
#[derive(Clone, Copy, Debug)]
struct Gap { from: f64, by: f64, /** `got` when the sounds were made afresh with it: (how many there were, a channel's going out as MIDI) */ fresh: Option<usize> }

/// One block, for a caller that makes sound of it.
pub struct Block<'a> { pub t0: f64, pub n: usize, pub here: &'a [(MidiEvent, ())], pub rhythm: Vec<MidiEvent>, pub app: Option<&'a App>, /** the audio starts afresh with it */ pub fresh: bool }

pub struct Run {
    pub piece: Piece, pub app: App, seed: u64,
    pub got: Vec<Got>, rhythm: Vec<Got>, busy: Vec<Busy>, gaps: Vec<Gap>,
    /// When the run starts, and the last moment before it was stopped.
    from: f64, stopped: f64,
    by_midi: u8, early: f64,
    pub problems: Vec<String>, pub most_late: f64, pub blocks: usize,
}

impl Run {
    pub fn new(piece: Piece, seed: u64) -> Run {
        let mut app = App::new(piece.song.clone());
        (app.cur_v, app.seq_cur) = (HAND, piece.start);
        let on = app.rhythm_save().map(|s| s.lines().replace("rhyon 0", "rhyon 1"));
        if let Some(t) = on { app.rhythm_restore(&t, 0.0); }
        Run { piece, app, seed, got: vec![], rhythm: vec![], busy: vec![], gaps: vec![], from: 0.0, stopped: 0.0, by_midi: 0, early: 0.0, problems: vec![], most_late: 0.0, blocks: 0 }
    }
    fn bad(&mut self, s: String) { if self.problems.len() < 40 { self.problems.push(s); } }

    /// What someone does meanwhile, on a column of its own: notes typed, taken out and undone, ENTER, the cursor, the help
    /// page. Whether an ENTER note has to come with the next block.
    fn hands(&mut self, r: &mut Rng, now: f64) -> bool {
        let a = &mut self.app;
        let mut key = |k: Key| { a.key_down(k, Mods::default(), false, now); a.key_up(k); };
        match r.n(9) {
            0..=2 => key(Key::Digit(1 + r.n(7) as u8)),
            3 => key(Key::Backspace),
            4 => key(if r.n(2) == 0 { Key::Down } else { Key::Up }),
            5 => { a.key_down(Key::Z, Mods { cmd: true, ..Mods::default() }, false, now); a.key_up(Key::Z); }
            6 => { key(Key::Slash); key(Key::Escape); }
            _ => {
                let was = a.player.latch_ids();
                a.key_down(Key::G, Mods::default(), false, now); a.key_up(Key::G);
                return a.player.latch_ids().iter().any(|l| !was.contains(l));
            }
        }
        a.cur_v = HAND;
        false
    }

    /// Play it for `secs`, stop, and let it end. `sound` gets every block.
    pub fn play(&mut self, secs: f64, mut sound: impl FnMut(&Block)) {
        let h = self.piece.hard;
        let mut r = Rng::new(self.seed * 977 + 13);
        let mut tr: Transport<()> = Transport::new();
        let size = r.one(&[128, 256, 512, 1024]);
        let odd = h.host && r.n(2) == 0;                             // (hosts split their blocks at will)
        let out = if h.latency { 0.25 } else { 0.012 };
        let early = if !h.host && r.n(3) == 0 { 0.01 } else { 0.0 };  // MIDI OUT TIMING below 0
        let by_midi = r.n(3) as u8;                                  // which channels go out as MIDI
        let dest = |e: &MidiEvent| sounds_here(by_midi, e.msg[0] & 15).then_some(());
        (self.by_midi, self.early) = (by_midi, early);
        let (mut t0, mut fresh) = (1.0, true);
        // the last block that had the app: what was handed out up to where
        let (mut drained, mut handed) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        let (mut busy, mut enter, mut was_busy) = (0.0, false, false);
        let mut restart = if h.restart { t0 + r.f(1.5, 4.0) } else { f64::INFINITY };
        let (mut phase, mut end) = (0, t0 + 0.05);
        let mut turn = t0 + r.f(1.0, 3.0);
        let mut bpm = self.app.song.bpm;
        loop {
            let n = if odd { 1 + r.n(size) } else { size } as usize;
            let (d, t1) = (n as f64 / SR, t0 + n as f64 / SR);
            // the clock on the wall as this block is asked for: its sound comes out later
            let wall = t0 - out;
            let lead = if h.host { d + 0.003 } else { out + d + 0.003 + early };
            if t0 >= end {
                match phase {
                    0 => {                                               // Space (a host: its play button)
                        if h.host { self.from = t0; } else { self.app.toggle_play(wall); self.from = wall + self.app.player.lead; }
                        end = self.from + secs;
                        if self.from > t0 + 2.0 * d + 0.003 + early + 1e-9 { self.bad(format!("starts {:.0} ms after the first block that could", (self.from - t0) * 1000.0)); }
                    }
                    1 => {
                        self.stopped = drained;
                        if !h.host { self.app.toggle_play(wall); }
                        end = t0 + 1.0;
                    }
                    2 => { if !self.app.player.latch_ids().is_empty() { self.app.player.release_latched(wall); } end = t0 + 1.0; }
                    _ => break,
                }
                phase += 1;
            }
            let playing = phase == 1;
            // (it ends calm: what is checked then is the end)
            let calm = !playing || t0 < self.from + 0.3 || t0 > end - 1.3;
            if h.busy && busy <= 0.0 && !calm && r.n((0.25 / d) as i64 + 1) == 0 { busy = if r.n(3) == 0 { r.f(0.1, 0.6) } else { r.f(0.0, 0.09) }; }
            if playing && t0 >= restart && !was_busy && busy <= 0.0 && !calm {
                // nothing asks for blocks for a while, then the sound starts afresh; a host's position waits
                let by = r.f(0.1, 1.2);
                if h.host { tr.host_stopped(&mut self.app, t0); } else { tr = Transport::new(); }
                let to = t0 + by;
                let c = if h.host { t0 } else { drained };
                self.gaps.push(Gap { from: c, by: to - c, fresh: (!h.host).then_some(self.got.len()) });
                end += by; restart = to + r.f(1.5, 4.0);
                // (nothing is known of what comes after it until a block has the app)
                (t0, fresh, drained, enter) = (to, true, if h.host { to - 0.1 } else { f64::NEG_INFINITY }, false);
                continue;
            }
            // the bpm turned by hand: it counts from the first moment not handed out yet
            if playing && self.piece.by_hand && busy <= 0.0 && t0 >= turn && !calm {
                self.app.song.bpm = (bpm + r.one(&[1.0, 1.0, 2.0, -1.0, -3.0, 10.0, -10.0])).clamp(60.0, 240.0);
                turn = t0 + if r.n(6) == 0 { r.f(0.5, 2.0) } else { 0.055 };
            }
            // (an undo takes it back too)
            if self.piece.by_hand && busy <= 0.0 && self.app.song.bpm != bpm {
                bpm = self.app.song.bpm;
                if playing { let x = self.piece.clock.at(self.ran(t0.max(handed))); self.piece.clock.leg(x, bpm, 0.0); }
            }
            let pos = h.host.then(|| {
                let t = self.ran(t0);
                HostPos { playing, ppq: Some(if playing { self.piece.ppq + self.piece.clock.at(t) / 4.0 } else { 0.0 }), tempo: Some(self.piece.clock.bpm(t)), cycle: None }
            });
            let app = &mut self.app;
            let went = if busy > 0.0 {
                heap(|| if !h.host || tr.goes_on(pos.as_ref(), d) { tr.skip(t0, t1, HALF, early, dest); } else { tr.hush(d); })
            } else { heap(|| tr.block(app, t0, t1, HALF, pos.as_ref(), Some(lead), early, dest)) };
            self.blocks += 1;
            if std::env::var_os("TRACE").is_some() { for (e, how) in tr.here.iter().map(|x| (&x.0, "here")).chain(tr.out.iter().map(|e| (e, "midi"))) { if e.is_note() { println!("block {:.4} {} {how} {:.4} {:?}", t0 - self.from, if busy > 0.0 { "BUSY" } else { "    " }, e.t - self.from, e.msg); } } }
            if went > 0 && self.blocks > 60 { self.bad(format!("{went} trips to the heap in the block at {:.3} (busy: {})", t0 - self.from, busy > 0.0)); }
            let rhythm: Vec<MidiEvent> = tr.rhythm().copied().collect();
            if std::env::var_os("TRACE").is_some() { println!("rhy {:.4} {} bpm {:.2} {:?}", t0 - self.from, if busy > 0.0 { "BUSY" } else { "" }, self.app.song.bpm, rhythm.iter().filter(|e| e.is_on()).map(|e| e.t - self.from).collect::<Vec<_>>()); }
            sound(&Block { t0, n, here: &tr.here, rhythm: rhythm.clone(), app: (busy <= 0.0).then_some(&self.app), fresh });
            fresh = false;
            for e in tr.here.iter().map(|x| &x.0) {
                if e.t > t1 - HALF + 1e-9 { self.bad(format!("{e:?} handed out before its block")); }
                self.got.push(Got { heard: e.t.max(t0), e: *e });
            }
            for e in &tr.out {
                if e.t > t1 - HALF + early + 1e-9 { self.bad(format!("{e:?} handed out before its block (MIDI)")); }
                self.got.push(Got { heard: e.t.max(t0), e: *e });
            }
            self.rhythm.extend(rhythm.iter().map(|e| Got { heard: e.t.max(t0), e: *e }));
            if busy > 0.0 {
                // (the tempo changing meanwhile: what was known is a little off)
                if !was_busy { self.busy.push(Busy { known: drained + if h.ramps && h.host { 0.0 } else { 0.1 }, end: t1 }); }
                self.busy.last_mut().unwrap().end = t1;
                // (what was known runs out in a long one: then it is the next block that has the app)
                handed = (t1 - HALF + early).min(drained + 0.1);
                busy -= d; was_busy = true;
            } else {
                // (what was handed out ahead for the same key comes first: MIDI OUT TIMING below 0)
                if enter && early == 0.0 && !tr.here.iter().map(|x| &x.0).chain(&tr.out).any(|e| e.is_on() && e.msg[0] & 15 == HAND_CH) { self.bad(format!("ENTER at {:.3} isn't heard with the next block", t0 - self.from)); }
                enter = false; was_busy = false;
                drained = t1 - HALF + early;
                handed = drained;
                if playing { self.screen(t0, d, out); }
                if playing && r.n((0.06 / d) as i64 + 1) == 0 && !calm { enter = self.hands(&mut r, wall + d); }
            }
            t0 = t1;
        }
    }

    /// The seconds the run has gone on for at `t` (what it waited taken out).
    fn ran(&self, t: f64) -> f64 { self.gaps.iter().fold(t, |a, g| if t >= g.from + g.by - 1e-9 { a - g.by } else if t > g.from { a - (t - g.from) } else { a }) - self.from }
    /// When what comes `s` seconds into the run is heard.
    fn when(&self, s: f64) -> f64 { let mut t = self.from + s; for g in &self.gaps { if t > g.from + 1e-9 { t += g.by; } } t }

    /// The playhead, the page and the tempo told to the sounds, after the block at `t0`: the screen shows what is heard now, by
    /// the clock on the wall.
    fn screen(&mut self, t0: f64, d: f64, out: f64) {
        let see = if self.piece.hard.host { t0 } else { t0 - out + d };
        if see < self.from + 0.001 { return; }
        // (just gone on after a wait: the bar it stood in)
        let x = self.piece.clock.at(self.ran(see));
        let Some(np) = self.app.player.now_playing(see) else { return self.bad(format!("no playhead at {:.3}", see - self.from)) };
        let (slot, into) = self.piece.slot(x);
        let off = |a: (usize, f64), b: (usize, f64)| if a.0 == b.0 { (a.1 - b.1).abs() } else { f64::INFINITY };
        let near = (off((np.slot, np.x), (slot, into))).min(off((np.slot, np.x), self.piece.slot((x - 0.04).max(0.0)))).min(off((np.slot, np.x), self.piece.slot(x + 0.04)));
        if near > 0.1 { self.bad(format!("the playhead at {:.3}: slot {} at {:.2}, heard: slot {slot} at {into:.2}", see - self.from, np.slot, np.x)); }
        // the page: turned when the bar is heard, by the block at the latest, never before
        let ok = [see - 2.5 * d - 0.03, see - d - 0.01, see + 0.004].iter().any(|t| self.piece.slot(self.piece.clock.at(self.ran(*t).max(0.0))).0 == self.app.seq_cur);
        if !ok { self.bad(format!("the page shows slot {} at {:.3}, heard: slot {slot} at {into:.2}", self.app.seq_cur, see - self.from)); }
        if t0 < self.from { return; }
        let (told, is) = (self.app.player.bpm_at(&self.app.song, t0), self.piece.clock.bpm(self.ran(t0)));
        // (a ramp goes in quarter 16ths)
        let near = (-8..=8).map(|i| self.piece.clock.bpm((self.ran(t0) + i as f64 * 0.01).max(0.0)));
        let (lo, hi) = near.fold((is, is), |(a, b), x| (a.min(x), b.max(x)));
        if told < lo - 1.0 || told > hi + 1.0 { self.bad(format!("the sounds are told {told:.1} bpm at {:.3}, it is {is:.1}", t0 - self.from)); }
    }

    /// Everything heard against what the song says.
    pub fn check(&mut self) {
        let h = self.piece.hard;
        // a synth's rules: no key struck while on, nothing left on or bent
        let mut on: BTreeMap<(u8, u8), usize> = BTreeMap::new();
        let mut bend = [[0u8, 64]; 16];
        let mut offs: BTreeMap<(u8, u8), Vec<(f64, f64)>> = BTreeMap::new();     // (struck, let go)
        let mut last = f64::NEG_INFINITY;
        let mut bad = vec![];
        for (i, g) in self.got.iter().enumerate() {
            // (new sounds with the audio: what sounded in the old ones is gone)
            if self.gaps.iter().any(|x| x.fresh == Some(i)) { on.retain(|k, _| !sounds_here(self.by_midi, k.0)); }
            let k = (g.e.msg[0] & 15, g.e.msg[1]);
            if g.e.msg[1] > 127 || g.e.msg[2] > 127 { bad.push(format!("out of range: {:?}", g.e)); }
            if g.e.msg[0] & 0xF0 == 0xE0 { bend[k.0 as usize] = [g.e.msg[1], g.e.msg[2]]; }
            if !g.e.is_note() { continue; }
            last = last.max(g.heard);
            if g.e.is_on() { if let Some(j) = on.insert(k, i) { bad.push(format!("{k:?} struck while on: at {:.4}, on since {:.4}", g.heard - self.from, self.got[j].heard - self.from)); } }
            else if let Some(j) = on.remove(&k) { offs.entry(k).or_default().push((self.got[j].heard, g.heard)); }
        }
        if !on.is_empty() { bad.push(format!("left on: {:?}", on.keys().collect::<Vec<_>>())); }
        for (c, b) in bend.iter().enumerate() { if *b != [0, 64] { bad.push(format!("channel {c} left bent: {b:?}")); } }

        // each key's strikes, the song's and those heard, side by side
        type Keys<T> = BTreeMap<(u8, u8), Vec<T>>;
        let deep = |t: f64| self.busy.iter().find(|b| t > b.known - 0.002 && t < b.end + 0.001).map(|b| b.end + 0.0015);
        let mut want: Keys<(f64, f64, bool, Want)> = BTreeMap::new();
        // (the tempo changes under a note already struck: a rolled chord's milliseconds bend with it, a little)
        let loose = h.ramps && (h.host || self.piece.by_hand);
        let mut n = 0;
        for w in &self.piece.wants {
            let (s0, s) = (self.piece.clock.time(w.of), self.piece.clock.time(w.x) + w.late);
            let t = self.when(s);
            // a host that stops cuts what sounds: its later hits never come
            // (but a rolled chord struck late, as the app was free again, may have come sooner)
            if h.host && self.gaps.iter().any(|g| self.when(s0) <= g.from - 2.0 * HALF && t > g.from) && !(w.late > 0.0 && deep(self.when(s0)).is_some()) { continue; }
            if t > self.stopped + 0.2 { continue; }
            let end = self.when(self.piece.clock.time(w.end).max(s + 0.03 * (w.late > 0.0) as u8 as f64));
            let end = if h.host { self.gaps.iter().filter(|g| t <= g.from).map(|g| g.from).fold(end, f64::min) } else { end };
            // (a host that goes on from between where a note is heard and the row it is nudged off strikes it again)
            if let Some(g) = self.gaps.iter().find(|g| h.host && t <= g.from && self.when(self.piece.clock.time(w.row)) > g.from) {
                let again = self.gaps.iter().map(|o| o.from).filter(|o| *o > g.from).fold(end.max(self.when(self.piece.clock.time(w.end))), f64::min);
                want.entry((w.ch, w.key)).or_default().push((g.from + g.by, again.min(self.stopped), false, *w));
            }
            want.entry((w.ch, w.key)).or_default().push((t, end.min(self.stopped), loose && (w.hit > 0 || w.late > 0.0), *w));
            n += 1;
        }
        let mut got: Keys<f64> = BTreeMap::new();
        for g in self.got.iter().filter(|g| g.e.is_on() && g.e.msg[0] & 15 != HAND_CH) { got.entry((g.e.msg[0] & 15, g.e.msg[1])).or_default().push(g.heard); }
        let mut keys: Vec<(u8, u8)> = want.keys().chain(got.keys()).copied().collect();
        keys.sort(); keys.dedup();
        for k in keys {
            let mut w = want.remove(&k).unwrap_or_default();
            w.sort_by(|a, b| a.0.total_cmp(&b.0));
            let g = got.remove(&k).unwrap_or_default();
            if std::env::var("KEY").is_ok_and(|v| v == format!("{} {}", k.0, k.1)) { for x in &w { println!("want {:.4} {:?}", x.0 - self.from, x.3); } println!("got {:?}", g.iter().map(|x| x - self.from).collect::<Vec<_>>()); }
            // the best way to pair them, in order: what each want may be (on time, late as the app was busy, not at all) costs
            // little, what may not be costs a lot and is told
            let may: Vec<(f64, Option<f64>, bool, f64, f64)> = w.iter().enumerate().map(|(i, (t, _, soft, what))| {
                let struck = self.when(self.piece.clock.time(what.of));
                // (nobody told a busy app the tempo there: what was struck meanwhile went by the old one)
                let tol = if loose && what.late > 0.0 && deep(struck).is_some() { 0.08 }
                    else if *soft || loose && deep(*t).or(deep(*t - 0.004)).is_some() { 0.006 + what.late * 0.1 }
                    // (a tempo column's ramp goes in quarter 16ths: a steep one is a little off inside each)
                    else if h.ramps { 2.0 * TOL } else { TOL };
                // (a host that goes on while the app is busy: the run starts, where the host is, with the first block that has it)
                let starts = |g: &Gap| deep(g.from + g.by + 1e-6).unwrap_or(g.from);
                let edge = *t > self.stopped - tol || h.host && self.gaps.iter().any(|g| struck > g.from - 2.0 * HALF && struck < starts(g) + 2.0 * HALF)
                    // (a host that goes on from between a row and where its note is nudged to: a start plays the rows from there on)
                    || h.host && self.gaps.iter().any(|g| *t > g.from && self.when(self.piece.clock.time(what.row)) < starts(g) + 2.0 * HALF && *t < starts(g).max(g.from + g.by) + 1.0)
                    || h.host && self.gaps.iter().any(|g| (*t - g.from).abs() < TOL)
                    // (handed out early for sounds the audio took with it: lost)
                    || sounds_here(self.by_midi, k.0) && self.gaps.iter().any(|g| g.fresh.is_some() && (*t > g.from - self.early - 0.001 && *t <= g.from + 0.001 || (*t - g.from - g.by).abs() < TOL));
                // (another note on the same key may hold it longer; a hit is over when the next one comes)
                let over = w[..=i].iter().map(|o| self.when(self.piece.clock.time(o.3.x + (o.3.end - o.3.of) / o.3.hits as f64))).fold(f64::NEG_INFINITY, f64::max) + 0.031;
                // (a rolled chord that was over before anybody could strike it)
                (tol, deep(*t).or(deep(struck).filter(|_| what.late > 0.0)), edge, over, if what.late > 0.0 { struck } else { *t })
            }).collect();
            const NO: f64 = 100.0;
            let pair = |i: usize, x: f64| { let ((tol, late, _, over, _), mut t) = (may[i], w[i].0);
                // (due right as the audio stopped: before the wait or after it)
                if let Some(g) = self.gaps.iter().find(|g| !h.host && (t - g.from - g.by).abs() <= tol && x <= g.from + tol) { t -= g.by; }
                else if let Some(g) = self.gaps.iter().find(|g| h.host && (t - g.from).abs() <= tol && x >= g.from + g.by - tol) { t += g.by; }
                if (x - t).abs() <= tol { (x - t).abs() }
                else if late.is_some_and(|l| x >= t.min(may[i].4) - tol && x <= l) { if x > over { NO } else { 1.0 + (x - t).abs() } }
                else if (x - t).abs() < 0.05 { NO + (x - t).abs() } else { f64::INFINITY } };
            let lose = |i: usize| if may[i].1.is_some() || may[i].2 { 2.0 } else { NO };
            let (nw, ng) = (w.len(), g.len());
            let mut cost = vec![vec![0.0f64; ng + 1]; nw + 1];
            for i in (0..=nw).rev() { for j in (0..=ng).rev() {
                if i == nw { cost[i][j] = (ng - j) as f64 * NO; continue; }
                let mut c = cost[i + 1][j] + lose(i);
                if j < ng { c = c.min(cost[i][j + 1] + NO).min(cost[i + 1][j + 1] + pair(i, g[j])); }
                // (two as good as together, the other way round)
                if i + 1 < nw && j + 1 < ng { c = c.min(cost[i + 2][j + 2] + pair(i, g[j + 1]) + pair(i + 1, g[j])); }
                cost[i][j] = c;
            } }
            let mut of = vec![None; nw];
            let (mut i, mut j) = (0, 0);
            while i < nw || j < ng {
                let c = cost[i][j] + 1e-9;
                if i < nw && j < ng && cost[i + 1][j + 1] + pair(i, g[j]) <= c { of[i] = Some(j); i += 1; j += 1; }
                else if i < nw && cost[i + 1][j] + lose(i) <= c { i += 1; }
                else if i + 1 < nw && j + 1 < ng && cost[i + 2][j + 2] + pair(i, g[j + 1]) + pair(i + 1, g[j]) <= c { (of[i], of[i + 1]) = (Some(j + 1), Some(j)); i += 2; j += 2; }
                else { bad.push(format!("{k:?} struck at {:.4} once too often", g[j] - self.from)); j += 1; }
            }
            for (i, (t, end, _, what)) in w.iter().enumerate() {
                let (_, late, edge, over, _) = may[i];
                let Some(x) = of[i].map(|j| g[j]) else {
                    if late.is_none() && !edge { bad.push(format!("{k:?} missing at {:.4}: {what:?}", t - self.from)); }
                    continue;
                };
                let c = pair(i, x);
                if c < 1.0 { if !w[i].2 && late.is_none() && may[i].0 <= TOL { self.most_late = self.most_late.max(c); } }
                else if c == NO { bad.push(format!("{k:?} due at {:.4} and over at {:.4} struck at {:.4}", t - self.from, over - 0.031 - self.from, x - self.from)); }
                else if c > NO { bad.push(format!("{k:?} due at {:.4} struck at {:.4}: {what:?}", t - self.from, x - self.from)); continue; }
                // its end, where nothing else touches the key
                let (a, z) = (x, *end);
                if what.hits > 1 || w.iter().any(|o| o.3.x != what.x && o.0 < z + 0.02 && self.when(self.piece.clock.time(o.3.end)) > a - 0.02) { continue; }
                if sounds_here(self.by_midi, k.0) && self.gaps.iter().any(|g| g.fresh.is_some() && a <= g.from + 0.001 && z > g.from - 0.02) { continue; }
                let Some(off) = offs.get(&k).and_then(|v| v.iter().find(|o| o.0 == a)).map(|o| o.1) else { bad.push(format!("{k:?} struck at {a:.4} never ends")); continue };
                let tol = if loose && what.late > 0.0 && w[i].0 != x && deep(self.when(self.piece.clock.time(what.of))).is_some() { 0.08 }
                    else if loose { if deep(z).is_some() { 0.008 } else { 0.004 } } else if h.ramps { 2.0 * TOL } else { TOL }.max(if edge || z > self.stopped - 0.002 { 0.03 } else { 0.0 });
                // (a host that stopped asking for blocks gets the note-offs with its next one)
                let waits = self.gaps.iter().find(|g| h.host && (z - g.from).abs() < TOL).map_or(z, |g| g.from + g.by);
                // (due right as the audio stopped: before the wait)
                let z = self.gaps.iter().find(|g| (z - g.from - g.by).abs() < TOL && off < g.from + TOL).map_or(z, |g| g.from);
                // (due right as the host stopped, struck as it went on)
                if h.host && self.gaps.iter().any(|g| (t - g.from).abs() < TOL && a > g.from + TOL) { continue; }
                let latest = deep(z).unwrap_or(z).max(deep(waits + 1e-6).unwrap_or(waits)) + tol;
                if off < z - tol || off > latest.max(a + 0.031) /* (a rolled chord's: 30 ms at least) */ { bad.push(format!("{k:?} struck at {:.4} ends at {:.4}, due at {:.4}: {what:?}", a - self.from, off - self.from, z - self.from)); }
            }
        }
        if std::env::var_os("TRACE").is_some() { println!("gaps {:?}\nbusy {:?}", self.gaps.iter().map(|g| (g.from - self.from, g.from + g.by - self.from)).collect::<Vec<_>>(), self.busy.iter().map(|b| (b.known - self.from, b.end - self.from)).collect::<Vec<_>>()); }
        if n < 20 { bad.push(format!("only {n} strikes in the song")); }

        // the RHY page's chain: every hit on a 12th of a beat
        let mut hits = 0;
        for g in self.rhythm.iter().filter(|g| g.e.is_on()) {
            // (the chain is known as far ahead as the song's sounds, not as its MIDI)
            if self.busy.iter().any(|b| g.e.t > b.known - self.early - 0.002 && g.e.t < b.end + 0.001) || g.e.t > self.stopped { continue; }
            hits += 1;
            // (the song's MIDI had gone out this much ahead as the audio stopped: the chain, which hadn't, makes up for it)
            if self.gaps.iter().any(|o| g.heard >= o.from && g.heard < o.from + o.by + self.early) { continue; }
            let x = self.piece.clock.at(self.ran(g.heard)) * 3.0;
            let off = (x - x.round()).abs() / 3.0 * 15.0 / self.piece.clock.bpm(self.ran(g.heard));
            if off > if loose && h.busy { 0.006 } else if h.ramps { 2.0 * TOL } else { TOL } { bad.push(format!("the rhythm's hit at {:.4} is {:.1} ms off the beat", g.heard - self.from, off * 1000.0)); }
        }
        if hits < 1 && !h.busy { bad.push(format!("only {hits} hits of the rhythm")); }
        for b in bad { self.bad(b); }
    }
}
/// Whether a channel plays here (else its notes go out as MIDI).
fn sounds_here(by_midi: u8, ch: u8) -> bool { by_midi == 0 || ch % 2 != by_midi % 2 }
/// How far off a strike may be (seconds).
pub const TOL: f64 = 0.001;
