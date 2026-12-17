//! The multi sound on the SOUNDS page (2026-11-28): its MULTI setting picks a multisample from the library, Elektron
//! style: D + ↑↓ the next / previous instrument, D + ←→ the next / previous pack (each heard as soon as it is there:
//! ENTER plays it), D tapped opens the browser over the settings (packs, their instruments, what each holds), BKSP none.

use super::*;
use crate::multis::Entry;

impl App {
    /// The library's multisamples again (a pack added while the app runs).
    pub fn rescan_multis(&mut self) {
        self.shell.multis = crate::multis::scan(&crate::multis::root(&self.files.root));
    }

    /// The multisample channel `ch` plays (its path under `multis::DIR`), if any.
    pub fn multi_of(&self, ch: u8) -> Option<&str> { self.song.multis.get(&ch).map(String::as_str) }

    /// Where channel `ch`'s multisample is in the library's list.
    fn multi_index(&self, ch: u8) -> Option<usize> {
        let p = self.multi_of(ch)?;
        self.shell.multis.iter().position(|e| e.rel == p)
    }

    fn set_multi(&mut self, ch: u8, rel: Option<String>) {
        match rel { Some(r) => { self.song.multis.insert(ch, r); } None => { self.song.multis.remove(&ch); } }
    }

    /// D + arrows on MULTI: ↑↓ the next / previous instrument (on into the next pack), ←→ the next / previous pack's
    /// first (round at the ends). With none yet: the first.
    pub(super) fn multi_step(&mut self, ch: u8, dx: i32, dy: i32) {
        let list = &self.shell.multis;
        if list.is_empty() { return; }
        let to = match self.multi_index(ch) {
            None => 0,
            Some(i) if dx != 0 => pack_jump(list, i, dx),
            Some(i) => (i as i32 - dy).rem_euclid(list.len() as i32) as usize,
        };
        self.set_multi(ch, Some(list[to].rel.clone()));
    }

    /// D tapped on MULTI: the browser, on the channel's instrument (else the first).
    pub(super) fn open_browse(&mut self, ch: u8) {
        let at = self.multi_index(ch).unwrap_or(0);
        self.snd.browse = Some(Browse { ch, at, before: self.multi_of(ch).map(str::to_string), confirm: None, msg: None });
    }

    /// The browser's keys: ↑↓ the instruments (each lands in the song, so ENTER plays it), ←→ the packs, D (tapped)
    /// keeps the one it is on and closes, ESC puts back what was there and closes, BKSP none.
    pub(super) fn browse_key(&mut self, k: Act, repeat: bool, now: f64) {
        let Some(b) = self.snd.browse.clone() else { return };
        let n = self.shell.multis.len();
        // asking whether to move it to the trash: arrows choose, D / ENTER do what is chosen, ESC / BKSP no; nothing else
        if let Some(yes) = b.confirm {
            if repeat { return; }
            if dir(k).is_some_and(|(dx, dy)| dx != 0 || dy != 0) { if let Some(br) = &mut self.snd.browse { br.confirm = Some(!yes); } }
            else if k == Act::Hear { self.browse_confirm(); }
            else if matches!(k, Act::Back | Act::Delete) { if let Some(br) = &mut self.snd.browse { br.confirm = None; } }
            return;
        }
        // X + D (as on the files page): ask whether to move the instrument under the cursor to the trash
        if k == Act::Edit && self.is_held(Act::Velocity) {
            if !repeat && b.at < n { if let Some(br) = &mut self.snd.browse { br.confirm = Some(false); br.msg = None; } }
            return;
        }
        if let Some((dx, dy)) = dir(k) {
            if self.any_held() || n == 0 { return; }
            let at = if dx != 0 { pack_jump(&self.shell.multis, b.at.min(n - 1), dx) } else { (b.at as i32 + dy).rem_euclid(n as i32) as usize };
            self.set_multi(b.ch, Some(self.shell.multis[at].rel.clone()));
            if let Some(br) = &mut self.snd.browse { br.at = at; br.msg = None; }
            return;
        }
        match k {
            Act::Hear if !repeat => {
                let (ch, _, params) = self.snd_current();
                self.hear_test(ch, snd_auto_note(params, self.snd.param), now);
            }
            Act::Delete if !repeat => self.set_multi(b.ch, None),
            Act::Back => { self.set_multi(b.ch, b.before); self.snd.browse = None; }
            _ => {}
        }
    }

    /// D tapped while the browser is open: keep what it is on (none yet: the one under the cursor) and close.
    pub(super) fn browse_tap(&mut self) {
        if self.snd.browse.as_ref().is_some_and(|b| b.confirm.is_some()) { return self.browse_confirm(); }
        let Some(b) = self.snd.browse.take() else { return };
        if self.multi_of(b.ch).is_none() { if let Some(e) = self.shell.multis.get(b.at) { self.song.multis.insert(b.ch, e.rel.clone()); } }
    }

    /// The question answered: on no, closed; on yes, the instrument under the cursor moved to `Multisamples/Trash`
    /// (nothing deleted; every channel playing it lets go of it, the cursor on the one after it), or, one in the trash,
    /// back into Captured (`multis::restore`; the cursor on it). Either lands in the song, as landing on it does.
    fn browse_confirm(&mut self) {
        use crate::multis::{in_trash, restore, trash, trash_target, TRASH};
        let Some(b) = self.snd.browse.as_mut() else { return };
        let yes = b.confirm.take() == Some(true);
        let Some(e) = self.shell.multis.get(b.at).cloned().filter(|_| yes) else { return };
        let (ch, at) = (b.ch, b.at);
        let root = crate::multis::root(&self.files.root);
        // what goes: the folder (or the file), and so every instrument under it
        let target = trash_target(&root, &e.rel);
        let gone: Vec<String> = self.shell.multis.iter().filter(|x| root.join(&x.rel).starts_with(&target)).map(|x| x.rel.clone()).collect();
        let restoring = in_trash(&e.rel);
        // where the cursor goes: the instrument it comes back as, else the next one left (the one before at the end)
        let land = if restoring { restore(&root, &e.rel).map(Some) } else { trash(&root, &e.rel).map(|_| None) };
        let Some(b) = self.snd.browse.as_mut() else { return };
        let to = match land {
            Err(err) => { b.msg = Some(format!("can't move {}: {err}", e.name)); return; }
            Ok(Some(now)) => { b.msg = Some(format!("{} is back in {}", e.name, now.rsplit_once('/').map_or(now.as_str(), |x| x.0))); now }
            Ok(None) => {
                b.msg = Some(format!("{} moved to Multisamples/{TRASH} (nothing deleted)", e.name));
                let list = &self.shell.multis;
                list[at + 1..].iter().chain(list[..at].iter().rev()).find(|x| !gone.contains(&x.rel)).map_or(String::new(), |x| x.rel.clone())
            }
        };
        if b.before.as_ref().is_some_and(|r| gone.contains(r)) { b.before = None; }
        self.song.multis.retain(|_, r| !gone.contains(r));
        self.rescan_multis();
        let n = self.shell.multis.len();
        let at = self.shell.multis.iter().position(|x| x.rel == to).unwrap_or(at.min(n.saturating_sub(1)));
        if let Some(br) = &mut self.snd.browse { br.at = at; }
        if n > 0 { self.set_multi(ch, Some(self.shell.multis[at].rel.clone())); }
    }

    /// The browser's list, its packs (each with its first instrument's place) and the pack the cursor is in.
    pub fn browse_view(&self) -> Option<BrowseView<'_>> {
        let b = self.snd.browse.as_ref()?;
        let list = &self.shell.multis[..];
        let packs = crate::multis::packs(list);
        let pk = packs.iter().rposition(|(_, i)| *i <= b.at).unwrap_or(0);
        Some((b, list, packs, pk))
    }
}

/// What the browser shows: its state, the library's list, its packs (name, first instrument) and the cursor's pack.
pub type BrowseView<'a> = (&'a Browse, &'a [Entry], Vec<(&'a str, usize)>, usize);

/// The first instrument of the pack `d` packs on from the one holding `i` (round).
fn pack_jump(list: &[Entry], i: usize, d: i32) -> usize {
    let packs = crate::multis::packs(list);
    if packs.is_empty() { return 0; }
    let here = packs.iter().rposition(|(_, s)| *s <= i).unwrap_or(0);
    packs[(here as i32 + d).rem_euclid(packs.len() as i32) as usize].1
}
