use super::*;

impl App {
    /// Use (and keep) the key map in this file: read it now, write it on every change.
    pub fn use_keys_file(&mut self, path: PathBuf) {
        self.keys = std::fs::read_to_string(&path).map(|t| crate::keys::KeyMap::from_text(&t)).unwrap_or_default();
        self.keys_file = Some(path);
    }
    pub(super) fn save_keys(&self) {
        if let Some(p) = &self.keys_file {
            if let Some(d) = p.parent() { let _ = std::fs::create_dir_all(d); }
            let tmp = p.with_extension("tmp");
            if std::fs::write(&tmp, self.keys.to_text()).is_ok() { let _ = std::fs::rename(&tmp, p); }
        }
    }
    /// What a letter does, in a few words: its first line on the help page.
    pub(super) fn job_of(&self, l: Key) -> String {
        crate::help::stops(true).iter().find(|s| s.tok.is_some_and(|t| t.1 == l)).map_or(String::new(), |s| crate::help::show_text(s.desc, &self.keys))
    }
    /// The keyboard key that does `l`'s job now.
    pub(super) fn kc(&self, l: Key) -> char { key_name(self.keys.physical(l)) }

    /// The help page: arrows walk its keys, ENTER on one remaps it (then the new key; if that one has a
    /// job, ENTER again swaps the two), BKSP puts it back on its own key, Space plays, ESC (or H) closes.
    pub(super) fn help_key(&mut self, k: Act, repeat: bool, now: f64) {
        // TAB: the next page; on the controller's pages ←→ turn them (their keys are not remapped)
        if k == Act::NextArea && !repeat && self.help.mode == HelpMode::Browse && self.help.page < HELP_PAGES.len() { self.help.page = (self.help.page + 1) % HELP_PAGES.len(); self.help.msg = None; return; }
        if self.help.page > 0 {
            match (k, dir(k)) {
                (_, Some((dx, 0))) if dx != 0 && self.help.page < HELP_PAGES.len() => self.help.page = (self.help.page as i32 + dx).clamp(0, HELP_PAGES.len() as i32 - 1) as usize,
                (Act::Play, _) if !repeat => self.toggle_play(now),
                (Act::Back, _) => self.util_leave(),
                _ => {}
            }
            return;
        }
        let stops = crate::help::stops(self.shell.sound_on);
        self.help.cur = self.help.cur.min(stops.len() - 1);
        if let Some((dx, dy)) = dir(k) {
            if self.help.mode == HelpMode::Browse { self.help.cur = crate::help::step(&stops, self.help.cur, dx, dy); self.help.msg = None; }
            return;
        }
        let here = stops[self.help.cur];
        match (self.help.mode, k) {
            (_, Act::Play) if !repeat => self.toggle_play(now),
            (HelpMode::Confirm(l, p), Act::Hear) if !repeat => {
                let (old, other) = (self.keys.physical(l), self.keys.logical(p));
                self.keys.put(l, p);
                self.save_keys();
                self.help.mode = HelpMode::Browse;
                self.help.msg = Some(format!("swapped: {} now does {} · {} does {}", key_name(p), self.job_of(l), key_name(old), self.job_of(other)));
            }
            (HelpMode::Confirm(..), Act::Back) => { self.help.mode = HelpMode::Browse; self.help.msg = Some("left as it was".into()); }
            (HelpMode::Browse, Act::Hear) if !repeat => match here.tok {
                Some((_, l)) => {
                    self.help.mode = HelpMode::Waiting(l);
                    self.help.msg = Some(format!("press the new key for {} ({}) · ESC: leave it", self.kc(l), self.job_of(l)));
                }
                None => self.help.msg = Some("nothing to remap here: only letter keys move".into()),
            },
            (HelpMode::Browse, Act::Delete) if !repeat => if let Some((_, l)) = here.tok {
                if self.keys.physical(l) == l { self.help.msg = Some(format!("{} is on its own key", key_name(l))); }
                else { self.keys.reset(l); self.save_keys(); self.help.msg = Some(format!("{} is back on its own key", key_name(l))); }
            },
            (HelpMode::Browse, Act::Back) => self.util_leave(),
            _ => {}
        }
    }

    /// The key pressed for a remap (as it is on the keyboard).
    pub(super) fn help_new_key(&mut self, p: Key) {
        let HelpMode::Waiting(l) = self.help.mode else { return };
        if p == Key::Escape { self.help.mode = HelpMode::Browse; self.help.msg = Some("left as it was".into()); return; }
        if crate::keys::letter(p).is_none() { self.help.msg = Some(format!("a letter key for {} ({}), or ESC", self.kc(l), self.job_of(l))); return; }
        if self.keys.physical(l) == p { self.help.mode = HelpMode::Browse; self.help.msg = Some(format!("{} is that key already", key_name(p))); return; }
        let m = self.keys.logical(p);
        self.help.mode = HelpMode::Confirm(l, p);
        self.help.msg = Some(format!("{} is in use ({}) · ENTER: swap them, that goes to {} · ESC: leave it", key_name(p), self.job_of(m), self.kc(l)));
    }
}

impl App {
    /// (2026-11-27) A hint with its keys named for what the player last used: the keyboard (as remapped) or the
    /// controller (`help::hint`).
    pub fn hint(&self, d: &str) -> String { crate::help::hint(d, &self.keys, self.pad.active) }
}
