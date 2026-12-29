//! The RHY page (2026-12-15: practise placements over any chord progression): one track of hits of its own, beside
//! the song. `PAGES` pages (2026-12-16), each `PAGE_BARS` one-bar programs ("bars" on screen), one shown at a time and edited in place as the
//! pattern is, a browser of them, and `PAGE_CHAINS` chains of them by number, each with its own loop. Turned on, the chain picked
//! starts with the song and goes round by itself, whatever the song does; another one picked takes over at the next bar.
//! Programs and chains are numbered through all pages here (`PROGRAMS`, `CHAINS`), on screen from 1 on each page; a chain plays its
//! own page's bars only. What the pages come with: `rhythm_set.rs`.
//!
//! A bar holds only where its hits fall (and their nudges, divisions, fx): what a hit is (SOUND, NOTE, VEL, LENGTH) is one
//! setting for the whole page, a metronome's tick unless changed (`HITS`), which every edit puts on every hit (`rhythm_tidy`).
//!
//! The page is an `App` of its own inside the app (`App.rhythm`), so every editing key, undo, copy, tuplets and fx work
//! there as on the pattern. Its song has one column; its sequence is the bars, one slot each in order (`0..PROGRAMS`: what the
//! page shows), then the chains, `STEPS` slots each (`chain_at`), the ones past a chain's end playing `NONE`, a pattern always empty:
//! the sequence never changes length. A chain's loop is written as a repeat's marks on its first and last slot.
//! One of the two apps has the keys and the pad at a time (`App::side`): the inner one while its page is open. What isn't the
//! page's to do (play, the page map, the help …) it asks of the outer one (`Ask`).
//!
//! Where the cursor is (`RhyZone`) follows from the focus and the slot: the bar (Pattern), the chains (Sequence, a chain's
//! slot), the browser or the settings (Sequence, a bar's slot; `Inner.row` tells which).

use super::*;

/// How many pages there are, how many one-bar programs each has, how many of them to a row of the browser, how many chains.
pub const PAGES: usize = 8;
pub const PAGE_BARS: usize = 24;
pub const PER_ROW: usize = 6;
pub const PAGE_CHAINS: usize = 8;
/// The programs and chains of all pages together, and how many steps a chain has room for.
pub const PROGRAMS: usize = PAGES * PAGE_BARS;
pub const CHAINS: usize = PAGES * PAGE_CHAINS;
pub const STEPS: usize = 16;
/// The pattern of a chain's unused slots, always empty.
const NONE: usize = PROGRAMS;
const SLOTS: usize = PROGRAMS + CHAINS * STEPS;
/// The channel its hits play on.
const CH: u8 = 9;

/// The page's settings, left of the bar.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RhyRow { On, Sound, Note, Vel, Len, Level, Ticks, Follow }

impl RhyRow {
    pub fn label(self) -> &'static str { match self { RhyRow::On => "ON", RhyRow::Sound => "SOUND", RhyRow::Note => "NOTE", RhyRow::Vel => "VEL", RhyRow::Len => "LENGTH", RhyRow::Level => "LEVEL", RhyRow::Ticks => "TICKS", RhyRow::Follow => "FOLLOW" } }
}

/// The part of the page the cursor is in.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RhyZone { Settings, Bar, Pages, Chains, Bars }

/// What a hit can sound like: (tab, name, the built-in sound, its preset by name ("": the first), the note it starts on).
/// What is saved is the place in the list: a new one anywhere but at the end moves the ones after it.
pub const HITS: [(&str, &str, &str, &str, i32); 17] = [
    ("metronome", "tick", "keys", "tick", 76), ("metronome", "wood", "keys", "wood block", 76), ("metronome", "clave", "keys", "clave", 76),
    ("metronome", "click", "keys", "click", 76), ("metronome", "beep", "keys", "beep", 76),
    ("drums", "kick", "drums", "", 36), ("drums", "stick", "drums", "", 37), ("drums", "snare", "drums", "", 38), ("drums", "clap", "drums", "", 39),
    ("drums", "tom", "drums", "", 40), ("drums", "conga", "drums", "", 41), ("drums", "ride", "drums", "", 42), ("drums", "hat", "drums", "", 43),
    ("drums", "shaker", "drums", "", 44), ("drums", "china", "drums", "", 45), ("drums", "bell", "drums", "", 46), ("drums", "crash", "drums", "", 47),
];
/// Where the drums start in `HITS` (kick first, then by semitone).
const DRUMS: usize = 5;
/// LEVEL, in dB on the sound's own; LENGTH's steps, % of a whole note (a 64th, a 16th).
const LEVEL: (f32, f32) = (-24.0, 12.0);
const LEN_STEP: f64 = 1.5625;

/// What the page's own app keeps besides an app's.
#[derive(Clone, Debug, Default)]
pub struct Inner {
    /// the chain picked plays with the song
    pub on: bool,
    /// FOLLOW: while the chain plays, the large bar is the one that sounds
    pub follow: bool,
    /// that bar, as `rhythm_follow` last found it (None: not following, or nothing of this page plays)
    at: Option<usize>,
    /// the chain picked (of all pages), the one last picked on each page (counted there), and the step the cursor was last on in
    /// each chain (its length: the "+")
    pub chain: usize,
    picked: [usize; PAGES],
    steps: [[usize; PAGE_CHAINS]; PAGES],
    /// the bar the cursor was last on
    pub program: usize,
    /// the setting the cursor is on (None in the browser)
    pub row: Option<RhyRow>,
    /// the cursor is on the list of pages
    on_pages: bool,
    pub(super) asked: Vec<Ask>,
}

impl Inner {
    fn pick(&mut self, c: usize) { self.chain = c; self.picked[c / PAGE_CHAINS] = c % PAGE_CHAINS; }
    /// The step the cursor was last on in the chain picked.
    fn step(&self) -> usize { self.steps[self.chain / PAGE_CHAINS][self.chain % PAGE_CHAINS] }
    fn step_mut(&mut self) -> &mut usize { &mut self.steps[self.chain / PAGE_CHAINS][self.chain % PAGE_CHAINS] }
}

/// What a key on the page asks of the app around it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Ask { Play, Step(i32, i32), Go(Area), NextArea(bool), Util, Help(usize), Hold, Cue, Paper, Save, Sessions }

/// One chain: its bars in order, its loop (first and last step).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chain { pub steps: Vec<usize>, pub looped: Option<(usize, usize)> }

/// The first slot of chain `c`.
const fn chain_at(c: usize) -> usize { PROGRAMS + c * STEPS }
/// How many steps chain `c` has.
fn chain_len(song: &Song, c: usize) -> usize { song.seq[chain_at(c)..chain_at(c) + STEPS].iter().position(|p| *p >= NONE).unwrap_or(STEPS) }
fn chain_loop(song: &Song, c: usize) -> Option<(usize, usize)> {
    let len = chain_len(song, c);
    let a = (0..len).find(|k| song.mark(chain_at(c) + k).start)?;
    (a..len).find(|k| song.mark(chain_at(c) + k).end > 0).map(|b| (a, b))
}
/// The slots chain `c` goes round: its loop, else all of it (one silent bar when it is empty). Allocates nothing (the audio thread).
fn chain_span(song: &Song, c: usize) -> (usize, usize) {
    let (a, b) = chain_loop(song, c).unwrap_or((0, chain_len(song, c).max(1) - 1));
    (chain_at(c) + a, chain_at(c) + b)
}
fn chain_of(song: &Song, c: usize) -> Chain { let at = chain_at(c); Chain { steps: song.seq[at..at + chain_len(song, c)].to_vec(), looped: chain_loop(song, c) } }
fn set_chain(song: &mut Song, c: usize, ch: &Chain) {
    for k in 0..STEPS {
        song.seq[chain_at(c) + k] = ch.steps.get(k).copied().unwrap_or(NONE);
        let m = Marks { start: ch.looped.is_some_and(|l| l.0 == k), end: if ch.looped.is_some_and(|l| l.1 == k) { 2 } else { 0 }, ..Marks::NONE };
        if song.mark(chain_at(c) + k) != m { *song.mark_mut(chain_at(c) + k) = m; }
    }
    song.fix_marks();
}

/// The pages as they first are (`rhythm_set::SET`): each page's bars in the order its chains first use them.
fn starter_song() -> Song {
    static MADE: std::sync::OnceLock<Song> = std::sync::OnceLock::new();
    MADE.get_or_init(|| {
        let mut s = Song::read(&format!("tracker 1\ntk 63000\nbpm 100\nloop -\nseq 0\ntrack 9 0 {CH} sound {} vel 100 len 6.25\npattern\nvoice\nrows 0\n", HITS[0].2), NONE).expect("the starter page");
        s.patterns = vec![s.empty_pattern(); NONE + 1];
        s.seq = (0..SLOTS).map(|i| i.min(NONE)).collect();
        let hit = hit_note(&s);
        for (p, page) in super::rhythm_set::SET.iter().enumerate() {
            let mut bars: Vec<&str> = vec![];
            for (c, chain) in page.iter().enumerate() {
                let steps = chain.iter().map(|b| p * PAGE_BARS + bars.iter().position(|x| x == b).unwrap_or_else(|| { bars.push(b); bars.len() - 1 })).collect();
                set_chain(&mut s, p * PAGE_CHAINS + c, &Chain { steps, looped: None });
            }
            for (i, b) in bars.iter().enumerate() { write_bar(&mut s.patterns[p * PAGE_BARS + i][0], b, &hit); }
        }
        s.settle_rows();
        s
    }).clone()
}
/// The bar `text` says (`rhythm_set`) into an empty one: a beat that isn't in 16ths is divided.
fn write_bar(v: &mut Voice, text: &str, hit: &Note) {
    for (b, hits) in super::rhythm_set::beats(text).iter().enumerate() {
        let (t0, n) = (b as Tk * 4 * TK, hits.len() as u32);
        let t1 = t0 + 4 * TK;
        if !4u32.is_multiple_of(n) { v.divide(t0, t1, n); }
        for i in (0..n).filter(|i| hits[*i as usize]) { v.notes.insert(split_at(t0, t1, n, i), hit.clone()); }
    }
}

/// The one page there was before 2026-12-16 (24 bars, then 8 chains): page 1 of the pages as they first are.
fn from_one_page(old: Song) -> Option<Song> {
    let mut s = starter_song();
    s.set_meter(old.beats_per_bar);
    s.set_ticks(old.ticks, true);
    for c in 0..PAGE_CHAINS { for k in 0..STEPS {
        let (from, to) = (PAGE_BARS + c * STEPS + k, chain_at(c) + k);
        s.seq[to] = if old.seq[from] < PAGE_BARS { old.seq[from] } else { NONE };
        if s.mark(to) != old.mark(from) { *s.mark_mut(to) = old.mark(from); }
    } }
    if old.patterns.len() < PAGE_BARS { return None; }
    for (p, bar) in old.patterns.into_iter().take(PAGE_BARS).enumerate() { s.patterns[p] = bar; }
    (s.tracks, s.sound_set, s.sound_locks, s.bpm) = (old.tracks, old.sound_set, old.sound_locks, old.bpm);
    s.fix_marks();
    Some(s)
}
/// A song read back for the page: one column, every bar there, its chains in their slots; None if it can't be made one.
fn fit(mut s: Song) -> Option<Song> {
    if s.tracks.len() != 1 || s.tracks[0].points() { return None; }
    if s.seq.len() == PAGE_BARS + PAGE_CHAINS * STEPS { s = from_one_page(s)?; }
    if s.seq.len() != SLOTS { return None; }
    s.patterns.truncate(PROGRAMS);
    s.ensure_pattern(NONE);
    for i in 0..PROGRAMS { s.seq[i] = i; *s.mark_mut(i) = Marks::NONE; }
    for (k, p) in s.seq[PROGRAMS..].iter_mut().enumerate() { *p = if *p < NONE { page_bar(k / STEPS / PAGE_CHAINS, *p) } else { NONE }; }
    for c in 0..CHAINS { let ch = chain_of(&s, c); set_chain(&mut s, c, &ch); }
    s.loop_range = None;
    s.views.clear(); s.sections.truncate(1); s.sections[0].fold = false; s.sections[0].start = 0;
    s.transpose = 0; s.bars_shown = 1; s.plugins.clear(); s.multis.clear();
    let t = &mut s.tracks[0];
    (t.mute, t.solo, t.ch, t.root) = (false, false, CH, 0);
    Some(s)
}
/// Program `p`'s place on page `page`: the bar of that number there.
fn page_bar(page: usize, p: usize) -> usize { page * PAGE_BARS + p % PAGE_BARS }

/// One of the page's hit settings that only it knows (`Song.sound_set` keeps it, the engine passes it over).
fn hit_set(song: &Song, key: &str, default: f32) -> f32 { song.sound_set.get(&(CH, format!("hit.{key}"))).copied().unwrap_or(default) }
fn set_hit(song: &mut Song, key: &str, v: f32, default: f32) {
    let k = (CH, format!("hit.{key}"));
    if v == default { song.sound_set.remove(&k); } else { song.sound_set.insert(k, v); }
}
/// The sound picked, its place in `HITS`.
fn hit_sound(song: &Song) -> usize { (hit_set(song, "sound", 0.0).max(0.0) as usize).min(HITS.len() - 1) }
/// What every hit of the page is.
fn hit_note(song: &Song) -> Note {
    let t = &song.tracks[0];
    Note { midi: (hit_set(song, "note", HITS[hit_sound(song)].4 as f32) as i32).clamp(0, 127), vel: t.vel, len: len_of_pct(t.len), off: 0, fx: vec![] }
}

impl App {
    /// The page's own app.
    pub(super) fn rhythm_app() -> App { App::rhythm_of(starter_song()) }
    fn rhythm_of(song: Song) -> App {
        let mut a = App::bare(song);
        a.inner = Some(Inner::default());
        a.layout = Layout::Bars;
        a.follow = false;
        a.set_row(0);
        a
    }

    // ----- outside: the page as the rest of the app sees it -----

    /// The chain plays with the song.
    pub fn rhythm_on(&self) -> bool { self.rhythm.as_ref().is_some_and(|r| r.inner.as_ref().is_some_and(|i| i.on)) }
    /// The RHY page's app while that page is on screen.
    pub fn rhythm_shown(&self) -> Option<&App> { if self.focus == Focus::Rhythm && !self.help.open { self.rhythm.as_deref() } else { None } }
    /// The chain's player and song (what the shells play beside the song).
    pub(crate) fn rhythm_player(&mut self) -> Option<&mut Player> { self.rhythm.as_mut().map(|r| &mut r.player) }
    /// The page's song: its drums' sound.
    pub fn rhythm_song(&self) -> Option<&Song> { self.rhythm.as_ref().map(|r| &r.song) }
    /// F+U, the command menu, the page's ON: the chain plays with the song, or not (while it plays too: from the next bar).
    pub fn toggle_rhythm(&mut self, now: f64) {
        let on = match (&mut self.inner, &mut self.rhythm) {
            (Some(i), _) => { i.on = !i.on; i.on }
            (None, Some(r)) => { let Some(i) = r.inner.as_mut() else { return }; i.on = !i.on; i.on }
            _ => return,
        };
        self.rhythm_sync();                                    // (a shell's first call: its sounds)
        self.last_key_at = now;
        self.ms_msg = Some((now, if on { "rhythm on: its hits play with the song" } else { "rhythm off" }.to_string()));
    }
    /// The chain goes along with the song's player (after it was scheduled, before either is drained).
    pub(crate) fn rhythm_along(&mut self, now: f64, ahead: f64) {
        let Some(r) = self.rhythm.as_deref_mut() else { return };
        let (on, chain) = r.inner.as_ref().map_or((false, 0), |i| (i.on, i.chain));
        r.song.bpm = self.song.bpm;
        r.player.built_in_sounds = self.shell.sound_on;
        let App { player, song, .. } = r;
        player.go_along(&self.player, song, on, now, ahead, chain_span(song, chain));
    }
    /// The page counts in the song's beats, and knows what the shell offers.
    pub(super) fn rhythm_sync(&mut self) {
        let Some(r) = self.rhythm.as_deref_mut() else { return };
        if r.song.beats_per_bar != self.song.beats_per_bar { r.set_meter(self.song.beats_per_bar); }
        r.song.bpm = self.song.bpm;
        r.shell.sound_on = self.shell.sound_on;
        r.shell.sound_params = self.shell.sound_params;
        r.shell.sound_arts = self.shell.sound_arts;
        r.shell.shapes = self.shell.shapes;
        r.hit_sound_sync();
    }

    /// Run a key or a button where it belongs: the page's own app while it is on screen, else this one. What the page asks
    /// for is done here after.
    pub(crate) fn side<R>(&mut self, f: impl FnOnce(&mut App) -> R) -> R {
        if self.inner.is_some() || self.nested { return f(self); }
        self.rhythm_side();
        self.nested = true;
        let out = match (self.rhythm_live, self.rhythm.as_deref_mut()) {
            (true, Some(r)) => {
                let out = f(r);
                let now = r.last_key_at;
                let asked = r.inner.as_mut().map(|i| std::mem::take(&mut i.asked)).unwrap_or_default();
                if std::mem::take(&mut r.shell.quit_asked) { self.shell.quit_asked = true; }
                if r.shell.redraw.take() { self.shell.redraw.set(true); }
                self.last_key_at = now;
                for a in asked { self.asked(a, now); }
                out
            }
            _ => f(self),
        };
        self.nested = false;
        self.tour_settle();
        self.rhythm_side();
        out
    }
    /// The keys and buttons down, the pad and the copy go over to the app that has them now.
    pub(super) fn rhythm_side(&mut self) {
        self.rhythm_sync();
        let signs = self.signs;
        if let Some(r) = self.rhythm.as_deref_mut() { r.signs = signs; }
        let want = self.focus == Focus::Rhythm && !self.help.open && !self.sess.open;
        if want == self.rhythm_live || self.rhythm.is_none() { return; }
        self.rhythm_live = want;
        let now = self.last_key_at;
        if want {                                              // notes a key holds here: let go (its key-up comes there)
            if self.snd.note.take().is_some() { self.player.release_key(now); }
            self.rig_hear_off();
            self.perf_keys_up();
        }
        self.edit_group = None;
        let Some(r) = self.rhythm.as_deref_mut() else { return };
        std::mem::swap(&mut self.input, &mut r.input);
        std::mem::swap(&mut self.pad, &mut r.pad);
        std::mem::swap(&mut self.clip, &mut r.clip);
        r.edit_group = None; r.fx_map = None; r.pending_oct = None;
        if want {
            r.keys = self.keys;
            r.last_key_at = now;
            r.halo_at = (r.focus == Focus::Pattern).then_some(now);
        } else {
            r.ms_msg = None;
            if self.focus == Focus::Pattern { self.halo_at = Some(now); }      // back into the pattern: the cursor shines
        }
        for p in [&mut self.pad, &mut r.pad] { p.forget_song(); }
    }
    fn asked(&mut self, a: Ask, now: f64) {
        match a {
            Ask::Play => self.toggle_play(now),
            Ask::Step(dx, dy) => self.jump(dx, dy),
            Ask::Go(a) => self.go_to(a),
            Ask::NextArea(back) => self.next_area(back),
            Ask::Util => self.util_cycle(),
            Ask::Help(p) => self.open_help(p),
            Ask::Hold => self.toggle_hold(now),
            Ask::Cue => self.toggle_cue(now),
            Ask::Paper => self.paper = !self.paper,
            Ask::Save => self.file_save(false),
            Ask::Sessions => self.toggle_sessions(now),
        }
        // what it says goes on the page's status line
        if let (Some((_, m)), Some(r)) = (self.ms_msg.clone().filter(|m| m.0 == now), self.rhythm.as_deref_mut()) { r.ms_msg = Some((now, m)); }
    }
    /// The controller's state, whichever app has it now.
    pub(super) fn live_pad(&self) -> &crate::pad::Pad { if self.rhythm_live { self.rhythm.as_ref().map_or(&self.pad, |r| &r.pad) } else { &self.pad } }
    pub(super) fn live_pad_mut(&mut self) -> &mut crate::pad::Pad { match &mut self.rhythm { Some(r) if self.rhythm_live => &mut r.pad, _ => &mut self.pad } }
    /// Whether the RHY page moves on screen: playback, notes sounding, the cursor's halo.
    pub(super) fn rhythm_moves(&self, now: f64) -> bool {
        self.rhythm_shown().is_some_and(|r| self.play_moves(now) || r.play_moves(now) || r.halo_at.is_some_and(|t| now - t < 1.8))
    }

    // ----- inside: the page's own app -----

    /// In the page's app: `a` is asked of the app around it (true); in the app itself: false, it does it.
    pub(super) fn ask(&mut self, a: Ask) -> bool { match &mut self.inner { Some(i) => { i.asked.push(a); true } None => false } }
    /// The first and last slot the cursor goes over by rows and notes: the song's; on RHY the one bar.
    pub(super) fn slot_span(&self) -> (usize, usize) { match self.program_slot() { None => (0, self.song.seq.len() - 1), Some(p) => (p, p) } }
    /// The bar on screen: the cursor's, or the one the chain's step names.
    pub(super) fn program_slot(&self) -> Option<usize> {
        let i = self.inner.as_ref()?;
        Some(if self.seq_cur < PROGRAMS { self.seq_cur } else { self.song.seq.get(self.seq_cur).copied().filter(|p| *p < PROGRAMS).unwrap_or(i.program) })
    }
    /// The bar shown large: the one that plays while FOLLOW is on, else the cursor's.
    pub fn rhythm_bar(&self) -> usize { self.inner.as_ref().and_then(|i| i.at).unwrap_or(self.view_slot()) }
    /// Once a frame: with FOLLOW on, the bar the chain plays is the one shown, and the cursor goes along, as on the pattern. On the
    /// chains and the small bars the cursor stays (it says which step or bar the keys mean), only what is shown large turns. A chain
    /// of another page still playing out its bar isn't followed: the page would turn back.
    pub(super) fn rhythm_follow(&mut self, now: f64) {
        let Some(r) = self.rhythm.as_deref_mut() else { return };
        let page = r.rhythm_page();
        let playing = r.player.place(now).and_then(|(s, _)| r.song.seq.get(s).copied()).filter(|p| *p < PROGRAMS && p / PAGE_BARS == page);
        let on_bar = !matches!(r.rhythm_zone(), Some(RhyZone::Chains | RhyZone::Bars));
        let Some(i) = r.inner.as_mut() else { return };
        i.at = playing.filter(|_| i.follow);
        let Some(p) = i.at.filter(|p| on_bar && *p != r.seq_cur) else { return };
        i.program = p;
        r.edit_group = None;                                   // (a key held on: what it does to this bar is a step of its own)
        r.seq_cur = p; r.last_slot = p;
        r.pat_anchor = None; r.fx_map = None;
        r.clamp_row();
        if r.cur_fx.is_some_and(|k| k >= r.fx_slots()) { r.cur_fx = None; }
    }
    fn toggle_follow(&mut self) {
        let now = self.last_key_at;
        let Some(i) = self.inner.as_mut() else { return };
        i.follow = !i.follow;
        self.ms_msg = Some((now, if i.follow { "follow on: the large bar is the one that plays" } else { "follow off: the large bar is the cursor's" }.to_string()));
    }
    /// The part of the page the cursor is in (None: not the page's app).
    pub fn rhythm_zone(&self) -> Option<RhyZone> {
        let i = self.inner.as_ref()?;
        Some(if self.focus != Focus::Sequence { RhyZone::Bar } else if self.seq_cur >= PROGRAMS { RhyZone::Chains } else if i.row.is_some() { RhyZone::Settings } else if i.on_pages { RhyZone::Pages } else { RhyZone::Bars })
    }
    /// Chain `c`.
    pub fn rhythm_chain(&self, c: usize) -> Chain { chain_of(&self.song, c) }
    /// The chain and step a slot is (the player's place).
    pub fn rhythm_step(slot: usize) -> Option<(usize, usize)> { slot.checked_sub(PROGRAMS).map(|s| (s / STEPS, s % STEPS)) }
    /// The step of the chain picked that the cursor is or was on (its length: the "+").
    pub fn rhythm_cursor(&self) -> (usize, usize) { self.inner.as_ref().map_or((0, 0), |i| (i.chain, i.step().min(chain_len(&self.song, i.chain)))) }
    /// The page on screen: the chain picked's.
    pub fn rhythm_page(&self) -> usize { self.inner.as_ref().map_or(0, |i| i.chain / PAGE_CHAINS) }
    fn chain_slot(&self) -> usize { let (c, k) = self.rhythm_cursor(); chain_at(c) + k.min(STEPS - 1) }

    /// The cursor into a part of the page: where it was there last (the browser, the bar: the one on screen).
    pub(super) fn go_zone(&mut self, z: RhyZone) {
        let Some(p) = self.program_slot() else { return };
        let row = match z { RhyZone::Settings => Some(self.rhythm_rows()[0]), _ => None };
        self.seq_cur = if z == RhyZone::Chains { self.chain_slot() } else { p };
        self.last_slot = self.seq_cur;
        if let Some(i) = self.inner.as_mut() { (i.row, i.program, i.on_pages) = (row, p, z == RhyZone::Pages); }
        self.focus = if z == RhyZone::Bar { Focus::Pattern } else { Focus::Sequence };
        self.pat_anchor = None; self.seq_anchor = None; self.cur_fx = None;
        self.clamp_row();
    }
    /// I / O (pad: left stick ↓ ↑): the next / previous part: the bar, the chains, the browser.
    pub(super) fn next_zone(&mut self, d: i32) {
        const ROUND: [RhyZone; 3] = [RhyZone::Bar, RhyZone::Chains, RhyZone::Bars];
        let at = ROUND.iter().position(|z| Some(*z) == self.rhythm_zone()).unwrap_or(0) as i32;
        self.go_zone(ROUND[(at + d).rem_euclid(3) as usize]);
    }
    /// Another chain picked (of all pages): on the chains the cursor goes with it, on the same step if it has one; it plays from the
    /// next bar. On another page the bar on screen is one of that page's: the one the chain's step names.
    pub(super) fn pick_chain(&mut self, c: usize) {
        let (on_chains, now) = (self.rhythm_zone() == Some(RhyZone::Chains), self.last_key_at);
        let (_, k) = self.rhythm_cursor();
        let c = c.min(CHAINS - 1);
        let len = chain_len(&self.song, c);
        let playing = self.player.playing;
        let Some(i) = self.inner.as_mut() else { return };
        if i.chain == c { return; }
        let turned = i.chain / PAGE_CHAINS != c / PAGE_CHAINS;
        i.pick(c);
        if on_chains { *i.step_mut() = k.min(len); }
        self.seq_anchor = None;
        if turned {
            let p = page_bar(c / PAGE_CHAINS, self.song.seq[self.chain_slot()] % NONE);
            self.inner.as_mut().unwrap().program = p;
            self.pat_anchor = None; self.cur_fx = None;
            if !on_chains { self.seq_cur = p; self.last_slot = p; self.clamp_row(); }
        }
        if on_chains { self.seq_cur = self.chain_slot(); self.last_slot = self.seq_cur; self.clamp_row(); }
        let on_pages = self.rhythm_zone() == Some(RhyZone::Pages);               // (the status line starts with the page there)
        let page = if turned && !on_pages { format!("page {} · ", c / PAGE_CHAINS + 1) } else { String::new() };
        if playing || !on_pages && (!on_chains || turned) { self.ms_msg = Some((now, format!("{page}chain {}{}{}", c % PAGE_CHAINS + 1, if len == 0 { ", empty" } else { "" }, if playing { " from the next bar" } else { "" }))); }
    }
    /// Page `p` picked, on the chain last picked there.
    fn pick_page(&mut self, p: usize) {
        let p = p.min(PAGES - 1);
        if let Some(i) = &self.inner { self.pick_chain(p * PAGE_CHAINS + i.picked[p]); }
    }
    /// U / P (pad: left stick ←→): the previous / next chain, from anywhere on the page, and on into the page before / after.
    pub(super) fn step_chain(&mut self, d: i32) { let (c, _) = self.rhythm_cursor(); self.pick_chain((c as i32 + d).clamp(0, CHAINS as i32 - 1) as usize); }

    /// Every edit's start: each hit is the page's one (its blanks go: there are no chords here), the empty pattern is empty.
    pub(super) fn rhythm_tidy(&mut self) {
        if self.inner.is_none() { return; }
        let h = hit_note(&self.song);
        for p in 0..self.song.patterns.len().min(NONE + 1) {
            if self.song.patterns[p][0].notes.is_empty() { continue; }
            let key_fx = |f: &Fx| matches!(f.kind, FxKind::Ton | FxKind::Key | FxKind::Scl);      // (it would carry into every chain's hits)
            let off = |n: &Note| n.is_blank() || n.midi != h.midi || n.vel != h.vel || n.len != h.len || n.fx.iter().any(key_fx);
            if p == NONE { self.song.patterns[p][0].notes.clear(); continue; }
            if !self.song.patterns[p][0].notes.values().any(off) { continue; }
            let notes = &mut self.song.patterns[p][0].notes;
            notes.retain(|_, n| !n.is_blank());
            for n in notes.values_mut() { (n.midi, n.vel, n.len) = (h.midi, h.vel, h.len); n.fx.retain(|f| !key_fx(f)); }
        }
    }
    /// What a new hit is, on the page.
    pub(super) fn page_hit(&self) -> Option<Note> { self.inner.as_ref().map(|_| hit_note(&self.song)) }
    /// Every key's end: where the cursor is, kept for when it comes back.
    pub(super) fn rhythm_settle(&mut self) {
        if self.inner.is_none() { return; }
        let seq = self.focus == Focus::Sequence;
        // an undo can leave the cursor in a chain with the focus on the bar
        if !seq && self.seq_cur >= PROGRAMS { self.seq_cur = self.inner.as_ref().unwrap().program; }
        if let Some((c, k)) = App::rhythm_step(self.seq_cur) {
            let k = k.min(chain_len(&self.song, c)).min(STEPS - 1);
            self.seq_cur = chain_at(c) + k;
            let p = self.song.seq[self.seq_cur];
            let i = self.inner.as_mut().unwrap();
            i.pick(c);
            *i.step_mut() = k;
            (i.row, i.on_pages) = (None, false);
            if p < PROGRAMS { i.program = p; } else if i.program / PAGE_BARS != c / PAGE_CHAINS { i.program = page_bar(c / PAGE_CHAINS, 0); }
            // a selection stays inside its chain
            self.seq_anchor = self.seq_anchor.filter(|a| App::rhythm_step(*a).is_some_and(|(ac, ak)| ac == c && ak < chain_len(&self.song, c)));
        } else {
            let i = self.inner.as_mut().unwrap();
            i.program = self.seq_cur;
            if !seq { (i.row, i.on_pages) = (None, false); }
            // an undo can put the bar of another page on screen: that page's chain
            let page = i.program / PAGE_BARS;
            if page != i.chain / PAGE_CHAINS { i.pick(page * PAGE_CHAINS + i.picked[page]); }
            self.seq_anchor = None;
        }
        self.last_slot = self.seq_cur;
    }

    // ----- what a hit is, and the settings -----

    /// The settings this build has.
    pub fn rhythm_rows(&self) -> &'static [RhyRow] {
        if self.shell.sound_on { &[RhyRow::On, RhyRow::Sound, RhyRow::Note, RhyRow::Vel, RhyRow::Len, RhyRow::Level, RhyRow::Ticks, RhyRow::Follow] }
        else { &[RhyRow::On, RhyRow::Note, RhyRow::Vel, RhyRow::Len, RhyRow::Ticks, RhyRow::Follow] }
    }
    /// The sound picked: its place in `HITS`.
    pub fn rhythm_hit(&self) -> usize { hit_sound(&self.song) }
    /// A setting's value as the page writes it (ON: a switch of its own).
    pub fn rhythm_show(&self, r: RhyRow) -> String {
        let h = hit_note(&self.song);
        match r {
            RhyRow::On | RhyRow::Follow => String::new(),
            RhyRow::Sound => HITS[self.rhythm_hit()].1.into(),
            RhyRow::Note => note_name(h.midi),
            RhyRow::Vel => h.vel.to_string(),
            RhyRow::Len => format!("{}%", format!("{:.2}", self.song.tracks[0].len).trim_end_matches('0').trim_end_matches('.')),
            RhyRow::Level => format!("{:.1} dB", hit_set(&self.song, "level", 0.0)),
            RhyRow::Ticks => self.song.ticks.to_string(),
        }
    }
    /// The engine's side of the hits: the column plays the sound picked, its preset found by name, at its own volume + LEVEL.
    fn hit_sound_sync(&mut self) {
        if !self.shell.sound_on { return; }
        let (_, _, sound, preset, _) = HITS[hit_sound(&self.song)];
        let named = |ps: &[crate::sound::SoundParam]| ps.iter().find(|p| p.key == crate::sound::PRESET_KEY)
            .and_then(|p| match p.fmt { crate::sound::Fmt::Pick(names) => names.iter().position(|n| *n == preset), _ => None }).unwrap_or(0);
        let k = if preset.is_empty() { 0 } else { named((self.shell.sound_params)(sound, 0)) };
        let Some(vol) = (self.shell.sound_params)(sound, k).iter().find(|p| p.key == "volume").copied() else { return };
        let v = (vol.default + hit_set(&self.song, "level", 0.0)).clamp(vol.min, vol.max);
        let s = SOUNDS.iter().position(|x| *x == sound).unwrap_or(0) as u8;
        if self.song.tracks[0].sound == s && crate::sound::preset_of(&self.song, CH, sound) == k && crate::sound::value(&self.song, CH, sound, &vol) == v { return; }
        self.song.tracks[0].sound = s;
        self.song.sound_set.retain(|(c, n), _| *c != CH || n.starts_with("hit."));
        crate::sound::set_preset(&mut self.song, CH, sound, k);
        crate::sound::set_value(&mut self.song, CH, sound, &vol, v);
    }
    /// Setting `r` moved by the arrows (←→ small, ↑↓ big); what a hit is, is heard.
    pub(super) fn rhythm_nudge(&mut self, r: RhyRow, dx: i32, dy: i32, repeat: bool) {
        let now = self.last_key_at;
        let d = |small: i32, big: i32| if dx != 0 { dx * small } else { -dy * big };
        match r {
            RhyRow::On => { if !repeat { self.toggle_rhythm(now); } return; }
            RhyRow::Follow => { if !repeat { self.toggle_follow(); } return; }
            RhyRow::Sound => {
                let at = self.rhythm_hit();
                // ↑↓ the next one; ←→ the next tab's first
                let to = if dx != 0 { if dx > 0 && at < DRUMS { DRUMS } else if dx < 0 { 0 } else { at } } else { (at as i32 - dy).clamp(0, HITS.len() as i32 - 1) as usize };
                if to == at { return; }
                set_hit(&mut self.song, "sound", to as f32, 0.0);
                self.song.sound_set.remove(&(CH, "hit.note".into()));
            }
            RhyRow::Note => {
                let to = (hit_note(&self.song).midi + d(1, 12)).clamp(0, 127);
                // a drum's note says which drum it is: SOUND goes along
                if self.rhythm_hit() >= DRUMS { set_hit(&mut self.song, "sound", (DRUMS + to as usize % 12) as f32, 0.0); }
                let own = HITS[self.rhythm_hit()].4;
                set_hit(&mut self.song, "note", to as f32, own as f32);
            }
            RhyRow::Vel => { let t = &mut self.song.tracks[0]; t.vel = (t.vel + d(1, 10)).clamp(1, 100); }
            RhyRow::Len => { let t = &mut self.song.tracks[0]; t.len = ((t.len / LEN_STEP).round() as i32 + d(1, 4)).clamp(1, 64) as f64 * LEN_STEP; }
            RhyRow::Level => { let v = (hit_set(&self.song, "level", 0.0) + d(1, 6) as f32 * 0.5).clamp(LEVEL.0, LEVEL.1); set_hit(&mut self.song, "level", v, 0.0); }
            RhyRow::Ticks => {
                if !self.player.playing { self.tick_exact = true; self.set_ticks((self.song.ticks as i32 + d(1, 1)).clamp(1, 9) as u32); }
                return;
            }
        }
        self.hit_changed(now);
    }
    fn hit_changed(&mut self, now: f64) {
        self.hit_sound_sync();
        let h = hit_note(&self.song);
        self.player.preview(&self.song, 0, &h, 0, false, now);
    }
    /// BKSP on a setting: as it came.
    fn rhythm_default(&mut self, r: RhyRow) {
        let now = self.last_key_at;
        match r {
            RhyRow::On => return,
            RhyRow::Follow => { if let Some(i) = self.inner.as_mut() { i.follow = false; } return; }
            RhyRow::Sound => { set_hit(&mut self.song, "sound", 0.0, 0.0); self.song.sound_set.remove(&(CH, "hit.note".into())); }
            RhyRow::Note => { self.song.sound_set.remove(&(CH, "hit.note".into())); }
            RhyRow::Vel => self.song.tracks[0].vel = 100,
            RhyRow::Len => self.song.tracks[0].len = 6.25,
            RhyRow::Level => set_hit(&mut self.song, "level", 0.0, 0.0),
            RhyRow::Ticks => { if !self.player.playing { self.tick_exact = true; self.set_ticks(4); } return; }
        }
        self.hit_changed(now);
    }

    // ----- its keys -----

    /// The keys off the bar: the settings, the chains, the browser.
    pub(super) fn rhythm_key(&mut self, k: Act, m: Mods, repeat: bool) {
        // the number row: that chain of the page; on the pages, that page
        if let (Act::Degree(n) | Act::Num(n @ 8), false, false) = (k, repeat, self.any_held()) {
            if n >= 1 { let n = n as usize - 1; return if self.rhythm_zone() == Some(RhyZone::Pages) { self.pick_page(n) } else { self.pick_chain(self.rhythm_page() * PAGE_CHAINS + n) }; }
        }
        match self.rhythm_zone() {
            Some(RhyZone::Settings) => self.setting_key(k, repeat),
            Some(RhyZone::Pages) => self.pages_key(k, repeat),
            Some(RhyZone::Chains) => self.chain_key(k, m, repeat),
            Some(RhyZone::Bars) => self.bars_key(k, repeat),
            _ => {}
        }
    }
    fn setting_key(&mut self, k: Act, repeat: bool) {
        let rows = self.rhythm_rows();
        let Some(r) = self.inner.as_ref().and_then(|i| i.row) else { return };
        let i = rows.iter().position(|x| *x == r).unwrap_or(0);
        if let Some((dx, dy)) = dir(k) {
            if self.is_held(Act::Edit) { return self.rhythm_nudge(r, dx, dy, repeat); }
            if self.any_held() { return; }
            if dx > 0 { return self.go_zone(RhyZone::Bar); }
            let to = (i as i32 + dy).clamp(0, rows.len() as i32 - 1) as usize;
            self.inner.as_mut().unwrap().row = Some(rows[to]);
            return;
        }
        match k {
            Act::Delete => self.rhythm_default(r),
            Act::Edit if !repeat && self.is_held(Act::Velocity) => self.rhythm_default(r),
            Act::Hear if !repeat => { let now = self.last_key_at; let h = hit_note(&self.song); self.player.preview(&self.song, 0, &h, 0, true, now); }
            _ => {}
        }
    }
    /// Edit tapped on a setting: ON and FOLLOW flip.
    pub(super) fn setting_tap(&mut self, now: f64) {
        match self.inner.as_ref().and_then(|i| i.row) { Some(RhyRow::On) => self.toggle_rhythm(now), Some(RhyRow::Follow) => self.toggle_follow(), _ => {} }
    }
    /// The list of pages: ↑↓ another one, → (or edit) its chains, ← the bar.
    fn pages_key(&mut self, k: Act, repeat: bool) {
        if self.any_held() { return; }
        match (dir(k), k) {
            (Some((0, dy)), _) => {
                let p = self.rhythm_page() as i32 + dy;
                if p >= PAGES as i32 { self.go_zone(RhyZone::Bars) } else if p >= 0 { self.pick_page(p as usize) }
            }
            (Some((dx, _)), _) => self.go_zone(if dx < 0 { RhyZone::Bar } else { RhyZone::Chains }),
            (_, Act::Edit) if !repeat => self.go_zone(RhyZone::Chains),
            (_, Act::Hear) if !repeat => self.hear_bar(),
            _ => {}
        }
    }
    /// The chain's steps selected, or the cursor's (None on its "+").
    pub fn chain_sel(&self) -> Option<(usize, usize)> {
        let (c, k) = self.rhythm_cursor();
        if self.rhythm_zone() != Some(RhyZone::Chains) || k >= chain_len(&self.song, c) { return None; }
        let a = self.seq_anchor.and_then(App::rhythm_step).map_or(k, |(_, a)| a);
        Some((a.min(k), a.max(k)))
    }
    fn to_step(&mut self, k: usize) {
        let Some(i) = self.inner.as_mut() else { return };
        *i.step_mut() = k;
        self.seq_cur = self.chain_slot(); self.last_slot = self.seq_cur;
        self.clamp_row();
    }
    fn chain_key(&mut self, k: Act, m: Mods, repeat: bool) {
        let (c, at) = self.rhythm_cursor();
        let len = chain_len(&self.song, c);
        if let Some((dx, dy)) = dir(k) {
            if self.is_held(Act::Edit) {                       // another bar on this step (↑↓ a row of the browser)
                if at >= len { return; }
                let p = self.song.seq[chain_at(c) + at] as i32 + if dx != 0 { dx } else { dy * PER_ROW as i32 };
                let first = (c / PAGE_CHAINS * PAGE_BARS) as i32;
                if (first..first + PAGE_BARS as i32).contains(&p) { self.song.seq[chain_at(c) + at] = p as usize; self.clamp_row(); }
                return;
            }
            if self.any_held() { return; }
            if dy != 0 {
                if m.shift { return; }
                let at = (c % PAGE_CHAINS) as i32 + dy;           // (U / P go on into the next page)
                if at >= PAGE_CHAINS as i32 { self.go_zone(RhyZone::Bars) } else if at >= 0 { self.step_chain(dy) }
                return;
            }
            if m.shift {
                if len == 0 { return; }
                if self.seq_anchor.is_none() { self.seq_anchor = Some(chain_at(c) + at.min(len - 1)); }
                return self.to_step((at as i32 + dx).clamp(0, len as i32 - 1) as usize);
            }
            self.seq_anchor = None;
            if dx < 0 && at == 0 { return self.go_zone(RhyZone::Pages); }
            return self.to_step((at as i32 + dx).clamp(0, len.min(STEPS - 1) as i32) as usize);
        }
        match k {
            Act::Edit if !repeat && self.is_held(Act::Velocity) => self.chain_delete(),
            Act::Delete => self.chain_delete(),
            Act::Edit if !repeat && at >= len => {             // "+": the bar the cursor was last on
                let p = self.inner.as_ref().map_or(0, |i| i.program);
                self.song.seq[chain_at(c) + len] = p;
                self.seq_anchor = None;
            }
            Act::Divide if !repeat => self.chain_add(true, false, 1),
            Act::Link if !repeat => if let Some(sel) = self.chain_sel() {
                let mut ch = chain_of(&self.song, c);
                ch.looped = if ch.looped == Some(sel) { None } else { Some(sel) };
                set_chain(&mut self.song, c, &ch);
                self.seq_anchor = None;
            },
            Act::Back => self.seq_anchor = None,
            Act::Hear if !repeat => self.hear_bar(),
            _ => {}
        }
    }
    fn chain_delete(&mut self) {
        let (Some((a, b)), (c, _)) = (self.chain_sel(), self.rhythm_cursor()) else { return };
        let mut ch = chain_of(&self.song, c);
        ch.steps.drain(a..=b);
        // the loop keeps the steps it still has
        ch.looped = ch.looped.and_then(|(x, y)| {
            let left = |k: usize| k - (a..=b).filter(|d| *d < k).count();
            let kept: Vec<usize> = (x..=y).filter(|k| !(a..=b).contains(k)).map(left).collect();
            Some((*kept.first()?, *kept.last()?))
        });
        set_chain(&mut self.song, c, &ch);
        self.seq_anchor = None;
        self.to_step(a.min(ch.steps.len()));
    }
    /// The chain's steps selected again (`copy`), or an empty bar, above or below them, `times` over (Z, the pad's SEQUENCE
    /// cross, A then X); in the browser: the bar copied (`copy_bar`).
    pub(super) fn chain_add(&mut self, copy: bool, above: bool, times: usize) {
        if self.rhythm_zone() == Some(RhyZone::Bars) { if copy { self.copy_bar(); } return; }
        let (c, _) = self.rhythm_cursor();
        let Some((a, b)) = self.chain_sel() else { return };
        let mut ch = chain_of(&self.song, c);
        let one: Vec<usize> = if copy { ch.steps[a..=b].to_vec() } else { vec![self.free_bar(self.rhythm_page() * PAGE_BARS).unwrap_or(ch.steps[a])] };
        let mut add: Vec<usize> = (0..times).flat_map(|_| one.iter().copied()).collect();
        let room = STEPS - ch.steps.len();
        if add.len() > room { self.ms_msg = Some((self.last_key_at, format!("a chain has {STEPS} steps at most"))); add.truncate(room); }
        if add.is_empty() { return; }
        let (at, n) = (if above { a } else { b + 1 }, add.len());
        ch.steps.splice(at..at, add);
        // inside the loop, or the loop's own steps again: part of it
        ch.looped = ch.looped.map(|(x, y)| if at > x && at <= y { (x, y + n) } else if at <= x { (x + n, y + n) } else { (x, y) });
        set_chain(&mut self.song, c, &ch);
        self.to_step(at + n - 1);
        self.seq_anchor = if n > 1 { Some(chain_at(c) + at) } else { None };
    }
    /// The part of the page the cursor is in beside `focus` and the slot: an undo step keeps it.
    pub(super) fn rhythm_row(&self) -> (Option<RhyRow>, bool) { self.inner.as_ref().map_or((None, false), |i| (i.row, i.on_pages)) }
    pub(super) fn set_rhythm_row(&mut self, (row, on_pages): (Option<RhyRow>, bool)) { if let Some(i) = self.inner.as_mut() { (i.row, i.on_pages) = (row, on_pages); } }
    /// The page's first bar with no hits (none hidden past a shorter bar's end either) that no chain plays (after `p`, else from its start).
    fn free_bar(&self, p: usize) -> Option<usize> {
        let first = self.rhythm_page() * PAGE_BARS;
        (p..first + PAGE_BARS).chain(first..p).find(|q| pattern_notes(&self.song.patterns[*q]) == 0 && !self.song.seq[PROGRAMS..].contains(q))
    }
    fn bars_key(&mut self, k: Act, repeat: bool) {
        let p = self.seq_cur.min(PROGRAMS - 1);
        if let Some((dx, dy)) = dir(k) {
            if self.any_held() { return; }
            let (col, row) = (p % PER_ROW, p % PAGE_BARS / PER_ROW);
            if dx < 0 && col == 0 { return self.go_zone(RhyZone::Bar); }
            if dy < 0 && row == 0 { return self.go_zone(RhyZone::Chains); }
            if (dx > 0 && col == PER_ROW - 1) || (dy > 0 && (row + 1) * PER_ROW >= PAGE_BARS) { return; }
            self.seq_cur = (p as i32 + dx + dy * PER_ROW as i32) as usize; self.last_slot = self.seq_cur;
            self.clamp_row();
            return;
        }
        match k {
            Act::Delete => self.empty_bar(p),
            Act::Edit if !repeat && self.is_held(Act::Velocity) => self.empty_bar(p),
            Act::Edit if !repeat => self.put_bar(p),
            Act::Divide if !repeat => self.copy_bar(),
            Act::Hear if !repeat => self.hear_bar(),
            _ => {}
        }
    }
    /// The browser's bar onto the step the chain's cursor is on; on its "+": a step more, the next "+" after it.
    fn put_bar(&mut self, p: usize) {
        let (c, k) = self.rhythm_cursor();
        let now = self.last_key_at;
        if k >= STEPS { self.ms_msg = Some((now, format!("chain {} is full ({STEPS} steps)", c % PAGE_CHAINS + 1))); return; }
        let more = k >= chain_len(&self.song, c);
        self.song.seq[chain_at(c) + k] = p;
        if more { if let Some(i) = self.inner.as_mut() { *i.step_mut() = k + 1; } }
        self.ms_msg = Some((now, format!("bar {:02} on step {:02} of chain {}", p % PAGE_BARS + 1, k + 1, c % PAGE_CHAINS + 1)));
    }
    fn empty_bar(&mut self, p: usize) { let v = self.song.empty_pattern(); self.song.patterns[p] = v; self.clamp_row(); }
    /// The browser's bar copied into a free one (after it, else from the start), the cursor on the copy: a variation to edit.
    fn copy_bar(&mut self) {
        let p = self.seq_cur.min(PROGRAMS - 1);
        match self.free_bar(p).filter(|q| *q != p) {
            Some(q) => {
                self.song.patterns[q] = self.song.patterns[p].clone();
                self.seq_cur = q; self.last_slot = q;
                self.clamp_row();
                self.ms_msg = Some((self.last_key_at, format!("bar {:02} copied to {:02}", p % PAGE_BARS + 1, q % PAGE_BARS + 1)));
            }
            None => self.ms_msg = Some((self.last_key_at, "no free bar on this page to copy it to".into())),
        }
    }
    /// G off the bar: the bar on screen once through (stopped only: while the song plays, it would cover the chain).
    fn hear_bar(&mut self) {
        if self.player.playing { return; }
        let (p, now) = (self.view_slot(), self.last_key_at);
        self.player.preview_bar(&self.song, 0, p, now);
    }

    // ----- kept with the session (and in the plugin's state), never in a song -----

    /// The page, quick to take (its text is made later, off the app's lock: `RhythmSave::lines`).
    pub fn rhythm_save(&self) -> Option<RhythmSave> { let r = self.rhythm.as_deref()?; let i = r.inner.as_ref()?; Some(RhythmSave { on: i.on, follow: i.follow, chain: i.chain, song: r.song.clone() }) }
    /// A session's place in it: whether it plays along, and the chain (its bars and chains are the same in every session).
    pub(super) fn rhythm_place(&mut self, text: &str) {
        let chain = text.lines().take_while(|l| *l != "song").find_map(|l| l.strip_prefix("rhychain ")).and_then(|n| n.trim().parse::<usize>().ok());
        let (Some(chain), Some(r)) = (chain, self.rhythm.as_deref_mut()) else { return };
        r.pick_chain(chain);
        if let Some(i) = r.inner.as_mut() { i.on = text.lines().take_while(|l| *l != "song").any(|l| l == "rhyon 1"); i.follow = text.lines().take_while(|l| *l != "song").any(|l| l == FOLLOW_LINE); }
    }
    /// The page back from `lines` (lines that aren't its own are skipped; none, or unreadable: it stays as it is).
    pub fn rhythm_restore(&mut self, text: &str, now: f64) {
        let mine: Vec<&str> = text.lines().filter_map(|l| l.strip_prefix(RHY_LINE)).collect();
        let Some(song) = Song::read(&mine.join("\n"), NONE).and_then(fit) else { return };
        let Some(r) = self.rhythm.as_deref_mut() else { return };
        r.player.stop(now);
        r.song = song;
        r.undo.clear(); r.redo.clear(); r.edit_group = None;
        r.pat_anchor = None; r.seq_anchor = None; r.cur_fx = None; r.fx_map = None;
        let chain = text.lines().find_map(|l| l.strip_prefix("rhychain ")).and_then(|n| n.trim().parse::<usize>().ok()).unwrap_or(0).min(CHAINS - 1);
        let mut i = Inner { on: text.lines().any(|l| l == "rhyon 1"), follow: text.lines().any(|l| l == FOLLOW_LINE), ..Inner::default() };
        i.pick(chain);
        r.inner = Some(i);
        let first = page_bar(chain / PAGE_CHAINS, 0);
        r.seq_cur = first; r.last_slot = first; r.focus = Focus::Pattern; r.set_row(0);
        r.inner.as_mut().unwrap().program = first;
        r.mark_settled();
        r.rhythm_tidy();
        self.rhythm_sync();
    }
}

const RHY_LINE: &str = "rhy ";
/// Written only while FOLLOW is on.
const FOLLOW_LINE: &str = "rhyfollow 1";

/// The RHY page to write.
#[derive(Clone, Debug, PartialEq)]
pub struct RhythmSave { on: bool, follow: bool, chain: usize, song: Song }
impl RhythmSave {
    /// Whether it is on, on which chain, and FOLLOW.
    pub(super) fn place(&self) -> String { format!("rhyon {}\nrhychain {}\n{}", self.on as u8, self.chain, if self.follow { format!("{FOLLOW_LINE}\n") } else { String::new() }) }
    /// Its song's text, each line after "rhy ", and whether it is on and on which chain.
    pub fn lines(&self) -> String {
        let mut s = self.place();
        for l in self.song.to_text().lines() { s += RHY_LINE; s += l; s.push('\n'); }
        s
    }
}
