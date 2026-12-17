//! The SAMPLE page (2026-11-28): any instrument the song plays (a built-in sound, an Audio Unit) captured as a
//! multisample of its own (`crate::capture`). Left: the instruments, D tapped picks one (several: played
//! together, one sound); right: the settings in groups, as on SOUNDS (D + arrows change one, BKSP its default, ENTER
//! hears the instrument as the setting would play it), and the CAPTURE button (D tapped: start, again: stop).

use super::*;
use crate::capture::{Progress, Spec, Stage, SETTINGS};

/// The settings' places on the page: two lines of three slots, each a group of `SETTINGS` (by its name) or the
/// CAPTURE button.
pub const CAP_LINES: [[&str; 3]; 2] = [["NOTES", "VELOCITY", "TIME"], ["TAKES", "OUTPUT", "CAPTURE"]];

/// A slot's settings, by place (the CAPTURE slot: `CAP_GO` alone).
pub fn cap_slot(name: &str) -> Vec<usize> {
    if name == "CAPTURE" { return vec![CAP_GO]; }
    SETTINGS.iter().enumerate().filter(|(_, p)| p.group == name).map(|(i, _)| i).collect()
}
/// Where setting (or the button) `i` is: (line, slot, row).
pub fn cap_place(i: usize) -> (usize, usize, usize) {
    for (li, line) in CAP_LINES.iter().enumerate() {
        for (k, g) in line.iter().enumerate() {
            if let Some(r) = cap_slot(g).iter().position(|j| *j == i) { return (li, k, r); }
        }
    }
    (0, 0, 0)
}

impl App {
    /// The instruments the page lists: every channel that plays something (no master), as SOUNDS lists them.
    pub fn cap_list(&self) -> Vec<(u8, &'static str)> {
        crate::sound::instruments(&self.song).into_iter().filter(|(c, _)| *c < crate::model::MASTER_CH).collect()
    }
    /// The channel under the list's cursor.
    pub fn cap_cur(&self) -> Option<u8> { let l = self.cap_list(); l.get(self.cap.inst.min(l.len().saturating_sub(1))).map(|x| x.0) }
    /// The channels CAPTURE takes: those picked, else the cursor's.
    pub fn cap_chosen(&self) -> Vec<u8> {
        let list = self.cap_list();
        let on: Vec<u8> = list.iter().map(|x| x.0).filter(|c| self.cap.on.contains(c)).collect();
        if on.is_empty() { self.cap_cur().into_iter().collect() } else { on }
    }
    /// What a channel's capture is called: its sound and preset ("LEAD shred vib"), an Audio Unit's name (and preset).
    pub fn cap_name(&self, ch: u8) -> String {
        let Some(&(_, sound)) = self.cap_list().iter().find(|x| x.0 == ch) else { return format!("ch {}", ch + 1) };
        if sound == crate::sound::AU {
            let p = self.song.plugins.get(&ch).and_then(|c| c.first());
            return p.map_or("AU".into(), |p| p.name.clone());
        }
        let params = self.params_of(ch, sound);
        let preset = params.iter().find(|p| p.key == crate::sound::PRESET_KEY).map(|p| p.show(crate::sound::value(&self.song, ch, sound, p)));
        match (sound, preset) {
            ("multi", _) => format!("{} resampled", self.multi_of(ch).map_or("multi", crate::multis::short_name)),
            (_, Some(p)) => format!("{} {p}", sound.to_uppercase()),
            _ => sound.to_uppercase(),
        }
    }
    /// The capture of channel `ch` under way, if one is.
    pub fn cap_running(&self, ch: u8) -> Option<&std::sync::Arc<Progress>> {
        self.cap.jobs.iter().rev().find(|j| j.chs.contains(&ch) && !j.over())
    }
    pub fn cap_busy(&self) -> bool { self.cap.jobs.iter().any(|j| !j.over()) }
    /// The settings as a capture would play them.
    pub fn cap_spec(&self) -> Spec { Spec::of(&self.cap.vals) }

    /// What a capture of `chs` together is called: each one's name, joined by "+".
    pub fn cap_names(&self, chs: &[u8]) -> String { chs.iter().map(|c| self.cap_name(*c)).collect::<Vec<_>>().join(" + ") }

    /// Start the capture (on a thread of its own): the chosen channels played together, each note on all of them at
    /// once, their sounds mixed into one instrument (a layered sound); or stop the one under way.
    pub fn cap_go(&mut self) {
        if self.cap_busy() { for j in &self.cap.jobs { j.stop(); } return; }
        let Some(make) = self.shell.capture else { return };
        let chs = self.cap_chosen();
        if chs.is_empty() { return; }
        let spec = self.cap_spec();
        let root = crate::multis::root(&self.files.root).join(crate::capture::DIR);
        self.cap.jobs.retain(|j| !j.over());
        let name = self.cap_names(&chs);
        let dir = crate::capture::free_dir(&root, &crate::capture::clean_name(&name));
        // a name of its own too, when the folder had to be "… 2"
        let name = dir.file_name().map_or(name.clone(), |n| n.to_string_lossy().into_owned());
        let p = Progress::new(&chs, &name, spec.takes());
        self.cap.jobs.push(p.clone());
        let song = self.song.clone();
        std::thread::spawn(move || {
            match make(&song, &chs, spec.rate, spec.master) {
                Ok(mut r) => { let _ = crate::capture::run(r.as_mut(), &chs, &spec, &dir, &name, &p); }
                Err(e) => { if let Ok(mut n) = p.now.lock() { n.stage = Stage::Failed(e); } }
            }
        });
    }

    /// A capture finished since the last look: the library listed again (the multi sound's browser shows it).
    pub(super) fn cap_settle(&mut self) {
        let done = self.cap.jobs.iter().filter(|j| j.is_done()).count();
        if done != self.cap.seen { self.cap.seen = done; if done > 0 { self.rescan_multis(); } }
    }

    /// D tapped: on the list, pick / unpick the instrument; on CAPTURE, start or stop.
    pub(super) fn cap_tap(&mut self) {
        match self.cap.param {
            None => if let Some(ch) = self.cap_cur() { if !self.cap.on.remove(&ch) { self.cap.on.insert(ch); } },
            Some(CAP_GO) => self.cap_go(),
            Some(i) if matches!(SETTINGS[i].fmt, crate::sound::Fmt::Pick(_)) && !self.cap.moved => {
                // a pick: the next choice (as an ON switch flips)
                let p = &SETTINGS[i];
                let v = self.cap.vals[i];
                self.cap.vals[i] = if v + 1.0 > p.max { p.min } else { v + 1.0 };
            }
            _ => {}
        }
        self.cap.moved = false;
    }

    /// The SAMPLE page's keys.
    pub(super) fn cap_key(&mut self, k: Act, repeat: bool, now: f64) {
        let n_list = self.cap_list().len();
        self.cap.inst = self.cap.inst.min(n_list.saturating_sub(1));
        if let Some((dx, dy)) = dir(k) {
            if self.is_held(Act::Edit) {
                if let Some(i) = self.cap.param.filter(|i| *i < CAP_GO) {
                    let p = &SETTINGS[i];
                    let v = self.cap.vals[i];
                    if self.cap.before.is_none_or(|b| b.0 != i) { self.cap.before = Some((i, v)); }
                    // a note: ↑↓ an octave; a pick: one either way; else ×10
                    let n = if dx != 0 { dx } else { -dy * match p.fmt { crate::sound::Fmt::Note => 12, crate::sound::Fmt::Pick(_) => 1, _ => 10 } };
                    self.cap.vals[i] = p.nudge(v, n);
                    self.cap.moved = true;
                    self.cap_keep_order(i);
                }
                return;
            }
            if self.any_held() { return; }
            match self.cap.param {
                None => {
                    if dy != 0 { self.cap.inst = (self.cap.inst as i32 + dy).clamp(0, n_list.saturating_sub(1) as i32) as usize; }
                    if dx > 0 { self.cap.param = Some(self.cap.last.min(CAP_GO)); }
                }
                Some(i) => {
                    let (li, k, r) = cap_place(i);
                    if dx != 0 {
                        if dx < 0 && k == 0 { self.cap.last = i; self.cap.param = None; return; }
                        let k2 = (k as i32 + dx).clamp(0, 2) as usize;
                        let s = cap_slot(CAP_LINES[li][k2]);
                        self.cap.param = Some(s[r.min(s.len() - 1)]);
                    }
                    if dy != 0 {
                        let s = cap_slot(CAP_LINES[li][k]);
                        let r2 = r as i32 + dy;
                        if r2 >= 0 && (r2 as usize) < s.len() { self.cap.param = Some(s[r2 as usize]); }
                        else if r2 < 0 && li > 0 { let s = cap_slot(CAP_LINES[li - 1][k]); self.cap.param = Some(*s.last().unwrap()); }
                        else if r2 >= 0 && li + 1 < CAP_LINES.len() { let s = cap_slot(CAP_LINES[li + 1][k]); self.cap.param = Some(s[0]); }
                    }
                }
            }
            return;
        }
        let k = if k == Act::Edit && self.is_held(Act::Velocity) { Act::Delete } else { k };   // Z+X: the default, as BKSP
        match k {
            Act::Delete if !repeat => match self.cap.param {
                Some(CAP_GO) => for j in &self.cap.jobs { j.stop(); },
                Some(i) => { self.cap.vals[i] = SETTINGS[i].default; self.cap_keep_order(i); }
                None => { if let Some(ch) = self.cap_cur() { self.cap.on.remove(&ch); } }
            },
            Act::Hear if !repeat => if let Some(&ch) = self.cap_chosen().first() {
                // every instrument picked, together, as the capture plays them
                let (note, vel) = self.cap_hear_note();
                let chs = self.cap_chosen();
                self.player.latch_keys(&chs, note, vel, now);
                self.snd.note = Some((ch, note));
            },
            Act::Back => self.go_to(Area::Pattern),
            _ => {}
        }
    }

    /// What ENTER plays from the cursor: FROM / TO that note, SOFTEST / LOUDEST at that velocity, else the middle of
    /// the range at the loudest.
    pub fn cap_hear_note(&self) -> (u8, u8) {
        let s = self.cap_spec();
        let g = |k| crate::capture::get(&self.cap.vals, k) as u8;
        let mid = s.notes.get(s.notes.len() / 2).copied().unwrap_or(60);
        match self.cap.param.map(|i| SETTINGS.get(i).map_or("", |p| p.key)) {
            Some("from") => (g("from"), g("vel_hi")),
            Some("to") => (g("to"), g("vel_hi")),
            Some("vel_lo") => (mid, g("vel_lo")),
            Some("vel_hi") => (mid, g("vel_hi")),
            _ => (mid, *s.vels.last().unwrap_or(&100)),
        }
    }

    /// FROM never above TO, SOFTEST never above LOUDEST: the other one follows a setting changed past it.
    fn cap_keep_order(&mut self, i: usize) {
        let pos = |k: &str| SETTINGS.iter().position(|p| p.key == k).unwrap();
        for (a, b) in [("from", "to"), ("vel_lo", "vel_hi")] {
            let (ia, ib) = (pos(a), pos(b));
            if self.cap.vals[ia] > self.cap.vals[ib] {
                if i == ia { self.cap.vals[ib] = self.cap.vals[ia]; } else if i == ib { self.cap.vals[ia] = self.cap.vals[ib]; }
            }
        }
    }

    /// The SAMPLE page moves on its own while a capture is under way.
    pub(super) fn cap_moves(&self) -> bool {
        if self.focus != Focus::Capture || self.help.open { return false; }
        let over = self.cap.jobs.iter().filter(|j| j.over()).count();
        over < self.cap.jobs.len() || over != self.cap.over_drawn.get()
    }
}
