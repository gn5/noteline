use super::*;

impl App {

    /// The tracks page: one row per column (MIDI channel, scale, root) and a "+" row to add one.
    pub(super) fn trk_key(&mut self, k: Act, repeat: bool) {
        if self.trk.view.is_some() { self.views_key(k, repeat); self.trk_scroll(); return; }
        let n = self.song.tracks.len();
        let on_add = self.trk.cur >= n;
        if let Some((dx, dy)) = dir(k) {
            let d = if dx != 0 { dx } else { -dy };
            if self.is_held(Act::Edit) && !on_add && self.trk.field == TrkField::Name {
                // X + arrows: the name, M8 style (←→ the letter, ↑↓ change it), into the song as it goes
                let (name, pos) = self.trk.name.get_or_insert_with(|| (self.song.track_name(self.trk.cur).chars().collect(), 0));
                if dx != 0 {
                    *pos = (*pos as i32 + dx).clamp(0, (name.len() as i32).min(TRACK_NAME_LEN as i32 - 1)) as usize;
                    if *pos == name.len() { name.push(' '); }
                } else {
                    let set: Vec<char> = TRACK_NAME_CHARS.chars().collect();
                    let i = set.iter().position(|c| *c == name[*pos]).unwrap_or(0) as i32;
                    name[*pos] = set[(i - dy).rem_euclid(set.len() as i32) as usize];
                }
                let text: String = name.iter().collect();
                self.song.tracks[self.trk.cur].name = crate::model::clean_name(&text);
            } else if self.is_held(Act::Edit) && !on_add {
                let t = &mut self.song.tracks[self.trk.cur];
                match self.trk.field {
                    TrkField::Ch => t.ch = (t.ch as i32 + d).clamp(0, 15) as u8,
                    TrkField::Scale => t.scale = (t.scale as i32 + d).rem_euclid(SCALES.len() as i32) as usize,
                    TrkField::Root => t.root = (t.root + d).rem_euclid(12),
                    TrkField::Kind => {
                        // notes → CC → tempo, round
                        let all = [TrackKind::Notes, TrackKind::Cc(74), TrackKind::Tempo];
                        let i = all.iter().position(|k| std::mem::discriminant(k) == std::mem::discriminant(&t.kind)).unwrap_or(0) as i32;
                        t.kind = all[(i + d.signum()).rem_euclid(3) as usize];
                        self.song.clamp_points();   // a CC column's 0–127 as bpm, a tempo's bpm as a CC value: in range
                    }
                    TrkField::Cc | TrkField::Sound if t.points() => if let TrackKind::Cc(n) = t.kind {   // the SOUND field of a CC column shows what the number drives: the same choice
                        // ←→ one number; ↑↓ the next / previous of the ones the popup offers
                        let to = if dx != 0 { (n as i32 + d).clamp(0, 127) as u8 } else {
                            let ch = self.cc_choices(self.trk.cur);
                            let next = if d > 0 { ch.iter().map(|c| c.0).find(|m| *m > n) } else { ch.iter().rev().map(|c| c.0).find(|m| *m < n) };
                            next.unwrap_or(n)
                        };
                        self.song.tracks[self.trk.cur].kind = TrackKind::Cc(to);
                    },
                    TrkField::Cc | TrkField::Name => {}                    // a notes column has no number
                    // a new note's velocity (←→ 1, ↑↓ 10) and length (←→ a 16th, ↑↓ a beat) when no note above has them
                    TrkField::Vel => if !t.points() { t.vel = (t.vel + if dx != 0 { d } else { d * 10 }).clamp(1, 100) },
                    TrkField::Len => if !t.points() {
                        let step = if dx != 0 { 6.25 } else { 25.0 };
                        t.len = (t.len + d as f64 * step).clamp(6.25, 100.0);
                    },
                    TrkField::Sound => if !t.points() {
                        // the built-in sounds, then the Audio Units: one choice
                        let all = (SOUNDS.len() + self.shell.au_instruments.len()) as i32;
                        let now = self.sound_choice(self.trk.cur) as i32;
                        // (past the end: a plugin that isn't installed here)
                        let to = if now < all { (now + d).rem_euclid(all) } else if d > 0 { 0 } else { all - 1 } as usize;
                        let drums = |c: usize| c < SOUNDS.len() && SOUNDS[c] == "drums";
                        self.set_sound_choice(self.trk.cur, to);
                        let t = &mut self.song.tracks[self.trk.cur];
                        // drums: C chromatic, every semitone a drum; off drums onto a tuned sound: C major
                        if drums(to) { t.scale = crate::model::chromatic(); t.root = 0; }
                        else if drums(now as usize) { t.scale = 0; t.root = 0; }
                    },
                    TrkField::Fx => if !t.points() {
                        let all = self.shell.au_effects.len() as i32 + 1;
                        let now = self.fx_choice(self.trk.cur) as i32;
                        let to = if now < all { (now + d).rem_euclid(all) } else if d > 0 { 0 } else { all - 1 } as usize;
                        self.set_fx_choice(self.trk.cur, to);
                    },
                }
            } else if self.is_held(Act::MoveCol) && !on_add {
                if dy != 0 { let i = self.trk.cur; self.trk.cur = self.song.move_track(i, dy); self.cur_v = self.trk.cur; self.columns_moved(&super::history::swapped(i, self.trk.cur)); }
            } else if !self.any_held() {
                if dy < 0 && self.trk.cur == 0 {                            // above the tracks: the views
                    self.trk.view = Some((self.song.views().len(), 0)); self.trk_scroll(); return;
                }
                if dy != 0 {
                    let last = if n < MAX_TRACKS { n } else { n - 1 };     // the "+" row only while there's room
                    self.trk.cur = (self.trk.cur as i32 + dy).clamp(0, last as i32) as usize;
                }
                if dx != 0 {
                    let i = TRK_FIELDS.iter().position(|f| *f == self.trk.field).unwrap() as i32;
                    let last = self.trk_fields() as i32 - 1;   // SOUND only with the sound engine, AU FX only with Audio Units
                    self.trk.field = TRK_FIELDS[(i + dx).clamp(0, last) as usize];
                }
            }
        } else {
            match k {
                Act::Edit if !repeat && self.is_held(Act::Velocity) && !on_add => {
                    if self.song.delete_track(self.trk.cur) { self.columns_moved(&super::history::removed(self.trk.cur)); self.trk.cur = self.trk.cur.min(self.song.tracks.len() - 1); }
                }
                Act::Edit if !repeat && on_add => {
                    if let Some(i) = self.song.add_track(n - 1) { self.trk.cur = i; self.columns_moved(&super::history::inserted(i)); }
                }
                // BKSP on NAME: the automatic name again
                Act::Delete if !repeat && !on_add && self.trk.field == TrkField::Name => self.song.tracks[self.trk.cur].name.clear(),
                // BKSP on VEL / LEN: what the column's instrument starts with
                Act::Delete if !repeat && !on_add && matches!(self.trk.field, TrkField::Vel | TrkField::Len) => {
                    let (v, l) = self.song.note_defaults(self.song.tracks[self.trk.cur].ch);
                    let t = &mut self.song.tracks[self.trk.cur];
                    if self.trk.field == TrkField::Vel { t.vel = v } else { t.len = l }
                }
                Act::Back | Act::Hear => { self.go_to(Area::Pattern); return; }
                _ => {}
            }
        }
        if self.trk.cur < self.song.tracks.len() { self.cur_v = self.trk.cur; }
        self.cur_v = self.cur_v.min(self.song.tracks.len() - 1);
        self.clamp_row();
        self.trk_scroll();
    }

    /// The tracks page's layout, as the view draws it (`view::trk_geometry`).
    pub fn trk_geometry(&self) -> (usize, f32, usize) { crate::view::trk_geometry(self) }
    /// Keep the tracks page's cursor on screen: the view lines and the tracks scroll on their own.
    pub(super) fn trk_scroll(&mut self) {
        let (lines, _, rows) = self.trk_geometry();
        let nv = self.song.views().len();
        let line = self.trk.view.map_or(self.trk.vfirst, |(l, _)| l);
        if line < self.trk.vfirst { self.trk.vfirst = line; }
        if line >= self.trk.vfirst + lines { self.trk.vfirst = line + 1 - lines; }
        self.trk.vfirst = self.trk.vfirst.min((nv + 1).saturating_sub(lines));
        let n = self.song.tracks.len() + 1;
        if self.trk.cur < self.trk.first { self.trk.first = self.trk.cur; }
        if self.trk.cur >= self.trk.first + rows { self.trk.first = self.trk.cur + 1 - rows; }
        self.trk.first = self.trk.first.min(n.saturating_sub(rows));
    }
    /// The column a view's slot changes to (X+arrows): the next one in that direction not in the view.
    pub(super) fn view_slot_step(&self, view: &[usize], c: usize, d: i32) -> usize {
        let n = self.song.tracks.len() as i32;
        let mut to = c as i32 + d;
        while (0..n).contains(&to) && view.contains(&(to as usize)) { to += d.signum(); }
        if (0..n).contains(&to) { to as usize } else { c }
    }
    /// The VIEWS block above the tracks: ↑↓ the views (and the "+" line under them; ↓ from it, the
    /// tracks), ←→ a view's columns and its "+" slot. X+←→ / X+↑↓ the column in a slot (one not in the
    /// view yet), X on a "+" adds a column (or a view), M+←→ moves it in the view, Z+X or BKSP takes it
    /// out (a view with none left goes), ENTER shows that view in the pattern.
    pub(super) fn views_key(&mut self, k: Act, repeat: bool) {
        let views = self.song.views();
        let nv = views.len();
        let Some((mut line, mut slot)) = self.trk.view else { return };
        line = line.min(nv);
        let len = views.get(line).map_or(0, |v| v.len());
        let slots = if line == nv { 1 } else if len < VIEW_COLS { len + 1 } else { len };
        slot = slot.min(slots - 1);
        let on_col = line < nv && slot < len;
        if let Some((dx, dy)) = dir(k) {
            let d = if dx != 0 { dx } else { -dy };
            if self.is_held(Act::Edit) {
                if on_col {
                    let to = self.view_slot_step(&views[line], views[line][slot], d);
                    self.song.own_views()[line][slot] = to;
                }
            } else if self.is_held(Act::MoveCol) {
                if on_col && dx != 0 {
                    let q = slot as i32 + dx;
                    if q >= 0 && (q as usize) < len { self.song.own_views()[line].swap(slot, q as usize); slot = q as usize; }
                }
            } else if !self.any_held() {
                if dy > 0 && line == nv { self.trk.view = None; self.trk.cur = 0; return; }   // below the views: the tracks
                if dy != 0 { line = (line as i32 + dy).clamp(0, nv as i32) as usize; }
                if dx != 0 { slot = (slot as i32 + dx).clamp(0, slots as i32 - 1) as usize; }
            }
        } else {
            match k {
                Act::Edit if !repeat && self.is_held(Act::Velocity) && on_col => self.drop_from_view(line, slot),
                Act::Delete if !repeat && on_col => self.drop_from_view(line, slot),
                Act::Edit if !repeat && line == nv && !self.is_held(Act::Velocity) => {
                    // a new view: a column in no view yet, else the cursor's
                    let c = (0..self.song.tracks.len()).find(|c| !views.iter().any(|v| v.contains(c))).unwrap_or(self.cur_v);
                    self.song.own_views().push(vec![c]);
                    slot = 0;
                }
                Act::Edit if !repeat && line < nv && slot == len && len < VIEW_COLS && !self.is_held(Act::Velocity) => {
                    // one more column: the next one after the view's last that isn't in it
                    let n = self.song.tracks.len();
                    let last = *views[line].last().unwrap();
                    if let Some(c) = (last + 1..n).chain(0..last).find(|c| !views[line].contains(c)) { self.song.own_views()[line].push(c); }   // the cursor stays on it: X+arrows picks another
                }
                Act::Hear if line < nv => {
                    let cols = &views[line];
                    if !cols.contains(&self.cur_v) {
                        let was = self.view_pos.get(line).copied().filter(|c| cols.contains(c));
                        self.cur_v = was.unwrap_or(cols[0]);
                    }
                    self.view = line; self.trk.view = None;
                    self.go_to(Area::Pattern);
                    return;
                }
                Act::Back => { self.trk.view = None; self.go_to(Area::Pattern); return; }
                _ => {}
            }
        }
        if self.trk.view.is_some() { self.trk.view = Some((line.min(self.song.views().len()), slot)); }
    }
    /// Take a column out of a view; a view left empty goes.
    pub(super) fn drop_from_view(&mut self, line: usize, slot: usize) {
        let vs = self.song.own_views();
        if let Some(v) = vs.get_mut(line) { if slot < v.len() { v.remove(slot); } }
        vs.retain(|v| !v.is_empty());
    }

    /// A channel's sound's settings under the preset the song has it on (its defaults are that preset's).
    pub fn params_of(&self, ch: u8, sound: &str) -> &'static [crate::sound::SoundParam] {
        if rig_of(ch).is_some() { return if sound == crate::rig::RIG { &crate::rig::RIG_PARAMS } else { &[] }; }
        (self.shell.sound_params)(sound, crate::sound::preset_of(&self.song, ch, sound))
    }

    /// Whether a built-in sound's setting is locked against presets (A tapped on it).
    pub fn snd_locked(&self, ch: u8, sound: &str, key: &str) -> bool {
        !self.song.sound_locks.is_empty() && self.song.sound_locks.contains(&(ch, format!("{sound}.{key}")))
    }
    /// A (pad: LB) tapped on a built-in sound's setting: locked, or no longer (PRESET itself: nothing).
    fn snd_lock(&mut self, ch: u8, sound: &str, key: &str) {
        if key == crate::sound::PRESET_KEY { return; }
        let k = (ch, format!("{sound}.{key}"));
        if !self.song.sound_locks.remove(&k) { self.song.sound_locks.insert(k); }
    }
    /// Another preset on a built-in sound: its own values, but the locked settings keep the values they had.
    pub(super) fn snd_set_preset(&mut self, ch: u8, sound: &str, preset: usize) {
        let pre = format!("{sound}.");
        let old = self.params_of(ch, sound);
        let kept: Vec<(&'static str, f32)> = self.song.sound_locks.iter().filter(|(c, k)| *c == ch && k.starts_with(&pre))
            .filter_map(|(_, k)| old.iter().find(|p| p.key == &k[pre.len()..]).map(|p| (p.key, crate::sound::value(&self.song, ch, sound, p))))
            .collect();
        crate::sound::set_preset(&mut self.song, ch, sound, preset);
        let new = self.params_of(ch, sound);
        for (key, v) in kept {
            if let Some(p) = new.iter().find(|p| p.key == key) { crate::sound::set_value(&mut self.song, ch, sound, p, v); }
        }
    }

    /// The instrument under the SOUNDS page cursor: its channel, its sound and that sound's settings.
    pub fn snd_current(&self) -> (u8, &'static str, &'static [crate::sound::SoundParam]) {
        if let Some(k) = self.rig_here() { return (crate::rig::rig_ch(k), crate::sound::AU, &[]); }       // the same pages, on a rig
        let list = crate::sound::instruments(&self.song);
        let (ch, s) = list[self.snd.inst.min(list.len() - 1)];
        (ch, s, self.params_of(ch, s))
    }

    /// A modulation source's target (`sound::Slot::Target`) on the SOUNDS page's sound: what its DEST moves now.
    pub fn snd_target(&self, src: usize) -> Option<crate::sound::Target> {
        let (ch, name, params) = self.snd_current();
        let gs = crate::sound::groups(params);
        let d = crate::sound::dest_param(params, &gs, src)?;
        crate::sound::target_of(params, src, crate::sound::value(&self.song, ch, name, &params[d]))
    }
    /// The settings a slot of the SOUNDS page holds the cursor on: a group's, a target's group's (none when it has none).
    pub fn slot_params(&self, sl: crate::sound::Slot) -> Vec<usize> {
        let (_, _, params) = self.snd_current();
        let gs = crate::sound::groups(params);
        match sl {
            crate::sound::Slot::Group(g) => gs.get(g).map_or(vec![], |x| x.1.clone()),
            crate::sound::Slot::Target(src) => self.snd_target(src).and_then(|t| t.group).map_or(vec![], |g| gs[g].1.clone()),
        }
    }
    /// The slot the SOUNDS cursor is in: a source's target when it stepped into one (`snd.via`) and its setting is still
    /// there (a DEST changed under it: back to the setting's own group), else its setting's group; None on the list.
    pub fn snd_spot(&self) -> Option<crate::sound::Slot> {
        use crate::sound::Slot;
        let p = self.snd.param?;
        if let Some(src) = self.snd.via {
            if self.slot_params(Slot::Target(src)).contains(&p) { return Some(Slot::Target(src)); }
        }
        let (_, _, params) = self.snd_current();
        crate::sound::groups(params).iter().position(|(_, v)| v.contains(&p)).map(Slot::Group)
    }

    /// The SOUNDS page is on a built-in sound with articulations: F (pad: Y) tapped opens its own page (`SOUND_PAGE`).
    pub fn sound_help_here(&self) -> Option<&'static str> {
        if self.focus != Focus::Sounds || self.help.open || !self.shell.sound_on { return None; }
        let (ch, name, _) = self.snd_current();
        Some(name).filter(|n| ch < 16 && *n != crate::sound::AU && crate::help::sound_help(n).is_some() && !(self.shell.sound_arts)(n).is_empty())
    }
    /// A built-in sound's page: what its articulations do and how to put them on notes. ESC or F again: back here.
    pub fn open_sound_help(&mut self, sound: &'static str) {
        self.open_help(0);
        self.help.page = SOUND_PAGE;
        self.help.sound = sound;
    }

    /// The SOUNDS page is on a channel Pianoteq plays: F (pad: Y) tapped opens the help's piano page.
    pub fn pianoteq_here(&self) -> bool {
        if self.focus != Focus::Sounds || self.help.open || !self.shell.sound_on { return false; }
        let (ch, name, _) = self.snd_current();
        name == crate::sound::AU && self.chain(ch).and_then(|c| c.first()).is_some_and(|p|
            p.name.to_lowercase().contains("pianoteq") || p.id.split(':').nth(1).is_some_and(|s| s.starts_with("Pt")))
    }

    /// The SOUNDS page's flow page (2026-11-27): its blocks for the sound under the cursor (`flow::layout`).
    pub fn flow_places(&self) -> Vec<crate::flow::Placed> {
        let (ch, _, params) = self.snd_current();
        let mp = self.params_of(crate::model::MASTER_CH, "master");
        let inputs = crate::sound::instruments(&self.song).len().saturating_sub(1);
        crate::flow::layout(params, mp, crate::sound::by_note(params), ch == crate::model::MASTER_CH, inputs, crate::flow::RIGHT)
    }
    /// The sound a flow block's settings are on: the master's for the master's blocks, else the page's sound.
    pub fn flow_owner(&self, it: crate::flow::Item) -> (u8, &'static str, &'static [crate::sound::SoundParam]) {
        match it {
            crate::flow::Item::Step(i) if crate::flow::STEPS[i].lane == crate::flow::Lane::Master =>
                (crate::model::MASTER_CH, "master", self.params_of(crate::model::MASTER_CH, "master")),
            _ => self.snd_current(),
        }
    }
    /// A flow block's settings by key (NaN: its sound has no such setting).
    pub fn flow_get(&self, it: crate::flow::Item) -> impl Fn(&str) -> f32 + '_ {
        let (ch, name, params) = self.flow_owner(it);
        move |k: &str| params.iter().find(|p| p.key == k).map_or(f32::NAN, |p| crate::sound::value(&self.song, ch, name, p))
    }
    /// The setting D + arrows change on a flow block (and where U lands): (its channel, sound, settings, which).
    pub fn flow_main(&self, it: crate::flow::Item) -> Option<(u8, &'static str, &'static [crate::sound::SoundParam], usize)> {
        let (ch, name, params) = self.flow_owner(it);
        let i = match it {
            crate::flow::Item::Step(i) => crate::flow::main_key(params, crate::flow::STEPS[i].show, crate::flow::STEPS[i].keys),
            crate::flow::Item::Source(i) => crate::flow::main_key(params, &[], crate::flow::SOURCES[i].1),
            crate::flow::Item::Drum(k) => { let key = format!("{}_level", crate::sound::DRUM_KINDS[k]); params.iter().position(|p| p.key == key) }
        }?;
        Some((ch, name, params, i))
    }
    /// While D + arrows change setting `key` on channel `ch`: its value when they began.
    pub fn snd_before(&self, ch: u8, key: &str) -> Option<f32> {
        self.snd.before.filter(|(c, k, _)| (*c, *k) == (ch, key)).map(|b| b.2)
    }
    /// Onto the flow page: the block holding the cursor's setting, else the first.
    fn enter_flow(&mut self) {
        let places = self.flow_places();
        let (_, _, params) = self.snd_current();
        let key = self.snd.param.and_then(|i| params.get(i)).map(|p| p.key);
        let holds = |it: crate::flow::Item| match it {
            crate::flow::Item::Step(i) => crate::flow::STEPS[i].lane != crate::flow::Lane::Master && key.is_some_and(|k| crate::flow::STEPS[i].keys.contains(&k)),
            crate::flow::Item::Source(i) => key.is_some_and(|k| crate::flow::SOURCES[i].1.contains(&k)),
            crate::flow::Item::Drum(_) => false,
        };
        self.snd.flow = Some(places.iter().position(|p| holds(p.item)).unwrap_or(0));
        self.snd.test_at = None;
    }
    /// Off the flow page onto the settings, the cursor on block `at`'s setting (its page shown).
    fn leave_flow_to(&mut self, at: usize) {
        let places = self.flow_places();
        self.snd.flow = None;
        let Some(p) = places.get(at) else { return };
        let (ch, _, _) = self.snd_current();
        match self.flow_main(p.item) {
            Some((c2, _, _, i)) if c2 == ch => { self.snd.param = Some(i); self.snd.via = None; }
            Some((c2, _, _, i)) => {
                // a master block: onto the master's own settings
                if let Some(k) = crate::sound::instruments(&self.song).iter().position(|(c, _)| *c == c2) { self.snd.inst = k; self.snd.param = Some(i); self.snd.via = None; }
            }
            None => {}
        }
    }
    /// The flow page's keys: arrows walk the blocks (← from the left edge: the instrument list, ↑ from the top: back to
    /// the settings), D + arrows change the block's setting (as on the settings' pages: a popup of its drawing big),
    /// BKSP its default, ENTER the test note.
    fn flow_key(&mut self, k: Act, repeat: bool, now: f64) {
        let places = self.flow_places();
        let at = self.snd.flow.unwrap_or(0).min(places.len().saturating_sub(1));
        self.snd.flow = Some(at);
        let Some(here) = places.get(at).copied() else { self.snd.flow = None; return };
        if let Some((dx, dy)) = dir(k) {
            if self.is_held(Act::Edit) {
                if let Some((ch, name, params, i)) = self.flow_main(here.item) { self.snd_nudge(ch, name, &params[i], dx, dy); }
                return;
            }
            if self.any_held() { return; }
            match crate::flow::step_to(&places, at, dx, dy) {
                Some(to) => self.snd.flow = Some(to),
                None if dy < 0 => self.snd.flow = None,
                None if dx < 0 => { self.snd.flow = None; self.snd.param = None; self.snd.via = None; }
                None => {}
            }
            return;
        }
        let k = if k == Act::Edit && self.is_held(Act::Velocity) { Act::Delete } else { k };
        match k {
            Act::Delete if !repeat => if let Some((ch, name, params, i)) = self.flow_main(here.item) {
                let p = &params[i];
                if p.key == crate::sound::PRESET_KEY { self.snd_set_preset(ch, name, 0) } else { crate::sound::set_value(&mut self.song, ch, name, p, p.default) }
            },
            Act::Hear if !repeat => { let (ch, _, params) = self.snd_current(); self.hear_test(ch, snd_auto_note(params, self.snd.param), now) }
            Act::Back => self.go_to(Area::Pattern),
            _ => {}
        }
    }
    /// D tapped on a flow block: its ON switch flipped, or (shown where its ROUTE could put it) moved there.
    fn flow_tap(&mut self) {
        let places = self.flow_places();
        let Some(p) = self.snd.flow.and_then(|i| places.get(i)).copied() else { return };
        let crate::flow::Item::Step(i) = p.item else { return };
        let s = &crate::flow::STEPS[i];
        let (ch, name, params) = self.flow_owner(p.item);
        let here = (s.here)(&self.flow_get(p.item));
        let set = |a: &mut App, key: &str, v: f32| if let Some(q) = params.iter().find(|q| q.key == key) { crate::sound::set_value(&mut a.song, ch, name, q, v) };
        match s.tap {
            crate::flow::Tap::Route(list) if !here => for (k, v) in list { set(self, k, *v) },
            crate::flow::Tap::Switch(k) => { let on = (self.flow_get(p.item))(k) >= 0.5; set(self, k, if on { 0.0 } else { 1.0 }) }
            _ => {}
        }
    }
    /// A setting changed by D + arrows (SOUNDS, its flow page): ←→ a step, ↑↓ ten (a list: one name); PRESET by its
    /// subgroups (←→ the subgroup, ↑↓ the next one as the popup shows them), a new preset clearing the old one's changes.
    fn snd_nudge(&mut self, ch: u8, name: &str, p: &crate::sound::SoundParam, dx: i32, dy: i32) {
        if p.key == crate::sound::MULTI_KEY { return self.multi_step(ch, dx, dy); }
        let v = crate::sound::value(&self.song, ch, name, p);
        if self.snd.before.is_none_or(|(c, k, _)| (c, k) != (ch, p.key)) { self.snd.before = Some((ch, p.key, v)); }
        let v2 = p.arrows(v, dx, dy);
        if p.key == crate::sound::PRESET_KEY { if v2 != v { self.snd_set_preset(ch, name, v2 as usize); } }
        else {
            crate::sound::set_value(&mut self.song, ch, name, p, v2);
            // a delay patch picked while MIX is at 0: heard, as it was made
            if p.key == "d_mode" && crate::delays::patch(v2 as usize).is_some() {
                if let Some(m) = self.params_of(ch, name).iter().find(|m| m.key == "d_mix") {
                    if crate::sound::value(&self.song, ch, name, m) <= 0.0 { crate::sound::set_value(&mut self.song, ch, name, m, m.max); }
                }
            }
        }
    }

    /// The SOUNDS page: ↑↓ the instruments, → into its settings (groups side by side, a few lines of
    /// them: arrows walk them, ← from the first column back to the list), X+←→ a step, X+↑↓ ten,
    /// Backspace the default (on the list: all of the instrument's), ENTER holds a test note.
    /// SOUNDS, U / P (pad: left stick ←→): the previous / next page of the sound, the cursor at the same place across and
    /// row, else the nearest setting there (from the instrument list or the TEST line: the page's first).
    pub(super) fn snd_turn_page(&mut self, d: i32) {
        use crate::sound::Slot;
        // an effect's page: its face and its settings page
        if self.plug_here().is_some() && self.snd.param.is_some() {
            let (ch, slot) = self.plug_here().unwrap();
            if self.plug_panel(ch, slot).is_some() { return; }        // a Valhalla: one page
            let spots = self.plug_spots(ch, slot);
            if !spots.is_empty() && self.snd.fx_list == (d < 0) { self.snd.fx_list = d > 0; self.snd.fx_at = if d > 0 { 0 } else { spots.iter().position(crate::aufx::Spot::editable).unwrap_or(0) }; }
            return;
        }
        let (_, name, params) = self.snd_current();
        if name == crate::sound::AU { return; }
        // the flow page, after the last: back from it onto its block's setting
        if let Some(at) = self.snd.flow { if d < 0 { self.leave_flow_to(at); } return; }
        let (lines, pages, page) = crate::sound::sound_pages(params, self.snd_spot());
        let Some(li2) = pages.iter().position(|p| *p as i32 == page as i32 + d) else {
            if d > 0 { self.enter_flow(); }
            return;
        };
        // this page's place kept; the other page's taken back if it was left from there
        let inst = self.snd.inst;
        self.snd.page_at.retain(|e| (e.0, e.1) != (inst, page));
        if let (Some(p), None) = (self.snd.param, self.snd.test_at) { self.snd.page_at.push((inst, page, p, self.snd.via)); }
        let page2 = pages[li2];
        if let Some(&(_, _, p, via)) = self.snd.page_at.iter().find(|e| (e.0, e.1) == (inst, page2)) {
            let (old_p, old_via) = (self.snd.param, self.snd.via);
            (self.snd.param, self.snd.via) = (Some(p), via);
            if p < params.len() && crate::sound::sound_pages(params, self.snd_spot()).2 == page2 { self.snd.test_at = None; return; }
            (self.snd.param, self.snd.via) = (old_p, old_via);
        }
        // where the cursor is: its line's place across (0..1) and its row
        let here = self.snd_spot().and_then(|sl| {
            let l = lines.iter().find(|l| l.slots.contains(&sl))?;
            let k = l.slots.iter().position(|x| *x == sl)?;
            let r = self.slot_params(sl).iter().position(|i| Some(*i) == self.snd.param)?;
            Some(((k as f32 + 0.5) / l.cols as f32, r))
        });
        let (across, row) = here.unwrap_or((0.0, 0));
        let l2 = &lines[li2];
        let at = ((across * l2.cols as f32) as usize).min(l2.slots.len() - 1);
        let mut order: Vec<usize> = (0..l2.slots.len()).collect();
        order.sort_by_key(|j| (*j as i32 - at as i32).abs());
        for j in order {
            let v = self.slot_params(l2.slots[j]);
            let Some(&p) = v.get(row.min(v.len().saturating_sub(1))) else { continue };
            self.snd.param = Some(p);
            self.snd.via = match l2.slots[j] { Slot::Target(src) => Some(src), Slot::Group(_) => None };
            self.snd.test_at = None;
            return;
        }
    }

    /// SOUNDS, I / O (pad: left stick ↓↑): the next / previous instrument, the cursor on the same setting when it has one
    /// (CUTOFF stays on CUTOFF), else on the setting at the same place in its list; on the instrument list it stays there.
    pub(super) fn snd_turn_inst(&mut self, d: i32) {
        let n = crate::sound::instruments(&self.song).len();
        let (_, _, old) = self.snd_current();
        let was = self.snd.param.and_then(|i| old.get(i)).map(|p| (p.key, self.snd.param.unwrap()));
        let to = (self.snd.inst as i32 + d).clamp(0, n as i32 - 1) as usize;
        if to == self.snd.inst { return; }
        self.snd.inst = to;
        self.snd.via = None;
        if self.snd.plug.take().is_some() { self.snd.param = None; self.snd.fx_list = false; return; }
        let (_, name, params) = self.snd_current();
        if name == crate::sound::AU { self.snd.param = None; self.snd.flow = None; return; }
        if let Some(f) = self.snd.flow { self.snd.flow = Some(f.min(self.flow_places().len().saturating_sub(1))); }
        if let Some((key, i)) = was {
            self.snd.param = params.iter().position(|p| p.key == key).or(Some(i.min(params.len().saturating_sub(1)))).filter(|_| !params.is_empty());
        }
    }

    pub(super) fn snd_key(&mut self, k: Act, repeat: bool, now: f64) {
        use crate::sound::{groups, set_value};
        let n_inst = crate::sound::instruments(&self.song).len();
        self.snd.inst = self.snd.inst.min(n_inst - 1);
        let (ch, name, params) = self.snd_current();
        // an effect's row or page (one taken out under it: back on the instrument)
        if self.snd.plug.is_some_and(|s| s != ADD_FX) && self.plug_here().is_none() { self.snd.plug = None; self.snd.param = None; }
        if self.snd.plug == Some(ADD_FX) { self.snd.param = None; if !self.takes_fx(ch) { self.snd.plug = None; } }
        if let Some(s) = self.snd.plug { self.snd.flow = None; return self.plug_key(ch, s, k, repeat, now); }
        if self.snd.browse.as_ref().is_some_and(|b| b.ch == ch && name == "multi") { return self.browse_key(k, repeat, now); }
        self.snd.browse = None;
        // the list: row to row (the instrument's effects between it and the next)
        if self.snd.param.is_none() && self.snd.flow.is_none() && self.snd.test_at.is_none() && !self.any_held() {
            if let Some((0, dy)) = dir(k) { return self.snd_list_move(dy); }
        }
        if name == crate::sound::AU { self.snd.flow = None; return self.au_key(ch, n_inst, k, repeat, now); }
        if self.snd.flow.is_some() { return self.flow_key(k, repeat, now); }
        use crate::sound::Slot;
        let gs = groups(params);
        let lines = crate::sound::layout(params);
        // the cursor's slot and where it is: (line, place on it, row)
        let at = self.snd_spot().and_then(|sl| {
            let (li, k) = lines.iter().enumerate().find_map(|(li, l)| l.slots.iter().position(|x| *x == sl).map(|k| (li, k)))?;
            let r = self.slot_params(sl).iter().position(|i| Some(*i) == self.snd.param)?;
            Some((li, k, r))
        });
        if at.is_none() { self.snd.param = None; self.snd.via = None; self.snd.test_at = None; }
        if let Some(f) = self.snd.test_at { return self.test_key(ch, snd_auto_note(params, self.snd.param), f, k, repeat, now); }
        if let Some((dx, dy)) = dir(k) {
            if self.is_held(Act::Edit) {
                if let Some(p) = self.snd.param.map(|i| &params[i]) { self.snd_nudge(ch, name, p, dx, dy); }
                return;
            }
            if self.any_held() { return; }
            // onto slot `sl`'s row `r` (its last when shorter); false: it holds nothing (a target going nowhere)
            let go = |a: &mut App, sl: Slot, r: usize| -> bool {
                let v = a.slot_params(sl);
                let Some(&p) = v.get(r.min(v.len().saturating_sub(1))) else { return false };
                a.snd.param = Some(p);
                a.snd.via = match sl { Slot::Target(src) => Some(src), Slot::Group(_) => None };
                true
            };
            match at {
                None => {
                    if dy != 0 { self.snd.inst = (self.snd.inst as i32 + dy).clamp(0, n_inst as i32 - 1) as usize; }
                    if dx > 0 && !gs.is_empty() { self.snd.param = Some(gs[0].1[0]); self.snd.via = None; }
                }
                Some((li, k, r)) => {
                    let line = &lines[li];
                    if dy != 0 {
                        let n = self.slot_params(line.slots[k]).len();
                        let r2 = r as i32 + dy;
                        if (0..n as i32).contains(&r2) { go(self, line.slots[k], r2 as usize); }
                        // on to the line above / below: the slot under the same place across (lines have 4 to 6), else the
                        // nearest one holding something
                        else if let Some(l2) = usize::try_from(li as i32 + dy).ok().and_then(|l2| lines.get(l2)) {
                            let across = (((k as f32 + 0.5) / line.cols as f32 * l2.cols as f32) as usize).min(l2.slots.len() - 1);
                            let mut order: Vec<usize> = (0..l2.slots.len()).collect();
                            order.sort_by_key(|j| (*j as i32 - across as i32).abs());
                            for j in order {
                                let n2 = self.slot_params(l2.slots[j]).len();
                                if n2 > 0 && go(self, l2.slots[j], if dy > 0 { 0 } else { n2 - 1 }) { break; }
                            }
                        }
                        else if dy < 0 && ch < 16 { self.snd.test_at = Some(0); }   // above the top row: the TEST line
                        else if dy > 0 { self.enter_flow(); }                       // under the last: the flow page
                    }
                    if dx < 0 && k == 0 { self.snd.param = None; self.snd.via = None; }
                    else if dx != 0 {
                        // the next slot that way holding something (an empty target is passed over)
                        let mut j = k as i32 + dx;
                        while let Some(&sl) = usize::try_from(j).ok().and_then(|j| line.slots.get(j)) {
                            if go(self, sl, r) { break; }
                            j += dx;
                        }
                    }
                }
            }
            return;
        }
        let k = if k == Act::Edit && self.is_held(Act::Velocity) { Act::Delete } else { k };   // Z+X: the default, as BKSP
        match k {
            Act::Delete if !repeat => match self.snd.param {
                Some(i) if params[i].key == crate::sound::PRESET_KEY => self.snd_set_preset(ch, name, 0),
                Some(i) if params[i].key == crate::sound::MULTI_KEY => { self.song.multis.remove(&ch); }
                Some(i) => set_value(&mut self.song, ch, name, &params[i], params[i].default),
                None => { let pre = format!("{name}."); self.song.sound_set.retain(|(c, key), _| *c != ch || !key.starts_with(&pre)); }
            },
            Act::Link if !repeat => if let Some(i) = self.snd.param { self.snd_lock(ch, name, params[i].key) },
            Act::Hear if !repeat => self.hear_test(ch, snd_auto_note(params, self.snd.param), now),
            Act::Back => self.go_to(Area::Pattern),
            _ => {}
        }
    }

    /// The note and velocity ENTER plays on channel `ch` (SOUNDS, MIXER): the TEST line's, its note else `auto`.
    pub fn test_note(&self, ch: u8, auto: Option<u8>) -> Option<(u8, u8)> {
        let (n, v) = self.snd.test.get(&ch).copied().unwrap_or((None, TEST_VEL));
        Some((n.or(auto)?, v))
    }

    /// ENTER (pad: LT held) on SOUNDS / MIXER: the test note, held until it goes up; or, with `from_pattern`, the
    /// pattern's row at its cursor as ENTER there plays it (the PLAY line's enter: chord / tick / all sounding, kept
    /// until Space or that column's next one; then: the pattern cursor moves on), to audition a row while shaping the sound.
    pub(super) fn hear_test(&mut self, ch: u8, auto: Option<u8>, now: f64) {
        if let Some(k) = rig_of(ch) { return self.rig_hear(k); }
        if self.snd.from_pattern { return self.audition(self.listen, now); }
        if let (Some((pitch, vel)), true) = (self.test_note(ch, auto), ch < 16) { self.hear_key(ch, pitch, vel, now); }
    }
    /// A key held on channel `ch` from SOUNDS (the test note, an AU instrument's ENTER): moved by the global transpose
    /// like the song's notes (not on a drum channel), dropped past 0–127 as they are; on until ENTER goes up.
    pub(super) fn hear_key(&mut self, ch: u8, pitch: u8, vel: u8, now: f64) {
        if let Some(k) = rig_of(ch) { return self.rig_hear(k); }
        let Ok(p) = u8::try_from(pitch as i32 + self.song.shift_of_ch(ch)) else { return };
        if p > 127 { return; }
        self.player.latch_key(ch, p, vel, now);
        self.snd.note = Some((ch, p));
    }

    /// The SOUNDS page's TEST line (field `f`: 0 the note, 1 its velocity, 2 what ENTER plays): X+←→ a semitone / 1, X+↑↓ an octave / 10,
    /// on the third X tapped or X+arrows flip test note / pattern; BKSP back to auto / `TEST_VEL` / test note, ←→ between them, ↓ back into the settings, ENTER plays it.
    fn test_key(&mut self, ch: u8, auto: Option<u8>, f: usize, k: Act, repeat: bool, now: f64) {
        let edit = |a: &mut App, g: &dyn Fn(&mut TestNote)| {
            let e = a.snd.test.entry(ch).or_insert((None, TEST_VEL));
            g(e);
            if *e == (None, TEST_VEL) { a.snd.test.remove(&ch); }
        };
        if let Some((dx, dy)) = dir(k) {
            if self.is_held(Act::Edit) {
                if f == 2 { self.snd.from_pattern = if dx != 0 { dx > 0 } else { !self.snd.from_pattern }; }
                else if f == 0 { edit(self, &|e| if let Some(n) = e.0.or(auto) { e.0 = Some((n as i32 + dx - dy * 12).clamp(0, 127) as u8) }); }
                else { edit(self, &|e| e.1 = (e.1 as i32 + dx - dy * 10).clamp(1, 127) as u8); }
                return;
            }
            if self.any_held() { return; }
            if dy > 0 { self.snd.test_at = None; }
            if dx != 0 { self.snd.test_at = Some((f as i32 + dx).clamp(0, 2) as usize); }
            return;
        }
        let k = if k == Act::Edit && self.is_held(Act::Velocity) { Act::Delete } else { k };
        match k {
            Act::Delete if !repeat && f == 2 => self.snd.from_pattern = false,
            Act::Delete if !repeat => edit(self, &|e| if f == 0 { e.0 = None } else { e.1 = TEST_VEL }),
            Act::Hear if !repeat => self.hear_test(ch, auto, now),
            Act::Back => self.go_to(Area::Pattern),
            _ => {}
        }
    }

    /// D tapped on the SOUNDS page: an Audio Unit channel's plugin under the cursor (the instrument from the
    /// list) gets its own window, or loses it.
    pub(super) fn au_window_key(&mut self) {
        if let Some(s) = self.snd.plug { return self.plug_tap(s); }
        if self.snd.browse.is_some() { return self.browse_tap(); }
        let insts = crate::sound::instruments(&self.song);
        let Some(&(ch, name)) = insts.get(self.snd.inst) else { return };
        if self.snd.test_at == Some(2) { self.snd.from_pattern = !self.snd.from_pattern; return; }   // the TEST line: test note / pattern
        if name != crate::sound::AU && self.snd.flow.is_some() { return self.flow_tap(); }
        if name != crate::sound::AU {
            // a built-in sound's ON setting (an effect's first): flip it
            let (ch, name, ps) = self.snd_current();
            if self.snd.param.filter(|_| self.snd.test_at.is_none()).and_then(|i| ps.get(i)).is_some_and(|p| p.key == crate::sound::MULTI_KEY) { return self.open_browse(ch); }
            if let Some(p) = self.snd.param.filter(|_| self.snd.test_at.is_none()).and_then(|i| ps.get(i)).filter(|p| crate::sound::is_on_switch(p)) {
                let v = crate::sound::value(&self.song, ch, name, p);
                crate::sound::set_value(&mut self.song, ch, name, p, if v >= 0.5 { 0.0 } else { 1.0 });
            }
            return;
        }
        let slot = if self.snd.param.is_some() { self.snd.au.0 } else { 0 };
        let (inside, at) = (self.snd.param.is_some(), self.snd.au.1);
        let Some(p) = self.chain_mut(ch).and_then(|c| c.get_mut(slot)) else { return };
        if inside && at + 1 < p.head_rows() { p.bypass = !p.bypass; return; }   // on ON: flip it
        self.shell.au_window = Some((ch, slot));
    }

    /// An Audio Unit setting's value: the song's (an override), else what the playing plugin has, else its default.
    pub fn au_value(&self, ch: u8, slot: usize, pi: usize) -> f32 {
        let Some(plug) = self.chain(ch).and_then(|c| c.get(slot)) else { return 0.0 };
        let Some(p) = self.shell.au_info.get(&plug.id).and_then(|i| i.params.get(pi)) else { return 0.0 };
        plug.params.iter().find(|(k, _)| *k == p.name).map(|(_, v)| *v)
            .or_else(|| self.shell.au_values.get(&(ch, slot)).and_then(|v| v.get(pi)).copied())
            .unwrap_or(p.default)
    }

    /// The SOUNDS page on an Audio Unit channel: the plugins side by side, each its preset then its settings.
    /// ←→ plugin to plugin (← from the first: the list), ↑↓ rows, X+←→ a step (a hundredth of the range), X+↑↓ ten;
    /// on PRESET X+arrows the previous / next one (the song's settings over it go). BKSP: the setting back to the
    /// preset's; ENTER holds middle C.
    pub(super) fn au_key(&mut self, ch: u8, n_inst: usize, k: Act, repeat: bool, now: f64) {
        let chain: Vec<crate::model::Plug> = self.chain(ch).map_or(vec![], |c| c.iter().take(1).filter(|p| p.is_instrument()).cloned().collect());
        if chain.is_empty() { self.snd.param = None; }
        let rows = |a: &App, u: usize| chain.get(u).map_or(1, |p| p.head_rows() + a.shell.au_info.get(&p.id).map_or(0, |i| i.params.len()));
        let (mut u, mut r) = self.snd.au;
        u = u.min(chain.len().saturating_sub(1));
        r = r.min(rows(self, u) - 1);
        if let Some((dx, dy)) = dir(k) {
            if self.is_held(Act::Edit) {
                if self.snd.param.is_none() { return; }
                let head = chain[u].head_rows();
                if r + 1 < head {                                 // an effect's ON: any arrow flips it
                    if let Some(p) = self.chain_mut(ch).and_then(|c| c.get_mut(u)) { p.bypass = !p.bypass; }
                    return;
                }
                let Some(info) = self.shell.au_info.get(&chain[u].id).cloned() else { return };
                let plug = self.chain_mut(ch).and_then(|c| c.get_mut(u)).unwrap();
                if r + 1 == head {
                    if info.presets.is_empty() { return; }
                    let at = plug.preset.and_then(|n| info.presets.iter().position(|(k, _)| *k == n)).map_or(-1, |i| i as i32);
                    let to = (at + if dx != 0 { dx } else { -dy }).clamp(0, info.presets.len() as i32 - 1) as usize;
                    if plug.preset == Some(info.presets[to].0) { return; }
                    let kept = self.plug_kept(ch, u);
                    let plug = self.chain_mut(ch).and_then(|c| c.get_mut(u)).unwrap();
                    plug.preset = Some(info.presets[to].0);
                    plug.params.clear();                          // a new preset: its own settings, but the locked ones
                    plug.state.clear(); plug.called.clear();
                    self.plug_keep(ch, u, kept);
                } else {
                    let Some(p) = info.params.get(r - head) else { return };
                    let v = self.au_value(ch, u, r - head);
                    let step = (p.max - p.min) / 100.0 * if dx != 0 { dx as f32 } else { -dy as f32 * 10.0 };
                    let nv = ((v + step) * 1e4).round() / 1e4;
                    let nv = nv.clamp(p.min.min(p.max), p.max.max(p.min));
                    let plug = self.chain_mut(ch).and_then(|c| c.get_mut(u)).unwrap();
                    match plug.params.iter_mut().find(|(k, _)| *k == p.name) { Some(e) => e.1 = nv, None => plug.params.push((p.name.clone(), nv)) }
                }
                return;
            }
            if self.any_held() { return; }
            if self.snd.param.is_none() {
                if dy != 0 { self.snd.inst = (self.snd.inst as i32 + dy).clamp(0, n_inst as i32 - 1) as usize; }
                if dx > 0 && !chain.is_empty() { self.snd.param = Some(0); self.snd.au = (0, 0); }
                return;
            }
            if dx < 0 && u == 0 { self.snd.param = None; return; }
            if dx != 0 { u = (u as i32 + dx).clamp(0, chain.len() as i32 - 1) as usize; r = r.min(rows(self, u) - 1); }
            if dy != 0 { r = (r as i32 + dy).clamp(0, rows(self, u) as i32 - 1) as usize; }
            self.snd.au = (u, r);
            return;
        }
        let k = if k == Act::Edit && self.is_held(Act::Velocity) { Act::Delete } else { k };
        match k {
            Act::Delete if !repeat && self.snd.param.is_some() && r >= chain[u].head_rows() => {
                if let Some(name) = self.shell.au_info.get(&chain[u].id).and_then(|i| i.params.get(r - chain[u].head_rows())).map(|p| p.name.clone()) {
                    self.au_back(ch, u, &name);
                }
            }
            Act::Link if !repeat && self.snd.param.is_some() && r >= chain[u].head_rows() => self.plug_lock(ch, u, r - chain[u].head_rows()),
            Act::Hear if !repeat => self.hear_key(ch, 60, 100, now),
            Act::Back => self.go_to(Area::Pattern),
            _ => {}
        }
    }

    /// The SETUP page: ↑↓ the setting, X+←→ / X+↑↓ the previous / next choice (applied by the shell
    /// when X is let go), ESC back.
    pub(super) fn setup_key(&mut self, k: Act, repeat: bool) {
        let (x_held, any) = (self.input.is_held(Act::Edit), self.any_held());
        let Some(s) = self.setup.as_mut() else { return self.go_to(Area::Pattern) };
        if s.rows.is_empty() { if k == Act::Back { self.util_leave(); } return; }
        self.setup_row = self.setup_row.min(s.rows.len() - 1);
        // waiting for a touch on an instrument: any key but the edit key leaves it
        if self.player.cue.learning() && !repeat && k != Act::Edit { self.player.cue.learn(false); if matches!(k, Act::Hear | Act::Back) { return; } }
        if k == Act::Hear && !repeat && s.rows[self.setup_row].key == "cue" { self.player.cue.learn(true); return; }
        if let Some((dx, dy)) = dir(k) {
            if x_held {
                let r = &mut s.rows[self.setup_row];
                let n = r.choices.len() as i32;
                if n > 0 {
                    let c = (r.cur as i32 + if dx != 0 { dx } else { -dy }).clamp(0, n - 1) as usize;
                    if c != r.cur { r.cur = c; s.changed = true; }
                }
                return;
            }
            if any || dy == 0 { return; }
            let n = s.rows.len() as i32;
            self.setup_row = (self.setup_row as i32 + dy).clamp(0, n - 1) as usize;
            return;
        }
        if k == Act::Back && !repeat { self.util_leave(); }
    }

    /// The MIXER page's strip under the cursor: its channel, sound and that sound's settings.
    pub fn mix_current(&self) -> (u8, &'static str, &'static [crate::sound::SoundParam]) {
        let list = self.mix_list();
        let (ch, s) = list[self.mix_at()];
        (ch, s, self.params_of(ch, s))
    }

    /// The MIXER page: one strip per instrument (as on the SOUNDS page) and the master. ←→ strip,
    /// ↑↓ row, X+←→ a step, X+↑↓ ten, BKSP the default; on MUTE / SOLO X+arrows or ENTER toggle
    /// (every column of the channel); elsewhere ENTER holds a test note.
    pub(super) fn mix_key(&mut self, k: Act, repeat: bool, now: f64) {
        use crate::sound::{strip_rows, MixRow};
        let n_inst = self.mix_list().len();
        self.mix.inst = self.mix_at();
        let (ch, name, params) = self.mix_current();
        let rows = strip_rows(ch, params);
        if rows.is_empty() { if k == Act::Back { self.go_to(Area::Pattern); } return; }
        self.mix.row = self.mix.row.min(rows.len() - 1);
        let row = rows[self.mix.row];
        // a rig's switches (ON, MAIN REV): flipped as MUTE is
        let flips = |i: usize| rig_of(ch).is_some() && crate::rig::is_switch(params[i].key);
        let row_key = |r: MixRow, ps: &[crate::sound::SoundParam]| match r { MixRow::Param(i, _) => ps[i].key, MixRow::Mute => "mute", MixRow::Solo => "solo" };
        if let Some((dx, dy)) = dir(k) {
            if self.is_held(Act::Edit) {
                match row {
                    MixRow::Param(i, _) if flips(i) => {}
                    MixRow::Param(i, _) => {
                        let p = &params[i];
                        let v = self.strip_value(ch, name, p);
                        self.strip_set(ch, name, p, p.nudge(v, if dx != 0 { dx } else { -dy * 10 }));
                    }
                    MixRow::Mute | MixRow::Solo => {}                             // X already switched it
                }
                return;
            }
            if self.any_held() { return; }
            if dx != 0 {
                // the next strip, on the same setting when it has it
                let key = row_key(row, params);
                self.mix.inst = (self.mix.inst as i32 + dx).clamp(0, n_inst as i32 - 1) as usize;
                let (c2, _, p2) = self.mix_current();
                let r2 = strip_rows(c2, p2);
                let line = crate::sound::row_line(row, params);
                self.mix.row = r2.iter().position(|r| row_key(*r, p2) == key)
                    .or_else(|| r2.iter().enumerate().min_by_key(|(_, r)| crate::sound::row_line(**r, p2).abs_diff(line)).map(|(i, _)| i)).unwrap_or(0);
            }
            if dy != 0 { self.mix.row = (self.mix.row as i32 + dy).clamp(0, rows.len() as i32 - 1) as usize; }
            return;
        }
        let k = if k == Act::Edit && self.is_held(Act::Velocity) { Act::Delete } else { k };   // Z+X: the default, as BKSP
        match k {
            Act::Edit if !repeat && matches!(row, MixRow::Mute | MixRow::Solo) => self.strip_toggle(ch, row == MixRow::Solo),   // X: on / off
            Act::Edit if !repeat => if let (MixRow::Param(i, _), Some(k)) = (row, rig_of(ch)) { if flips(i) { self.rigs[k].flip(params[i].key); } },
            Act::Delete if !repeat => if let MixRow::Param(i, _) = row { self.strip_set(ch, name, &params[i], params[i].default) },
            Act::Hear if !repeat => match row {
                MixRow::Mute | MixRow::Solo => self.strip_toggle(ch, row == MixRow::Solo),
                MixRow::Param(..) => self.hear_test(ch, snd_auto_note(params, None), now),
            },
            Act::Back => self.go_to(Area::Pattern),
            _ => {}
        }
    }
    /// The CC numbers worth offering a CC column, in order, named: what each drives in its channel's
    /// built-in sound, or (no sound there) the usual MIDI meanings. The popup lists them; X+↑↓ walks them.
    pub fn cc_choices(&self, track: usize) -> Vec<(u8, String)> {
        let Some(t) = self.song.tracks.get(track) else { return vec![] };
        let sound = if self.shell.sound_on { crate::sound::instruments(&self.song).into_iter().find(|(c, _)| *c == t.ch).map(|(_, s)| s) } else { None };
        let mut v: Vec<(u8, String)> = match sound {
            Some(s) => {
                let ps = self.params_of(t.ch, s);
                let mut v: Vec<(u8, String)> = vec![];
                for (n, _) in crate::sound::CC_KEYS {
                    if v.iter().any(|(m, _)| *m == n) { continue; }
                    if let Some(i) = crate::sound::cc_param(ps, n) { v.push((n, crate::sound::long_name(&ps[i]))); }
                }
                v
            }
            None => crate::sound::MIDI_CCS.iter().map(|(n, s)| (*n, s.to_string())).collect(),
        };
        v.sort_by_key(|(n, _)| *n);
        v
    }

    /// The instrument (index in `sound::instruments`) that plays channel `ch`, if any.
    pub(super) fn inst_of(&self, ch: u8) -> Option<usize> { crate::sound::instruments(&self.song).iter().position(|(c, _)| *c == ch && *c != crate::model::MASTER_CH) }

    /// The first column on channel `ch`, unless the cursor's column is on it already.
    pub(super) fn col_on(&mut self, ch: u8) {
        if self.song.tracks.get(self.cur_v).is_some_and(|t| t.ch == ch) { return; }
        if let Some(i) = self.song.tracks.iter().position(|t| t.ch == ch && !t.points()) { self.cur_v = i; self.cur_fx = None; self.clamp_row(); }
    }

    /// The layout map, above the song map's dots on the pattern screen; V + U I O P step on it (V tapped: the next one).
    /// Multitrack in the middle, mono (one column) left, split bar right, harmonic (six bars as degrees) on top.
    ///
    /// ```text
    ///          HARM
    ///   MONO   MULTI   SPLIT
    ///          DRUM
    /// ```
    /// DRUM only where the cursor's view is made of drum columns (`drum_lanes`); elsewhere steps pass it by.
    pub const LAYOUT_MAP: [(Layout, bool, i32, i32); 5] =
        [(Layout::Overview, false, 1, 0), (Layout::Bars, false, 0, 1), (Layout::Columns, false, 1, 1), (Layout::Columns, true, 2, 1), (Layout::Drums, false, 1, 2)];

    /// How many of `TRK_FIELDS` the tracks page shows: SOUND with the sound engine, AU FX where there are Audio Units.
    pub fn trk_fields(&self) -> usize { 8 + usize::from(self.shell.sound_on) + usize::from(self.shell.sound_on && !self.shell.au_effects.is_empty()) }
    /// A track's SOUND as one choice: a built-in sound (its index in SOUNDS), else past them its channel's Audio Unit
    /// instrument (its place in `au_instruments`; one not installed here: past the last).
    pub fn sound_choice(&self, i: usize) -> usize {
        let t = &self.song.tracks[i];
        match self.chain(t.ch).and_then(|c| c.first()).filter(|p| p.is_instrument()) {
            Some(p) => SOUNDS.len() + self.shell.au_instruments.iter().position(|(id, _)| *id == p.id).unwrap_or(self.shell.au_instruments.len()),
            None => t.sound as usize % SOUNDS.len(),
        }
    }
    /// The built-in sound channel `ch` plays ("": none).
    fn chan_sound(&self, ch: u8) -> &'static str { crate::sound::instruments(&self.song).into_iter().find(|(c, s)| *c == ch && *s != crate::sound::AU).map_or("", |(_, s)| s) }
    /// Pick a SOUND: a built-in one takes the channel's Audio Units away; an Audio Unit instrument goes first in the
    /// channel's chain (its effects stay) and the track's built-in sound goes back to none (MIDI).
    pub fn set_sound_choice(&mut self, i: usize, to: usize) {
        let ch = self.song.tracks[i].ch;
        if to < SOUNDS.len() {
            let was = self.chan_sound(ch);
            self.song.tracks[i].sound = to as u8;
            // its CROSSFADE settings go along, so the old sound crosses into the new one by them
            let now = self.chan_sound(ch);
            crate::sound::carry_xfade(&mut self.song, ch, was, now);
            // off an instrument with its own velocity / length: the plain ones again (where they weren't changed)
            let was = self.chain(ch).and_then(|c| c.first()).filter(|p| p.is_instrument()).and_then(|p| crate::model::sound_defaults(&p.name));
            if let Some(old) = was {
                for t in self.song.tracks.iter_mut().filter(|t| t.ch == ch && (t.vel, t.len) == old) { (t.vel, t.len) = (DEFAULT_NOTE.vel, crate::model::pct_of_len(DEFAULT_NOTE.len)); }
            }
            // its Audio Unit instrument goes; its effects stay, now on the built-in sound
            if let Some(c) = self.chain_mut(ch) { c.retain(|p| !p.is_instrument()); if c.is_empty() { self.song.plugins.remove(&ch); } }
        } else if let Some((id, name)) = self.shell.au_instruments.get(to - SOUNDS.len()).cloned() {
            for t in self.song.tracks.iter_mut().filter(|t| t.ch == ch) { t.sound = 0; }
            let chain = self.song.plugins.entry(ch).or_default();
            let was = chain.first().filter(|p| p.is_instrument()).map(|p| p.name.clone());
            chain.retain(|p| !p.is_instrument());
            chain.insert(0, crate::model::Plug::new(&id, &name));
            // an instrument with its own velocity / length for new notes (Pianoteq: 40 %, a beat), on the channel's
            // columns still at the last instrument's (or the plain) ones
            let old = was.as_deref().and_then(crate::model::sound_defaults).unwrap_or((DEFAULT_NOTE.vel, crate::model::pct_of_len(DEFAULT_NOTE.len)));
            let new = crate::model::sound_defaults(&name).unwrap_or((DEFAULT_NOTE.vel, crate::model::pct_of_len(DEFAULT_NOTE.len)));
            for t in self.song.tracks.iter_mut().filter(|t| t.ch == ch && (t.vel, t.len) == old) { (t.vel, t.len) = new; }
        }
    }
    /// The AU FX choice: 0 none, else 1 + the first effect's place in `au_effects` (past the last: not installed here).
    pub fn fx_choice(&self, i: usize) -> usize {
        let ch = self.song.tracks[i].ch;
        self.chain(ch).and_then(|c| c.iter().find(|p| !p.is_instrument()))
            .map_or(0, |p| 1 + self.shell.au_effects.iter().position(|(id, _)| *id == p.id).unwrap_or(self.shell.au_effects.len()))
    }
    /// Pick the AU FX (the chain's first effect; none takes them all away): behind an Audio Unit instrument or, since
    /// 2026-11-27, a built-in sound (after its own effects).
    pub fn set_fx_choice(&mut self, i: usize, to: usize) {
        let ch = self.song.tracks[i].ch;
        if !self.chain(ch).and_then(|c| c.first()).is_some_and(|p| p.is_instrument()) && !self.channel_sounds(ch) { return; }
        let chain = self.song.plugins.entry(ch).or_default();
        let first_fx = chain.iter().position(|p| !p.is_instrument());
        match (to.checked_sub(1).and_then(|k| self.shell.au_effects.get(k)), first_fx) {
            (None, _) => chain.retain(|p| p.is_instrument()),
            (Some((id, name)), Some(at)) => chain[at] = crate::model::Plug::new(id, name),
            (Some((id, name)), None) => chain.push(crate::model::Plug::new(id, name)),
        }
        if chain.is_empty() { self.song.plugins.remove(&ch); }
    }
    /// Whether channel `ch` plays a built-in sound (one of its note columns has one).
    pub fn channel_sounds(&self, ch: u8) -> bool {
        self.shell.sound_on && self.song.tracks.iter().any(|t| t.ch == ch && t.sound != 0 && !t.points())
    }
}

/// The test note when the TEST line has none: the setting's own (a drum's key), else the sound's first one.
pub fn snd_auto_note(params: &[crate::sound::SoundParam], param: Option<usize>) -> Option<u8> {
    param.and_then(|i| params.get(i)).map(|p| p.note).filter(|n| *n > 0).or_else(|| params.iter().map(|p| p.note).find(|n| *n > 0))
}
