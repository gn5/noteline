//! The timing glue every shell shares (2026-11-22): what used to be written three times (the standalone's audio
//! callback, its MIDI-only thread, the VST3's `process`) and could not be tested there. The shells now only move
//! bytes: they give a block's times (and a host's transport), say where each event plays, and send what comes back.
//!
//! - `BlockClock`: a sound card's blocks, seamless from one to the next, drawn gently towards the device's stamps.
//! - `HostPos` + `Transport::block`: follow a host (start, stop, jumps, a count-in, loops wrapping inside a block,
//!   blocks skipped while the editor held the lock, a song loaded while it plays), schedule as far as the block
//!   needs, and hand out its events: those that play here (`Some(dest)`) only once due, those that go out as MIDI
//!   as early as `early` asks (MIDI OUT TIMING earlier than the sound), the rest kept for later blocks.
//! - `KeyRoutes`: where each key's note-on went, so its note-off goes there too (a channel can change between them).
//! - `OutQueue`: MIDI out in time order, each stamped at its time + the offset, never before one sent earlier.

use std::sync::{Mutex, MutexGuard, TryLockError};
use std::time::{Duration, Instant};
use crate::app::App;
use crate::player::{MidiEvent, Player, LOOKAHEAD, TOO_LATE};

/// A lock an audio callback may wait for, but not for long: whoever holds it needs it only a moment (a key, a frame's
/// drawing calls, a plugin's setting), so trying for `budget` nearly always gets it, where giving up at once costs a
/// block. None: still taken. (One a panic left poisoned is taken too.)
pub fn lock_within<T>(m: &Mutex<T>, budget: Duration) -> Option<MutexGuard<'_, T>> {
    let mut since = None;
    loop {
        match m.try_lock() {
            Ok(g) => return Some(g),
            Err(TryLockError::Poisoned(p)) => return Some(p.into_inner()),
            Err(TryLockError::WouldBlock) => if since.get_or_insert_with(Instant::now).elapsed() < budget { std::hint::spin_loop() } else { return None },
        }
    }
}

/// How far past a block its events are known beforehand (seconds; under the player's `LOOKAHEAD`): that long the app can be
/// busy (a folder listed, a song saved or loaded) with playback going on in time.
pub const STANDBY: f64 = 0.1;

/// A sound card's blocks: where each starts (when its first sample is heard).
#[derive(Default)]
pub struct BlockClock {
    next: Option<f64>,
    /// How often the device jumped (a block more than 2 ms off where the last one ended): started afresh.
    pub resyncs: u64,
}

impl BlockClock {
    /// The block whose first sample the device says is heard at `stamp`, `dur` long: seamless, it starts where the
    /// last one ended, drawn 1 % towards the stamp (the device's clock and the machine's drift apart a little); a
    /// jump past 2 ms starts afresh there.
    pub fn start(&mut self, stamp: f64, dur: f64) -> f64 {
        let t0 = match self.next {
            Some(prev) if (stamp - prev).abs() < 0.002 => prev + (stamp - prev) * 0.01,
            Some(_) => { self.resyncs += 1; stamp }
            None => stamp,
        };
        self.next = Some(t0 + dur);
        t0
    }
}

/// A host's transport in one block (VST3: its ProcessContext).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct HostPos {
    pub playing: bool,
    /// Quarter notes from the song's start (negative during a count-in), if the host says.
    pub ppq: Option<f64>,
    pub tempo: Option<f64>,
    /// The host loops from .0 to .1 (quarter notes), if it says so.
    pub cycle: Option<(f64, f64)>,
}

/// Where each key's (channel, pitch) note-on went: its note-off goes the same way, even when the channel's
/// destination changed between them (a sound picked while playing, an Audio Unit landing later).
pub struct KeyRoutes<D: Copy> { held: [[Option<D>; 128]; 16] }

impl<D: Copy> Default for KeyRoutes<D> { fn default() -> Self { KeyRoutes { held: [[None; 128]; 16] } } }

impl<D: Copy> KeyRoutes<D> {
    /// Where a message goes: a note-off to where its note-on went (then forgotten); anything else by `now`
    /// (a note-on remembered).
    pub fn route(&mut self, m: &[u8; 3], now: impl FnOnce() -> D) -> D {
        let (ch, key) = ((m[0] & 15) as usize, (m[1] & 127) as usize);
        match m[0] & 0xF0 {
            0x90 if m[2] > 0 => { let d = now(); self.held[ch][key] = Some(d); d }
            0x80 | 0x90 => self.held[ch][key].take().unwrap_or_else(now),
            _ => now(),
        }
    }
}

/// What messages leave a synth in: each channel's keys on, its controllers (255: never set), its bend.
struct Heard { on: [u128; 16], cc: Box<[[u8; 128]; 16]>, bend: [[u8; 2]; 16] }

impl Heard {
    fn new() -> Heard { Heard { on: [0; 16], cc: Box::new([[255; 128]; 16]), bend: [[0, 64]; 16] } }
    fn note(&mut self, e: &MidiEvent) {
        let (c, a, b) = ((e.msg[0] & 15) as usize, (e.msg[1] & 127) as usize, e.msg[2]);
        match e.msg[0] & 0xF0 {
            0x90 if b > 0 => self.on[c] |= 1 << a,
            0x80 | 0x90 => self.on[c] &= !(1 << a),
            0xB0 => self.cc[c][a] = b,
            0xE0 => self.bend[c] = [e.msg[1], b],
            _ => {}
        }
    }
    /// A message that brings channel `c` nearer to `to` (a key left on, a pedal, a controller, the bend), if it isn't there.
    fn differs(&self, to: &Heard, c: usize) -> Option<[u8; 3]> {
        let left = self.on[c] & !to.on[c];
        if left != 0 { return Some([0x80 | c as u8, left.trailing_zeros() as u8, 0]); }
        if self.bend[c] != to.bend[c] { return Some([0xE0 | c as u8, to.bend[c][0], to.bend[c][1]]); }
        // (one the player never set: 0)
        let i = self.cc[c].iter().zip(&to.cc[c]).position(|(a, b)| a != b && !(*a == 0 && *b == 255))?;
        Some([0xB0 | c as u8, i as u8, if to.cc[c][i] == 255 { 0 } else { to.cc[c][i] }])
    }
}

/// The transport: one per shell, kept across blocks. `D`: where an event that plays here goes (the synth, an Audio
/// Unit…); `None` from the shell's choice = MIDI out.
pub struct Transport<D: Copy> {
    host_playing: bool,
    expect_ppq: Option<f64>,
    /// The tempo it last told: over blocks played without the app it was between this and the one it tells next.
    tempo: f64,
    /// The run the host started and the quarter note it started at: where the host is now says where the run should be.
    from_ppq: Option<(u32, f64)>,
    /// When the first of the blocks played without the app since the last one with it began.
    busy_from: Option<f64>,
    /// Up to when those blocks handed out what was known, and up to when it was (the last block's `STANDBY`).
    busy_to: f64,
    known: f64,
    seen_loads: u64,
    /// Seconds of blocks played without the app (its lock was busy): the host moved on by them.
    skipped: f64,
    /// Events drained ahead (for MIDI out, `early`) that play here and are not due yet, with where they go.
    carry: Vec<(MidiEvent, D)>,
    spare: Vec<(MidiEvent, D)>,
    due: Vec<MidiEvent>,
    /// What comes after the last block as the player had it then (`Player::peek_into`): `skip` plays from it; and what it
    /// played so, for the next block to pass over.
    next: Vec<MidiEvent>,
    played: Vec<MidiEvent>,
    keys: [Vec<(u8, u8)>; 2],
    /// Where a synth is after what the player handed out, and after what went out: the same, but for what `skip` played
    /// and the player then took back.
    told: Heard,
    sent: Heard,
    /// This block's events that play here, in time order, with where they go.
    pub here: Vec<(MidiEvent, D)>,
    /// This block's MIDI out (some of it ahead of the block, by `early`), in time order.
    pub out: Vec<MidiEvent>,
    /// The RHY page's chain beside the song (2026-12-15): its own player, handed out the same way: its events are in `beside`'s
    /// `here` (for a synth of their own), or with `beside_out` go out as MIDI with the song's (a shell that makes no sound).
    beside: Option<Box<Transport<()>>>,
    pub beside_out: bool,
}

/// Where the events of the chain beside the song go: here (a synth of their own).
fn here(_: &MidiEvent) -> Option<()> { Some(()) }

impl<D: Copy> Default for Transport<D> { fn default() -> Self { Self::new() } }

impl<D: Copy> Transport<D> {
    /// With room for a few thousand events, so a block allocates nothing.
    pub fn new() -> Self { Transport { beside: Some(Box::new(Transport::alone())), ..Self::alone() } }
    /// This block's events of the RHY page's chain, in time order (none with `beside_out`: they are in `out`).
    pub fn rhythm(&self) -> impl Iterator<Item = &MidiEvent> { self.beside.iter().flat_map(|b| b.here.iter().map(|e| &e.0)) }
    fn alone() -> Self {
        let room = 4096;
        Transport { host_playing: false, expect_ppq: None, tempo: 120.0, from_ppq: None, busy_from: None, busy_to: f64::NEG_INFINITY, known: f64::NEG_INFINITY, seen_loads: 0, skipped: 0.0,
            carry: Vec::with_capacity(room), spare: Vec::with_capacity(room), due: Vec::with_capacity(room),
            next: Vec::with_capacity(room), played: Vec::with_capacity(room), keys: [Vec::with_capacity(512), Vec::with_capacity(512)], told: Heard::new(), sent: Heard::new(),
            here: Vec::with_capacity(room), out: Vec::with_capacity(room), beside: None, beside_out: false }
    }
    /// Whether the host's transport is playing (as last followed).
    pub fn host_playing(&self) -> bool { self.host_playing }
    /// The host stopped us (setActive / setProcessing off): playback stops, and starts again from its position.
    pub fn host_stopped(&mut self, app: &mut App, now: f64) { app.player.stop(now); self.host_playing = false; self.expect_ppq = None; }

    /// A block played without the app (its lock was busy), `secs` long: the host moved on by it (no jump).
    pub fn skipped(&mut self, secs: f64) { self.skipped += secs; }
    /// A block from `t0` to `t1` played without the app (its lock was busy; `half`, `early`, `sound` as for `block`): what
    /// was drained ahead and is due in it, and the notes the player already had for it (`STANDBY`), on time. Only what
    /// changed meanwhile (a key) comes with the next block.
    pub fn skip(&mut self, t0: f64, t1: f64, half: f64, early: f64, mut sound: impl FnMut(&MidiEvent) -> Option<D>) {
        self.skipped(t1 - t0);
        self.busy_from.get_or_insert(t0);
        self.busy_to = (t1 - half + early).min(self.known);
        self.here.clear(); self.out.clear();
        let until = t1 - half;
        self.carry_due(until);
        let room = self.played.capacity() - self.played.len();
        let n = self.next.iter().take_while(|e| e.t <= until + early).count().min(room);
        let mut next = std::mem::take(&mut self.next);
        for e in next.drain(..n) { self.played.push(e); let d = sound(&e); self.hand(e, d, until); }
        self.next = next;
        self.in_order();
        if let Some(b) = self.beside.as_mut() { b.skip(t0, t1 + if self.beside_out { early } else { 0.0 }, half, 0.0, here); }
        self.beside_to_out();
    }
    /// Whether the host simply goes on in a block `secs` long that has to be played without the app: `skip` can play it.
    /// Else (it stopped, started, jumped, loops back in it) what was known beforehand is wrong: `hush`.
    pub fn goes_on(&self, h: Option<&HostPos>, secs: f64) -> bool {
        let Some(h) = h else { return !self.host_playing };
        if h.playing != self.host_playing { return false; }
        let bpm = h.tempo.filter(|t| *t > 0.0).unwrap_or(self.tempo);
        let beat = 60.0 / bpm;
        match (h.playing, h.ppq, self.expect_ppq) {
            (true, Some(p), Some(e)) => self.off_by(p - e, self.skipped, bpm) <= 0.01 && !h.cycle.is_some_and(|(_, c1)| p < c1 && p + secs / beat > c1),
            _ => true,
        }
    }
    /// How far (quarter notes) a host that moved on by `moved` is from where `secs` seconds took it: anywhere between the tempo
    /// it told last and `bpm`, which it tells now, is where they did (its tempo ramps: a busy app looked like a jump, and
    /// every note sounding was cut).
    fn off_by(&self, moved: f64, secs: f64, bpm: f64) -> f64 {
        let (a, b) = (secs * self.tempo.min(bpm) / 60.0, secs * self.tempo.max(bpm) / 60.0);
        // (it may have gone up and come down again meanwhile: a third of a quarter note a second is no jump, `steer` puts it right)
        ((a - moved).max(moved - b) - secs * 0.3).max(0.0)
    }
    /// A block of `secs` with nothing in it: its events come with the next one.
    pub fn hush(&mut self, secs: f64) {
        self.skipped(secs);
        self.here.clear(); self.out.clear();
        if let Some(b) = self.beside.as_mut() { b.here.clear(); b.out.clear(); }
    }
    /// A shell without sound: the chain's events go out with the song's.
    fn beside_to_out(&mut self) {
        let Some(b) = self.beside.as_mut().filter(|_| self.beside_out) else { return };
        for (e, _) in b.here.drain(..) {
            let i = self.out.iter().rposition(|o| o.t <= e.t).map_or(0, |i| i + 1);
            self.out.insert(i, e);
        }
    }

    /// An event to where it goes: MIDI out (as early as asked), here (due by `until`), or here in a later block.
    /// A key struck while it is on is let go first.
    /// (What was handed out ahead on the same key, for a later moment, comes first: an ENTER note put before it was let go at once
    /// by the other's note-off.)
    fn hand(&mut self, mut e: MidiEvent, to: Option<D>, until: f64) {
        if to.is_some() && e.is_note() {
            let same = |o: &&(MidiEvent, D)| o.0.is_note() && o.0.msg[0] & 15 == e.msg[0] & 15 && o.0.msg[1] == e.msg[1];
            e.t = self.here.iter().chain(&self.carry).filter(same).fold(e.t, |t, o| t.max(o.0.t));
        }
        if e.is_on() && self.sent.on[(e.msg[0] & 15) as usize] & 1 << (e.msg[1] & 127) != 0 { self.hand(MidiEvent::off(e.t, e.msg[0] & 15, e.msg[1]), to, until); }
        self.sent.note(&e);
        match to {
            None => self.out.push(e),
            Some(d) if e.t <= until => self.here.push((e, d)),
            Some(d) => self.carry.push((e, d)),
        }
    }
    /// `here` in time order: the carried events came first, but a key (ENTER, MIDI in) drained now can be stamped before
    /// them, and the synth applies events in list order. Insertion sort: stable, in place, nearly sorted already.
    fn in_order(&mut self) {
        for i in 1..self.here.len() {
            let mut j = i;
            while j > 0 && self.here[j].0.t < self.here[j - 1].0.t { self.here.swap(j, j - 1); j -= 1; }
        }
    }

    /// The block from `t0` to `t1` (seconds; events up to `t1 - half` are this block's, the one at `t1` is the next
    /// block's first sample: `half` = half a sample): follow the host (if any), schedule as far as needed, and hand out
    /// its events into `here` / `out`. `lead`: how far ahead Space starts (the shell's latency), if it sets it;
    /// `early`: how much sooner MIDI out is needed than its time (MIDI OUT TIMING < 0); `sound(e)`: where an event
    /// plays here, None = MIDI out (asked once per event, as it is drained: in time order).
    #[allow(clippy::too_many_arguments)]
    pub fn block(&mut self, app: &mut App, t0: f64, t1: f64, half: f64, host: Option<&HostPos>, lead: Option<f64>, early: f64,
                 sound: impl FnMut(&MidiEvent) -> Option<D>) {
        if let Some(l) = lead { app.player.lead = l; }
        self.here.clear(); self.out.clear();
        let until = t1 - half;
        // nobody asked for blocks for a while: a run of our own waited (a host's goes by the host's position)
        if !self.host_playing {
            let by = app.player.waited(t0 - self.skipped);
            if by > 0.0 { if let Some(p) = app.rhythm_player().filter(|p| p.playing) { p.go_on_later(by); } }
        }
        // what blocks without the app handed out is out: a tempo turned meanwhile counts from after it (it took back and
        // struck again what MIDI OUT TIMING had sent ahead)
        if self.busy_from.is_some() {
            app.player.handed_out(self.busy_to);
            if let Some(p) = app.rhythm_player() { p.handed_out(self.busy_to); }
        }
        let wrap = match host { Some(h) => self.follow(app, h, t0, t1), None => { self.skipped = 0.0; None } };
        // (the clock on the wall now: a lead is what it takes from there to the end of this block, `lead` in the shells)
        let seen = lead.map_or(t0, |l| (t1 + 0.003 + early - l).min(t0));
        app.update_seen(t0, seen);
        app.player.schedule_ahead(&app.song, t0, t1 + early - t0 + LOOKAHEAD);
        app.rhythm_along(t0, t1 + early - t0 + LOOKAHEAD);
        let mut due = std::mem::take(&mut self.due);
        // the chain beside the song: handed out with its own block (by MIDI, as early as the song's)
        let ahead = if self.beside_out { early } else { 0.0 };
        let mut side = self.beside.as_mut().map(|b| std::mem::take(&mut b.due)).unwrap_or_default();
        match wrap {
            // the host loops back inside this block: up to the wrap, then from the loop's start at that time
            // (a loop shorter than the block: again and again)
            Some(Wrap { mut at, to, secs }) => {
                app.player.drain_into(at - half, &mut due);
                if let Some(p) = app.rhythm_player() { p.drain_into(at - half, &mut side); }
                let mut more = std::mem::take(&mut self.out);   // (empty: a spare list, so nothing is allocated)
                loop {
                    let next = at + secs;
                    let last = next >= t1 - 1e-9;
                    let (end, side_end) = if last { (until + early, until + ahead) } else { (next - half, next - half) };
                    host_start(app, to, at);
                    self.from_ppq = Some((app.player.run_id(), to));
                    app.update(at);
                    app.player.schedule_ahead(&app.song, at, t1 + early - at + LOOKAHEAD);
                    app.player.drain_into(end, &mut more);
                    due.append(&mut more);
                    app.rhythm_along(at, t1 + early - at + LOOKAHEAD);
                    if let Some(p) = app.rhythm_player() { p.drain_into(side_end, &mut more); side.append(&mut more); }
                    if last { break; }
                    at = next;
                }
                self.out = more;
            }
            None => {
                app.player.drain_into(until + early, &mut due);
                if let Some(p) = app.rhythm_player() { p.drain_into(until + ahead, &mut side); }
            }
        }
        self.give(&mut app.player, due, t0, until, early, sound);
        if let (Some(p), Some(b)) = (app.rhythm_player(), self.beside.as_mut()) {
            b.here.clear(); b.out.clear();
            // (by MIDI everything drained goes now, as the song's does)
            b.give(p, side, t0, until + ahead, 0.0, here);
            self.beside_to_out();
        }
    }
    /// What the player handed out (`due`) to where it goes, less what `skip` played of it already, and what comes after it
    /// kept for a block without the app.
    fn give(&mut self, player: &mut Player, mut due: Vec<MidiEvent>, t0: f64, until: f64, early: f64, mut sound: impl FnMut(&MidiEvent) -> Option<D>) {
        // what earlier blocks drained ahead first (it is earlier), then this block's
        self.carry_due(until);
        // the app was busy for longer than what was known beforehand: a hit that was over before this block is not struck now
        // (it was a burst of them, all at once)
        if let Some(from) = self.busy_from.take() {
            let mut i = 0;
            while i < due.len() {
                let e = due[i];
                let over = e.is_on() && e.t >= from && e.t < t0 - TOO_LATE && !self.played.iter().any(|p| p.t == e.t && p.msg == e.msg);
                let key = |o: &MidiEvent| o.is_note() && o.msg[0] & 15 == e.msg[0] & 15 && o.msg[1] == e.msg[1];
                match due[i + 1..].iter().position(key).map(|j| i + 1 + j).filter(|j| over && !due[*j].is_on() && due[*j].t < t0 + 0.001) {
                    Some(j) => { due.remove(j); due.remove(i); }
                    None => i += 1,
                }
            }
        }
        // what blocks without the app played already (`skip`) isn't played again
        for e in &due { self.told.note(e); }
        // (what changed meanwhile comes after what was played on the same key or bend, never sorted in before it)
        for e in &mut due {
            let same = |p: &&MidiEvent| p.msg[0] & 15 == e.msg[0] & 15 && if e.is_note() { p.is_note() && p.msg[1] == e.msg[1] } else { !p.is_note() && p.msg[0] == e.msg[0] && (p.msg[0] & 0xF0 == 0xE0 || p.msg[1] == e.msg[1]) };
            if self.played.iter().any(|p| p.t == e.t && p.msg == e.msg) { continue; }
            if let Some(p) = self.played.iter().rev().find(same) { e.t = e.t.max(p.t); }
        }
        let mut played = std::mem::take(&mut self.played);
        let was_busy = !played.is_empty();
        played.retain(|p| {
            if p.t > until + early { return true; }                       // (asked for less ahead now: not its turn yet)
            if let Some(i) = due.iter().position(|e| e.t == p.t && e.msg == p.msg) {
                due.remove(i);
                // struck again over a key pressed meanwhile: that strike was heard already, its note-off with it
                if p.is_on() && i > 0 && due[i - 1] == MidiEvent::off(p.t, p.msg[0] & 15, p.msg[1]) { due.remove(i - 1); }
            }
            false
        });
        self.played = played;
        for e in due.drain(..) { let d = sound(&e); self.hand(e, d, until); }
        // and what the player took back meanwhile (Space, a cue, another song) is put right: notes it never knew
        // sounded let go, bends and controllers as it last set them
        if was_busy { for k in 0..16 { while let Some(msg) = self.sent.differs(&self.told, k) { let e = MidiEvent { t: until + early, msg }; let d = sound(&e); self.hand(e, d, until); } } }
        self.in_order();
        self.due = due;
        let [on, stale] = &mut self.keys;
        self.known = until + early + STANDBY;
        player.peek_into(self.known, &mut self.next, on, stale);
    }

    /// What earlier blocks drained ahead and is due by `until` → `here`, the rest kept.
    fn carry_due(&mut self, until: f64) {
        let mut keep = std::mem::take(&mut self.spare);
        keep.clear();
        let mut carried = std::mem::take(&mut self.carry);
        for (e, d) in carried.drain(..) { if e.t <= until { self.here.push((e, d)); } else { keep.push((e, d)); } }
        self.carry = keep;
        self.spare = carried;
    }

    /// Follow the host's transport: tempo, start / stop / jumps, a count-in, a song loaded meanwhile, a loop wrapping
    /// in this block (returned: when, and to which quarter note).
    fn follow(&mut self, app: &mut App, h: &HostPos, t0: f64, t1: f64) -> Option<Wrap> {
        let skipped = std::mem::take(&mut self.skipped);
        // a song loaded (state, editor) stopped the player: start again from where the host is
        if app.shell.loads != self.seen_loads { self.seen_loads = app.shell.loads; self.host_playing = false; self.expect_ppq = None; }
        // the host's tempo as it is (the 20–300 of the bpm field is for playing on our own)
        if let Some(t) = h.tempo.filter(|t| *t > 0.0) { app.song.bpm = t.clamp(1.0, 999.0); }
        let beat = 60.0 / app.song.bpm;
        let qn = (t1 - t0) / beat;                                   // quarter notes in this block
        let mut wrap = None;
        if let (true, Some(p), Some((c0, c1))) = (h.playing, h.ppq, h.cycle) {
            // (a loop shorter than a 64th can't be one)
            if c1 > c0 + 1.0 / 16.0 - 1e-9 && p < c1 - 1e-9 && p + qn > c1 + 1e-9 { wrap = Some(Wrap { at: t0 + (c1 - p) * beat, to: c0, secs: (c1 - c0) * beat }); }
        }
        // (blocks skipped while the app was busy: the host moved on by them, so they are no jump)
        let jumped = match (h.ppq, self.expect_ppq) { (Some(p), Some(e)) => self.off_by(p - e, skipped, app.song.bpm) > 0.01, _ => false };
        self.tempo = app.song.bpm;
        // where the host says it is, not only how fast it goes: the run it started is put right as soon as it is a hair off
        if let (true, true, false, Some(p), Some((run, from))) = (h.playing, self.host_playing, jumped, h.ppq, self.from_ppq) {
            if app.player.playing && app.player.run_id() == run {
                let dx = (p - from) * 4.0 - app.player.pos_at(t0);
                if dx.abs() * beat / 4.0 > STEER { app.player.steer(&app.song, t0, dx); }
            }
        }
        let mut on = h.playing;
        if h.playing && (!self.host_playing || jumped) {
            match h.ppq {
                // a count-in (before the song's start): nothing yet; the song starts where the host reaches 0
                // (a note held by ENTER sounds on through it)
                Some(p) if p < 0.0 => { let at = t0 - p * beat; if at < t1 { host_start(app, 0.0, at); } else { if app.player.playing { app.player.stop(t0); } on = false; } }
                p => host_start(app, p.unwrap_or(0.0), t0),
            }
            self.from_ppq = h.ppq.filter(|_| on).map(|p| (app.player.run_id(), p.max(0.0)));
        } else if !h.playing && self.host_playing {
            app.player.stop(t0);
        }
        self.host_playing = on;
        self.expect_ppq = match (h.playing, h.ppq, &wrap, h.cycle) {
            (true, Some(p), Some(_), Some((c0, c1))) => Some(c0 + (p + qn - c1) % (c1 - c0)),
            (true, Some(p), _, _) => Some(p + qn),
            _ => None,
        };
        wrap
    }
}

/// The host's loop goes back inside a block: when, to which quarter note, and how long the loop is (seconds).
struct Wrap { at: f64, to: f64, secs: f64 }

/// How far (seconds) the run may be from where the host says it is.
const STEER: f64 = 0.00005;

/// Start the player where the host's transport is (quarter notes from the song's start, counted in the song's
/// meter: the host's bars are the song's), at `at`.
pub fn host_start(app: &mut App, beats: f64, at: f64) {
    let song = &app.song;
    if !song.one_meter() {
        // bars in their own meters (2026-12-18): the host's quarter notes walked bar by bar in the order they play
        let (mut n, mut left) = (0u64, beats.max(0.0));
        let mut there = None;
        if song.loop_range.is_none() && song.has_marks() {
            // the song's repeats followed once through, not from the top again for each bar (2.5 ms on a long song)
            let (bars, all) = song.walk().fold((0u64, 0.0), |(k, b), (s, _)| (k + 1, b + song.slot_beats(s) as f64));
            let rounds = ((left + 1e-6) / all.max(1.0)).floor();
            (n, left) = (rounds as u64 * bars, (left - rounds * all).max(0.0));
            for (s, r) in song.walk() {
                let b = song.slot_beats(s) as f64;
                if left < b - 1e-6 { there = Some((s, r)); break; }
                left -= b; n += 1;
            }
        } else {
            loop {
                let b = song.slot_beats(app.player.place_for_bar(song, n).0) as f64;
                if left < b - 1e-6 || n >= 1 << 20 { break; }
                left -= b; n += 1;
            }
        }
        let (slot, route) = there.unwrap_or_else(|| app.player.place_for_bar(song, n));
        app.player.set_start_route(route);
        app.player.host_bar = Some(n);
        app.player.start_at(&app.song, slot, left.max(0.0) * 4.0, at);
        return;
    }
    let bpb = song.beats_per_bar as f64;
    let bar = (beats.max(0.0) / bpb).floor();
    let t = (beats.max(0.0) - bar * bpb) * 4.0;
    let ((slot, route), t) = if t >= crate::model::time_of(song.bar_end()) - 1e-6 { (app.player.place_for_bar(song, bar as u64 + 1), 0.0) } else { (app.player.place_for_bar(song, bar as u64), t) };
    app.player.set_start_route(route);
    app.player.host_bar = Some(bar as u64 + (t == 0.0 && beats - bar * bpb > 1e-6) as u64);
    app.player.start_at(&app.song, slot, t, at);
}

/// MIDI out waiting for its time: in time order (a note-off before a note-on at the same time), each sent at its
/// time + the offset (MIDI OUT TIMING), never stamped before one sent earlier (the offset changed while playing: a
/// note-on would overtake the note-off before it): by channel, so a key played now doesn't wait behind the song's notes of
/// other channels, handed over ahead.
#[derive(Default)]
pub struct OutQueue { queue: Vec<MidiEvent>, last: [f64; 16] }

impl OutQueue {
    pub fn push(&mut self, e: MidiEvent) { self.queue.push(e); }
    pub fn extend(&mut self, es: impl IntoIterator<Item = MidiEvent>) { self.queue.extend(es); }
    pub fn is_empty(&self) -> bool { self.queue.is_empty() }
    /// When the next one is due (its time + `off`), if any.
    pub fn next_due(&mut self, off: f64) -> Option<f64> { self.sort(); self.queue.first().map(|e| e.t + off) }
    fn sort(&mut self) {
        // insertion sort: stable and in place; the queue is nearly in order already
        // only note-offs move ahead at the same time, the rest keeps the order it came in (`Player::drain`'s rule: a chord's
        // CCs stay by their own note-on; 2026-11-26: every other message went ahead of every note-on)
        let off = |e: &MidiEvent| e.is_note() && !e.is_on();
        let before = |a: &MidiEvent, b: &MidiEvent| a.t < b.t || (a.t == b.t && off(a) && !off(b));
        for i in 1..self.queue.len() {
            let mut j = i;
            while j > 0 && before(&self.queue[j], &self.queue[j - 1]) { self.queue.swap(j, j - 1); j -= 1; }
        }
    }
    /// Hand over everything due by `now + ahead` (a port that holds messages takes them `ahead` early): `send(time,
    /// msg)`, time = its own + `off`, never before the last one sent on its channel.
    pub fn take(&mut self, now: f64, off: f64, ahead: f64, mut send: impl FnMut(f64, [u8; 3])) {
        self.sort();
        let k = self.queue.iter().take_while(|e| e.t + off <= now + ahead).count();
        for e in self.queue.drain(..k) {
            let last = &mut self.last[(e.msg[0] & 15) as usize];
            let at = (e.t + off).max(*last);
            *last = at;
            send(at, e.msg);
        }
    }
}
