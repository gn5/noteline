//! Audio Unit effects on the SOUNDS page (2026-11-27). The list shows each instrument's effects under it (the master's
//! too) and, under the cursor's instrument, a row that adds one (D + arrows: the effects installed, in turn). → on an
//! effect opens its own page: its face (`aufx`), the plugin's window drawn in the tracker's style, every control edited
//! there as a built-in sound's settings are (arrows between controls, D + arrows change, BKSP back to the preset's, D
//! tapped flips a switch or opens the plugin's own window); ↓ past the face (or U / P) its settings page, all of them in
//! columns; ← past the left edge back to the list.

use super::*;
use crate::aufx::{self, Kind, What};

/// Rows a column of the settings page holds.
pub const PLUG_ROWS: usize = 17;

impl App {
    /// A channel's effects: their places in its chain (its instrument, first, is not one).
    pub fn au_fx_slots(&self, ch: u8) -> Vec<usize> {
        self.chain(ch).map_or(vec![], |c| c.iter().enumerate().filter(|(_, p)| !p.is_instrument()).map(|(i, _)| i).collect())
    }
    /// Whether effects can go on channel `ch` (the master: `MASTER_CH`): Audio Units are installed, and an Audio Unit
    /// instrument or a built-in sound plays there.
    pub fn takes_fx(&self, ch: u8) -> bool {
        self.shell.sound_on && !self.shell.au_effects.is_empty()
            && (ch == MASTER_CH || self.chain(ch).and_then(|c| c.first()).is_some_and(|p| p.is_instrument()) || rig_of(ch).is_some_and(|k| self.rigs[k].own.on) || self.channel_sounds(ch))
    }
    /// The SOUNDS list: (instrument, None) for each, (instrument, Some(place)) for its effects, and under the cursor's
    /// instrument (instrument, Some(`ADD_FX`)).
    pub fn snd_rows(&self) -> Vec<(usize, Option<usize>)> {
        let mut out = vec![];
        for (i, (ch, _)) in crate::sound::instruments(&self.song).iter().enumerate() {
            out.push((i, None));
            out.extend(self.au_fx_slots(*ch).into_iter().map(|s| (i, Some(s))));
            if i == self.snd.inst && self.takes_fx(*ch) { out.push((i, Some(ADD_FX))); }
        }
        out
    }
    /// The effect under the cursor: (channel, its place in the chain).
    pub fn plug_here(&self) -> Option<(u8, usize)> {
        let s = self.snd.plug.filter(|s| *s != ADD_FX)?;
        let (ch, _, _) = self.snd_current();
        self.chain(ch).and_then(|c| c.get(s)).filter(|p| !p.is_instrument())?;
        Some((ch, s))
    }
    /// ↑↓ on the list: row to row (an instrument, its effects, the add row).
    pub(super) fn snd_list_move(&mut self, dy: i32) {
        if self.rig_here().is_some() { return self.rig_list_move(dy); }
        let rows = self.snd_rows();
        let at = rows.iter().position(|r| *r == (self.snd.inst, self.snd.plug)).unwrap_or(0);
        let (i, p) = rows[(at as i32 + dy).clamp(0, rows.len() as i32 - 1) as usize];
        if (i, p) == (self.snd.inst, self.snd.plug) { return; }
        (self.snd.inst, self.snd.plug) = (i, p);
        self.snd.param = None; self.snd.flow = None; self.snd.via = None; self.snd.test_at = None;
        self.snd.fx_at = 0; self.snd.fx_list = false;
    }

    /// An effect's face placed against what the plugin has (empty: no face, or the plugin not loaded yet).
    pub fn plug_spots(&self, ch: u8, slot: usize) -> Vec<aufx::Spot> {
        let Some(plug) = self.chain(ch).and_then(|c| c.get(slot)) else { return vec![] };
        let (Some(face), Some(info)) = (aufx::face(&plug.id), self.shell.au_info.get(&plug.id)) else { return vec![] };
        aufx::spots(face, info, &|i| self.au_value(ch, slot, i))
    }
    /// An effect's settings page: ON, PRESET, then its settings (those its face doesn't hide).
    pub fn plug_rows(&self, ch: u8, slot: usize) -> Vec<What> {
        let Some(plug) = self.chain(ch).and_then(|c| c.get(slot)) else { return vec![] };
        let mut out = vec![What::On, What::Preset];
        if let Some(info) = self.shell.au_info.get(&plug.id) {
            out.extend(aufx::settings(aufx::face(&plug.id), info, &|i| self.au_value(ch, slot, i)).into_iter().map(What::Param));
        }
        out
    }
    /// A Valhalla's one page (`aufx::Face::one_page`): its settings in groups (None: another effect, or not loaded yet).
    pub fn plug_panel(&self, ch: u8, slot: usize) -> Option<Vec<aufx::Group>> {
        let plug = self.chain(ch).and_then(|c| c.get(slot))?;
        let face = aufx::face(&plug.id).filter(|f| f.one_page())?;
        let info = self.shell.au_info.get(&plug.id)?;
        let val = |i| self.au_value(ch, slot, i);
        Some(aufx::panel(face, info, &aufx::spots(face, info, &val), &aufx::settings(Some(face), info, &val)))
    }
    /// The control the cursor is on, on an effect's page: what it edits and the control it is on the face (None: a
    /// row of the settings page, a list's or a knob's).
    pub fn plug_cur(&self, ch: u8, slot: usize) -> (What, Option<Kind>) {
        if let Some(gs) = self.plug_panel(ch, slot) {
            let items: Vec<&aufx::Item> = gs.iter().flat_map(|g| &g.items).collect();
            return items.get(self.snd.fx_at.min(items.len().saturating_sub(1))).map_or((What::Nothing, None), |i| (i.what, Some(i.kind)));
        }
        let spots = self.plug_spots(ch, slot);
        if !spots.is_empty() && !self.snd.fx_list { let s = &spots[self.snd.fx_at.min(spots.len() - 1)]; return (s.what, Some(s.kind)); }
        let what = self.plug_rows(ch, slot).get(self.snd.fx_at).copied().unwrap_or(What::Nothing);
        let kind = match what { What::Param(pi) => self.chain(ch).and_then(|c| c.get(slot)).and_then(|p| self.shell.au_info.get(&p.id))
            .and_then(|i| i.params.get(pi)).filter(|p| p.is_list()).map(|_| Kind::Leds(&[])), _ => None };
        (what, kind)
    }
    /// Where the cursor lands on an effect's page: its first knob (the one page's, the face's), else its first control.
    fn plug_enter(&mut self, ch: u8, slot: usize) {
        self.snd.param = Some(0);
        if let Some(gs) = self.plug_panel(ch, slot) {
            let items: Vec<&aufx::Item> = gs.iter().flat_map(|g| &g.items).collect();
            self.snd.fx_list = false;
            self.snd.fx_at = items.iter().position(|i| i.kind == Kind::Knob).unwrap_or(0);
            return;
        }
        let spots = self.plug_spots(ch, slot);
        self.snd.fx_list = spots.is_empty();
        self.snd.fx_at = if spots.is_empty() { 0 } else { self.plug_first(&spots) };
    }
    /// What a setting of an effect reads now: as its face says, else as the plugin says (when what it said is for this
    /// value), else its list's name or a share of its range.
    pub fn au_display(&self, ch: u8, slot: usize, pi: usize) -> String {
        let Some(plug) = self.chain(ch).and_then(|c| c.get(slot)) else { return String::new() };
        let Some(p) = self.shell.au_info.get(&plug.id).and_then(|i| i.params.get(pi)) else { return String::new() };
        let v = self.au_value(ch, slot, pi);
        let live = self.shell.au_values.get(&(ch, slot)).and_then(|x| x.get(pi)).copied();
        let said = self.shell.au_texts.get(&(ch, slot)).and_then(|t| t.get(pi)).filter(|_| live.is_some_and(|l| (l - v).abs() < 1e-6));
        aufx::shown(aufx::face(&plug.id), p, v, said.map(String::as_str))
    }
    /// A plugin's preset as the page names it.
    pub fn au_preset_name(&self, ch: u8, slot: usize) -> String {
        let Some(plug) = self.chain(ch).and_then(|c| c.get(slot)) else { return String::new() };
        if !plug.file.is_empty() {
            // a preset file: its name, "*" once a setting is changed from it
            let name = plug.file.rsplit('/').next().unwrap_or(&plug.file).to_string();
            let changed = self.plug_file_at(ch, slot).zip(self.shell.au_files.get(&plug.id)).is_some_and(|(k, files)| {
                let info = self.shell.au_info.get(&plug.id);
                files[k].values.iter().filter(|(n, _)| !plug.locks.contains(n)).any(|(n, v)| {
                    let Some(i) = info.and_then(|i| i.params.iter().position(|p| p.name == *n)) else { return false };
                    let p = &info.unwrap().params[i];
                    (self.au_value(ch, slot, i) - (p.min + v * (p.max - p.min))).abs() > 1e-4 * (p.max - p.min).abs().max(1e-6)
                })
            });
            return if changed { format!("{name} *") } else { name };
        }
        let presets = self.shell.au_info.get(&plug.id).map_or(&[][..], |i| &i.presets[..]);
        plug.preset.and_then(|n| presets.iter().find(|(k, _)| *k == n)).map_or_else(
            || if !plug.called.is_empty() { if plug.called.ends_with(" *") || plug.params.iter().all(|(k, _)| plug.locks.contains(k)) { plug.called.clone() } else { format!("{} *", plug.called) } } else if !plug.state.is_empty() { "as saved".into() } else if presets.is_empty() { "—".into() } else { "its own".into() },
            |(_, n)| n.clone())
    }

    /// The plugin's preset files (Valhalla's), if it keeps any.
    pub fn plug_files(&self, ch: u8, slot: usize) -> Option<std::sync::Arc<Vec<aufx::files::FilePreset>>> {
        let plug = self.chain(ch)?.get(slot)?;
        self.shell.au_files.get(&plug.id).filter(|f| !f.is_empty()).cloned()
    }
    /// Which of them the effect plays (None: none, or one this Mac doesn't have).
    pub fn plug_file_at(&self, ch: u8, slot: usize) -> Option<usize> {
        let plug = self.chain(ch)?.get(slot)?;
        if plug.file.is_empty() { return None; }
        self.shell.au_files.get(&plug.id)?.iter().position(|f| f.path == plug.file)
    }
    /// Put preset file `k` on the effect: every setting it has (from 0..1 of each range), the song keeping its name.
    pub fn plug_choose_file(&mut self, ch: u8, slot: usize, k: usize) {
        let Some(files) = self.plug_files(ch, slot) else { return };
        let Some(f) = files.get(k) else { return };
        let Some(id) = self.chain(ch).and_then(|c| c.get(slot)).map(|p| p.id.clone()) else { return };
        let info = self.shell.au_info.get(&id);
        let params: Vec<(String, f32)> = f.values.iter().filter_map(|(n, v)| match info {
            Some(i) => i.params.iter().find(|p| p.name == *n).map(|p| (n.clone(), p.min + v.clamp(0.0, 1.0) * (p.max - p.min))),
            None => Some((n.clone(), *v)),
        }).collect();
        let kept = self.plug_kept(ch, slot);
        let Some(plug) = self.chain_mut(ch).and_then(|c| c.get_mut(slot)) else { return };
        plug.params = params;
        plug.file = f.path.clone();
        plug.preset = None;
        plug.state.clear(); plug.called.clear();
        self.plug_keep(ch, slot, kept);                   // the locked settings stay as they were
    }
    /// D + arrows on PRESET with preset files: ↑↓ the next / previous in order, ←→ the next / previous group's first.
    fn plug_step_file(&mut self, ch: u8, slot: usize, dx: i32, dy: i32) {
        let Some(files) = self.plug_files(ch, slot) else { return };
        let n = files.len() as i32;
        let at = self.plug_file_at(ch, slot).map_or(-1, |k| k as i32);
        let to = if dx == 0 {
            (at - dy.signum()).clamp(0, n - 1)
        } else {
            // as the built-in presets' subgroups: the previous / next group's first
            let tabs = aufx::files::tabs(&files);
            let gi = if at < 0 { -1 } else { tabs.iter().position(|t| *t == files[at as usize].tab).map_or(0, |g| g as i32) };
            let g = (gi + dx.signum()).clamp(0, tabs.len() as i32 - 1) as usize;
            files.iter().position(|f| f.tab == tabs[g]).map_or(at, |k| k as i32)
        };
        if to != at { self.plug_choose_file(ch, slot, to as usize); }
    }
    /// Whether setting `pi` of an effect / instrument is locked (another preset leaves it as it is).
    pub fn plug_locked(&self, ch: u8, slot: usize, pi: usize) -> bool {
        let Some(plug) = self.chain(ch).and_then(|c| c.get(slot)) else { return false };
        if plug.locks.is_empty() { return false; }
        self.shell.au_info.get(&plug.id).and_then(|i| i.params.get(pi)).is_some_and(|p| plug.locks.contains(&p.name))
    }
    /// A (pad: LB) tapped on a setting: locked, or no longer.
    pub(super) fn plug_lock(&mut self, ch: u8, slot: usize, pi: usize) {
        let Some(name) = self.chain(ch).and_then(|c| c.get(slot)).and_then(|p| self.shell.au_info.get(&p.id)).and_then(|i| i.params.get(pi)).map(|p| p.name.clone()) else { return };
        let Some(plug) = self.chain_mut(ch).and_then(|c| c.get_mut(slot)) else { return };
        match plug.locks.iter().position(|k| *k == name) { Some(i) => { plug.locks.remove(i); } None => plug.locks.push(name) }
    }
    /// The locked settings' values as they are now, before another preset comes in (`plug_keep` puts them back over it).
    pub(super) fn plug_kept(&self, ch: u8, slot: usize) -> Vec<(String, f32)> {
        let Some(plug) = self.chain(ch).and_then(|c| c.get(slot)) else { return vec![] };
        let info = self.shell.au_info.get(&plug.id);
        plug.locks.iter().filter_map(|n| match info.and_then(|i| i.params.iter().position(|p| p.name == *n)) {
            Some(i) => Some((n.clone(), self.au_value(ch, slot, i))),
            None => plug.params.iter().find(|(k, _)| k == n).cloned(),
        }).collect()
    }
    pub(super) fn plug_keep(&mut self, ch: u8, slot: usize, kept: Vec<(String, f32)>) {
        for (n, v) in kept { self.au_set(ch, slot, &n, v); }
    }
    /// BKSP on a setting: the preset's again. A preset file's values are kept in the song, so its value is written; else the
    /// song lets go of it and the plugin puts back what its preset (or saved state) has.
    pub(super) fn au_back(&mut self, ch: u8, slot: usize, name: &str) {
        let Some(plug) = self.chain(ch).and_then(|c| c.get(slot)) else { return };
        let of_file = self.plug_file_at(ch, slot).filter(|_| plug.state.is_empty()).zip(self.shell.au_files.get(&plug.id)).and_then(|(k, f)| {
            let v = f[k].values.iter().find(|(n, _)| n == name)?.1.clamp(0.0, 1.0);
            let p = self.shell.au_info.get(&plug.id)?.params.iter().find(|p| p.name == name)?;
            Some(p.min + v * (p.max - p.min))
        });
        if let Some(v) = of_file { return self.au_set(ch, slot, name, v); }
        if let Some(plug) = self.chain_mut(ch).and_then(|c| c.get_mut(slot)) { plug.params.retain(|(k, _)| k != name); }
    }
    pub(super) fn au_set(&mut self, ch: u8, slot: usize, name: &str, v: f32) {
        let Some(plug) = self.chain_mut(ch).and_then(|c| c.get_mut(slot)) else { return };
        match plug.params.iter_mut().find(|(k, _)| k == name) { Some(e) => e.1 = v, None => plug.params.push((name.to_string(), v)) }
    }
    /// D + arrows on a control: its setting a step (`aufx::step`), the preset the previous / next, ON on or off.
    fn plug_edit(&mut self, ch: u8, slot: usize, what: What, dx: i32, dy: i32) {
        let up = if dx != 0 { dx } else { -dy };
        let Some(id) = self.chain(ch).and_then(|c| c.get(slot)).map(|p| p.id.clone()) else { return };
        match what {
            What::On | What::Bypass => {
                let on = (up > 0) == (what == What::On);
                if let Some(p) = self.chain_mut(ch).and_then(|c| c.get_mut(slot)) { p.bypass = !on; }
            }
            What::Preset if self.plug_files(ch, slot).is_some() => self.plug_step_file(ch, slot, dx, dy),
            What::Preset => {
                let Some(presets) = self.shell.au_info.get(&id).map(|i| i.presets.clone()).filter(|p| !p.is_empty()) else { return };
                let kept = self.plug_kept(ch, slot);
                let Some(plug) = self.chain_mut(ch).and_then(|c| c.get_mut(slot)) else { return };
                let at = plug.preset.and_then(|n| presets.iter().position(|(k, _)| *k == n)).map_or(-1, |i| i as i32);
                let to = Some(presets[(at + up.signum()).clamp(0, presets.len() as i32 - 1) as usize].0);
                if to == plug.preset { return; }
                plug.preset = to;
                plug.params.clear();                              // a new preset: its own settings, but the locked ones
                plug.state.clear(); plug.called.clear();
                self.plug_keep(ch, slot, kept);
            }
            What::Param(pi) => {
                let Some(p) = self.shell.au_info.get(&id).and_then(|i| i.params.get(pi)).cloned() else { return };
                let v = aufx::step(aufx::face(&id), &p, self.au_value(ch, slot, pi), dx, dy);
                self.au_set(ch, slot, &p.name, v);
            }
            What::Nothing => {}
        }
    }
    /// D tapped on a control that switches (a button, a lever, lights, a footswitch, a list in a pill, ON): its next
    /// choice, round; anything else opens the plugin's own window.
    fn plug_flip(&mut self, ch: u8, slot: usize, what: What, kind: Option<Kind>) {
        let Some(id) = self.chain(ch).and_then(|c| c.get(slot)).map(|p| p.id.clone()) else { return };
        match what {
            What::On | What::Bypass => if let Some(p) = self.chain_mut(ch).and_then(|c| c.get_mut(slot)) { p.bypass = !p.bypass; },
            What::Param(pi) if matches!(kind, Some(Kind::Toggle(_) | Kind::Lever(_) | Kind::Leds(_) | Kind::Foot | Kind::Pill(_) | Kind::Dial)) => {
                let Some(p) = self.shell.au_info.get(&id).and_then(|i| i.params.get(pi)).cloned() else { return };
                let face = aufx::face(&id);
                let v = self.au_value(ch, slot, pi);
                let mut nv = aufx::step(face, &p, v, 1, 0);
                if (nv - v).abs() < 1e-6 { nv = aufx::step(face, &p, p.min, 0, 0).min(p.min.max(p.max)).max(p.min.min(p.max)); }   // past the last: the first
                self.au_set(ch, slot, &p.name, nv);
            }
            _ => self.shell.au_window = Some((ch, slot)),
        }
    }
    /// The first control the cursor lands on: the face's first knob (else its first control); the settings page's first row.
    fn plug_first(&self, spots: &[aufx::Spot]) -> usize {
        spots.iter().position(|s| s.editable() && s.kind == Kind::Knob).or_else(|| spots.iter().position(aufx::Spot::editable)).unwrap_or(0)
    }

    /// Keys on an effect's list row or its page (`snd.plug` = Some(place); `snd.param` Some: on its page).
    pub(super) fn plug_key(&mut self, ch: u8, slot: usize, k: Act, repeat: bool, now: f64) {
        if self.snd.param.is_none() { return self.plug_list_key(ch, slot, k, repeat); }
        // a Valhalla: one page, its groups in columns
        if let Some(gs) = self.plug_panel(ch, slot) {
            let n = gs.iter().map(|g| g.items.len()).sum::<usize>();
            self.snd.fx_at = self.snd.fx_at.min(n.saturating_sub(1));
            if let Some((dx, dy)) = dir(k) {
                if self.is_held(Act::Edit) { let (what, _) = self.plug_cur(ch, slot); return self.plug_edit(ch, slot, what, dx, dy); }
                if self.any_held() { return; }
                let (placed, _) = aufx::panel_layout(&gs);
                match aufx::panel_step(&placed, self.snd.fx_at, dx, dy) { Some(i) => self.snd.fx_at = i, None if dx < 0 => self.snd.param = None, None => {} }
                return;
            }
            return self.plug_other_key(ch, slot, k, repeat, now);
        }
        let spots = self.plug_spots(ch, slot);
        let face_on = !spots.is_empty() && !self.snd.fx_list;
        let rows = self.plug_rows(ch, slot);
        if face_on { self.snd.fx_at = self.snd.fx_at.min(spots.len() - 1); } else { self.snd.fx_at = self.snd.fx_at.min(rows.len().saturating_sub(1)); }
        let what = if face_on { spots[self.snd.fx_at].what } else { rows.get(self.snd.fx_at).copied().unwrap_or(What::Nothing) };
        if let Some((dx, dy)) = dir(k) {
            if self.is_held(Act::Edit) { return self.plug_edit(ch, slot, what, dx, dy); }
            if self.any_held() { return; }
            if face_on {
                match aufx::step_to(&spots, self.snd.fx_at, dx, dy) {
                    Some(i) => self.snd.fx_at = i,
                    None if dx < 0 => self.snd.param = None,
                    None if dy > 0 => { self.snd.fx_list = true; self.snd.fx_at = 0; }
                    None => {}
                }
                return;
            }
            let (n, r) = (rows.len() as i32, self.snd.fx_at as i32);
            if dy < 0 && r == 0 {
                if !spots.is_empty() { self.snd.fx_list = false; self.snd.fx_at = self.plug_first(&spots); }
            } else if dy != 0 {
                self.snd.fx_at = (r + dy).clamp(0, (n - 1).max(0)) as usize;
            } else if dx < 0 && r < PLUG_ROWS as i32 {
                self.snd.param = None;
            } else {
                let to = r + dx * PLUG_ROWS as i32;
                if to >= 0 && to < n { self.snd.fx_at = to as usize; } else if dx > 0 && r / PLUG_ROWS as i32 + 1 < (n + PLUG_ROWS as i32 - 1) / PLUG_ROWS as i32 { self.snd.fx_at = n as usize - 1; }
            }
            return;
        }
        self.plug_other_key(ch, slot, k, repeat, now)
    }
    /// An effect's page, a key that isn't an arrow: BKSP the preset's value, ENTER the test note, ESC back.
    fn plug_other_key(&mut self, ch: u8, slot: usize, k: Act, repeat: bool, now: f64) {
        let (what, _) = self.plug_cur(ch, slot);
        let k = if k == Act::Edit && self.is_held(Act::Velocity) { Act::Delete } else { k };
        match k {
            Act::Delete if !repeat => if let What::Param(pi) = what {
                let name = self.chain(ch).and_then(|c| c.get(slot)).and_then(|p| self.shell.au_info.get(&p.id)).and_then(|i| i.params.get(pi)).map(|p| p.name.clone());
                if let Some(name) = name { self.au_back(ch, slot, &name); }
            },
            Act::Link if !repeat => if let What::Param(pi) = what { self.plug_lock(ch, slot, pi) },
            Act::Hear if !repeat => self.plug_hear(ch, now),
            Act::Back => self.go_to(Area::Pattern),
            _ => {}
        }
    }
    /// ENTER on an effect: the instrument's test note (or the pattern's row, as the TEST line says).
    fn plug_hear(&mut self, ch: u8, now: f64) {
        if let Some(k) = rig_of(ch) { return self.rig_hear(k); }
        if ch >= 16 { return; }
        let (_, name, params) = self.snd_current();
        let auto = if name == crate::sound::AU { Some(60) } else { snd_auto_note(params, None) };
        self.hear_test(ch, auto, now);
    }
    /// On the list, an effect's row or the add row: D + arrows put in an effect / the next one installed in its place,
    /// BKSP takes it out, → opens its page.
    fn plug_list_key(&mut self, ch: u8, slot: usize, k: Act, repeat: bool) {
        if let Some((dx, dy)) = dir(k) {
            // the add row: ←→ (or D + arrows, the list shown) choose among the installed effects; D puts it in
            if slot == ADD_FX && (dx != 0 || self.is_held(Act::Edit)) {
                let n = self.shell.au_effects.len();
                if n == 0 || self.any_held() && !self.is_held(Act::Edit) { return; }
                let up = if dx != 0 { dx } else { -dy };
                self.snd.fx_pick = (self.snd.fx_pick.min(n - 1) as i32 + up.signum()).rem_euclid(n as i32) as usize;
                if self.is_held(Act::Edit) { self.snd.fx_picked = true; }
                return;
            }
            if self.is_held(Act::Edit) {
                let up = if dx != 0 { dx } else { -dy };
                let id = self.chain(ch).and_then(|c| c.get(slot)).map(|p| p.id.clone()).unwrap_or_default();
                let n = self.shell.au_effects.len() as i32;
                let at = self.shell.au_effects.iter().position(|(i, _)| *i == id).map_or(0, |i| i as i32);
                let to = (at + up.signum()).clamp(0, n - 1) as usize;
                if to as i32 != at {
                    let (id, name) = self.shell.au_effects[to].clone();
                    self.window_first(ch, slot, false);
                    let new = self.plug_new(ch, &id, &name);
                    if let Some(old) = self.chain_mut(ch).and_then(|c| c.get_mut(slot)).map(|p| std::mem::replace(p, new)) { self.plug_gone(ch, old); }
                }
                return;
            }
            if self.any_held() { return; }
            if dy != 0 { return self.snd_list_move(dy); }
            if dx > 0 && slot != ADD_FX { self.plug_enter(ch, slot); }
            return;
        }
        let k = if k == Act::Edit && self.is_held(Act::Velocity) { Act::Delete } else { k };
        match k {
            Act::Delete if !repeat && slot != ADD_FX => self.remove_fx(ch, slot),
            Act::Back => self.go_to(Area::Pattern),
            _ => {}
        }
    }
    /// Put the `k`th installed effect at the end of channel `ch`'s chain; the cursor goes onto it.
    pub fn add_fx(&mut self, ch: u8, k: usize) {
        let Some((id, name)) = self.shell.au_effects.get(k).cloned() else { return };
        let new = self.plug_new(ch, &id, &name);
        self.window_first(ch, usize::MAX, false);              // (its chain is made again)
        let chain = self.chain_entry(ch);
        chain.push(new);
        self.snd.plug = Some(chain.len() - 1);
    }
    /// D let go on the add row after D + arrows chose an effect: it goes in.
    pub(super) fn plug_picked(&mut self) {
        if !std::mem::take(&mut self.snd.fx_picked) || self.snd.plug != Some(ADD_FX) { return; }
        let (ch, _, _) = self.snd_current();
        if self.takes_fx(ch) { self.add_fx(ch, self.snd.fx_pick); }
    }
    /// The effect the cursor's place in the add row / an effect row stands for, as a popup lists them: (names, current).
    pub fn fx_choices(&self) -> Option<(Vec<String>, usize)> {
        let names: Vec<String> = self.shell.au_effects.iter().map(|(_, n)| n.clone()).collect();
        if names.is_empty() { return None; }
        let cur = match self.snd.plug? {
            ADD_FX => self.snd.fx_pick.min(names.len() - 1),
            s => {
                let (ch, _, _) = self.snd_current();
                let id = &self.chain(ch)?.get(s)?.id;
                self.shell.au_effects.iter().position(|(i, _)| i == id).unwrap_or(0)
            }
        };
        Some((names, cur))
    }
    /// Take effect `slot` out of channel `ch`'s chain; the cursor goes onto the row above.
    pub fn remove_fx(&mut self, ch: u8, slot: usize) {
        let Some(chain) = self.chain_mut(ch) else { return };
        if slot >= chain.len() { return; }
        self.window_first(ch, slot, true);
        let Some(chain) = self.chain_mut(ch) else { return };
        let old = chain.remove(slot);
        self.plug_gone(ch, old);
        let Some(chain) = self.chain_mut(ch) else { return };
        if chain.is_empty() && rig_of(ch).is_none() { self.song.plugins.remove(&ch); }
        let before = self.au_fx_slots(ch).into_iter().rfind(|s| *s < slot);
        self.snd.plug = before;
    }
    /// D tapped with the cursor on an effect: the add row puts the first installed one in; on its page a switch flips;
    /// else the plugin's own window opens (or closes).
    pub(super) fn plug_tap(&mut self, slot: usize) {
        let (ch, _, _) = self.snd_current();
        if slot == ADD_FX { if self.takes_fx(ch) { self.add_fx(ch, self.snd.fx_pick); } return; }
        if self.plug_here().is_none() { return; }
        if self.snd.param.is_none() { self.shell.au_window = Some((ch, slot)); return; }
        let (what, kind) = self.plug_cur(ch, slot);
        self.plug_flip(ch, slot, what, kind);
    }
    /// The effect's meters move: on its page while the rack plays blocks (the last 0.3 s) and it hears something.
    pub(super) fn plug_moves(&self, now: f64) -> bool {
        if self.focus != Focus::Sounds || self.help.open { return false; }
        let Some((ch, slot)) = self.plug_here() else { return false };
        let live = &self.shell.meters.au;
        let blocks = live.blocks.load(std::sync::atomic::Ordering::Relaxed);
        let (seen, at) = self.snd.plug_seen.get();
        let at = if blocks != seen { now } else { at };
        self.snd.plug_seen.set((blocks, at));
        let [i, o, _] = live.get(ch, slot);
        now - at < 0.3 && (i > 1e-4 || o > 1e-4)
    }
}
