//! The EWI and SL88 pages (2026-12-15) and their strips on the MIXER: the rigs they play (`crate::rig`), which belong to the
//! app and not to the song. The list on the left holds the instrument, its effects (with the row that adds one) and the
//! rig's own settings; → goes into a plugin's settings, the same pages as an Audio Unit's on SOUNDS. The page shares
//! `App.snd`'s cursor with SOUNDS: `rig_side` swaps the pages' cursors as the focus goes from one to the other.

use super::*;
use crate::rig::{is_switch, rig_ch, rig_of, KINDS, RIG, RIGS, RIG_PARAMS};
use crate::sound::SoundParam;
use std::sync::atomic::Ordering::Relaxed;

/// The rigs' pages, next to `App.snd` (which holds the cursor of whichever of them, or SOUNDS, is in use).
#[derive(Clone, Debug, Default)]
pub struct RigPage {
    /// on one of the rig's settings (`RIG_PARAMS`); None: on a plugin's row (`snd.plug`)
    pub set: [Option<usize>; RIGS],
    /// whose cursor `snd` has now (0 SOUNDS, 1.. the rigs), and the other pages' cursors meanwhile
    here: usize,
    kept: [SndCur; RIGS + 1],
    /// plugins taken out (another one picked, BKSP) since the app opened, as they were set: picked again, each comes back so
    /// (undo leaves the rigs alone)
    gone: Vec<(usize, Plug)>,
    /// the rig whose test note ENTER holds
    test: Option<usize>,
    /// messages and time when they last changed (a page moves while its instrument plays)
    seen: std::cell::Cell<(u32, f64)>,
}
/// What of `SndPage` is a cursor of the page it is on.
#[derive(Clone, Debug, Default)]
struct SndCur { param: Option<usize>, via: Option<usize>, au: (usize, usize), flow: Option<usize>, test_at: Option<usize>, plug: Option<usize>, fx_at: usize, fx_list: bool, browse: Option<Browse> }

/// A row of a rig page's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RigRow { Inst, Fx(usize), Add, Set(usize) }

/// The test note's velocity (and breath).
const TEST_VEL: u8 = 100;

impl App {
    /// The Audio Units of channel `ch`: the song's, or a rig's (`rig_ch`).
    pub fn chain(&self, ch: u8) -> Option<&Vec<Plug>> { match rig_of(ch) { Some(k) => Some(&self.rigs[k].chain), None => self.song.plugins.get(&ch) } }
    pub fn chain_mut(&mut self, ch: u8) -> Option<&mut Vec<Plug>> { match rig_of(ch) { Some(k) => Some(&mut self.rigs[k].chain), None => self.song.plugins.get_mut(&ch) } }
    pub(super) fn chain_entry(&mut self, ch: u8) -> &mut Vec<Plug> { match rig_of(ch) { Some(k) => &mut self.rigs[k].chain, None => self.song.plugins.entry(ch).or_default() } }
    /// The rigs as the shell read them (their files, when the app opens), and what it shares with them.
    pub fn set_rigs(&mut self, rigs: [crate::rig::Rig; RIGS]) {
        self.shell.rigs = rigs.iter().map(crate::rig::RigIn::new).collect();
        self.rigs = rigs;
    }
    /// The audio side told what the rigs' settings are.
    pub(super) fn rigs_follow(&mut self) {
        for (r, rig) in self.shell.rigs.iter().zip(&self.rigs) { r.follow(rig); }
        // one switched off with a plugin's window open: the window closes first, so what was changed in it is kept; and none
        // opens while it is off (nothing is loaded)
        let off = |w: Option<(u8, usize)>| w.and_then(|(ch, _)| rig_of(ch)).is_some_and(|k| !self.rigs[k].on);
        if off(self.shell.au_open) { self.shell.au_window = self.shell.au_open; }
        else if off(self.shell.au_window) { self.shell.au_window = None; }
    }
    /// Channel `ch`'s chain is about to change (a plugin in, out, another one): its open window closes first, its changes kept
    /// in the plugin it belongs to (`window_closed`), wherever that goes: `slot` is the place that changes, `out` when what
    /// follows moves up.
    pub(super) fn window_first(&mut self, ch: u8, slot: usize, out: bool) {
        let Some((_, at)) = self.shell.au_open.filter(|(c, _)| *c == ch) else { return };
        self.shell.au_window = self.shell.au_open;
        if at == slot { self.shell.au_open = None; } else if out && at > slot { self.shell.au_open = Some((ch, at - 1)); }
    }
    /// Another song may come now (the files page, the sessions): an open plugin window closes first, so what was changed in it
    /// is in the song it was changed for, not lost (the shell closes it after this key).
    pub(super) fn window_home(&mut self) { if self.shell.au_open.is_some() { self.shell.au_window = self.shell.au_open; } }
    /// A plugin's window closed: the plugin it showed (`id`), to keep what was changed in it; one just taken off a rig too.
    pub fn window_closed(&mut self, ch: u8, id: &str) -> Option<&mut Plug> {
        match self.shell.au_open.take() {
            Some((_, slot)) => self.chain_mut(ch)?.get_mut(slot).filter(|p| p.id == id),
            None => { let k = rig_of(ch)?; self.rig_page.gone.iter_mut().find(|(i, g)| *i == k && g.id == id).map(|(_, p)| p) }
        }
    }
    /// The MIXER's strip under the cursor. The strips of the rigs come and go (an instrument plugged in or out): the cursor
    /// stays on its own.
    pub fn mix_at(&self) -> usize {
        let list = self.mix_list();
        let at = self.mix.inst.min(list.len() - 1);
        match self.mix.on { Some((i, ch)) if i == self.mix.inst && list[at].0 != ch => list.iter().position(|(c, _)| *c == ch).unwrap_or(at), _ => at }
    }
    /// The strip the cursor is on now, kept by its channel (after every key).
    pub(super) fn mix_settle(&mut self) {
        if self.focus != Focus::Mixer { return; }
        self.mix.inst = self.mix_at();
        self.mix.on = self.mix_list().get(self.mix.inst).map(|s| (self.mix.inst, s.0));
    }
    /// A plugin leaves channel `ch`: a rig remembers how it was set.
    pub(super) fn plug_gone(&mut self, ch: u8, p: Plug) {
        let Some(k) = rig_of(ch) else { return };
        self.rig_page.gone.retain(|(i, g)| (*i, &g.id) != (k, &p.id));
        self.rig_page.gone.push((k, p));
    }
    /// A plugin for channel `ch`: as it comes, or on a rig as it was when it was taken out.
    pub(super) fn plug_new(&mut self, ch: u8, id: &str, name: &str) -> Plug {
        match self.rig_page.gone.iter().position(|(k, g)| Some(*k) == rig_of(ch) && g.id == id) { Some(i) => self.rig_page.gone.remove(i).1, None => Plug::new(id, name) }
    }
    /// The rig whose page this is.
    pub fn rig_here(&self) -> Option<usize> { if let Focus::Rig(k) = self.focus { Some(k as usize) } else { None } }
    /// Rig `k`'s plugins, when they are to be loaded: switched on, with an instrument, and wanted (`RigIn::wanted`).
    pub fn rig_chain(&self, k: usize) -> Option<&Vec<Plug>> {
        let r = &self.rigs[k];
        self.shell.rigs.get(k).filter(|e| r.on && r.has_instrument() && e.wanted.load(Relaxed)).map(|_| &r.chain)
    }

    /// SOUNDS and the rigs' pages each keep their cursor: swapped when the focus went from one to another.
    pub(super) fn rig_side(&mut self) {
        // (anywhere else SOUNDS' stays in `snd`: the page map goes by it)
        let to = self.rig_here().map_or(0, |k| k + 1);
        let from = self.rig_page.here;
        if to == from { return; }
        self.rig_page.here = to;
        for i in [from, to] {                                  // out into its place, then the other's in
            use std::mem::swap;
            let (s, o) = (&mut self.snd, &mut self.rig_page.kept[i]);
            swap(&mut s.param, &mut o.param); swap(&mut s.via, &mut o.via); swap(&mut s.au, &mut o.au); swap(&mut s.flow, &mut o.flow);
            swap(&mut s.test_at, &mut o.test_at); swap(&mut s.plug, &mut o.plug); swap(&mut s.fx_at, &mut o.fx_at); swap(&mut s.fx_list, &mut o.fx_list); swap(&mut s.browse, &mut o.browse);
        }
        if let Some(e) = to.checked_sub(1).and_then(|k| self.shell.rigs.get(k)) { e.wanted.store(true, Relaxed); }
    }
    fn rig(&self) -> &crate::rig::Rig { &self.rigs[self.rig_here().unwrap_or(0)] }
    fn rig_mut(&mut self) -> &mut crate::rig::Rig { let k = self.rig_here().unwrap_or(0); &mut self.rigs[k] }

    /// The list's rows: the instrument, its effects (and the row that adds one), the settings.
    pub fn rig_rows(&self) -> Vec<RigRow> {
        let ch = rig_ch(self.rig_here().unwrap_or(0));
        let mut v = vec![RigRow::Inst];
        v.extend(self.au_fx_slots(ch).into_iter().map(RigRow::Fx));
        if self.takes_fx(ch) { v.push(RigRow::Add); }
        v.extend((0..RIG_PARAMS.len()).map(RigRow::Set));
        v
    }
    /// The row the cursor is on (inside a plugin's settings: that plugin's).
    pub fn rig_row(&self) -> RigRow {
        match (self.rig_page.set[self.rig_here().unwrap_or(0)], self.snd.plug) { (Some(i), _) => RigRow::Set(i), (_, None) => RigRow::Inst, (_, Some(ADD_FX)) => RigRow::Add, (_, Some(s)) => RigRow::Fx(s) }
    }
    pub(super) fn rig_list_move(&mut self, dy: i32) {
        let rows = self.rig_rows();
        let at = rows.iter().position(|r| *r == self.rig_row()).unwrap_or(0) as i32;
        let to = rows[(at + dy).clamp(0, rows.len() as i32 - 1) as usize];
        if to == self.rig_row() { return; }
        (self.rig_page.set[self.rig_here().unwrap_or(0)], self.snd.plug) = match to { RigRow::Inst => (None, None), RigRow::Fx(s) => (None, Some(s)), RigRow::Add => (None, Some(ADD_FX)), RigRow::Set(i) => (Some(i), None) };
        self.snd.param = None; self.snd.fx_at = 0; self.snd.fx_list = false;
    }
    /// The instrument's choices as the popup lists them: none, then the Audio Unit instruments; and which it is.
    pub fn rig_choices(&self) -> (Vec<String>, usize) {
        let id = self.rig().chain.first().filter(|p| p.is_instrument()).map(|p| p.id.as_str());
        let mut v = vec!["none".to_string()];
        v.extend(self.shell.au_instruments.iter().map(|(_, n)| n.clone()));
        (v, id.and_then(|id| self.shell.au_instruments.iter().position(|(i, _)| i == id)).map_or(0, |i| i + 1))
    }
    /// Another instrument in front of the effects (0: none).
    fn rig_pick(&mut self, to: usize) {
        let (names, at) = self.rig_choices();
        // (an instrument not installed here counts as none in the list, but BKSP takes it out)
        if to == at && (to > 0 || !self.rig().has_instrument()) || to >= names.len() { return; }
        let ch = rig_ch(self.rig_here().unwrap_or(0));
        // (one in front of the effects, or none: they keep their places unless the instrument comes or goes)
        self.window_first(ch, 0, to == 0);
        if self.rig().has_instrument() { let old = self.rig_mut().chain.remove(0); self.plug_gone(ch, old); }
        if let Some((id, name)) = to.checked_sub(1).and_then(|k| self.shell.au_instruments.get(k)).cloned() { let p = self.plug_new(ch, &id, &name); self.rig_mut().chain.insert(0, p); }
    }

    /// Keys on a rig's page (D tapped: `rig_tap`).
    pub(super) fn rig_key(&mut self, k: Act, repeat: bool, now: f64) {
        let me = self.rig_here().unwrap_or(0);
        let ch = rig_ch(me);
        // an effect taken out under the cursor: back on the instrument
        if self.snd.plug.is_some_and(|s| s != ADD_FX) && self.plug_here().is_none() || self.snd.plug == Some(ADD_FX) && !self.takes_fx(ch) { self.snd.plug = None; self.snd.param = None; }
        let row = self.rig_row();
        match row {
            RigRow::Fx(s) => return self.plug_key(ch, s, k, repeat, now),
            RigRow::Add => return self.plug_key(ch, ADD_FX, k, repeat, now),
            RigRow::Inst if self.snd.param.is_some() => return self.au_key(ch, 1, k, repeat, now),
            _ => {}
        }
        if let Some((dx, dy)) = dir(k) {
            if self.is_held(Act::Edit) {
                match row {
                    RigRow::Set(i) => self.rig_nudge(&RIG_PARAMS[i], dx, dy),
                    _ => { let (names, at) = self.rig_choices(); self.rig_pick((at as i32 + if dx != 0 { dx } else { -dy }).clamp(0, names.len() as i32 - 1) as usize); }
                }
                return;
            }
            if self.any_held() { return; }
            if dy != 0 { return self.rig_list_move(dy); }
            if dx > 0 && row == RigRow::Inst && self.rig().has_instrument() { self.snd.param = Some(0); self.snd.au = (0, 0); }
            return;
        }
        let k = if k == Act::Edit && self.is_held(Act::Velocity) { Act::Delete } else { k };
        match k {
            Act::Delete if !repeat => match row { RigRow::Set(i) => self.rig_mut().set(RIG_PARAMS[i].key, RIG_PARAMS[i].default), _ => self.rig_pick(0) },
            Act::Hear if !repeat => self.rig_hear(me),
            Act::Back => self.go_to(Area::Pattern),
            _ => {}
        }
    }
    fn rig_nudge(&mut self, p: &SoundParam, dx: i32, dy: i32) {
        let up = if dx != 0 { dx } else { -dy * if p.key == "transpose" { 12 } else { 10 } };
        let v = p.nudge(self.rig().get(p.key), up);
        self.rig_mut().set(p.key, v);
    }
    /// D tapped on a rig's page: a plugin's window (or its switch), a setting's switch.
    pub(super) fn rig_tap(&mut self) {
        match self.rig_row() {
            RigRow::Set(i) => if is_switch(RIG_PARAMS[i].key) { self.rig_mut().flip(RIG_PARAMS[i].key); },
            // (switched off: it isn't loaded, there is no window)
            RigRow::Inst => if self.rig().has_instrument() && self.rig().on { self.shell.au_window = Some((rig_ch(self.rig_here().unwrap_or(0)), 0)); },
            RigRow::Fx(s) => self.plug_tap(s),
            RigRow::Add => self.plug_tap(ADD_FX),
        }
    }
    /// ENTER: a test note on rig `k` (breath behind it, for the EWI: CC 2 and aftertouch), until ENTER goes up.
    pub(super) fn rig_hear(&mut self, k: usize) {
        let Some(e) = self.shell.rigs.get(k).cloned() else { return };
        self.rig_hear_off();                                   // (one still held on the other page)
        self.rigs_follow();
        e.wanted.store(true, Relaxed);
        if KINDS[k].wind { for m in [[0xB0, 2, TEST_VEL], [0xD0, TEST_VEL, 0]] { e.play(m); } }
        e.play([0x90, KINDS[k].test, TEST_VEL]);
        self.rig_page.test = Some(k);
    }
    pub(super) fn rig_hear_off(&mut self) {
        let Some(k) = self.rig_page.test.take() else { return };
        let Some(e) = self.shell.rigs.get(k) else { return };
        e.play([0x80, KINDS[k].test, 0]);
        if KINDS[k].wind { for m in [[0xD0, 0, 0], [0xB0, 2, 0]] { e.play(m); } }
    }
    /// A rig's page moves while its instrument plays (and while its sound goes on).
    pub(super) fn rig_moves(&self, now: f64) -> bool {
        let Some(k) = self.rig_here().filter(|_| !self.help.open) else { return false };
        let Some(e) = self.shell.rigs.get(k) else { return false };
        let (n, at) = self.rig_page.seen.get();
        let at = if e.count() != n { now } else { at };
        self.rig_page.seen.set((e.count(), at));
        now - at < 0.3 || crate::sound::meter(&self.shell.meters, rig_ch(k)) > 1e-4
    }

    /// The MIXER's strips: the song's instruments (as on SOUNDS), the rigs set up (or plugged in), the master.
    pub fn mix_list(&self) -> Vec<(u8, &'static str)> {
        let mut v = crate::sound::instruments(&self.song);
        for (k, e) in self.shell.rigs.iter().enumerate() { if !self.rigs[k].chain.is_empty() || e.connected() { v.insert(v.len() - 1, (rig_ch(k), RIG)); } }
        v
    }
    /// The strip of channel `ch`.
    pub(super) fn strip_of(&self, ch: u8) -> Option<usize> { self.mix_list().iter().position(|(c, _)| *c == ch) }
    /// A strip's setting: the song's, or a rig's.
    pub fn strip_value(&self, ch: u8, name: &str, p: &SoundParam) -> f32 { match rig_of(ch) { Some(k) => self.rigs[k].get(p.key), None => crate::sound::value(&self.song, ch, name, p) } }
    pub(super) fn strip_set(&mut self, ch: u8, name: &str, p: &SoundParam, v: f32) { match rig_of(ch) { Some(k) => self.rigs[k].set(p.key, v), None => crate::sound::set_value(&mut self.song, ch, name, p, v) } }
    pub fn strip_muted(&self, ch: u8) -> bool { match rig_of(ch) { Some(k) => self.rigs[k].mute, None => crate::sound::ch_muted(&self.song, ch) } }
    /// A strip's mute or solo on / off (a rig plays beside the song: muted only, a solo in the song leaves it alone).
    pub(super) fn strip_toggle(&mut self, ch: u8, solo: bool) {
        if let Some(k) = rig_of(ch) { if !solo { self.rigs[k].flip("mute"); } }
        else if ch != MASTER_CH { crate::sound::toggle_ch(&mut self.song, ch, solo); }
    }
}
