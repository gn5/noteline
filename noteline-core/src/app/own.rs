//! The app's own sounds on the EWI's page (2026-12-23): a browser of them, to try them while playing. Every sound is on the
//! screen, by family; the arrows go from one to the next and it plays at once. Under them, the settings worth a turn. ENTER
//! has a phrase go round (`crate::phrase`) while the hands are on the keys.

use super::*;
use crate::phrase::{demo, PHRASES};
use crate::rig::{Own, EWI, OWN_SOUND};
use crate::sound::{Fmt, SoundParam};

/// The settings under the sounds: (key, label); with no key: the first is the phrase ENTER plays, `OWN_MINE` and `OWN_ALL` two switches.
pub const OWN_ROWS: [(&str, &str); 27] = [("", "PHRASE"), ("wi_level", "BREATH → LEVEL"), ("wi_cut", "BREATH → FILTER"), ("wi_vib", "PLATE VIBRATO"), ("wi_edge", "SLUR EDGE"), ("volume", "VOLUME"), ("", "KEEP IN THIS SOUND"),
    ("wave", "WAVE"), ("o3_wave", "SECOND WAVE"), ("square", "SECOND LEVEL"), ("pw", "PULSE WIDTH"), ("drive", "DRIVE"), ("body", "BODY"), ("", "KEEP ON ALL SOUNDS"),
    ("cutoff", "CUTOFF"), ("key", "HIGH NOTES OPEN"), ("reso", "RESONANCE"), ("attack", "ATTACK"), ("release", "RELEASE"), ("glide", "GLIDE"),
    ("d_mode", "ECHO PATCH"), ("d_mix", "ECHOES"), ("d2_patch", "SECOND PATCH"), ("d2_mix", "SECOND ECHOES"), ("d2_way", "THE TWO GO"), ("bbd_tone", "ECHO TONE"), ("d_duck", "ECHOES STEP BACK")];
/// KEEP IN THIS SOUND: what is changed in the sound stays with it (`Own::mine`).
pub const OWN_MINE: usize = 6;
/// KEEP ON ALL SOUNDS: every changed setting is locked, or no setting at all.
pub const OWN_ALL: usize = 13;
/// The row each of their columns starts with (and past the last).
const OWN_COLS: [usize; 5] = [0, 7, 14, 20, OWN_ROWS.len()];
/// Where row `i` is under the sounds: (column, how far down).
pub fn own_spot(i: usize) -> (usize, usize) { let c = OWN_COLS.iter().rposition(|s| *s <= i).unwrap_or(0).min(OWN_COLS.len() - 2); (c, i - OWN_COLS[c]) }
/// The row at column `c`, `down` it (past either's end: the last there is).
pub fn own_row(c: usize, down: usize) -> usize { let c = c.min(OWN_COLS.len() - 2); (OWN_COLS[c] + down).min(OWN_COLS[c + 1] - 1) }
pub const OWN_ACROSS: usize = OWN_COLS.len() - 1;
/// The most rows of sounds on the page (their families' names among them).
pub const OWN_TALL: usize = 16;

/// One empty bar on one column: all the engine needs to know a sound by.
pub(super) fn small_song() -> Song { Song::from_text("tracker 1\ntk 63000\nbpm 100\nloop -\nseq 0\ntrack 9 0 0 vel 100 len 6.25\npattern\nvoice\nrows 0\n").expect("a small song") }

impl App {
    /// A build with the sounds, on the page of an instrument that is blown.
    pub(super) fn own_offered(&self) -> bool { self.rig_here().is_some_and(|k| crate::rig::KINDS[k].wind) && !(self.shell.sound_params)(OWN_SOUND, 0).is_empty() }
    pub fn own(&self) -> &Own { &self.rigs[EWI].own }
    /// The sounds' names, their families, a line on each.
    pub fn own_list(&self) -> Option<&'static SoundParam> { (self.shell.sound_params)(OWN_SOUND, 0).first().filter(|p| p.key == crate::sound::PRESET_KEY) }
    fn own_names(&self) -> &'static [&'static str] { match self.own_list().map(|p| p.fmt) { Some(Fmt::Pick(n)) => n, _ => &[] } }
    /// The families side by side: (its name, its sounds' places).
    pub fn own_columns(&self) -> Vec<(&'static str, Vec<usize>)> {
        let Some(p) = self.own_list() else { return vec![] };
        p.subs().into_iter().map(|g| (g, p.pick_order().into_iter().filter(|i| p.sub.get(*i) == Some(&g)).collect())).collect()
    }
    /// The families on the screen, side by side, a short one under the one before it: each column's (family, the row its name is
    /// on, its sounds' places from the row after).
    pub fn own_page(&self) -> Vec<Vec<(&'static str, usize, Vec<usize>)>> {
        let mut out: Vec<Vec<(&'static str, usize, Vec<usize>)>> = vec![];
        for (g, v) in self.own_columns() {
            let under = out.last().map(|c| c.last().map_or(0, |(_, y, v)| y + 1 + v.len() + 1)).filter(|y| y + 1 + v.len() <= OWN_TALL);
            match under { Some(y) => out.last_mut().unwrap().push((g, y, v)), None => out.push(vec![(g, 0, v)]) }
        }
        out
    }
    /// The sound's settings, with its preset's values as defaults.
    fn own_params(&self) -> &'static [SoundParam] { (self.shell.sound_params)(OWN_SOUND, self.own().preset) }
    pub fn own_param(&self, row: usize) -> Option<&'static SoundParam> { self.own_params().iter().find(|p| p.key == OWN_ROWS[row].0) }
    pub fn own_value(&self, p: &SoundParam) -> f32 {
        self.own().set.get(p.key).copied().unwrap_or(p.default).clamp(p.min, p.max)
    }
    /// The sound playing, " *" once something in it was changed that another sound would lose.
    pub fn own_name(&self) -> String {
        let o = self.own();
        let n = self.own_names().get(o.preset).copied().unwrap_or("");
        if !o.mine.contains_key(&o.preset) && self.own_open().next().is_some() { format!("{n} *") } else { n.to_string() }
    }
    /// The song the engine plays it from: one column on the first channel, no reverb (the page's own effects come after), one
    /// sound fading into the next.
    fn own_make(&self) -> Song {
        let mut s = self.own_song.clone();
        s.tracks.truncate(1);
        for v in &mut s.patterns { v.truncate(1); }
        if let (Some(t), Some(i)) = (s.tracks.first_mut(), crate::model::SOUNDS.iter().position(|x| *x == OWN_SOUND)) { t.sound = i as u8; t.ch = 0; t.mute = false; t.solo = false; }
        s.sound_set.clear();
        let o = self.own();
        let mut set = |k: &str, v: f32| { s.sound_set.insert((0, format!("{OWN_SOUND}.{k}")), v); };
        if o.preset > 0 { set(crate::sound::PRESET_KEY, o.preset as f32); }
        for p in self.own_params() { if o.set.contains_key(p.key) { set(p.key, self.own_value(p)); } }
        set("xf_mode", 2.0);
        set("xf_sound", 80.0);
        s.sound_set.insert((MASTER_CH, "master.rev_on".into()), 0.0);
        s
    }
    /// After every key: a sound past the list's end is the first, and the engine's song goes along when something changed.
    pub(super) fn own_follow(&mut self) {
        let n = self.own_names().len();
        if n == 0 { return; }
        if let Some(i) = self.rig_page.own_at { self.rig_page.own_row = i; }
        let o = &mut self.rigs[EWI].own;
        if o.preset >= n { o.preset = 0; }
        o.stars.retain(|i| *i < n);
        o.mine.retain(|i, _| *i < n);
        self.own_note();
        if self.own_was.as_ref() != Some(self.own()) { self.own_song = self.own_make(); self.own_was = Some(self.own().clone()); }
        // the phrase goes round while its page is open
        if self.rig_here() != Some(EWI) || self.help.open || !self.rigs[EWI].on { if let Some(e) = self.shell.rigs.get(EWI) { if e.round() { e.stop(); } } }
    }
    /// The song the engine plays the EWI's own sound from; None: a plugin plays, or nothing.
    pub fn own_playing(&self) -> Option<&Song> { let r = &self.rigs[EWI]; (r.on && r.own.on && !self.own_names().is_empty()).then_some(&self.own_song) }

    /// The changed settings that aren't locked.
    fn own_open(&self) -> impl Iterator<Item = &String> { self.own().set.keys().filter(|k| !self.own_kept(k)) }
    /// KEEP ON ALL SOUNDS: how many settings are locked, how many changed ones aren't.
    pub fn own_locked(&self) -> (usize, usize) { (self.own().locks.len(), self.own_open().count()) }
    /// The sound here keeps its changes: as they are now. A locked setting goes over every sound, so what the sound itself had there stays noted.
    fn own_note(&mut self) {
        let o = self.own();
        let Some(was) = o.mine.get(&o.preset) else { return };
        let now = o.set.iter().filter(|(k, _)| !self.own_kept(k)).chain(was.iter().filter(|(k, _)| self.own_kept(k))).map(|(k, v)| (k.clone(), *v)).collect();
        if *was != now { let o = &mut self.rigs[EWI].own; o.mine.insert(o.preset, now); }
    }
    /// KEEP IN THIS SOUND / KEEP ON ALL SOUNDS on or off (None: the other way).
    fn own_switch(&mut self, row: usize, on: Option<bool>) {
        let (_, open) = self.own_locked();
        let more: Vec<String> = self.own_open().cloned().collect();
        let kept = self.own_kept_keys();
        let o = &mut self.rigs[EWI].own;
        if row == OWN_MINE {
            if on.unwrap_or(!o.mine.contains_key(&o.preset)) { let set = o.set.clone(); o.mine.entry(o.preset).or_insert(set); } else { o.mine.remove(&o.preset); }
        } else if on.unwrap_or(open > 0) { o.locks.extend(more); } else { o.locks.clear(); }
        self.own_let_go(kept);
    }
    /// The settings locked now, those that go along with one too.
    fn own_kept_keys(&self) -> Vec<&'static str> { self.own_params().iter().map(|p| p.key).filter(|k| self.own_kept(k)).collect() }
    /// Locks came off (`was`: the settings locked before): a sound that keeps its changes has its own back there.
    fn own_let_go(&mut self, was: Vec<&'static str>) {
        let gone: Vec<&str> = was.into_iter().filter(|k| !self.own_kept(k)).collect();
        let o = &mut self.rigs[EWI].own;
        let Some(mine) = o.mine.get(&o.preset) else { return };
        for k in gone { match mine.get(k) { Some(v) => { o.set.insert(k.into(), *v); } None => { o.set.remove(k); } } }
    }

    /// Another sound: a clean one, or as it was left if it keeps its changes; over that, the settings locked.
    pub(super) fn own_pick(&mut self, to: usize) {
        if to >= self.own_names().len() || to == self.own().preset { return; }
        self.own_note();
        let keep: Vec<(&str, f32)> = self.own_params().iter().filter(|p| self.own_kept(p.key)).map(|p| (p.key, self.own_value(p))).collect();
        let o = &mut self.rigs[EWI].own;
        (o.preset, o.set) = (to, o.mine.get(&to).cloned().unwrap_or_default());
        for (k, v) in keep { self.own_put(k, v); }
    }
    /// Locked (A): every sound gone to has it as it is. A delay patch brings how much of it there is (ECHOES) along,
    /// the second one also where it goes.
    fn own_kept(&self, key: &str) -> bool { let l = &self.own().locks; l.contains(key) || (key == "d_mix" && l.contains("d_mode") && self.own_patch()) || (matches!(key, "d2_mix" | "d2_way") && l.contains(crate::delays::SECOND)) }
    /// ECHO PATCH is on one of the published ones (`delays`).
    fn own_patch(&self) -> bool { self.own_params().iter().find(|p| p.key == "d_mode").is_some_and(|p| crate::delays::patch(self.own_value(p) as usize).is_some()) }
    fn own_put(&mut self, key: &str, v: f32) {
        let Some(p) = self.own_params().iter().find(|p| p.key == key) else { return };
        let o = &mut self.rigs[EWI].own;
        if (v - p.default).abs() < p.step * 0.01 { o.set.remove(key); } else { o.set.insert(key.into(), v); }
    }
    /// Keys in the browser.
    pub(super) fn own_key(&mut self, k: Act, repeat: bool, now: f64) {
        // each column's sounds by their rows on the screen
        let cols: Vec<Vec<(usize, usize)>> = self.own_page().into_iter().map(|c| c.into_iter().flat_map(|(_, y, v)| v.into_iter().enumerate().map(move |(j, i)| (y + 1 + j, i))).collect()).collect();
        if cols.is_empty() { self.snd.param = None; return; }
        let at = self.rig_page.own_at;
        if let Some((dx, dy)) = dir(k) {
            if let (Some(row), true) = (at, self.is_held(Act::Edit)) { return self.own_nudge(row, dx, dy); }
            if self.is_held(Act::Velocity) || self.is_held(Act::Length) { return; }
            match at {
                None => {
                    let on = self.own().preset;
                    let (c, r) = cols.iter().enumerate().find_map(|(c, v)| Some((c, v.iter().position(|x| x.1 == on)?))).unwrap_or((0, 0));
                    if dx < 0 && c == 0 { self.snd.param = None; return; }
                    if dy > 0 && r + 1 >= cols[c].len() { if !repeat { self.rig_page.own_at = Some(own_row(c * OWN_ACROSS / cols.len(), 0)); } return; }
                    let to = if dx != 0 {
                        let y = cols[c][r].0;
                        cols[(c as i32 + dx).clamp(0, cols.len() as i32 - 1) as usize].iter().min_by_key(|x| x.0.abs_diff(y)).map(|x| x.1)
                    } else { cols[c].get((r as i32 + dy).max(0) as usize).map(|x| x.1) };
                    if let Some(i) = to { self.own_pick(i); }
                }
                Some(i) => {
                    let (c, r) = own_spot(i);
                    if dy < 0 && r == 0 { self.rig_page.own_at = None; return; }
                    if dx < 0 && c == 0 { self.rig_page.own_at = None; self.snd.param = None; return; }
                    self.rig_page.own_at = Some(own_row((c as i32 + dx) as usize, (r as i32 + dy) as usize));
                }
            }
            return;
        }
        let k = if k == Act::Edit && self.is_held(Act::Velocity) { Act::Delete } else { k };
        match (k, at) {
            (Act::Delete, Some(0)) if !repeat => { self.rig_page.own_phrase = None; self.own_again(); }
            (Act::Delete, Some(i @ (OWN_MINE | OWN_ALL))) if !repeat => self.own_switch(i, Some(false)),
            (Act::Link, Some(i @ (OWN_MINE | OWN_ALL))) if !repeat => self.own_switch(i, None),
            (Act::Delete, Some(i)) if !repeat => {
                let key = OWN_ROWS[i].0;
                if key == "d_mode" && self.own_patch() && !self.own().locks.contains("d_mix") { self.rigs[EWI].own.set.remove("d_mix"); }
                self.rigs[EWI].own.set.remove(key);
            }
            // on the sounds: this one as it came, unless it keeps its changes
            (Act::Delete, None) if !repeat && self.own().mine.contains_key(&self.own().preset) => self.ms_msg = Some((now, "this sound keeps your changes: KEEP IN THIS SOUND off first".into())),
            (Act::Delete, None) if !repeat => { let kept = self.own_kept_keys(); self.rigs[EWI].own.set.retain(|k, _| kept.contains(&k.as_str())); }
            (Act::Link, None) if !repeat => { let o = &mut self.rigs[EWI].own; if !o.stars.remove(&o.preset) { o.stars.insert(o.preset); } }
            (Act::Link, Some(i)) if !repeat && i > 0 => {
                let (kept, key) = (self.own_kept_keys(), OWN_ROWS[i].0);
                let o = &mut self.rigs[EWI].own;
                if !o.locks.remove(key) { o.locks.insert(key.into()); }
                self.own_let_go(kept);
            }
            (Act::Hear, _) if !repeat && !self.rigs[EWI].on => self.ms_msg = Some((now, "the EWI is off: ON first".into())),
            (Act::Hear, _) if !repeat => self.own_hear(),
            (Act::Back, _) => { self.rig_page.own_at = None; self.snd.param = None; }
            _ => {}
        }
    }
    /// The EWI's page with the app's own sounds playing, the cursor on them (or on INSTRUMENT).
    pub(super) fn own_here(&self) -> bool { !self.help.open && self.own_offered() && self.own().on && self.rig_row() == RigRow::Inst }
    /// The left stick (U / P, I / O) while the app's own sounds are what plays: down from the sounds onto the settings under them
    /// (the one left there), up again; left / right the next family, on the settings the next column.
    pub(super) fn own_stick(&mut self, k: Act) {
        let Some((dx, dy)) = dir(k) else { return };
        match (self.snd.param.is_some(), self.rig_page.own_at) {
            (false, _) => if dx > 0 || dy > 0 { self.snd.param = Some(0); self.rig_page.own_at = None; },
            (true, None) if dy > 0 => self.rig_page.own_at = Some(self.rig_page.own_row.min(OWN_ROWS.len() - 1)),
            (true, None) if dx != 0 => {
                let fams = self.own_columns();
                let at = fams.iter().position(|f| f.1.contains(&self.own().preset)).unwrap_or(0) as i32;
                if at + dx < 0 { self.snd.param = None; }
                else if let Some(i) = fams.get((at + dx) as usize).and_then(|f| f.1.first()) { self.own_pick(*i); }
            }
            (true, Some(_)) if dy < 0 => self.rig_page.own_at = None,
            (true, Some(i)) if dx != 0 => {
                let (c, r) = own_spot(i);
                if let Some(c) = c.checked_add_signed(dx as isize) { self.rig_page.own_at = Some(own_row(c, r)); }
            }
            _ => {}
        }
    }
    fn own_nudge(&mut self, row: usize, dx: i32, dy: i32) {
        if row == 0 {
            let to = (self.own_phrase() as i32 + if dx != 0 { dx } else { -dy }).clamp(0, PHRASES.len() as i32 - 1) as usize;
            if to == 0 && self.shell.rigs.get(EWI).and_then(|e| e.phrase()).is_none() { return; }      // (nothing was played yet)
            self.rig_page.own_phrase = Some(to);
            return self.own_again();
        }
        if matches!(row, OWN_MINE | OWN_ALL) { return self.own_switch(row, Some(dx > 0 || dy < 0)); }
        let Some(p) = self.own_param(row) else { return };
        let had = self.own_patch();
        self.own_put(p.key, p.arrows(self.own_value(p), dx, dy));
        if p.key == "d_mode" && self.own_patch() != had && !self.own().locks.contains("d_mix") {
            // onto a patch: as it was made, note against echoes; off them again: the sound's own amount
            if had { self.rigs[EWI].own.set.remove("d_mix"); } else { self.own_put("d_mix", 100.0); }
        }
    }
    /// D tapped: the next starred sound (on the page's list: into the sounds; on a switch: flipped).
    pub(super) fn own_tap(&mut self) {
        if self.snd.param.is_none() { self.snd.param = Some(0); return; }
        if let Some(i) = self.rig_page.own_at { if matches!(i, OWN_MINE | OWN_ALL) { self.own_switch(i, None); } return; }
        let order: Vec<usize> = self.own_columns().into_iter().flat_map(|c| c.1).collect();
        let at = order.iter().position(|i| *i == self.own().preset).unwrap_or(0);
        let next = order.iter().cycle().skip(at + 1).take(order.len()).find(|i| self.own().stars.contains(i)).copied();
        if let Some(i) = next { self.own_pick(i); }
    }
    /// The phrase ENTER plays (its place in `PHRASES`).
    pub fn own_phrase(&self) -> usize {
        // (another family picked while it goes round: still the same one)
        if self.shell.rigs.get(EWI).is_some_and(|e| e.round()) { return self.rig_page.own_round; }
        let played = self.shell.rigs.get(EWI).is_some_and(|e| e.phrase().is_some());
        match self.rig_page.own_phrase {
            Some(0) if !played => 2,
            Some(i) => i,
            None if played => 0,
            None => if self.own_list().and_then(|p| p.sub.get(self.own().preset)).is_some_and(|s| *s == "bowed") { 1 } else { 2 },
        }
    }
    /// ENTER in the browser: the phrase goes round, or stops.
    fn own_hear(&mut self) {
        let Some(e) = self.shell.rigs.get(EWI).cloned() else { return };
        if e.round() { return e.stop(); }
        self.rig_hear_off();
        self.rigs_follow();
        e.wanted.store(true, std::sync::atomic::Ordering::Relaxed);
        let which = self.own_phrase();
        self.rig_page.own_round = which;
        let ev = match which { 0 => e.phrase().unwrap_or_default(), i => demo(i, self.rigs[EWI].transpose) };
        e.go_round(&ev);
    }
    /// The phrase changed while one goes round: the new one, from its start.
    fn own_again(&mut self) { if self.shell.rigs.get(EWI).is_some_and(|e| e.round()) { self.own_hear(); self.own_hear(); } }
}
