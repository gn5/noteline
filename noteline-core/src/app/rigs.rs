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
    /// the instrument (its id) D + arrows started from: the ones only passed on the way to the app's own sounds don't take its place
    pub(super) from: Option<Option<Inst>>,
    /// a patch that left with its plugin's window open (rig, patch): what the window changed goes to it as it closes
    shut: Option<(usize, usize)>,
    /// a patch BKSP has just taken out of its place (rig, patch): BKSP again takes it off the list too
    pub drop: Option<(usize, usize)>,
    /// the rig whose test note ENTER holds
    test: Option<usize>,
    /// the browser of the app's own sounds: the setting under them the cursor is on (None: on the sounds), and which phrase ENTER
    /// plays (None: the player's last, else one that suits the sound)
    pub own_at: Option<usize>,
    /// the setting it was on last (the left stick goes back to it)
    pub(super) own_row: usize,
    pub own_phrase: Option<usize>, /** the one going round */ pub own_round: usize,
    /// messages and time when they last changed (a page moves while its instrument plays)
    seen: std::cell::Cell<(u32, f64)>,
}
/// An instrument for a rig: a plugin (id, name), as it comes or was left, or one of the player's own patches.
#[derive(Clone, Debug, PartialEq)]
pub(super) enum Inst { Plug(String, String), Patch(usize) }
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
    /// The rigs as the shell read them (their files, when the app opens), and what it shares with them (after `shell.sound_params`:
    /// the EWI's own sound is made ready here).
    pub fn set_rigs(&mut self, rigs: [crate::rig::Rig; RIGS]) {
        self.shell.rigs = rigs.iter().map(crate::rig::RigIn::new).collect();
        for (e, k) in self.shell.rigs.iter().zip(&crate::rig::KINDS) { e.wind.store(k.wind, std::sync::atomic::Ordering::Relaxed); }
        self.rigs = rigs;
        self.rigs_follow();
    }
    /// The rigs were changed from outside the keys: the engine's side told.
    pub fn rigs_changed(&mut self) { self.rigs_follow(); }
    /// The audio side told what the rigs' settings are.
    pub(super) fn rigs_follow(&mut self) {
        for r in &mut self.rigs { r.keep_patch(); }
        for (r, rig) in self.shell.rigs.iter().zip(&self.rigs) { r.follow(rig); }
        self.own_follow();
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
            None => if let Some((k, p)) = self.rig_page.shut.take().filter(|(k, _)| rig_of(ch) == Some(*k)) { self.rigs[k].patches.get_mut(p).filter(|p| p.id == id) }
                else { let k = rig_of(ch)?; self.rigs[k].gone.iter_mut().find(|g| g.id == id) }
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
        self.rigs[k].gone.retain(|g| g.id != p.id);
        // (one only passed by has nothing to keep; one whose window is still to close may have)
        let open = self.shell.au_open.is_none() && self.shell.au_window.is_some_and(|(c, _)| c == ch);
        if open || p != Plug::new(&p.id, &p.name) { self.rigs[k].gone.push(p); }
    }
    /// A plugin for channel `ch`: as it comes, or on a rig as it was when it was taken out.
    pub(super) fn plug_new(&mut self, ch: u8, id: &str, name: &str) -> Plug {
        let Some(k) = rig_of(ch) else { return Plug::new(id, name) };
        match self.rigs[k].gone.iter().position(|g| g.id == id) { Some(i) => self.rigs[k].gone.remove(i), None => Plug::new(id, name) }
    }
    /// The rig whose page this is.
    pub fn rig_here(&self) -> Option<usize> { if let Focus::Rig(k) = self.focus { Some(k as usize) } else { None } }
    /// Rig `k`'s plugins, when they are to be loaded: switched on, with an instrument, and wanted (`RigIn::wanted`).
    pub fn rig_chain(&self, k: usize) -> Option<&Vec<Plug>> {
        let r = &self.rigs[k];
        self.shell.rigs.get(k).filter(|e| r.on && !r.chain.is_empty() && r.sounds() && e.wanted.load(Relaxed)).map(|_| &r.chain)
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
        // (a line of single notes: not for a piano's chords)
        let wind = KINDS[self.rig_here().unwrap_or(0)].wind;
        v.extend((0..RIG_PARAMS.len()).filter(|i| wind || !crate::rig::wind_only(RIG_PARAMS[*i].key)).map(RigRow::Set));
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
    /// The instrument's choices as the popup lists them: none, the app's own sounds, the player's patches, then the Audio Unit
    /// instruments; and which it is.
    pub fn rig_choices(&self) -> (Vec<String>, usize) {
        let own = self.own_offered();
        let id = self.rig().chain.first().filter(|p| p.is_instrument()).map(|p| p.id.as_str());
        let mut v = vec!["none".to_string()];
        if own { v.push(crate::rig::OWN_NAME.into()); }
        v.extend((0..self.rig().patches.len()).map(|k| self.rig().patch_name(k)));
        let plugs = v.len();
        v.extend(self.shell.au_instruments.iter().map(|(_, n)| n.clone()));
        if self.rig().own.on { return (v, usize::from(own)); }
        if let Some(k) = self.rig().patch { return (v, 1 + usize::from(own) + k); }
        (v, id.and_then(|id| self.shell.au_instruments.iter().position(|(i, _)| i == id)).map_or(0, |i| i + plugs))
    }
    /// Another instrument in front of the effects (0: none).
    fn rig_pick(&mut self, to: usize) {
        let (names, at) = self.rig_choices();
        // (an instrument not installed here counts as none in the list, but BKSP takes it out)
        if to == at && (to > 0 || !self.rig().sounds()) || to >= names.len() { return; }
        if !self.is_held(Act::Edit) { self.rig_page.from = None; }
        let from = self.rig_page.from.clone().unwrap_or_else(|| self.rig_inst());
        self.rig_page.from = Some(from.clone());
        // the app's own: the plugin the arrows started from stays behind it, loaded and as it was set (not one passed on the way),
        // so going back to it is one key
        let own = usize::from(self.own_offered());
        if own == 1 && to == 1 {
            self.rig_mut().own.on = true;
            if from != self.rig_inst() { self.rig_plugin(from); }
            return;
        }
        let was_own = std::mem::take(&mut self.rig_mut().own.on);
        let to = match to.checked_sub(1 + own) {
            None => None,
            Some(k) if k < self.rig().patches.len() => Some(Inst::Patch(k)),
            // back to the plugin behind them, wherever it is in the list
            _ if was_own && self.rig_inst().is_some() => return,
            Some(k) => self.shell.au_instruments.get(k - self.rig().patches.len()).map(|(id, n)| Inst::Plug(id.clone(), n.clone())),
        };
        if to != self.rig_inst() { self.rig_plugin(to); }
    }
    /// The instrument in front of the effects now.
    fn rig_inst(&self) -> Option<Inst> {
        let p = self.rig().chain.first().filter(|p| p.is_instrument())?;
        Some(match self.rig().patch { Some(k) => Inst::Patch(k), None => Inst::Plug(p.id.clone(), p.name.clone()) })
    }
    /// Another instrument, or none.
    fn rig_plugin(&mut self, to: Option<Inst>) {
        let me = self.rig_here().unwrap_or(0);
        let ch = rig_ch(me);
        self.rig_mut().keep_patch();                           // (as it is now)
        let open = self.shell.au_open == Some((ch, 0));
        // (one in front of the effects, or none: they keep their places unless the instrument comes or goes)
        self.window_first(ch, 0, to.is_none());
        if self.rig().has_instrument() {
            let old = self.rig_mut().chain.remove(0);
            match self.rig_mut().patch.take() { Some(k) => if open { self.rig_page.shut = Some((me, k)); }, None => self.plug_gone(ch, old) }
        }
        let new = match to {
            None => return,
            Some(Inst::Patch(k)) => { let Some(p) = self.rig().patches.get(k).cloned() else { return }; self.rig_mut().patch = Some(k); p }
            Some(Inst::Plug(id, name)) => self.plug_new(ch, &id, &name),
        };
        self.rig_mut().chain.insert(0, new);
    }
    /// BKSP on INSTRUMENT: none; again, on a patch of the player's own that was there: off the list as well.
    fn rig_delete(&mut self, was: Option<(usize, usize)>) {
        let me = self.rig_here().unwrap_or(0);
        if let Some((_, k)) = was.filter(|(r, _)| *r == me && !self.rig().sounds()) {
            if k < self.rig().patches.len() { self.rig_mut().patches.remove(k); }
            return;
        }
        let k = self.rig().patch.filter(|_| !self.rig().own.on);
        self.rig_pick(0);
        self.rig_page.drop = k.map(|k| (me, k));
    }

    /// Keys on a rig's page (D tapped: `rig_tap`).
    pub(super) fn rig_key(&mut self, k: Act, repeat: bool, now: f64) {
        let me = self.rig_here().unwrap_or(0);
        let ch = rig_ch(me);
        // an effect taken out under the cursor: back on the instrument
        if self.snd.plug.is_some_and(|s| s != ADD_FX) && self.plug_here().is_none() || self.snd.plug == Some(ADD_FX) && !self.takes_fx(ch) { self.snd.plug = None; self.snd.param = None; }
        let row = self.rig_row();
        // (the key held with edit for BKSP on a controller doesn't count)
        let drop = if k == Act::Velocity { None } else { self.rig_page.drop.take() };
        match row {
            RigRow::Fx(s) => return self.plug_key(ch, s, k, repeat, now),
            RigRow::Add => return self.plug_key(ch, ADD_FX, k, repeat, now),
            RigRow::Inst if self.snd.param.is_some() && self.rig().own.on => return self.own_key(k, repeat, now),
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
            if dx > 0 && row == RigRow::Inst && self.rig().sounds() { self.snd.param = Some(0); self.snd.au = (0, 0); }
            return;
        }
        let k = if k == Act::Edit && self.is_held(Act::Velocity) { Act::Delete } else { k };
        match k {
            Act::Delete if !repeat => match row { RigRow::Set(i) => self.rig_mut().set(RIG_PARAMS[i].key, RIG_PARAMS[i].default), _ => self.rig_delete(drop) },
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
            RigRow::Set(i) => if is_switch(RIG_PARAMS[i].key) || crate::rig::wind_only(RIG_PARAMS[i].key) { self.rig_mut().flip(RIG_PARAMS[i].key); },
            RigRow::Inst if self.rig().own.on => self.own_tap(),
            // (switched off: it isn't loaded, there is no window)
            RigRow::Inst => if self.rig().has_instrument() && self.rig().on { self.shell.au_window = Some((rig_ch(self.rig_here().unwrap_or(0)), 0)); },
            RigRow::Fx(s) => self.plug_tap(s),
            RigRow::Add => self.plug_tap(ADD_FX),
        }
    }
    /// ENTER: a test note on rig `k` (breath behind it, for the EWI: CC 2 and aftertouch), until ENTER goes up.
    pub(super) fn rig_hear(&mut self, k: usize) {
        let Some(e) = self.shell.rigs.get(k).cloned() else { return };
        if e.round() { return e.stop(); }                      // (a phrase going round: ENTER stops it, wherever the cursor is)
        self.rig_hear_off();                                   // (one still held on the other page)
        self.rigs_follow();
        e.wanted.store(true, Relaxed);
        if KINDS[k].wind { for m in [[0xB0, 2, TEST_VEL], [0xD0, TEST_VEL, 0]] { e.say(m); } }
        e.say([0x90, KINDS[k].test, TEST_VEL]);
        self.rig_page.test = Some(k);
    }
    pub(super) fn rig_hear_off(&mut self) {
        let Some(k) = self.rig_page.test.take() else { return };
        let Some(e) = self.shell.rigs.get(k) else { return };
        e.say([0x80, KINDS[k].test, 0]);
        if KINDS[k].wind { for m in [[0xD0, 0, 0], [0xB0, 2, 0]] { e.say(m); } }
    }
    /// A rig's page moves while its instrument plays (and while its sound goes on).
    pub(super) fn rig_moves(&self, now: f64) -> bool {
        let Some(k) = self.rig_here().filter(|_| !self.help.open) else { return false };
        let Some(e) = self.shell.rigs.get(k) else { return false };
        let (n, at) = self.rig_page.seen.get();
        let at = if e.count() != n { now } else { at };
        self.rig_page.seen.set((e.count(), at));
        now - at < 0.3 || e.round() || crate::sound::meter(&self.shell.meters, rig_ch(k)) > 1e-4 && self.meters_move(now)
    }

    /// The MIXER's strips: the song's instruments (as on SOUNDS), the rigs set up (or plugged in), the master.
    pub fn mix_list(&self) -> Vec<(u8, &'static str)> {
        let mut v = crate::sound::instruments(&self.song);
        for (k, e) in self.shell.rigs.iter().enumerate() { if self.rigs[k].own.on || !self.rigs[k].chain.is_empty() || e.connected() { v.insert(v.len() - 1, (rig_ch(k), RIG)); } }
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
