//! Playback: turns the song into timed MIDI messages.
//!
//! The caller owns the clock (seconds, monotonic). A run is a list of bars (where each sits in the run) and a tempo
//! timeline; `schedule` strikes the notes heard in the next little window, read from the song as it is then, and
//! queues what they send with exact times; `drain` hands back the ones that are due.
//! The standalone app sends them on a timer thread; a plugin would convert them to sample offsets.

use crate::model::*;
use std::collections::VecDeque;

pub const LOOKAHEAD: f64 = 0.15;
/// The least time from Space to the first note: room to queue it before it is due.
pub const START_LEAD: f64 = 0.05;
/// How far ahead of now a shell may drain (an audio block, MIDI sent early to be held by CoreMIDI).
const DRAIN_AHEAD: f64 = 0.1;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MidiEvent { pub t: f64, pub msg: [u8; 3] }

impl MidiEvent {
    pub fn on(t: f64, ch: u8, note: u8, vel: u8) -> Self { MidiEvent { t, msg: [0x90 | (ch & 15), note, vel] } }
    pub fn off(t: f64, ch: u8, note: u8) -> Self { MidiEvent { t, msg: [0x80 | (ch & 15), note, 0] } }
    pub fn cc(t: f64, ch: u8, cc: u8, val: u8) -> Self { MidiEvent { t, msg: [0xB0 | (ch & 15), cc & 127, val.min(127)] } }
    pub fn is_on(&self) -> bool { self.msg[0] & 0xF0 == 0x90 && self.msg[2] > 0 }
    pub fn is_note(&self) -> bool { matches!(self.msg[0] & 0xF0, 0x80 | 0x90) }
    /// Pitch bend by `semis` semitones (of `BEND_RANGE`).
    pub fn bend(t: f64, ch: u8, semis: f64) -> Self {
        let v = (8192.0 + semis / BEND_RANGE * 8191.0).round().clamp(0.0, 16383.0) as u16;
        MidiEvent { t, msg: [0xE0 | (ch & 15), (v & 127) as u8, (v >> 7) as u8] }
    }
}

/// The pitch-bend range the bend and glide fx assume, in semitones: sent as RPN 0 before a channel's first bend.
pub const BEND_RANGE: f64 = 12.0;
/// The controllers that carry a note's articulation to the built-in sounds: palm mute (0..127), dead note (127).
pub const ART_MUTE: u8 = 20;
pub const ART_DEAD: u8 = 21;
/// The articulation the next notes play (built-in sounds): its place in `sound::ARTS` + 1, 0 none.
pub const ART_KIND: u8 = 22;
/// The next note's own crossfade (`FxKind::Xfd`), in tenths of a second; only sent before a note that has one.
pub const ART_XFADE: u8 = 23;

#[derive(Clone, Copy, Debug, PartialEq)]
/// One 16th of playback. `pre`: part of a pre-roll (heard, but the view stays on your bar);
/// `pre_left`: 16ths of pre-roll still to come after this one starts.
pub struct StepEvent { pub t: f64, pub slot: usize, pub step: usize, pub pre: bool, pub pre_left: f64,
    /// Where the playhead is at `t` and how far it may glide (16ths): a lock between two 16ths starts or cuts it there.
    pub from: f64, pub cap: f64,
    /// Where the playhead is at the time asked for (16ths, gliding from this step towards the next at the tempo heard there,
    /// never past the cut).
    pub x: f64 }

/// How long the colour a struck note leaves (`view/touches.rs`) takes to melt away once the note is over, seconds: `sounding` keeps it that long.
pub const SMEAR: f64 = 1.1;
/// A short note's colour stays at least this long before it goes.
pub const SMEAR_MIN: f64 = 0.35;
/// When the last of a note's colour is gone.
pub fn smear_end(s: &Sounding) -> f64 { s.t1.max(s.t0 + SMEAR_MIN) + SMEAR }
/// A note that is (or will be) sounding, for the piano display.
#[derive(Clone, Copy, Debug)]
/// `midi` is the note sent; `rel` the note's number as if the root were C (what the screen shows).
pub struct Sounding { pub midi: i32, pub rel: i32, pub vel: i32, pub t0: f64, pub t1: f64, pub track: usize, pub ch: u8,
    /// Which note of the song it is (slot, time key), for the glow on screen; None for an audition.
    pub at: Option<(usize, i64)>,
    /// The ENTER note (`Latch::id`) it is a hit of; 0: playback struck it. Letting one go never touches the other's.
    pub latch: u32 }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlayMode { BarStart, LoopBar, LoopSeq, Locks, BeforeBar, BeforeCursor }

impl PlayMode {
    pub const ALL: [PlayMode; 6] = [PlayMode::BarStart, PlayMode::LoopBar, PlayMode::LoopSeq, PlayMode::Locks, PlayMode::BeforeBar, PlayMode::BeforeCursor];
    /// The order the session file numbers them in (loop seq and locks came later: last, so old sessions read the same).
    pub const SAVED: [PlayMode; 6] = [PlayMode::BarStart, PlayMode::LoopBar, PlayMode::BeforeBar, PlayMode::BeforeCursor, PlayMode::LoopSeq, PlayMode::Locks];
    pub fn label(self) -> &'static str {
        match self { PlayMode::BarStart => "bar start", PlayMode::LoopBar => "loop bar", PlayMode::LoopSeq => "loop seq", PlayMode::Locks => "locks", PlayMode::BeforeBar => "before bar", PlayMode::BeforeCursor => "before cursor" }
    }
    pub fn uses_beats(self) -> bool { matches!(self, PlayMode::BeforeBar | PlayMode::BeforeCursor) }
}

/// A bar of the run: the slot it plays, the rows it plays ([from, end), cut short by the end lock), where it sits in the
/// run (`at`: the run position of `from`, the run starting at 0) and its number in the run (chance fx differ by pass).
#[derive(Clone, Copy, Debug)]
struct Bar { slot: usize, from: Tk, end: Tk, at: Tk, n: u64, full: Tk,
    /// The end lock is where it stops: the run jumps back to the start lock from here.
    jumps: bool,
    /// What the key fx of the slots before it set, by column (`Ton`): made with the bar, from the bar before it.
    ton: Ton }

/// By column: the root and scale the key fx of earlier slots set (-1 / 255: none set, the track's own counts).
type Ton = [(i8, u8); MAX_TRACKS];
const NO_TON: Ton = [(-1, u8::MAX); MAX_TRACKS];

/// A note the player strikes in a bar: its column, row key, MIDI pitch and when it is heard.
type Todo = (usize, Tk, i32, f64);

/// A rolled chord (A fx on its chord group): how late this note of it starts, its notes `ms` apart by pitch (low to high,
/// or high to low below 0), counting the group's notes struck with it (`todo`). None: not rolled.
fn roll_delay(pat: &[Voice], todo: &[Todo], (vi, k, pitch): (usize, Tk, i32)) -> Option<f64> {
    let (lead, last) = group_at(pat, vi, k);
    let ms = (lead..=last).find_map(|c| pat[c].notes.get(&k).and_then(|m| m.fx_val(FxKind::Arp))).filter(|ms| *ms != 0)?;
    let group = |c: usize| c >= lead && c <= last;
    let below = todo.iter().filter(|(c, kk, p, _)| *kk == k && group(*c) && (*p < pitch || (*p == pitch && *c < vi))).count();
    let count = todo.iter().filter(|(c, kk, _, _)| *kk == k && group(*c)).count();
    let rank = if ms > 0 { below } else { count - 1 - below };
    Some(rank as f64 * ms.unsigned_abs() as f64 / 1000.0)
}
/// `Ton` after the key fx of `v` (one column of one slot).
fn ton_after(t: &mut (i8, u8), v: &Voice) {
    let mut acc = ((t.0 >= 0).then_some(t.0 as i32), (t.1 != u8::MAX).then_some(t.1 as usize));
    v.tonality_through(None, &mut acc);
    *t = (acc.0.map_or(-1, |r| r.rem_euclid(12) as i8), acc.1.map_or(u8::MAX, |s| s.min(254) as u8));
}
impl Bar {
    /// The run position of a time `t` inside this bar.
    fn pos(&self, t: Tk) -> Tk { self.at + t - self.from }
    fn last(&self) -> Tk { self.pos(self.end) }
}

/// A stretch of the tempo timeline: from time `t` (seconds) the run is at position `x` (16ths), moving a 16th each `sd`.
#[derive(Clone, Copy, Debug)]
struct Seg { t: f64, x: f64, sd: f64 }

/// What a queued message belongs to: a note struck by playback (its note-on time: a tempo change takes back the ones
/// not handed out yet and strikes them again), a CC column's value, a hit of an ENTER note (its id, which hit), or nothing (auditions, RPN, centres).
/// A note ENTER holds: its column (`usize::MAX`: the SOUNDS page's key), channel and pitch, when its held hit starts,
/// its id (what it sends is owned by `Own::Hit(id, hit)`) and which hit is the held one.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Latch { pub track: usize, pub ch: u8, pub pitch: u8, pub on_at: f64, id: u32, held: u16,
    /// When it stops by itself (play mode's STOP): its note-off is queued since its key came up (`let_ring`). Infinite: held.
    until: f64 }
/// `Latch.track` / `Sounding.track` of a column taken out (`columns_moved`): it belongs to none.
const GONE: usize = usize::MAX - 1;

#[derive(Clone, Copy, Debug, PartialEq, Default)]
enum Own { #[default] None, Note(f64), Cc, Hit(u32, u16) }

/// A note playback struck (or rings on with, `Player::hold`), while its note-off is still to come: its key, its row, the
/// run positions it starts and ends at, and when its note-off is queued for.
/// `on`: where it was struck, however many passes ago (`x0` moves with each), `t`: when (a rolled chord's later).
#[derive(Clone, Copy, Debug)]
struct Ring { ch: u8, pitch: u8, k: Tk, on: f64, t: f64, x0: f64, x1: f64, off: f64 }

#[derive(Default)]
pub struct Player {
    pub playing: bool,
    /// The run: its bars (generated as far ahead as playback looks), the next one to generate (slot, from, at, n),
    /// the tempo timeline, and how far notes are struck (run position, 16ths).
    bars: VecDeque<Bar>,
    next: (usize, Tk, Tk, u64),
    /// Where the next bar is in the song's repeats and jumps (`Song::next_slot`).
    route: Route,
    /// Where the next run starts in them (`set_start_route`, a host's bar), else at the first pass.
    start_route: Option<Route>,
    /// A pre-roll walked back to earlier slots: the slot it leads into (they play straight up to it, their marks aside).
    pre_to: Option<usize>,
    segs: Vec<Seg>,
    struck: f64,
    /// How far the notes went out before the run was put back by its host (`retime` with `dx` < 0): never struck again.
    put_back: f64,
    pre_steps: f64,
    play_loop: Option<(usize, usize)>,
    /// The sounding state: what struck notes still have to send (hits, bends, note-offs), with what it belongs to.
    pending: Vec<(MidiEvent, Own)>,
    /// What `pick` found due, with its place in `pending`.
    picked: Vec<(MidiEvent, u32)>,
    own: Own,
    on_notes: Vec<(u8, u8)>,
    /// Note-offs to drop: a key struck again while it sounded keeps sounding to its later note-off.
    stale_offs: Vec<(u8, u8)>,
    pub sounding: Vec<Sounding>,
    /// Notes ENTER started, held until Space (or the column's next ENTER note): (column, channel, pitch).
    pub latched: Vec<Latch>,
    latches: u32,
    /// Start / end locks (I / O): (slot, time). Read by `start`: play starts at the start lock, and at the
    /// end lock jumps back to where it started (a custom loop, to any row). Not used while following a host.
    pub lock_start: Option<(usize, Tk)>,
    pub lock_end: Option<(usize, Tk)>,
    /// The tempo the timeline's last stretch runs at.
    sched_bpm: f64,
    /// Strike no note of a bar that starts at or after this time (the MIDI export plays the sequence once).
    pub until: Option<f64>,
    /// The same as a run position (16ths): a tempo column moves the time a position is heard at.
    pub until_x: Option<f64>,
    /// The loop the end lock makes for this run: (from, to).
    lock_loop: Option<((usize, Tk), (usize, Tk))>,
    /// Channels (bits) told the bend range, and channels whose pitch may be bent (set back on stop).
    bend_ready: u16,
    bent: u16,
    /// The build plays built-in sounds (`App::sound_on`): only then do articulations (CC 20 / 21) go out.
    pub built_in_sounds: bool,
    /// HOLD on the PLAY line: a note that lasts until its own row of the next bar played, where the same pitch comes again
    /// (a chord held over a loop), rings on: no note-off, no new note-on (`ring_on`).
    pub hold: bool,
    rings: Vec<Ring>,
    /// CUE on the PLAY line: playback goes round one bar until a cue comes, then is at once on the loop's next bar
    /// (`cued`). Shared with the MIDI-in callbacks. `cues`: those already answered; `may_wait`: this run is our own, not a
    /// host's; `cue_locks`: the loop is the bars from the start lock to the end lock.
    pub cue: crate::cue::Cue,
    cues: u32,
    may_wait: bool,
    cue_locks: bool,
    /// Last CC value struck per column, so only changes are sent.
    last_cc: Vec<Option<u8>>,
    /// How far ahead of the key Space starts playback (seconds; 0: `START_LEAD`): the shell sets it to just cover its
    /// audio output's latency, so the first notes come out on time like the ones after them, and no later than that.
    pub lead: f64,
    /// The latest `until` handed out by `drain`: what went out may sound up to then, so a stop's note-offs
    /// come no earlier (a note-off sent before its own note-on would leave the note hanging).
    drained: f64,
    /// The last time it was asked to make ready what comes (`schedule_ahead`).
    asked: f64,
    /// By channel: the pedals (CC 64 / 66 / 67: bits 0 / 2 / 3) last handed out down: `stop` lifts them.
    pedals: [u8; 16],
    /// The song's tempo column plays in this run (`start`; a host's tempo rules when following one: `start_at`), and the
    /// tempo entering the next bar made, if that bar is this slot from its start.
    tempo_on: bool,
    tempo_next: Option<(usize, TempoIn)>,
    /// Keep the whole tempo timeline (the MIDI export reads it back), not just the last seconds.
    pub keep_segs: bool,
    /// `strike`'s lists, kept so playing allocates nothing: the notes to strike (column, key, pitch, time) and the CC
    /// values (column, channel, controller, value, time).
    todo: Vec<Todo>,
    ccs: Vec<(usize, u8, u8, u8, f64)>,
    /// The last bar made: its slot and what its earlier slots' key fx set (the next bar starts from it).
    last_ton: Option<(usize, Ton)>,
    /// `Bar.ton` of the bars made may be out of date: `retone` on the next pass.
    ton_stale: bool,
    /// For a player that goes along with this one (`go_along`): how many runs it has started and where in its bar the last
    /// one began, the host's bar it is at when it follows one, how many cues cut a bar and where the last did (run
    /// position), how many tempo changes it took.
    run: u32,
    run_from: Tk,
    pub host_bar: Option<u64>,
    cuts: (u32, Tk),
    retimes: u32,
    /// What this player has seen of the one it goes along with: its runs, cuts and tempo changes.
    along: (u32, u32, u32),
    /// and the slots it goes round there.
    walk: Option<(usize, usize)>,
}

/// Walk back `steps` 16ths from (slot, t) through the previous slots; stops at the start of the song.
pub fn walk_back(mut slot: usize, mut t: f64, mut steps: f64, bar: impl Fn(usize) -> f64) -> (usize, f64, f64) {
    let mut walked = 0.0;
    while steps > 1e-9 {
        if t >= steps { t -= steps; walked += steps; steps = 0.0; }
        else {
            walked += t; steps -= t;
            if slot == 0 { t = 0.0; break; }
            slot -= 1; t = bar(slot);
        }
    }
    if t >= bar(slot) - 1e-9 { slot += 1; t = 0.0; }
    (slot, t, walked)
}

/// One message on its way out (`drain`, `peek_into`): `on` = the keys sounding, `stale` = those whose next note-off belongs
/// to an earlier note.
fn due_of(e: MidiEvent, on: &mut Vec<(u8, u8)>, stale: &mut Vec<(u8, u8)>, due: &mut Vec<MidiEvent>) {
    if !e.is_note() { due.push(e); return; }
    let k = (e.msg[0] & 15, e.msg[1]);
    if e.is_on() {
        if on.contains(&k) { due.push(MidiEvent::off(e.t, k.0, k.1)); stale.push(k); } else { on.push(k); }
        due.push(e);
    } else if let Some(i) = stale.iter().position(|x| *x == k) {
        stale.remove(i);
    } else {
        if let Some(i) = on.iter().position(|x| *x == k) { on.remove(i); }
        due.push(e);
    }
}

/// A pedal's CC noted in `down` (`Player::pedals`).
fn pedal_of(e: &MidiEvent, down: &mut [u8; 16]) {
    if e.msg[0] & 0xF0 != 0xB0 || !is_pedal(e.msg[1]) { return; }
    let (d, bit) = (&mut down[(e.msg[0] & 15) as usize], 1 << (e.msg[1] - 64));
    if e.msg[2] > 0 { *d |= bit; } else { *d &= !bit; }
}

impl Player {
    /// A player with room for a busy song's events, so playback allocates nothing on the audio thread.
    pub fn new() -> Player {
        let mut p = Player::default();
        p.pending.reserve(16384); p.picked.reserve(4096); p.sounding.reserve(1024); p.on_notes.reserve(256); p.stale_offs.reserve(256);
        p.bars.reserve(64); p.segs.reserve(4096); p.last_cc.reserve(MAX_TRACKS); p.latched.reserve(64);
        p.todo.reserve(1024); p.ccs.reserve(1024); p.rings.reserve(1024);
        p
    }

    /// The slot played after `s`: inside a loop (the sequence's, the PLAY line's, the locks') the next one, round (the marks
    /// play no part: a loop is for practising exactly that span); else as the song's repeats and jumps say, from the start
    /// again after its end.
    fn slot_after(&mut self, song: &Song, s: usize) -> usize {
        if self.waits() { return s; }                            // CUE: the same bar until a cue comes
        if let Some((a, b)) = self.walk { return if s >= a && s < b { s + 1 } else { a }; }     // (going along: its span, round)
        // a pre-roll's bars before where it leads: straight on to it (out of a loop range they lie in too)
        if let Some(to) = self.pre_to {
            if s < to { if s + 1 >= to { self.pre_to = None; } return s + 1; }
            self.pre_to = None;
        }
        // while the locks loop, the sequence's loop range doesn't count: it could lead away from the end lock
        let range = if self.lock_loop.is_some() { self.play_loop } else { self.play_loop.or(song.loop_range) };
        if let Some((a, b)) = range {
            if s >= a && s <= b { return if s >= b { a } else { s + 1 }; }
        }
        // a loop (the locks', or a loop range the song comes into later) plays everything straight, as a host's bar counts
        if self.lock_loop.is_some() || range.is_some() { return (s + 1) % song.seq.len(); }
        match song.next_slot(s, &mut self.route) {
            Some(n) => n,
            None => { self.route = Route::default(); song.first_slot() }
        }
    }

    /// The sequence changed under playback: every slot it holds goes where `map` puts it (None: that slot is gone,
    /// `fallback` instead), so a loop, the next bar and the locks' loop stay on the same bars. A tempo ramp carried into a
    /// slot and the glow's notes follow too, and the bars made work out again which key each column comes into them in
    /// (`ton_stale`: the key fx of slots taken out or put in before them count no more / now; 2026-11-26 a slot deleted
    /// before the playhead left the next bar in the key of the slot before it).
    pub fn slots_moved(&mut self, map: &dyn Fn(usize) -> Option<usize>, fallback: usize) {
        let m = |s: usize| map(s).unwrap_or(fallback);
        self.play_loop = self.play_loop.map(|(a, b)| { let (a, b) = (m(a), m(b)); (a.min(b), b) });
        self.next.0 = m(self.next.0);
        self.route.remap(map);
        self.pre_to = self.pre_to.and_then(map);
        for b in self.bars.iter_mut() { b.slot = m(b.slot); }
        self.lock_loop = self.lock_loop.and_then(|((s, t), (e, u))| Some(((map(s)?, t), (map(e)?, u))));
        self.tempo_next = self.tempo_next.and_then(|(s, t)| Some((map(s)?, t)));
        for s in &mut self.sounding { s.at = s.at.and_then(|(sl, k)| Some((map(sl)?, k))); }
        self.ton_stale = true;
    }
    /// The song's key fx may have changed (a pattern or the sequence edited): the bars already made work out again, on the
    /// next pass, which key each column comes into them in.
    pub fn key_fx_changed(&mut self) { self.ton_stale = true; }
    /// Each bar made: the key each column comes into it in, read again (`ton_stale`).
    fn retone(&mut self, song: &Song) {
        self.ton_stale = false;
        self.last_ton = None;
        let mut bars = std::mem::take(&mut self.bars);
        for b in bars.iter_mut() { b.ton = self.ton_for(song, b.slot); }
        self.bars = bars;
    }

    /// Columns were moved, put in or taken out (`map`: a column's old index → its new one, None: gone). What the player keeps
    /// by column follows: ENTER notes (one of a column taken out sounds on until Space, belonging to none), the notes
    /// sounding (glow), the last CC values sent; and the bars already made work out again which key each column comes into
    /// them in (`Bar.ton`).
    pub fn columns_moved(&mut self, map: &dyn Fn(usize) -> Option<usize>) {
        let m = |c: usize| if c >= GONE { c } else { map(c).unwrap_or(GONE) };
        for l in &mut self.latched { l.track = m(l.track); }
        for s in &mut self.sounding { s.track = m(s.track); }
        let old = self.last_cc.clone();             // (cleared, not taken: it keeps the room `new` reserved for the audio thread)
        self.last_cc.clear();
        for (c, v) in old.into_iter().enumerate() {
            if let Some(n) = map(c) { if self.last_cc.len() <= n { self.last_cc.resize(n + 1, None); } self.last_cc[n] = v; }
        }
        self.ton_stale = true;
    }

    /// How long after the key Space starts: what the shell says it needs (a small buffer starts sooner), else `START_LEAD`.
    /// The first moment not handed out yet: when what a key plays now is heard at the earliest. A note is stamped at the key and
    /// comes out with the first block it can, but what is timed from it (a roll, a retrigger, its length) counts from here:
    /// counted from the key, the output's latency ate the first gaps.
    pub(crate) fn soon(&self, now: f64) -> f64 { now.max(self.drained.min(now + DRAIN_AHEAD.max(self.lead + 0.02))) }
    fn start_lead(&self) -> f64 { if self.lead > 0.0 { self.lead } else { START_LEAD } }

    /// Start playback. `cursor_t` is the cursor's time within the current bar (used by BeforeCursor).
    pub fn start(&mut self, song: &Song, slot: usize, cursor_t: Tk, mode: PlayMode, pre_beats: u32, now: f64) {
        let start = slot.min(song.seq.len() - 1);
        self.play_loop = None; self.pre_steps = 0.0; self.pre_to = None;
        self.host_bar = None;                                  // (this run is our own: the RHY chain starts on its first step)
        self.may_wait = true;
        self.cue_locks = mode == PlayMode::Locks;
        if self.waits() {
            // CUE: the loop's first bar, from its top, whatever `from` says
            self.lock_loop = None;
            // CUE turned off while it plays: these bars go on round by themselves, where the mode is a loop
            let range = self.cue_range(song, start);
            if mode == PlayMode::LoopSeq || (self.cue_locks && self.lock_start.is_some() && self.lock_end.is_some()) { self.play_loop = Some(range); }
            self.tempo_on = song.tempo_col().is_some();
            self.begin(song, range.0, 0, now + self.start_lead());
            self.schedule(song, now);
            return;
        }
        let (mut s, mut t): (usize, Tk) = (start, 0);
        match mode {
            PlayMode::LoopBar => self.play_loop = Some((start, start)),
            PlayMode::LoopSeq => {
                // the sequence's loop (A / LB on the SEQ list), else the cursor's section: from the cursor's bar if it is
                // in it, else from its start, round and round
                let (a, b) = song.loop_range.unwrap_or_else(|| song.section_span(song.section_of(start)));
                let b = b.min(song.seq.len() - 1);
                self.play_loop = Some((a.min(b), b));
                if start < a || start > b { s = a.min(b); }
            }
            PlayMode::BeforeBar | PlayMode::BeforeCursor => {
                let from = if mode == PlayMode::BeforeCursor { cursor_t } else { 0 };
                let (ws, wt, walked) = walk_back(start, time_of(from), pre_beats as f64 * 4.0, |s| time_of(song.slot_end(s)));
                s = ws; t = key(wt); self.pre_steps = walked;
                if ws < start { self.pre_to = Some(start); }
            }
            PlayMode::BarStart | PlayMode::Locks => {
                if let Some((a, b)) = song.loop_range { if start < a || start > b { s = a; } }
            }
        }
        // the locks count only in the locks mode (with none set it plays as bar start)
        let locks = mode == PlayMode::Locks;
        if let Some((ls, lt)) = self.lock_start.filter(|l| locks && l.0 < song.seq.len()) {
            // the start lock: exactly there, no pre-roll, no one-bar loop
            s = ls; t = lt.clamp(0, song.slot_end(ls) - 1); self.pre_steps = 0.0; self.play_loop = None; self.pre_to = None;
        }
        // the end lock, if it comes after the start in the sequence: loop back to the start from there
        self.lock_loop = self.lock_end.filter(|(es, et)| locks && *es < song.seq.len() && (*es > s || (*es == s && *et > t))).map(|(es, et)| ((s, t), (es, et)));
        if self.lock_loop.is_some() { self.play_loop = None; }
        self.tempo_on = song.tempo_col().is_some();
        self.begin(song, s, t, now + self.start_lead());
        self.schedule(song, now);
    }

    /// Start exactly at `t` 16ths into the bar of sequence `slot` at time `now`, with no start delay
    /// and no pre-roll: used to follow a host's transport.
    pub fn start_at(&mut self, song: &Song, slot: usize, t: f64, now: f64) { self.start_at_with(song, slot, t, now, false) }
    /// As `start_at`; `tempo_map`: the song's tempo column plays (the MIDI export), else the song's bpm (a host's).
    pub fn start_at_with(&mut self, song: &Song, slot: usize, t: f64, now: f64, tempo_map: bool) {
        self.tempo_on = tempo_map && song.tempo_col().is_some();
        if self.playing { self.stop(now); }                    // a jump: nothing of the old position may still sound
        self.play_loop = None; self.pre_steps = 0.0; self.lock_loop = None; self.pre_to = None;
        self.may_wait = false;                                  // the host's clock moves this run, no cue
        self.begin(song, slot.min(song.seq.len() - 1), key(t).clamp(0, song.slot_end(slot.min(song.seq.len() - 1)) - 1), now);
        self.schedule(song, now);
    }

    /// A new run: (slot, t) heard at `t0`.
    fn begin(&mut self, song: &Song, slot: usize, t: Tk, t0: f64) {
        self.playing = true;
        self.run = self.run.wrapping_add(1);
        self.run_from = t;
        self.cues = self.cue.count();
        self.tempo_next = None;
        self.bars.clear();
        self.rings.clear();
        self.next = (slot, t, 0, 0);
        self.route = self.start_route.take().unwrap_or_default();
        self.segs.clear();
        self.segs.push(Seg { t: t0, x: 0.0, sd: song.step_dur() });
        self.last_ton = None;
        self.put_back = f64::NEG_INFINITY;
        self.struck = f64::NEG_INFINITY;
        self.last_cc.clear();
        self.sched_bpm = song.bpm;
    }

    /// The run position (16ths) heard at time `t`, and the time a run position is heard: by the tempo timeline.
    pub fn pos_at(&self, t: f64) -> f64 {
        let i = self.segs.iter().rposition(|s| s.t <= t).unwrap_or(0);
        let Some(s) = self.segs.get(i) else { return t };
        let x = s.x + (t - s.t) / s.sd;
        // (never past where the next stretch starts: a run that waited stands still meanwhile, `go_on_later`)
        match self.segs.get(i + 1) { Some(n) if n.t > s.t => x.min(n.x.max(s.x)), _ => x }
    }
    /// The tempo heard at time `t` (bpm): a tempo column's (its ramps too), else the song's.
    pub fn bpm_at(&self, song: &Song, t: f64) -> f64 {
        if !self.playing || !self.tempo_on { return song.bpm; }
        self.segs.iter().rev().find(|s| s.t <= t).or(self.segs.first()).map_or(song.bpm, |s| 15.0 / s.sd)
    }
    /// The beat heard at time `t` (quarters since the run began), if playing.
    pub fn beat_at(&self, t: f64) -> Option<f64> { self.playing.then(|| (self.pos_at(t) / 4.0).max(0.0)) }
    /// The tempo timeline: (run position in 16ths, bpm) where each stretch starts (the MIDI export's tempo changes).
    pub fn tempo_changes(&self) -> impl Iterator<Item = (f64, f64)> + '_ { self.segs.iter().map(|s| (s.x, 15.0 / s.sd)) }
    fn time_at(&self, x: f64) -> f64 {
        let i = self.segs.iter().rposition(|s| s.x <= x).unwrap_or(0);
        let Some(s) = self.segs.get(i) else { return x };
        let t = s.t + (x - s.x) * s.sd;
        // (never past when the next stretch starts: a run put further on where its host is passes over what is between, `steer`)
        match self.segs.get(i + 1) { Some(n) if n.x > s.x => t.min(n.t.max(s.t)), _ => t }
    }

    /// The tempo changed while playing (a host's tempo, its automation): from now on (after what was handed out)
    /// the run moves at the new tempo (and is `dx` 16ths further on). The notes struck but not handed out are taken back and
    /// struck again at the new tempo; those sounding keep their place in the song too (`keep_places`).
    fn retime(&mut self, song: &Song, now: f64, dx: f64) {
        let c = now.max(self.drained);
        let xc = self.pos_at(c);
        // put back (`dx` < 0: the host slowed down while the app was busy): what was due by now but isn't yet, and hasn't gone out,
        // waits for its place too
        let from = if dx < 0.0 { self.time_at(xc + dx).max(self.drained).min(c) } else { c };
        let xf = if from < c { self.pos_at(from) } else { xc };
        self.retimes = self.retimes.wrapping_add(1);
        self.take_back(from);
        self.keep_places(from, |segs| {
            segs.retain(|s| s.t < c);
            segs.push(Seg { t: c, x: xc + dx, sd: song.step_dur() });
        });
        // stretches long past go (nothing asks about times seconds back: the playhead, the glow), however many
        // tempo changes came (a host's automation: one a block)
        let old = now - 4.0;
        let gone = self.segs.iter().skip(1).take_while(|s| s.t <= old).count();
        if gone > 0 || self.segs.len() > 4096 { self.segs.drain(..gone.max(self.segs.len().saturating_sub(4096))); }
        // a note right at c went out already; so did what is before `put_back` (a second tempo change in the stretch it goes
        // over again struck those twice)
        if from < c || dx < 0.0 { self.put_back = self.put_back.max(xf); }
        self.struck = self.struck.min(xf.max(self.put_back) + 1e-9);
    }
    /// The timeline changes from `c` on (`change`): what the notes sounding then still send (later hits, bends, their
    /// note-offs) stays where it is written in the song, at the tempo there is now. (It stayed at the time worked out as they
    /// were struck: under a host's tempo ramp a long note rang a second past its end.)
    fn keep_places(&mut self, c: f64, change: impl FnOnce(&mut Vec<Seg>)) {
        // (times → places → times, in place: nothing is allocated; a place on `Tk`, as a note's start is worked out from,
        // so an end right on the next start is still right on it)
        fn each(p: &mut Player, c: f64, f: impl Fn(&Player, f64) -> f64) {
            let (mut pending, mut sounding, mut rings) = (std::mem::take(&mut p.pending), std::mem::take(&mut p.sounding), std::mem::take(&mut p.rings));
            for (e, o) in &mut pending { if matches!(o, Own::Note(on) if *on <= c) { e.t = f(p, e.t); } }
            for s in sounding.iter_mut().filter(|s| s.latch == 0) { s.t1 = f(p, s.t1); }
            for r in &mut rings { r.off = f(p, r.off); }
            (p.pending, p.sounding, p.rings) = (pending, sounding, rings);
        }
        // (a place is kept below 0 meanwhile, so what is over by `c` stays as it is)
        each(self, c, |p, t| if t > c { -1.0 - time_of(key(p.pos_at(t))) } else { t });
        change(&mut self.segs);
        each(self, c, |p, t| if t < 0.0 { p.time_at(-1.0 - t).max(c) } else { t });
    }

    /// The host's position says the run is `dx` 16ths off: from now on (after what was handed out) it is where the host is.
    /// (Its tempo told once a block, or rounded, adds up to a drift: a ramp of 16 bars came out up to 28 ms off.)
    pub fn steer(&mut self, song: &Song, now: f64, dx: f64) {
        self.sched_bpm = song.bpm;
        self.retime(song, now, dx);
    }
    /// Which run this is (counts up with every start): a run started by hand isn't the host's to steer.
    pub fn run_id(&self) -> u32 { self.run }
    /// What is due by `until` went out without this player being asked (`Transport::skip`).
    pub(crate) fn handed_out(&mut self, until: f64) { self.drained = self.drained.max(until); }
    /// Nobody asked for blocks for a while (a host that suspended the plugin, a sound device gone) up to `now`: the run waited
    /// and goes on from where it was; all it missed isn't struck at once. How long it waited, if it did.
    pub fn waited(&mut self, now: f64) -> f64 {
        if !self.playing || self.segs.is_empty() { return 0.0; }
        let by = now - self.drained.max(self.segs[0].t);
        if by <= 0.05 { return 0.0; }
        self.go_on_later(by);
        by
    }
    /// Everything still to come `by` seconds later (what was handed out stays).
    pub fn go_on_later(&mut self, by: f64) {
        let c = self.drained;
        let late = |t: &mut f64| if *t > c { *t += by };
        let (x, sd) = (self.pos_at(c), self.segs.iter().rev().find(|s| s.t <= c).map(|s| s.sd));
        for s in &mut self.segs { late(&mut s.t); }
        if let Some(sd) = sd {
            let i = self.segs.iter().position(|s| s.t > c + by).unwrap_or(self.segs.len());
            self.segs.insert(i, Seg { t: c + by, x, sd });
        }
        for (e, o) in &mut self.pending {
            match o { Own::Note(on) => { late(&mut e.t); late(on); } Own::Cc => late(&mut e.t), Own::None | Own::Hit(..) => {} }
        }
        for s in self.sounding.iter_mut().filter(|s| s.latch == 0) { late(&mut s.t0); late(&mut s.t1); }
        for r in &mut self.rings { late(&mut r.t); late(&mut r.off); }
    }

    /// What was struck to sound after `c` and not handed out: dropped (it is struck again, at a new tempo).
    fn take_back(&mut self, c: f64) {
        self.pending.retain(|(e, o)| match o { Own::Note(on) => *on <= c, Own::Cc => e.t <= c, Own::None | Own::Hit(..) => true });
        self.sounding.retain(|s| s.latch != 0 || s.t0 <= c);
        self.last_cc.clear();                                  // the CC values queued were dropped: send again
        // HOLD's notes that never sounded: nothing to ring on from
        let mut rings = std::mem::take(&mut self.rings);
        rings.retain(|r| r.t <= c || self.ring_off(r).is_some());
        self.rings = rings;
    }

    /// Play `song` along with `main` (2026-12-15, the RHY page's chain beside the song): on the same clock (its tempo
    /// timeline, whatever moves it), from where it starts, in step with its bars, then round and round by full bars whatever
    /// slot `main` goes to. `on` off, or `main` stopped: stopped. Turned on while `main` plays: from its next bar. A cue
    /// that cuts `main`'s bar takes this one on to its next step too. `span`: the slots it goes round (first, last); another one
    /// counts from the next bar. Call it after `main` was scheduled, before either is drained.
    pub fn go_along(&mut self, main: &Player, song: &Song, on: bool, now: f64, ahead: f64, span: (usize, usize)) {
        self.lead = main.lead;
        let seen = std::mem::replace(&mut self.along, (main.run, main.cuts.0, main.retimes));
        let fresh = seen.0 != main.run;
        if !on || !main.playing {
            if self.playing || (fresh && main.playing && !self.pending.is_empty()) { self.stop(now); }      // (a bar heard alone: `preview_bar`)
            return;
        }
        let full = song.bar_end();
        let other = self.walk.replace(span).is_some_and(|w| w != span);
        if fresh || !self.playing {
            if self.playing || !self.pending.is_empty() { self.stop(now); }
            // a run that starts now: where it does (after its pre-roll, as far into a bar as `main` is there); one going on:
            // `main`'s next bar that isn't about to sound
            let pre = key(main.pre_steps);
            let (from, at) = if fresh { ((main.run_from + pre) % full, pre) } else {
                let soon = key(main.pos_at(now.max(main.drained) + 0.02));
                let bar = main.bars.iter().find(|b| b.from == 0 && b.at > soon).map(|b| b.at);
                (0, bar.unwrap_or(if main.next.1 == 0 { main.next.2 } else { main.next.2 + full - main.next.1 }))
            };
            self.tempo_on = false; self.may_wait = false; self.play_loop = None; self.lock_loop = None; self.pre_to = None; self.pre_steps = 0.0;
            // a host's bar n: the step that would be there by then, else the first
            let n = main.host_bar.filter(|_| fresh).unwrap_or(0) % (span.1 + 1 - span.0) as u64;
            self.begin(song, span.0 + n as usize, from, now);
            self.next.2 = at;
            self.segs.clone_from(&main.segs);
        } else {
            let c = now.max(self.drained);
            let cut = seen.1 != main.cuts.0;
            if seen.2 != main.retimes {
                self.take_back(c);
                self.keep_places(c, |segs| segs.clone_from(&main.segs));
                self.struck = self.struck.min(self.pos_at(c) + 1e-9);
            } else { self.segs.clone_from(&main.segs); }
            if cut {
                let at = main.cuts.1;
                match self.bars.iter().rev().find(|b| b.at <= at).map(|b| b.slot) {
                    Some(s) => { let next = self.slot_after(song, s); self.cut(song, now, at, next); }
                    None => { self.next.1 = 0; self.next.2 = at; self.bars.clear(); self.take_back(c); self.struck = f64::NEG_INFINITY; }   // (not started yet: from here)
                }
            }
            if other {
                // the bars made that haven't begun: made again, from the new span (what they struck taken back, as `retime`)
                self.take_back(c);
                self.struck = self.struck.min(self.pos_at(c) + 1e-9);
                let soon = key(self.pos_at(c + 0.005));
                if let Some(i) = self.bars.iter().position(|b| b.at > soon) { (self.next.1, self.next.2, self.next.3) = (0, self.bars[i].at, self.bars[i].n); self.bars.truncate(i); }
                self.next.0 = match self.bars.back().copied() { Some(b) => self.slot_after(song, b.slot), None => span.0 };
            }
        }
        self.sched_bpm = song.bpm;                             // the tempo is `main`'s: never a change of our own
        self.schedule_ahead(song, now, ahead);
    }
    /// Where the run is now, once its first bar sounds: (slot, 16ths into it).
    pub fn place(&self, now: f64) -> Option<(usize, f64)> {
        let x = self.pos_at(now);
        let b = self.bars.iter().rev().find(|b| time_of(b.at) <= x + 1e-9).filter(|_| self.playing)?;
        Some((b.slot, (time_of(b.from) + (x - time_of(b.at)).max(0.0)).min(time_of(b.end) - 1e-9)))
    }

    /// CUE is on and this run is our own (a host's transport moves by itself): each bar goes round until a cue.
    pub fn waits(&self) -> bool { self.may_wait && self.cue.on() }
    /// The bars cues walk round, seen from slot `s`: from the start lock to the end lock (a run started from the locks),
    /// else the sequence's loop, else the section `s` is in.
    pub fn cue_range(&self, song: &Song, s: usize) -> (usize, usize) { self.cue_range_from(song, s, self.cue_locks) }
    /// As `cue_range`, `locks`: for a run started from them.
    pub fn cue_range_from(&self, song: &Song, s: usize, locks: bool) -> (usize, usize) {
        let last = song.seq.len().saturating_sub(1);
        if let (true, Some((a, _)), Some((b, t))) = (locks, self.lock_start, self.lock_end) {
            let b = if t == 0 { b.saturating_sub(1) } else { b };          // (a lock on a bar's first row: up to that bar)
            if a <= b && b <= last { return (a, b); }
        }
        let (a, b) = song.loop_range.unwrap_or_else(|| song.section_span(song.section_of(s.min(last))));
        (a.min(last), b.min(last))
    }
    /// Where a cue given while slot `s` plays goes.
    pub fn cue_next(&self, song: &Song, s: usize) -> usize {
        let (a, b) = self.cue_range(song, s);
        if s >= a && s < b { s + 1 } else { a }
    }
    /// A cue: the bar playing is cut here and the loop's next one starts, as soon as what was handed out allows. What was
    /// struck ahead and not handed out is taken back; what sounds is let go here, but for HOLD's notes: each ends here too,
    /// and rings on if the next bar starts with it (`ring_on`, as at a loop's end). The run goes on (positions, tempo).
    fn cued(&mut self, song: &Song, now: f64) {
        let c = now.max(self.drained);
        let at = key(self.pos_at(c));
        let Some(b) = self.bars.iter().rev().find(|b| b.at <= at).copied() else { return };
        if at <= self.bars[0].at { return; }                     // not a note of it heard yet
        let next = self.cue_next(song, b.slot);
        self.cuts = (self.cuts.0.wrapping_add(1), at);
        self.cut(song, now, at, next);
    }
    /// The bar playing cut at run position `at`, `next` starting there (`cued`, and the player going along).
    fn cut(&mut self, song: &Song, now: f64, at: Tk, next: usize) {
        let x = time_of(at);
        let Some(b) = self.bars.iter().rev().find(|b| b.at <= at).copied() else { return };
        let c = self.time_at(x).max(self.drained).max(now);
        // HOLD's notes sounding now: they end here, unless the next bar takes them up
        let (hold, mut rings) = (self.hold, std::mem::take(&mut self.rings));
        rings.retain(|r| hold && r.on < x - 1e-9 && r.t < c && r.x1 > x && self.ring_off(r).is_some());
        let held = |e: &MidiEvent, rings: &[Ring]| rings.iter().any(|r| e.msg == MidiEvent::off(0.0, r.ch, r.pitch).msg && (e.t - r.off).abs() < 1e-9);
        self.pending.retain(|(e, o)| e.t < c || match o { Own::Note(_) => held(e, &rings), Own::Cc => false, Own::None | Own::Hit(..) => true });
        self.rings = rings;
        for i in 0..self.rings.len() {
            if let Some(j) = self.ring_off(&self.rings[i]) { self.move_off(i, j, c); }
            let r = &mut self.rings[i];
            (r.x0, r.x1) = (r.on, x);
        }
        // every key still on here whose note-off went with the rest gets one now (as many as `drain` counts for it)
        let mut owed = [[0i8; 128]; 16];
        let mut add = |ch: u8, p: u8, n: i8| { let o = &mut owed[(ch & 15) as usize][(p & 127) as usize]; *o = o.saturating_add(n); };
        for &(ch, p) in self.on_notes.iter().chain(&self.stale_offs) { add(ch, p, 1); }
        for (e, _) in self.pending.iter().filter(|(e, _)| e.is_note()) { add(e.msg[0], e.msg[1], if e.is_on() { 1 } else { -1 }); }
        for l in self.latched.iter().filter(|l| l.until.is_infinite()) { add(l.ch, l.pitch, -1); }       // (ENTER's: on until Space; one stopping by itself has its note-off queued)
        for (ch, keys) in owed.iter().enumerate() {
            for (p, n) in keys.iter().enumerate() { for _ in 0..*n { self.pending.push((MidiEvent::off(c, ch as u8, p as u8), Own::Note(f64::NEG_INFINITY))); } }
        }
        self.unbend(c);
        // a pedal the bar would have lifted later on: up
        for (i, t) in song.tracks.iter().enumerate() {
            if let Some(cc) = t.cc().filter(|cc| is_pedal(*cc) && self.last_cc.get(i).is_some_and(|v| v.is_some_and(|v| v > 0))) { self.pending.push((MidiEvent::cc(c, t.ch, cc, 0), Own::None)); }
        }
        self.last_cc.clear();
        self.sounding.retain(|s| s.latch != 0 || s.t0 < c);
        for s in &mut self.sounding { if s.latch == 0 && s.t1.is_finite() { s.t1 = s.t1.min(c); } }
        // the next bar, from here
        if self.tempo_on { let n = self.segs.iter().skip(1).take_while(|s| s.x <= x).count() + 1; self.segs.truncate(n); }
        self.tempo_next = None;
        self.next = (next, 0, at, b.n + 1);
        self.bars.clear();
        self.struck = f64::NEG_INFINITY;
    }

    /// Where `bar` bars from the start of the song lands in the sequence, following the loop
    /// range the way playback does (used to map a host's bar number to a slot).
    pub fn slot_for_bar(&self, song: &Song, bar: u64) -> usize { self.place_for_bar(song, bar).0 }
    /// As `slot_for_bar`, with where that bar is in the song's repeats (a song with marks and no loop range follows them).
    pub fn place_for_bar(&self, song: &Song, bar: u64) -> (usize, Route) {
        let len = song.seq.len().max(1);
        match song.loop_range {
            Some((a, b)) if (bar as usize) > b => (a + (bar as usize - a) % (b - a + 1), Route::default()),
            _ if song.loop_range.is_none() && song.has_marks() => song.route_at(bar),
            _ => (bar as usize % len, Route::default()),
        }
    }
    /// Where the next run starts in the song's repeats (a start in the middle of them: a host's bar).
    pub fn set_start_route(&mut self, r: Route) { self.start_route = Some(r); }

    pub fn stop(&mut self, now: f64) {
        // after anything already handed out (an audio block and the output's latency can be well past now)
        let off_at = now.max(self.drained.min(now + DRAIN_AHEAD.max(self.lead + 0.02)));
        self.playing = false;
        // drop everything still to come, but a bend back to the centre of a released ENTER note (untagged; a playing
        // note's centre goes with it, `unbend` below centres its channel)
        let centre = |e: &MidiEvent| e.msg[0] & 0xF0 == 0xE0 && e.msg[1] == 0 && e.msg[2] == 64;
        // (two notes bending one channel: the first's end centred it, the other's way back is among what goes here)
        for (e, _) in &self.pending { if e.msg[0] & 0xF0 == 0xE0 { self.bent |= 1 << (e.msg[0] & 15); } }
        // (and an earlier stop's note-offs not handed out yet: Space three times in one audio block left its notes on)
        let on = &self.on_notes;
        let owed = |e: &MidiEvent| e.is_note() && !e.is_on() && e.t <= off_at && !on.contains(&(e.msg[0] & 15, e.msg[1]));
        self.pending.retain(|(e, o)| (!e.is_on() && e.t <= now) || owed(e) || (matches!(o, Own::None | Own::Hit(..)) && centre(e)));
        // a pedal down (a pedal column, a re-pedal) comes up: nothing would lift it any more
        for (e, _) in &self.pending { pedal_of(e, &mut self.pedals); }
        for ch in 0..16u8 { for cc in [64u8, 66, 67] { if self.pedals[ch as usize] & (1 << (cc - 64)) != 0 { self.pending.push((MidiEvent::cc(off_at, ch, cc, 0), Own::None)); } } }
        self.bars.clear();
        self.rings.clear();
        self.unbend(off_at);
        self.bend_ready = 0;
        for (ch, note) in self.on_notes.drain(..) { self.pending.push((MidiEvent::off(off_at, ch, note), Own::None)); }
        self.stale_offs.clear();
        self.sounding.retain(|s| s.t0 <= now);
        for s in &mut self.sounding { s.t1 = s.t1.min(now); }
        self.latched.clear();                                  // their note-offs went out with on_notes
    }
    /// Another MIDI port: it hasn't been told the pitch-bend range yet (RPN 0 again before its first bend).
    pub fn new_port(&mut self) { self.bend_ready = 0; }
    fn push(&mut self, e: MidiEvent) { self.pending.push((e, self.own)); }
    /// Every channel's controllers back to their defaults (CC 121): a new song starts from its own settings, not
    /// from what the last one's CC columns left (the built-in sounds' CC-driven settings, external gear's).
    pub fn reset_controllers(&mut self, now: f64) {
        let at = now.max(self.drained.min(now + DRAIN_AHEAD.max(self.lead + 0.02))) + 0.001;
        for ch in 0..16u8 { self.pending.push((MidiEvent::cc(at, ch, 121, 0), Own::None)); }
        self.last_cc.clear();
    }
    /// Bent channels back to the centre now (what was queued for them is gone).
    fn unbend(&mut self, now: f64) {
        for ch in 0..16u8 { if self.bent & (1 << ch) != 0 { self.push(MidiEvent::bend(now, ch, 0.0)); } }
        self.bent = 0;
    }
    /// The bend (B) and glide-in (G) fx of a note from `t` to `end`: pitch bends every 8 ms, back to the centre at its end.
    /// `hold`: an ENTER note, still sounding at `end`: the bend stays until Space (`release_latched`).
    fn bends(&mut self, ch: u8, n: &Note, t: f64, end: f64, hold: bool) {
        let (b, g) = (n.fx_val(FxKind::Bnd).filter(|v| *v != 0), n.fx_val(FxKind::Gls).filter(|v| *v != 0));
        let bit = 1u16 << (ch & 15);
        if b.is_none() && g.is_none() {
            if hold && self.bent & bit != 0 { self.push(MidiEvent::bend(t, ch, 0.0)); self.bent &= !bit; }   // an earlier ENTER note left it bent
            return;
        }
        if self.bend_ready & bit == 0 {
            // RPN 0 (pitch-bend range) = BEND_RANGE semitones, then the RPN closed again
            // untagged: told once, so never dropped with a note queued again after a tempo change
            for (cc, v) in [(101, 0), (100, 0), (6, BEND_RANGE as u8), (38, 0), (101, 127), (100, 127)] { self.pending.push((MidiEvent::cc((t - 0.002).max(self.drained.min(t)).max(0.0), ch, cc, v), Own::None)); }
            self.bend_ready |= bit;
        }
        self.bent |= bit;
        let dur = (end - t).max(0.001);
        let mut ramp = |from: f64, to: f64, t0: f64, len: f64| {
            let steps = ((len / 0.008).ceil() as usize).clamp(1, 40);
            for i in 0..=steps {
                let x = i as f64 / steps as f64;
                self.push(MidiEvent::bend(t0 + len * x, ch, from + (to - from) * x * x * (3.0 - 2.0 * x)));
            }
        };
        let mut at = t;
        if let Some(g) = g { let len = (dur * 0.5).min(0.12); ramp(g as f64, 0.0, t, len); at = t + len; }
        if let Some(b) = b { ramp(0.0, b as f64, at, (dur * 0.5).min(0.25).min((end - at) * 0.9).max(0.001)); }
        if !hold { self.push(MidiEvent::bend(end, ch, 0.0)); }
    }

    /// ENTER: start a note that keeps sounding (its length is ignored) until Space releases it. A column
    /// holds one ENTER note at a time: its earlier one stops here. `at`: the (slot, key) it sits on (glow).
    pub fn latch(&mut self, song: &Song, track: usize, n: &Note, root: i32, at: Option<(usize, i64)>, now: f64) {
        if n.is_blank() { return; }
        self.release(|l| l.track == track, now);               // the column's earlier ENTER note stops, whatever this one is
        let (pitch, vel) = (n.midi + root + song.shift_of(track), n.midi_velocity());
        if vel == 0 || !(0..=127).contains(&pitch) { return; }
        let ch = song.tracks.get(track).map_or(0, |t| t.ch);
        let id = self.latch_id();
        // its fx as in playback: retrigger / roll hits over its length (the last one held), palm mute and
        // dead note (built-in sounds), bend and glide in (the bend held while it sounds); each hit owns what it sends
        let built_in = self.built_in_sounds && song.tracks.get(track).is_some_and(|t| t.sound != 0);
        let sd = song.step_dur();
        let d = (n.len_steps() * sd).max(0.03);
        let (hits, each, len) = hit_plan(n, d, sd);
        let moves = hits > 1 || [FxKind::Bnd, FxKind::Gls].iter().any(|f| n.fx_val(*f).is_some_and(|v| v != 0));
        let t0 = if moves { self.soon(now) } else { now };
        for h in 0..hits - 1 {
            self.own = Own::Hit(id, h as u16);
            let t = t0 + h as f64 * each;
            self.note(track, ch, n, hit_vel(n, h, hits), pitch, t, t + len, at, built_in);
        }
        let t = t0 + (hits - 1) as f64 * each;
        let last = midi_velocity(hit_vel(n, hits - 1, hits));
        self.own = Own::Hit(id, (hits - 1) as u16);
        if built_in {
            self.articulation(t, ch, n);
        }
        if hits == 1 { self.bends(ch, n, t, t + d, true); }
        self.push(MidiEvent::on(t, ch, pitch as u8, last.max(1)));
        self.own = Own::None;
        self.latched.push(Latch { track, ch, pitch: pitch as u8, on_at: t, id, held: (hits - 1) as u16, until: f64::INFINITY });
        self.sounding.push(Sounding { midi: pitch, rel: n.midi, vel: n.vel, t0: t, t1: f64::INFINITY, track, ch, at, latch: id });
    }
    fn latch_id(&mut self) -> u32 { self.latches = self.latches.wrapping_add(1); self.latches }
    /// A key held from the SOUNDS page (ENTER down): on until `release_key` (ENTER up) or Space.
    pub fn latch_key(&mut self, ch: u8, pitch: u8, vel: u8, now: f64) {
        self.release(|l| l.track == usize::MAX, now);
        let t = now;
        let id = self.latch_id();
        self.own = Own::Hit(id, 0);
        self.push(MidiEvent::on(t, ch & 15, pitch.min(127), vel.clamp(1, 127)));
        self.own = Own::None;
        self.latched.push(Latch { track: usize::MAX, ch: ch & 15, pitch: pitch.min(127), on_at: t, id, held: 0, until: f64::INFINITY });
    }
    /// The same key on several channels at once (the SAMPLE page: instruments heard together), let go by `release_key`.
    pub fn latch_keys(&mut self, chs: &[u8], pitch: u8, vel: u8, now: f64) {
        self.release(|l| l.track == usize::MAX, now);
        let t = now;
        for &ch in chs {
            let id = self.latch_id();
            self.own = Own::Hit(id, 0);
            self.push(MidiEvent::on(t, ch & 15, pitch.min(127), vel.clamp(1, 127)));
            self.own = Own::None;
            self.latched.push(Latch { track: usize::MAX, ch: ch & 15, pitch: pitch.min(127), on_at: t, id, held: 0, until: f64::INFINITY });
        }
    }
    pub fn release_key(&mut self, now: f64) { self.release(|l| l.track == usize::MAX, now); }
    /// The ENTER notes held now: (id, column) (play mode tells its own apart by them).
    pub fn latch_ids(&self) -> Vec<(u32, usize)> { self.latched.iter().map(|l| (l.id, l.track)).collect() }
    /// Let go of the ENTER notes with these ids (those still held: a column's next note may have stopped one already).
    pub fn release_ids(&mut self, ids: &[u32], now: f64) { if !ids.is_empty() { self.release(|l| ids.contains(&l.id), now); } }
    /// Play mode's STOP: the key of these ENTER notes came up at `now`: each stops `secs` later (counted from its strike if
    /// that is still to come, a rolled chord's), unless something lets it go sooner. A retrigger's hits due past it aren't struck.
    pub fn let_ring(&mut self, ids: &[u32], secs: f64, now: f64) {
        let now = self.soon(now);                               // (as heard: the strike came out this much after its key too)
        for i in (0..self.latched.len()).rev() {
            let l = &self.latched[i];
            if !ids.contains(&l.id) || l.until.is_finite() { continue; }
            let (id, held, ch, pitch, on_at) = (l.id, l.held, l.ch, l.pitch, l.on_at);
            let at = if held == 0 { now.max(on_at) } else { now } + secs;
            let mine = |o: &Own, h: u16| matches!(o, Own::Hit(i, k) if *i == id && *k == h);
            let same = |s: &Sounding| s.latch == id;
            if on_at < at {
                self.pending.retain(|(e, o)| !(mine(o, held) && e.msg[0] & 0xF0 == 0xE0 && e.t >= at));   // (a bend's ramp past it)
                self.own = Own::Hit(id, held);
                let off = at.max(on_at + 0.001);
                self.push(MidiEvent::off(off, ch, pitch));
                if self.bent & (1 << (ch & 15)) != 0 { self.push(MidiEvent::bend(off, ch, 0.0)); }
                self.own = Own::None;
                self.latched[i].until = off;
                for s in &mut self.sounding { if same(s) && s.t1.is_infinite() { s.t1 = off; } }
                continue;
            }
            // a retrigger stopped before its last hit: the ones due past it go, and the last one left is the one it holds,
            // up to its own note-off
            let late: Vec<u16> = self.pending.iter().filter_map(|(e, o)| match o { Own::Hit(i, h) if *i == id && e.is_on() && e.t >= at => Some(*h), _ => None }).collect();
            self.pending.retain(|(_, o)| !late.iter().any(|h| mine(o, *h)));
            self.sounding.retain(|s| !(same(s) && s.t0 >= at));
            let left = self.pending.iter().filter_map(|(e, o)| match o { Own::Hit(i, h) if *i == id && e.is_note() && !e.is_on() => Some((*h, e.t)), _ => None }).max_by_key(|x| x.0);
            let Some((h, off)) = left else { self.latched.remove(i); continue };
            let on = self.pending.iter().find(|(e, o)| mine(o, h) && e.is_on()).map_or(f64::NEG_INFINITY, |(e, _)| e.t);
            let l = &mut self.latched[i];
            (l.held, l.on_at, l.until) = (h, on, off);
        }
    }
    /// Space: note-offs for every latched note. False if none was held.
    pub fn release_latched(&mut self, now: f64) -> bool {
        let any = !self.latched.is_empty();
        self.release(|_| true, now);
        if any { self.unbend(now); }                    // an ENTER note's bend, held: back to the centre
        any
    }
    fn release(&mut self, which: impl Fn(&Latch) -> bool, now: f64) {
        let (gone, keep): (Vec<_>, Vec<_>) = self.latched.drain(..).partition(|l| which(l));
        self.latched = keep;
        // the ENTER bends still to come on their channels go (all of them first: two released on one channel keep its
        // centre), then each bent channel comes back to the centre
        let chs = gone.iter().fold(0u16, |m, l| m | 1 << l.ch);
        self.pending.retain(|(e, o)| !(matches!(o, Own::Hit(..)) && e.msg[0] & 0xF0 == 0xE0 && chs & (1 << (e.msg[0] & 15)) != 0 && e.t > now));
        // (a channel playback is bending too keeps its bend: the playing note centres it at its end, stop at once)
        let played = self.pending.iter().fold(0u16, |m, (e, o)| if !matches!(o, Own::Hit(..)) && e.msg[0] & 0xF0 == 0xE0 { m | 1 << (e.msg[0] & 15) } else { m });
        for ch in 0..16u8 { if chs & self.bent & !played & (1 << ch) != 0 { self.push(MidiEvent::bend(now, ch, 0.0)); self.bent &= !(1 << ch); } }
        // (a hit due at once stays: a quick tap still sounds, a blip)
        let edge = self.soon(now) + 0.01;
        let later = |e: &MidiEvent| e.t > edge;
        for l in gone {
            // each hit not started yet (its note-on still to come) goes whole, with its note-off; one started keeps it
            let (unstarted, at): (Vec<u16>, Vec<f64>) = self.pending.iter().filter_map(|(e, o)| match o { Own::Hit(id, h) if *id == l.id && e.is_on() && later(e) => Some((*h, e.t)), _ => None }).unzip();
            self.pending.retain(|(_, o)| !matches!(o, Own::Hit(id, h) if *id == l.id && unstarted.contains(h)));
            self.sounding.retain(|s| !(s.latch == l.id && at.contains(&s.t0)));
            // (the note-off of one stopping by itself: now instead)
            if l.until.is_finite() { self.pending.retain(|(e, o)| !(matches!(o, Own::Hit(id, h) if *id == l.id && *h == l.held) && e.is_note() && !e.is_on())); }
            // the held one, started: off now (never before its own note-on: an ENTER and a Space a millisecond apart
            // would leave it on)
            // (nor after the end it had: one that stopped by itself a moment ago)
            if !unstarted.contains(&l.held) { self.push(MidiEvent::off(now.min(l.until).max(l.on_at + 0.001), l.ch, l.pitch)); }
            for s in &mut self.sounding { if s.latch == l.id && (s.t1.is_infinite() || s.t1 == l.until) { s.t1 = s.t1.min(now); } }
        }
    }

    /// What a built-in sound plays the next note with: palm mute (CC 20), dead note (CC 21), an articulation (CC 22).
    fn articulation(&mut self, t: f64, ch: u8, n: &Note) {
        let pm = n.fx_val(FxKind::Pm).unwrap_or(0).clamp(0, 100);
        self.push(MidiEvent::cc(t, ch, ART_MUTE, (pm * 127 / 100) as u8));
        self.push(MidiEvent::cc(t, ch, ART_DEAD, if n.fx_val(FxKind::Ded).is_some() { 127 } else { 0 }));
        self.push(MidiEvent::cc(t, ch, ART_KIND, n.fx_val(FxKind::Art).map_or(0, |a| (a + 1).clamp(0, 127) as u8)));
        if let Some(x) = n.fx_val(FxKind::Xfd) { self.push(MidiEvent::cc(t, ch, ART_XFADE, x.clamp(0, 127) as u8)); }
    }

    /// `pitch`: the MIDI note sent, the note moved up by its root (1 in E♭ is an E♭).
    /// `built_in`: the column plays a built-in sound, which gets the note's articulation first (palm mute as
    /// CC 20, dead note as CC 21; never sent to MIDI devices).
    /// `vel`: this hit's velocity (0–100: a roll swells, `hit_vel`). From `t` to `end`.
    #[allow(clippy::too_many_arguments)]
    fn note(&mut self, track: usize, ch: u8, n: &Note, vel: i32, pitch: i32, t: f64, end: f64, at: Option<(usize, i64)>, built_in: bool) {
        let (hit_vel, vel) = (vel, midi_velocity(vel));
        if vel == 0 || !(0..=127).contains(&pitch) { return; }
        if built_in {
            self.articulation(t, ch, n);
        }
        let end = end.max(t + 0.0005);
        self.bends(ch, n, t, end, false);                      // first: a glide starts off pitch before its note-on
        self.push(MidiEvent::on(t, ch, pitch as u8, vel));
        self.push(MidiEvent::off(end, ch, pitch as u8));
        self.sounding.push(Sounding { midi: pitch, rel: n.midi, vel: hit_vel, t0: t, t1: end, track, ch, at, latch: if let Own::Hit(i, _) = self.own { i } else { 0 } });
    }

    /// Send a CC value now (while editing a CC point, so you hear where it is).
    pub fn send_cc(&mut self, ch: u8, cc: u8, val: i32, now: f64) {
        self.push(MidiEvent::cc(now + 0.002, ch, cc, val.clamp(0, 127) as u8));
    }

    /// Audition one note now (Enter, or while editing). `full` plays its whole length.
    pub fn preview(&mut self, song: &Song, track: usize, n: &Note, root: i32, full: bool, now: f64) {
        if n.is_blank() { return; }
        if self.playing && !full { return; }
        let len = n.len_steps() * song.step_dur();             // a whole note is 16 16ths in 3/4 too
        let dur = if full { len.max(0.05) } else { len.clamp(0.03, 0.25) };
        let ch = song.tracks.get(track).map_or(0, |t| t.ch);
        let built_in = self.built_in_sounds && song.tracks.get(track).is_some_and(|t| t.sound != 0);
        // (at once, as long as it should be once it is heard)
        self.note(track, ch, n, n.vel, n.midi + root + song.shift_of(track), now, self.soon(now) + dur, None, built_in);
    }

    /// Slot `slot`'s notes in column `track` once through, from now, as they are timed (no fx): a bar heard alone while
    /// nothing plays. Another one, or a run starting, cuts it short.
    pub fn preview_bar(&mut self, song: &Song, track: usize, slot: usize, now: f64) {
        self.stop(now);
        let (Some(t), Some(v)) = (song.tracks.get(track), song.seq.get(slot).and_then(|p| song.patterns.get(*p)).and_then(|p| p.get(track))) else { return };
        let built_in = self.built_in_sounds && t.sound != 0;
        for (k, n) in v.notes.iter().filter(|(_, n)| !n.is_blank()) {
            let at = self.soon(now) + time_of((*k + n.off).max(0)) * song.step_dur();
            self.note(track, t.ch, n, n.vel, n.midi + t.root + song.shift_of(track), at, at + n.len_steps() * song.step_dur(), Some((slot, *k)), built_in);
        }
    }

    /// Strike everything heard before `now + LOOKAHEAD`.
    pub fn schedule(&mut self, song: &Song, now: f64) { self.schedule_ahead(song, now, LOOKAHEAD) }

    /// As `schedule`, `ahead` seconds past `now` (at least LOOKAHEAD): a host's long block (an offline bounce)
    /// needs everything up to its end. A note is struck when its heard position (row + nudge, on the run) comes
    /// into that window: what it sends (hits, bends, note-off) is queued then; the song is read again for each
    /// window, so edits and tempo changes count for whatever has not been struck yet.
    pub fn schedule_ahead(&mut self, song: &Song, now: f64, ahead: f64) {
        let ahead = ahead.max(LOOKAHEAD);
        self.asked = now;
        if !self.playing || song.seq.is_empty() { return; }
        // (with a tempo column the bpm only counts before its first point: bars made from now on read it)
        if (song.bpm - self.sched_bpm).abs() > 1e-9 { if self.sched_bpm > 0.0 && !self.tempo_on { self.retime(song, now, 0.0); } self.sched_bpm = song.bpm; }
        if self.ton_stale { self.retone(song); }
        // cues since the last pass (a thread or two away: one at most, as a rule): the loop's next bar, now
        let cues = self.cue.count();
        for _ in 0..cues.wrapping_sub(std::mem::replace(&mut self.cues, cues)).min(8) { if self.waits() { self.cued(song, now); } }
        let hi = self.pos_at(now + ahead + self.lead);         // (a shell hands out up to its lead ahead)
        let lo = self.struck;
        if hi <= lo { return; }
        // HOLD's notes long ended go (here, once a pass: a line's later notes are struck before a chord to its right)
        if lo.is_finite() { self.rings.retain(|r| r.x1 > lo - 1.0); }
        // a note may be heard up to NUDGE_LIMIT away from its row: the bars that far on are read too
        let margin = time_of(NUDGE_LIMIT);
        self.extend_bars(song, hi + margin);
        for i in 0..self.bars.len() {
            let b = self.bars[i];
            if time_of(b.last()) + margin < lo || time_of(b.at) - margin >= hi { continue; }
            self.strike(song, b, lo, hi, now);
        }
        self.struck = hi;
        // a tempo column's stretches long past go (nothing asks about times seconds back)
        if self.tempo_on && !self.keep_segs {
            let old = now - 4.0;
            let gone = self.segs.iter().skip(1).take_while(|s| s.t <= old).count();
            if gone > 0 { self.segs.drain(..gone); }
        }
        // bars long gone go (kept a second for the playhead)
        let keep = self.pos_at(now - 1.0).min(lo - margin);
        while self.bars.len() > 1 && time_of(self.bars[0].last()) < keep { self.bars.pop_front(); }
    }

    /// The run's bars up to run position `to`: each one follows the last (the loop, the end lock's jump back).
    fn extend_bars(&mut self, song: &Song, to: f64) {
        while time_of(self.next.2) <= to && self.bars.len() < 4096 {
            let (mut slot, from, at, n) = self.next;
            if slot >= song.seq.len() { slot = 0; }
            let full = song.slot_end(slot);
            let from = from.clamp(0, full - 1);
            if self.until.is_some_and(|u| self.time_at(time_of(at - from)) >= u - 1e-9) { break; }
            if self.until_x.is_some_and(|u| time_of(at - from) >= u - 1e-9) { break; }
            // the end lock cuts this bar short (when it is in it, after where this bar starts playing)
            let locks = self.lock_loop.filter(|_| !self.waits());
            let end = match locks { Some((_, (es, et))) if es == slot && et > from => et.min(full), _ => full };
            let ton = self.ton_for(song, slot);
            let after = if locks.is_some_and(|_| end < full) { slot } else { self.slot_after(song, slot) };
            let jumps = locks.is_some_and(|(_, (es, et))| end < full || (after == es && et == 0));
            self.bars.push_back(Bar { slot, from, end, at, n, full, jumps, ton });
            let at = at + end - from;
            self.next = match locks {
                Some(((fs, ft), _)) if end < full => (fs, ft, at, n + 1),     // back to the start: right where this bar was cut
                // an end lock on a bar's first row: that bar is never played, the run goes back to the start instead
                Some(((fs, ft), (es, 0))) if after == es => (fs, ft, at, n + 1),
                _ => (after, 0, at, n + 1),
            };
            if self.tempo_on { self.tempo_segs(song, slot, from, end, at - (end - from)); }
            if jumps { self.stop_at(time_of(at)); }
        }
    }
    /// The run position of the end lock's jump back that ends bar `b` or the first one after it that has one (of the bars
    /// made so far): nothing struck before it sounds past it.
    fn jump_after(&self, b: &Bar) -> Option<Tk> { self.bars.iter().find(|x| x.at >= b.at && x.jumps).map(|x| x.last()) }
    /// The end lock's jump back is at run position `x`, known now: what was struck in the bars before and lasts longer stops
    /// there (its hits past it aren't played, its bend goes back to the centre). A note held over from an earlier bar rang on
    /// over the loop's next pass, once more every time round.
    fn stop_at(&mut self, x: f64) {
        let c = self.time_at(x).max(self.drained);
        let (mut hits, mut bent) = ([[0u8; 128]; 16], 0u16);
        let key = |e: &MidiEvent| ((e.msg[0] & 15) as usize, (e.msg[1] & 127) as usize);
        self.pending.retain(|(e, o)| {
            if !matches!(o, Own::Note(_)) || e.t < c - 1e-9 { return true; }
            match e.msg[0] & 0xF0 {
                0xE0 if e.t > c + 1e-9 => { bent |= 1 << (e.msg[0] & 15); false }
                0xE0 => true,
                _ if e.is_on() => { let (ch, p) = key(e); hits[ch][p] = hits[ch][p].saturating_add(1); false }
                _ => e.is_note(),
            }
        });
        // (each hit dropped takes one note-off of its key with it; the others go to the jump)
        self.pending.retain_mut(|(e, o)| {
            if !matches!(o, Own::Note(_)) || !e.is_note() || e.is_on() || e.t <= c + 1e-9 { return true; }
            let (ch, p) = key(e);
            if hits[ch][p] > 0 { hits[ch][p] -= 1; return false; }
            e.t = c;
            true
        });
        for ch in 0..16u8 { if bent & (1 << ch) != 0 { self.pending.push((MidiEvent::bend(c, ch, 0.0), Own::Note(f64::NEG_INFINITY))); } }
        for r in self.rings.iter_mut().filter(|r| r.off > c) { (r.off, r.x1) = (c, r.x1.min(x)); }
        self.sounding.retain(|s| s.latch != 0 || s.t0 < c);
        for s in self.sounding.iter_mut().filter(|s| s.latch == 0) { s.t1 = s.t1.min(c); }
    }

    /// The tempo column's stretches for the bar just made (rows [from, end) of `slot`, its `from` at run position `at`)
    /// go onto the timeline: a held tempo as one stretch, a ramp in steps of a quarter 16th.
    fn tempo_segs(&mut self, song: &Song, slot: usize, from: Tk, end: Tk, at: Tk) {
        let entering = match self.tempo_next { Some((s, st)) if s == slot && from == 0 => st, _ => song.tempo_entering(slot) };
        let next = (self.next.1 == 0).then_some(self.next.0);
        let (f, e, a) = (time_of(from), time_of(end), time_of(at));
        let segs = &mut self.segs;
        let mut last = entering.bpm;                            // the tempo where this bar stops
        let out = song.tempo_bar(slot, next, entering, |x0, x1, b0, b1| {
            if x0 < e { last = if x1 > e { b0 + (b1 - b0) * (e - x0) / (x1 - x0).max(1e-9) } else { b1 }; }
            // (the whole piece's slope: a bar entered or cut in the middle of a ramp has the tempo the ramp is at there)
            let bpm_at = |x: f64| (b0 + (b1 - b0) * (x - x0) / (x1 - x0).max(1e-9)).max(1.0);
            let (x0, x1) = (x0.max(f), x1.min(e));
            if x1 <= x0 { return; }
            let parts = if (b1 - b0).abs() < 1e-9 { 1 } else { ((x1 - x0) * 4.0).ceil().max(1.0) as usize };
            for i in 0..parts {
                let (p0, p1) = (x0 + (x1 - x0) * i as f64 / parts as f64, x0 + (x1 - x0) * (i + 1) as f64 / parts as f64);
                // as long as the ramp takes to go through it (its middle's tempo made every step a hair short: a steep ramp
                // came out 1.5 ms early)
                let (b, c) = (bpm_at(p0), bpm_at(p1));
                push_seg(segs, a + p0 - f, if (c - b).abs() < 1e-6 { 15.0 / b } else { 15.0 * (c / b).ln() / (c - b) });
            }
        });
        // cut by the end lock: what comes after it (a point, a ramp) is never played
        let out = if end < song.slot_end(slot) { TempoIn::hold(last) } else { out };
        self.tempo_next = next.map(|n| (n, out));
    }

    /// What the key fx before `slot` set, by column: from the last bar made when it is this slot or the one before
    /// (playing on), else read from the song's start (a start, a jump, a loop back: once a bar, not once a note).
    fn ton_for(&mut self, song: &Song, slot: usize) -> Ton {
        let ton = match self.last_ton {
            Some((s, t)) if s == slot => t,
            Some((s, mut t)) if s + 1 == slot => {
                if let Some(pat) = song.seq.get(s).and_then(|p| song.patterns.get(*p)) { for (t, v) in t.iter_mut().zip(pat.iter()) { ton_after(t, v); } }
                t
            }
            _ => {
                let mut t = NO_TON;
                for s in 0..slot.min(song.seq.len()) {
                    if let Some(pat) = song.patterns.get(song.seq[s]) { for (t, v) in t.iter_mut().zip(pat.iter()) { ton_after(t, v); } }
                }
                t
            }
        };
        self.last_ton = Some((slot, ton));
        ton
    }

    /// Strike the notes (and CC values) of bar `b` heard in run positions [lo, hi): what falls in it (`gather`), the CC
    /// values that changed, then each note (`play_note`).
    fn strike(&mut self, song: &Song, b: Bar, lo: f64, hi: f64, now: f64) {
        let Some(pat) = song.seq.get(b.slot).and_then(|p| song.patterns.get(*p)) else { return };
        let (mut todo, mut ccs) = (std::mem::take(&mut self.todo), std::mem::take(&mut self.ccs));
        todo.clear(); ccs.clear();
        self.gather(song, pat, &b, (lo, hi), now, &mut todo, &mut ccs);
        for &(vi, ch, cc, val, t) in &ccs {
            if self.last_cc.len() <= vi { self.last_cc.resize(vi + 1, None); }
            if self.last_cc[vi] != Some(val) { self.last_cc[vi] = Some(val); self.own = Own::Cc; self.push(MidiEvent::cc(t, ch, cc, val)); self.own = Own::None; }
        }
        // the end lock: a pedal still down there comes up (its lift is written past it), or it would blur the next pass
        let x = time_of(b.last());
        if b.jumps && x >= lo && x < hi {
            for (vi, tr) in song.tracks.iter().enumerate() {
                let Some(cc) = tr.cc().filter(|c| is_pedal(*c)) else { continue };
                if self.last_cc.len() <= vi { self.last_cc.resize(vi + 1, None); }
                if self.last_cc[vi].map_or(self.pedals[(tr.ch & 15) as usize] & (1 << (cc - 64)) != 0, |v| v > 0) {
                    self.last_cc[vi] = Some(0);
                    self.pending.push((MidiEvent::cc(self.time_at(x).max(now), tr.ch, cc, 0), Own::Cc));
                }
            }
        }
        for &note in &todo { self.play_note(song, pat, &b, note, &todo); }
        (self.todo, self.ccs) = (todo, ccs);
    }

    /// What bar `b` has heard in [lo, hi): each audible column's CC values into `ccs` (a pedal's points each at its own
    /// time, a curve sampled `CC_RES` times a 16th), its notes into `todo` (chance thrown, the root added). A tempo column
    /// plays through the timeline (`tempo_segs`).
    #[allow(clippy::too_many_arguments)]
    fn gather(&self, song: &Song, pat: &[Voice], b: &Bar, (lo, hi): (f64, f64), now: f64, todo: &mut Vec<Todo>, ccs: &mut Vec<(usize, u8, u8, u8, f64)>) {
        let inside = |x: f64| x >= lo && x < hi;
        for (vi, v) in pat.iter().enumerate() {
            let tr = song.tracks.get(vi);
            if !song.audible(vi) {                             // muted, or another column is soloed
                // (a pedal it left down comes up: its own lift won't be sent)
                if let Some(cc) = tr.and_then(|t| t.cc()).filter(|c| is_pedal(*c) && self.last_cc.get(vi).is_some_and(|v| v.is_some_and(|v| v > 0))) {
                    ccs.push((vi, tr.map_or(0, |t| t.ch), cc, 0, if lo.is_finite() { self.time_at(lo).max(now) } else { now }));
                }
                continue;
            }
            if tr.is_some_and(|t| t.is_tempo()) { continue; }
            if let Some(cc) = tr.and_then(|t| t.cc()).filter(|c| is_pedal(*c)) {
                // a pedal: each point at its own time (no glide), so a lift lands where it is written
                let ch = tr.map_or(0, |t| t.ch);
                for (k, p) in &v.points {
                    if *k < b.from || *k >= b.end || !inside(time_of(b.pos(*k))) { continue; }
                    ccs.push((vi, ch, cc, p.val.clamp(0, 127) as u8, self.time_at(time_of(b.pos(*k))).max(now)));
                }
                continue;
            }
            if let Some(cc) = tr.and_then(|t| t.cc()) {
                // a CC column: the curve, sampled every 1/4 of a 16th, sent when the value changes
                let ch = tr.map_or(0, |t| t.ch);
                for i in 0..((b.full / TK) as usize * CC_RES) {
                    let at = i as f64 / CC_RES as f64;
                    let k = key(at);
                    if k < b.from || k >= b.end || !inside(time_of(b.pos(k))) { continue; }
                    if let Some(val) = v.cc_at(at) { ccs.push((vi, ch, cc, val.round().clamp(0.0, 127.0) as u8, self.time_at(time_of(b.pos(k))).max(now))); }
                }
                continue;
            }
            // the root: what the column came into this slot in (changes carry across bars: `Bar.ton`), then this bar's key fx
            let base = match b.ton.get(vi) {
                Some(t) if t.0 >= 0 => t.0 as i32,
                Some(_) => tr.map_or(0, |t| t.root),
                None => song.tonality_entering(b.slot, vi).0,
            };
            let shift = song.shift_of(vi);                    // the global transpose, on top of all that (drums: 0)
            let jump = self.jump_after(b);
            for (k, n) in &v.notes {
                if n.is_blank() { continue; }                     // a blank (0) sends nothing
                // by the row (a note on row 0 nudged early still plays, just before the bar line), heard where its nudge puts it
                if *k < b.from || *k >= b.end { continue; }
                let x = b.pos(*k) + n.off;
                if !inside(time_of(x)) { continue; }
                if jump.is_some_and(|j| x >= j) { continue; }     // nudged past the end lock: heard after the jump back
                // chance: a hash of the pass, the column and the note's time decides (same every run)
                let lead = group_at(pat, vi, *k).0;                 // a chord group throws one dice: its first column's
                if let Some(p) = n.fx_val(FxKind::Cha) { if (mix(b.n, lead as u64, *k as u64) % 100) as i32 >= p { continue; } }
                todo.push((vi, *k, n.midi + v.root_at(*k, base) + shift, self.time_at(time_of(x)).max(now)));
            }
        }
    }

    /// Where the note-off of a ringing note is queued (None: handed out already, or taken back).
    fn ring_off(&self, r: &Ring) -> Option<usize> {
        let off = MidiEvent::off(r.off, r.ch, r.pitch);
        self.pending.iter().position(|(e, o)| matches!(o, Own::Note(_)) && e.msg == off.msg && (e.t - r.off).abs() < 1e-9)
    }
    /// Ring `i`'s note-off (queued at `j`) goes to `off`.
    fn move_off(&mut self, i: usize, j: usize, off: f64) {
        self.pending[j].0.t = off;
        self.rings[i].off = off;
    }
    /// HOLD: the note of key (`ch`, `pitch`) and row `k`, heard from run position `x0` to `x1`, goes on from the pass before:
    /// the same key struck on the same row of an earlier bar, lasting until here. Its note-off moves to the new end and
    /// nothing else is sent. False: nothing rings into it (strike it). The row makes the difference between a held chord and
    /// a pulse of repeated notes, whose last one also touches the first of the next bar: those are all struck.
    fn ring_on(&mut self, ch: u8, pitch: u8, k: Tk, (x0, x1): (f64, f64)) -> Option<f64> {
        const E: f64 = 1e-4;
        let into = |r: &Ring| r.ch == ch && r.pitch == pitch && r.k == k && r.x1 >= x0 - E;
        // (struck here already: a tempo change struck the window again)
        let i = self.rings.iter().position(|r| into(r) && r.x0 < x0 - E).or_else(|| self.rings.iter().position(|r| into(r) && (r.x0 - x0).abs() <= E))?;
        let j = self.ring_off(&self.rings[i])?;
        let r = &mut self.rings[i];
        (r.x0, r.x1) = (x0, x1);
        let off = self.time_at(x1);
        self.move_off(i, j, off);
        Some(off)
    }

    /// One note of bar `b` struck (`todo` = all the bar's, for a rolled chord's order): its length and a 16th where it is
    /// heard by the tempo timeline (a tempo column can change them in the note), a rolled chord's delay, the end lock's cut,
    /// its hits (retrigger, roll), re-pedal.
    fn play_note(&mut self, song: &Song, pat: &[Voice], b: &Bar, (vi, k, pitch, t): Todo, todo: &[Todo]) {
        let Some(n) = pat[vi].notes.get(&k) else { return };
        let xh = time_of(b.pos(k) + n.off);
        // with a tempo column a note's end may lie in bars not made yet: make them first, so their tempo is on the timeline
        // (2026-11-26: a whole note into a bar at half the tempo ended a third early, its end read at the old tempo)
        if self.tempo_on { self.extend_bars(song, xh + n.len_steps()); }
        // the end lock's jump back, in this bar or one it is held into
        let jump = self.jump_after(b).map(time_of);
        let cut_at = jump.map(|x| self.time_at(x));
        // (where it ends: worked out as the start of a note there is, or a rounding error put a tuplet's note-off after the next
        // note-on, and a MONO sound slid into it instead of striking it)
        let xe = time_of(b.pos(k) + n.off + n.len);
        let ends = self.time_at(xe);
        let mut d = ends - self.time_at(xh);
        let sd = self.time_at(xh + 1.0) - self.time_at(xh);
        let (mut t, t_chord) = (t, t);
        let mut ends = ends;
        // where it is written, when that is behind (nobody could make bars for a while: the app was busy longer than the player
        // looks ahead): a note over by now isn't struck any more (all it missed came at once, 0.5 ms each), one still
        // on comes late and ends on time, its hits stay where they are (one nudged to before the run's start isn't missed: it comes
        // as the run starts)
        let mut due = self.time_at(xh);
        let here = self.pos_at(t);
        if xh >= 0.0 && xe <= here && (here - xh) * (self.time_at(here + 1.0) - t) > TOO_LATE { return; }
        let mut x0 = xh;
        if let Some(delay) = roll_delay(pat, todo, (vi, k, pitch)) { t = (due + delay).max(t); due += delay; x0 = self.pos_at(due); d = (d - delay).max(0.03); ends = due + d; }
        if cut_at.is_some_and(|c| t >= c - 1e-9) { return; }  // a rolled chord's later notes, past the end lock: not at all
        // the end lock: what is still on stops there (else it would cut its own repeat)
        let cut = cut_at.map_or(f64::INFINITY, |c| (c - t).max(0.0005));
        let ends = ends.min(cut_at.unwrap_or(f64::INFINITY)).max(t + 0.0005);
        if n.fx_val(FxKind::Ret).is_none() && n.fx_val(FxKind::Rol).is_none() { d = d.min(cut); }   // hits are planned on the whole note, cut below
        let ch = song.tracks.get(vi).map_or(0, |t| t.ch);
        // retrigger: n hits evenly over the note's length
        // a roll instead: n hits a 16th for as long as the note lasts, swelling
        let (hits, _, _) = hit_plan(n, d, sd);
        let built_in = self.built_in_sounds && song.tracks.get(vi).is_some_and(|t| t.sound != 0);
        // owned by when its chord is heard: a tempo change takes back (and strikes again) the notes whose position is still
        // ahead, a rolled chord whole (2026-11-26: tagged by its delayed start, a roll's later notes were taken back and
        // never struck again, their position being behind)
        self.own = Own::Note(t_chord);
        // HOLD: a plain note (no hits, bends, articulation or re-pedal: those are struck) going on from the pass before
        let plain = n.fx.iter().all(|f| matches!(f.kind, FxKind::Cha | FxKind::Ton | FxKind::Scl | FxKind::Key | FxKind::Arp | FxKind::Xfd));
        if plain && hits == 1 && midi_velocity(n.vel) > 0 && (0..=127).contains(&pitch) && song.tuned(vi) {
            let end = jump.map_or(xe, |x| xe.min(x));
            if let Some(off) = self.hold.then(|| self.ring_on(ch, pitch as u8, k, (xh, end))).flatten() {
                self.sounding.push(Sounding { midi: pitch, rel: n.midi, vel: n.vel, t0: t_chord, t1: off, track: vi, ch, at: Some((b.slot, k)), latch: 0 });
                self.own = Own::None;
                return;
            }
            // what `note` queues its note-off for, below
            if self.rings.len() < self.rings.capacity() { self.rings.push(Ring { ch, pitch: pitch as u8, k, on: xh, t, x0: xh, x1: end, off: ends }); }
        }
        let at = Some((b.slot, k));
        if hits == 1 { self.note(vi, ch, n, hit_vel(n, 0, 1), pitch, t, ends, at, built_in); }
        else {
            // each hit at its place in the note by the tempo there (they were counted off by the one it starts at)
            let step = match n.fx_val(FxKind::Rol) { Some(r) => 1.0 / r.max(1) as f64, None => (xe - x0) / hits as f64 };
            let hits = if n.fx_val(FxKind::Rol).is_some() { (((xe - x0) / step - 1e-6).ceil().max(1.0)) as i32 } else { hits };
            for h in 0..hits {
                let (a, z) = (self.time_at(x0 + h as f64 * step) - due, self.time_at(x0 + (h + 1) as f64 * step) - due);
                let (start, len) = (a.max(0.0), hit_len(z - a));
                if due + start >= t + cut - 1e-9 { break; }  // the end lock cuts the rest
                // no hit outlasts its note (a roll's last one) or the cut
                let len = len.min(d - start).min(t + cut - due - start).max(0.0005);
                let (on, off) = (due + start, due + start + len);
                if due + z <= t + 1e-6 && h + 1 < hits { continue; }    // (behind: over by now)
                self.note(vi, ch, n, hit_vel(n, h, hits), pitch, on.max(t), off, at, built_in);
            }
        }
        // re-pedal: the sustain pedal lifts as the chord starts and goes down again `ms` later
        if let Some(ms) = n.fx_val(FxKind::Ped) {
            self.push(MidiEvent::cc(t_chord, ch, 64, 0));
            self.push(MidiEvent::cc(t_chord + ms.max(1) as f64 / 1000.0, ch, 64, 127));
        }
        self.own = Own::None;
    }

    /// MIDI messages due by `until`, in time order (note-offs before note-ons at the same time).
    pub fn drain(&mut self, until: f64) -> Vec<MidiEvent> { let mut due = Vec::new(); self.drain_into(until, &mut due); due }

    /// As `drain`, into `due` (cleared first): the audio callback keeps one, so nothing is allocated there.
    pub fn drain_into(&mut self, until: f64, due: &mut Vec<MidiEvent>) {
        due.clear();
        self.pick(until);
        if !self.picked.is_empty() { self.pending.retain(|(e, _)| e.t > until); }
        // MIDI can't tell two notes on the same key (channel + pitch) apart: a second note-on while the
        // key sounds becomes note-off + note-on (struck again), and the next note-off of that key is
        // dropped (it belonged to the earlier note and would cut this one short). The key sounds until
        // the last of them ends.
        for (e, _) in self.picked.drain(..) { pedal_of(&e, &mut self.pedals); due_of(e, &mut self.on_notes, &mut self.stale_offs, due); }
        self.latched.retain(|l| l.until > until);              // those that stopped by themselves: their note-off just went out
        self.drained = self.drained.max(until);
        // kept until its glow has faded on screen (the screen shows what is heard: `until` is the output's latency ahead)
        self.sounding.retain(|s| smear_end(s) + 0.05 + self.lead >= until);
    }

    /// What is due by `until`, in time order, into `picked` (left in `pending`). Note-offs first at the same time; the rest
    /// keeps the order it was queued in, so each note's articulation CCs stay right before its own note-on. Only what is due
    /// is sorted (a roll queues all its hits at once: putting the whole queue in order held a block up for 50 ms with
    /// twelve of them), in place: nothing is allocated on the audio thread.
    fn pick(&mut self, until: f64) {
        self.picked.clear();
        self.picked.extend(self.pending.iter().enumerate().filter(|(_, (e, _))| e.t <= until).map(|(i, (e, _))| (*e, i as u32)));
        let off = |e: &MidiEvent| e.is_note() && !e.is_on();
        self.picked.sort_unstable_by(|(a, i), (b, j)| a.t.total_cmp(&b.t).then(off(b).cmp(&off(a))).then(i.cmp(j)));
        // a chord bent together on one channel: each bend once, not once a note (it filled a MIDI cable)
        let mut last = [None; 16];
        self.picked.retain(|(e, _)| e.msg[0] & 0xF0 != 0xE0 || last[(e.msg[0] & 15) as usize].replace((e.t, e.msg)) != Some((e.t, e.msg)));
    }

    /// What `drain` would hand out up to `until` as things are, without handing it out, into `next` (cleared; never past the
    /// room it has): what the audio plays if the app is busy when its time comes. `on` / `stale`: room for a copy of what sounds.
    pub fn peek_into(&mut self, until: f64, next: &mut Vec<MidiEvent>, on: &mut Vec<(u8, u8)>, stale: &mut Vec<(u8, u8)>) {
        next.clear();
        if self.on_notes.len() > on.capacity() || self.stale_offs.len() > stale.capacity() { return; }
        on.clear(); on.extend_from_slice(&self.on_notes);
        stale.clear(); stale.extend_from_slice(&self.stale_offs);
        self.pick(until);
        for (e, _) in &self.picked {
            if next.len() + 2 > next.capacity() || on.len() == on.capacity() || stale.len() == stale.capacity() { return; }
            due_of(*e, on, stale, next);
        }
    }

    /// The step being heard right now, if playing: read off the run's bars and the tempo timeline.
    pub fn now_playing(&self, now: f64) -> Option<StepEvent> {
        if !self.playing { return None; }
        // (what nobody asked for yet isn't heard: the audio starting again, a host that suspended the plugin)
        let now = if self.drained > self.segs.first()?.t { now.min(self.drained.max(self.asked) + STANDS) } else { now };
        let x = self.pos_at(now);
        if x < -1e-9 { return None; }
        let b = self.bars.iter().rev().find(|b| time_of(b.at) <= x + 1e-9).or(self.bars.front())?;
        let (from, end, at) = (time_of(b.from), time_of(b.end), time_of(b.at));
        let p = (from + (x - at).max(0.0)).min(end - 1e-9);   // (past the bars made so far: the last one's last step)
        let step = p.floor().max(0.0);
        let sf = step.max(from);
        let rp = at + sf - from;
        Some(StepEvent { t: self.time_at(rp), slot: b.slot, step: step as usize, pre: rp < self.pre_steps - 1e-9,
            pre_left: (self.pre_steps - rp).max(0.0), from: sf, cap: (step + 1.0).min(end), x: p.min((step + 1.0).min(end) - 1e-3).max(sf) })
    }


    pub fn has_pending(&self) -> bool { !self.pending.is_empty() }

    /// The notes sent out and not yet released, as (channel, MIDI note): what the synth is playing.
    pub fn sent_notes(&self) -> &[(u8, u8)] { &self.on_notes }
}

/// CC curve samples per 16th.
pub const CC_RES: usize = 4;

/// A small integer hash (splitmix64) for chance fx: deterministic, different per pass and note.
fn mix(a: u64, b: u64, c: u64) -> u64 {
    let mut z = a.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ b.rotate_left(21) ^ c.rotate_left(42);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// How a note of `d` seconds is played: (hits, seconds between them, each hit's length). Retrigger:
/// n hits evenly over the note; roll: n hits a 16th for as long as it lasts. A hit never reaches the
/// next one (they'd cut each other on the same pitch).
fn hit_plan(n: &Note, d: f64, sd: f64) -> (i32, f64, f64) {
    let roll = n.fx_val(FxKind::Rol).map(|r| sd / r.max(1) as f64);
    let (hits, each) = match roll {
        Some(each) => ((((d / each) - 1e-6).ceil().max(1.0)) as i32, each),
        None => { let h = n.fx_val(FxKind::Ret).unwrap_or(1).max(1); (h, d / h as f64) }
    };
    let len = if hits > 1 { hit_len(each) } else { d.max(0.03) };
    (hits, each, len)
}
/// A note this late (seconds) and over already isn't struck any more.
pub(crate) const TOO_LATE: f64 = 0.03;
/// How far past what was handed out the playhead may go (seconds) before it stands and waits (a busy app: what `Transport::skip`
/// plays meanwhile).
const STANDS: f64 = 0.1;
/// How long a hit sounds, the next one `each` seconds after it.
fn hit_len(each: f64) -> f64 { (each * 0.8).min(each - 0.001).max(0.0005) }

/// The velocity (0–100) of hit `h` of `hits`: a roll swells up to the note's velocity.
fn hit_vel(n: &Note, h: i32, hits: i32) -> i32 {
    if n.fx_val(FxKind::Rol).is_some() && hits > 1 { ((n.vel as f64) * (0.6 + 0.4 * h as f64 / (hits - 1) as f64)).round().max(1.0) as i32 } else { n.vel }
}

/// A stretch of the tempo timeline from run position `x` at `sd` seconds a 16th: its time follows from the stretch
/// before it (pushed in order; one at the same position is replaced).
fn push_seg(segs: &mut Vec<Seg>, x: f64, sd: f64) {
    let Some(last) = segs.last_mut() else { return };
    if x <= last.x + 1e-9 { if x >= last.x - 1e-9 { last.sd = sd; } return; }
    let t = last.t + (x - last.x) * last.sd;
    if (sd - last.sd).abs() > 1e-12 { segs.push(Seg { t, x, sd }); }
}
