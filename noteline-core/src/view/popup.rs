use super::*;


/// The fx kinds map, where its cursor is: open (edit tapped on an fx), or while A + edit are held on one
/// (A + edit + ↑↓ step the kind: the map shows where it is).
pub fn fx_map_shown(app: &App) -> Option<(usize, usize)> {
    if app.help.open || app.focus != Focus::Pattern { return None; }
    let n = app.note_at()?;
    let i = app.cur_fx?;
    if let Some(p) = app.fx_map { return Some(p); }                 // open: over an fx or its "+"
    let f = *n.fx.get(i)?;
    if app.is_held(Act::Edit) && app.phys_held(Key::A) { return app.fx_map_pos(&f); }
    None
}

/// The fx kinds as a map, M8 style: a row per family (time, pitch, touch), each kind as it shows on a note with
/// its name under it, the cursor's cell boxed in cyan, the fx's own kind in white; beside the fx slot.
/// A map of named rows of cells (M8 style: the fx kinds map, the marks map) drawn as a box: its title, each row's name
/// (once for rows of the same name in a run), the cursor's cell lit, the hint at its foot; `cell(c, (row, col), x, y, on)`
/// draws each cell's own part (`x`, `y`: its top left; `cw` × `ch` with the gap). `x_of(w)` places it across; down it
/// keeps the cursor's row beside `y`. Its rectangle (x, top, w, h).
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_grid_box(c: &mut Canvas, title: &str, rows: &[(&str, usize)], (cw, ch, lw): (f32, f32, f32), hint: &str,
    cur: (usize, usize), x_of: impl Fn(f32) -> f32, y: f32, mut cell: impl FnMut(&mut Canvas, (usize, usize), f32, f32, bool)) -> (f32, f32, f32, f32) {
    let cols = rows.iter().map(|r| r.1).max().unwrap_or(1) as f32;
    let w = (lw + cols * cw + 16.0).max(c.measure(hint, Face::R12) + 28.0);
    let h = 30.0 + rows.len() as f32 * ch + 26.0;
    let x = x_of(w);
    let top = (y - 30.0 - cur.0 as f32 * ch - ch / 2.0).clamp(12.0, H as f32 - 50.0 - h);
    c.bar(x, top, w, h, col::BG);
    c.stroke_rect(x, top, w, h, col::BOX_DIM);
    c.text(title, x + 14.0, top + 14.0, Face::R12, col::DIM, Align::Left);
    for (r, &(row_name, n)) in rows.iter().enumerate() {
        let ry = top + 30.0 + r as f32 * ch;
        if r == 0 || rows[r - 1].0 != row_name { c.text(row_name, x + 14.0, ry + ch / 2.0, Face::R12, col::DIM, Align::Left); }
        for ci in 0..n {
            let cx = x + lw + ci as f32 * cw;
            let on = (r, ci) == cur;
            if on { c.bar_a(cx, ry + 2.0, cw - 6.0, ch - 4.0, col::CYAN, 0.15); c.stroke_rect(cx, ry + 2.0, cw - 6.0, ch - 4.0, col::CYAN); }
            cell(c, (r, ci), cx, ry, on);
        }
    }
    c.text(hint, x + 14.0, top + h - 13.0, Face::R12, col::DIM, Align::Left);
    (x, top, w, h)
}

pub(super) fn draw_fx_map(c: &mut Canvas, app: &App, cur: (usize, usize), at: (f32, f32, f32)) {
    use crate::model::FxKind;
    let Some(n) = app.note_at() else { return };
    let f = app.cur_fx.and_then(|i| n.fx.get(i).copied());          // None: the "+" slot, a new one
    let map = app.fx_map_rows();
    let rows: Vec<(&str, usize)> = map.iter().map(|r| (r.0, r.1.len())).collect();
    let hint = app.hint("{D} pick · {G} hear it · {X} back");
    let x_of = |w: f32| if at.1 + 10.0 + w <= W as f32 - 12.0 { at.1 + 10.0 } else { (at.0 - 10.0 - w).max(12.0) };
    draw_grid_box(c, if f.is_some() { "FX" } else { "NEW FX" }, &rows, (92.0, 40.0, 58.0), &hint, cur, x_of, at.2, |c, (r, ci), cx, y, on| {
        let g = map[r].1[ci];
        let own = f.is_some_and(|f| f.kind == g.kind && (g.kind != FxKind::Art || f.val == g.val));
        // the value picking it would give (the slot's own, the column's last, else the default): what LT plays
        let label = if g.kind == FxKind::Ton && !own { "key".to_string() } else { app.fx_candidate(g).label() };
        let lc = if on || own { col::TEXT } else { col::DIM };
        c.text(&label, cx + 8.0, y + 13.0, Face::B13, lc, Align::Left);
        let name = if g.kind == FxKind::Art { crate::sound::art(g.val).1 } else { g.kind.name() };
        c.text(name, cx + 8.0, y + 28.0, Face::R12, if on { col::TEXT } else { col::DIM }, Align::Left);
    });
}

/// A small list over the page, next to the field being changed, showing what X+↑↓ chooses from
/// (M8 style): the CC numbers and what they drive, scales, sounds, fx kinds, a setting's names.
#[derive(Clone, Debug, PartialEq)]
pub struct Popup {
    pub title: String, pub items: Vec<(String, String)>, pub cur: usize,
    /// subgroups shown as tabs over the list (PRESET), the one shown; empty: none
    pub tabs: Vec<String>, pub tab: usize,
}

/// A setting that picks from a list: its choices, in tabs when it has subgroups (the list only the shown one's).
fn pick_popup(p: &crate::sound::SoundParam, names: &[&str], v: f32) -> Option<Popup> {
    // a published delay patch: its delays' times
    let about = |i: usize| match crate::delays::of(p.key, i) {
        Some(d) => d.bands.iter().map(|b| format!("{:.0}", b.ms * b.tap / 100.0)).collect::<Vec<_>>().join(" ") + " ms",
        None => String::new(),
    };
    let v = v.round().max(0.0) as usize;
    // in subgroups: the subgroups as tabs, the list only the shown one's
    if let Some(g) = p.sub.get(v) {
        let tabs = p.subs();
        let idx: Vec<usize> = p.pick_order().into_iter().filter(|i| p.sub.get(*i) == Some(g) && *i < names.len()).collect();
        return Some(Popup {
            title: p.label.into(), items: idx.iter().map(|i| (names[*i].to_string(), about(*i))).collect(),
            cur: idx.iter().position(|i| *i == v).unwrap_or(0),
            tab: tabs.iter().position(|t| t == g).unwrap_or(0), tabs: tabs.iter().map(|t| t.to_string()).collect(),
        });
    }
    let idx: Vec<usize> = p.pick_order().into_iter().filter(|i| *i < names.len()).collect();
    Some(Popup { tabs: vec![], tab: 0, title: p.label.into(), items: idx.iter().map(|i| (names[*i].to_string(), about(*i))).collect(), cur: idx.iter().position(|i| *i == v).unwrap_or(0) })
}

/// The popup for what the cursor is changing (while X is held), if it chooses from a list.
pub fn popup(app: &App) -> Option<Popup> {
    use crate::app::TrkField;
    if !app.is_held(Act::Edit) || app.help.open { return None; }
    match app.focus {
        Focus::Tracks => {
            if let Some((line, slot)) = app.trk.view {          // the views block: which column goes in this place
                let vi = *app.song.views().get(line)?.get(slot)?;
                let items = (0..app.song.tracks.len()).map(|i| ((i + 1).to_string(), app.song.track_name(i))).collect();
                return Some(Popup { tabs: vec![], tab: 0, title: format!("VIEW {} COLUMN", line + 1), items, cur: vi });
            }
            let t = app.song.tracks.get(app.trk.cur)?;
            match (app.trk.field, t.cc()) {
                (TrkField::Cc | TrkField::Sound, Some(n)) => {   // the number, or what it drives: one choice
                    let mut items: Vec<(u8, String)> = app.cc_choices(app.trk.cur);
                    if !items.iter().any(|(m, _)| *m == n) { items.push((n, "—".into())); items.sort_by_key(|(m, _)| *m); }
                    let cur = items.iter().position(|(m, _)| *m == n)?;
                    let title = match crate::sound::instruments(&app.song).iter().find(|(c, _)| *c == t.ch && app.shell.sound_on) {
                        Some((_, s)) => format!("CC → {s}"), None => format!("CC → MIDI ch {}", t.ch + 1) };
                    Some(Popup { tabs: vec![], tab: 0, title, items: items.into_iter().map(|(m, s)| (m.to_string(), s)).collect(), cur })
                }
                (TrkField::Root, None) => Some(Popup { tabs: vec![], tab: 0, title: "ROOT".into(), items: ROOTS.iter().map(|s| (s.to_string(), String::new())).collect(), cur: t.root.rem_euclid(12) as usize }),
                (TrkField::Kind, _) => Some(Popup { tabs: vec![], tab: 0, title: "KIND".into(), items: vec![("notes".into(), String::new()), ("CC".into(), "a controller curve".into())], cur: t.cc().is_some() as usize }),
                (TrkField::Ch, _) => {                           // each channel with the columns on it
                    let items = (0..16u8).map(|ch| {
                        let on: Vec<String> = (0..app.song.tracks.len()).filter(|i| app.song.tracks[*i].ch == ch).map(|i| app.song.track_name(i)).collect();
                        let d = if on.len() > 3 { format!("{} +{}", on[..3].join(" "), on.len() - 3) } else { on.join(" ") };
                        ((ch + 1).to_string(), d)
                    }).collect();
                    Some(Popup { tabs: vec![], tab: 0, title: "MIDI CHANNEL".into(), items, cur: t.ch as usize })
                }
                (TrkField::Scale, None) => Some(Popup { tabs: vec![], tab: 0, title: "SCALE".into(), items: SCALES.iter().map(|s| (s.0.to_string(), String::new())).collect(), cur: t.scale }),
                (TrkField::Sound, None) if app.shell.sound_on => {          // the built-in sounds, then the Audio Units
                    let mut items: Vec<(String, String)> = SOUNDS.iter().map(|s| (s.to_string(), String::new())).collect();
                    items.extend(app.shell.au_instruments.iter().map(|(_, n)| (n.clone(), "Audio Unit".to_string())));
                    let cur = app.sound_choice(app.trk.cur);
                    if cur == items.len() { items.extend(app.chain(t.ch).and_then(|c| c.first()).map(|p| (p.name.clone(), "not installed here".to_string()))); }
                    Some(Popup { tabs: vec![], tab: 0, title: "SOUND".into(), items, cur })
                }
                (TrkField::Fx, None) => {
                    let mut items = vec![("none".to_string(), String::new())];
                    items.extend(app.shell.au_effects.iter().map(|(_, n)| (n.clone(), String::new())));
                    let cur = app.fx_choice(app.trk.cur);
                    if cur == items.len() { items.extend(app.chain(t.ch).and_then(|c| c.iter().find(|p| !p.is_instrument())).map(|p| (p.name.clone(), "not installed here".to_string()))); }
                    Some(Popup { tabs: vec![], tab: 0, title: "AU EFFECT".into(), items, cur })
                }
                _ => None,
            }
        }
        Focus::Setup => {
            let r = app.setup.as_ref()?.rows.get(app.setup_row)?;
            Some(Popup { tabs: vec![], tab: 0, title: r.label.clone(), items: r.choices.iter().map(|s| (s.clone(), String::new())).collect(), cur: r.cur })
        }
        Focus::Sounds | Focus::Rig(_) => {
            // a rig page's list: its instrument's choices (its settings are numbers)
            if app.rig_here().is_some() && app.snd.param.is_none() {
                match app.rig_row() {
                    crate::app::RigRow::Inst => {
                        let (names, cur) = app.rig_choices();
                        return Some(Popup { tabs: vec![], tab: 0, title: "INSTRUMENT".into(), items: names.into_iter().map(|n| (n, String::new())).collect(), cur });
                    }
                    crate::app::RigRow::Set(_) => return None,
                    _ => {}
                }
            }
            if app.rig_here().is_some_and(|k| app.rigs[k].own.on) && app.snd.plug.is_none() {
                // the app's own sounds: they are on the page; the phrases have a list, and the settings that pick from one
                app.snd.param?;
                let at = app.rig_page.own_at?;
                if at > 0 {
                    let p = app.own_param(at)?;
                    let crate::sound::Fmt::Pick(names) = p.fmt else { return None };
                    return pick_popup(p, names, app.own_value(p)).map(|q| Popup { title: crate::app::OWN_ROWS[at].1.into(), ..q });
                }
                return Some(Popup { tabs: vec![], tab: 0, title: "PHRASE".into(), items: crate::phrase::PHRASES.iter().map(|n| (n.to_string(), String::new())).collect(), cur: app.own_phrase() });
            }
            let (ch, name, ps) = app.snd_current();
            // (2026-11-27) an Audio Unit effect's row / page: its own lists, never its instrument's
            if let Some(s) = app.snd.plug {
                let one = |title: String, items: Vec<String>, cur: usize| Some(Popup { tabs: vec![], tab: 0, title, items: items.into_iter().map(|n| (n, String::new())).collect(), cur });
                if s == crate::app::ADD_FX || app.snd.param.is_none() {
                    let (names, cur) = app.fx_choices()?;
                    return one("AU EFFECT".into(), names, cur);
                }
                let plug = app.chain(ch)?.get(s)?;
                let info = app.shell.au_info.get(&plug.id)?;
                let (what, _) = app.plug_cur(ch, s);
                return match what {
                    // the plugin's preset files (Valhalla's): its groups as tabs, the shown group's presets (the folder
                    // under the group beside each)
                    crate::aufx::What::Preset if app.plug_files(ch, s).is_some() => {
                        let files = app.plug_files(ch, s)?;
                        let tabs = crate::aufx::files::tabs(&files);
                        let at = app.plug_file_at(ch, s);
                        let tab = at.map_or_else(|| tabs[0].clone(), |k| files[k].tab.clone());
                        let idx: Vec<usize> = (0..files.len()).filter(|k| files[*k].tab == tab).collect();
                        Some(Popup {
                            title: format!("{} PRESET", plug.name.strip_prefix("Valhalla").unwrap_or(&plug.name).to_uppercase()),
                            items: idx.iter().map(|k| (files[*k].name.clone(), files[*k].sub.clone())).collect(),
                            cur: at.and_then(|a| idx.iter().position(|k| *k == a)).unwrap_or(0),
                            tab: tabs.iter().position(|t| *t == tab).unwrap_or(0), tabs,
                        })
                    }
                    crate::aufx::What::Preset if !info.presets.is_empty() => {
                        let cur = plug.preset.and_then(|n| info.presets.iter().position(|(k, _)| *k == n)).unwrap_or(0);
                        one(format!("{} PRESET", plug.name.to_uppercase()), info.presets.iter().map(|(_, n)| n.clone()).collect(), cur)
                    }
                    crate::aufx::What::Param(pi) => {
                        let p = info.params.get(pi)?;
                        let face = crate::aufx::face(&plug.id);
                        let listed = p.is_list() || face.and_then(|f| f.read(&p.name)).is_some_and(|r| matches!(r, crate::aufx::Read::Names(_)));
                        if !listed || p.unit == 2 { return None; }          // a knob, or two choices: no list
                        let (names, cur) = crate::aufx::choices(face, p, app.au_value(ch, s, pi));
                        one(crate::aufx::spaced(&p.name).to_uppercase(), names, cur)
                    }
                    _ => None,
                };
            }
            if name == crate::sound::AU {                     // an Audio Unit's PRESET row: its presets
                let (u, r) = app.snd.au;
                let plug = app.chain(ch)?.get(u)?;
                let info = app.shell.au_info.get(&plug.id)?;
                if r + 1 != plug.head_rows() || info.presets.is_empty() { return None; }
                let cur = plug.preset.and_then(|n| info.presets.iter().position(|(k, _)| *k == n)).unwrap_or(0);
                return Some(Popup { tabs: vec![], tab: 0, title: format!("{} PRESET", plug.name.to_uppercase()), items: info.presets.iter().map(|(_, n)| (n.clone(), String::new())).collect(), cur });
            }
            let p = ps.get(app.snd.param.filter(|_| app.snd.test_at.is_none())?)?;     // (undo can bring back a sound with fewer settings)
            if crate::sound::is_on_switch(p) { return None; }          // two choices: D flips it, no list
            let crate::sound::Fmt::Pick(names) = p.fmt else { return None };
            pick_popup(p, names, crate::sound::value(&app.song, ch, name, p))
        }
        Focus::Sequence if app.inner.is_some() => {             // RHY: what a hit sounds like, a tab at a time
            let at = app.inner.as_ref().filter(|i| i.row == Some(crate::app::RhyRow::Sound)).map(|_| app.rhythm_hit())?;
            let (hits, tab) = (crate::app::HITS, crate::app::HITS[at].0);
            let mut tabs: Vec<String> = hits.iter().map(|h| h.0.to_string()).collect();
            tabs.dedup();
            let first = hits.iter().position(|h| h.0 == tab)?;
            let items = hits.iter().filter(|h| h.0 == tab).map(|h| (h.1.to_string(), String::new())).collect();
            Some(Popup { title: "SOUND".into(), items, cur: at - first, tab: tabs.iter().position(|t| t == tab)?, tabs })
        }
        Focus::Sequence => {                                    // the PLAY fields that pick from a few
            let f = app.seq_field?;
            let (title, n, cur) = match f { Field::Beats | Field::Bpm => return None, _ => (play_title(f), play_choices(app, f)?.0, play_choices(app, f)?.1) };
            Some(Popup { tabs: vec![], tab: 0, title: title.into(), items: (0..n).map(|i| { let (k, d) = play_choice(f, i); (k.into(), d.into()) }).collect(), cur })
        }
        Focus::Pattern => {
            let f = *app.note_at()?.fx.get(app.cur_fx?)?;
            if f.kind == crate::model::FxKind::Ton && !app.phys_held(Key::A) {   // a key fx: X+↑↓ is its scale
                let (root, sc) = crate::model::ton_parts(f.val);
                let items = KEY_SCALE.iter().zip(SCALES.iter()).map(|(k, s)| (format!("{}{k}", crate::model::DEG1[root as usize]), s.0.to_string())).collect();
                return Some(Popup { tabs: vec![], tab: 0, title: format!("KEY · {} ←→", ROOTS[root.rem_euclid(12) as usize]), items, cur: sc });
            }
            // the kinds are a map of their own (`fx_map_shown`); X alone + arrows change the value: no list
            None
        }
        _ => None,
    }
}

/// Draw a popup beside its field (`at`: the field's left, right and middle y): the list runs upwards
/// (X+↑ is the next one, as everywhere), the current entry level with the field, a few around it.
pub(super) fn draw_popup(c: &mut Canvas, p: &Popup, at: (f32, f32, f32)) {
    const ROW: f32 = 20.0;
    const SHOWN: usize = 13;
    let n = p.items.len();
    let (lo, hi) = if n <= SHOWN { (0, n) } else { let lo = p.cur.saturating_sub(SHOWN / 2).min(n - SHOWN); (lo, lo + SHOWN) };
    let kw = p.items.iter().map(|(k, _)| c.measure(k, Face::B13)).fold(0.0f32, f32::max);
    let dw = p.items.iter().map(|(_, d)| c.measure(d, Face::R12)).fold(0.0f32, f32::max);
    // items with a picture (waves, filters, kinds) get it before their name
    let iw = if p.items.iter().any(|(k, _)| matches!(k.as_str(), "saw" | "low" | "notes" | "CC" | "sine")) { 26.0 } else { 0.0 };
    let kw = kw + iw;
    let more = if n > SHOWN { 36.0 } else { 0.0 };            // room for the "+3" past the title
    // subgroups: a row of tabs under the title (D+←→ walks them)
    let title = if p.tabs.is_empty() { p.title.clone() } else { format!("{}  ·  ←→ group", p.title) };
    // the tabs in rows no wider than the list (at least TABS_W): many groups wrap
    const TABS_W: f32 = 560.0;
    let body_w = (kw + if dw > 0.0 { dw + 18.0 } else { 0.0 } + 28.0).max(c.measure(&title, Face::R12) + 28.0 + more);
    let tab_ws: Vec<f32> = p.tabs.iter().map(|t| c.measure(t, Face::R12) + 12.0).collect();
    let tabs_w = tab_ws.iter().map(|w| w + 4.0).sum::<f32>() + 20.0;
    let row_w = tabs_w.min(body_w.max(TABS_W));
    let mut tab_at = vec![];                                    // (x from the left edge, row)
    let (mut tx, mut tr) = (12.0f32, 0usize);
    for w in &tab_ws {
        if tx > 12.0 && tx + w + 8.0 > row_w { tx = 12.0; tr += 1; }
        tab_at.push((tx, tr));
        tx += w + 4.0;
    }
    let th = if p.tabs.is_empty() { 0.0 } else { 26.0 * (tr + 1) as f32 };
    let w = body_w.max(if p.tabs.is_empty() { 0.0 } else { row_w });
    let h = (hi - lo) as f32 * ROW + 34.0 + th;
    // right of the field, else left of it; the current entry level with the field, kept on screen
    let x = if at.1 + 10.0 + w + c.ox <= W as f32 - 12.0 { at.1 + 10.0 } else { (at.0 - 10.0 - w).max(12.0 - c.ox) };   // on a page, x is right of the strip (c.ox)
    let row_y = |i: usize| -> f32 { (hi - 1 - i) as f32 * ROW };          // upwards: the last one on top
    let top = (at.2 - 26.0 - th - row_y(p.cur) - ROW / 2.0).clamp(12.0, H as f32 - 50.0 - h);
    c.bar(x, top, w, h, col::BG);
    c.stroke_rect(x, top, w, h, col::BOX_DIM);
    c.text(&title, x + 14.0, top + 14.0, Face::R12, col::DIM, Align::Left);
    for (i, t) in p.tabs.iter().enumerate() {
        let (tw, (dx, r)) = (tab_ws[i], tab_at[i]);
        let (tx, ty) = (x + dx, top + 25.0 + 26.0 * r as f32);
        let on = i == p.tab;
        if on { c.bar_a(tx, ty, tw, 20.0, col::CYAN, 0.15); c.stroke_rect(tx, ty, tw, 20.0, col::CYAN); }
        c.text(t, tx + 6.0, ty + 10.0, Face::R12, if on { col::TEXT } else { col::DIM }, Align::Left);
    }
    for i in lo..hi {
        let y = top + 26.0 + th + row_y(i) + ROW / 2.0;
        let (k, d) = &p.items[i];
        let on = i == p.cur;
        if on { c.bar_a(x + 4.0, y - ROW / 2.0, w - 8.0, ROW, col::CYAN, 0.15); c.stroke_rect(x + 4.0, y - ROW / 2.0, w - 8.0, ROW, col::CYAN); }
        let kc = if on { col::TEXT } else { col::DIM };
        if iw > 0.0 { pick_icon(c, k, x + 14.0, y, kc); }
        c.text(k, x + 14.0 + iw, y, Face::B13, kc, Align::Left);
        if !d.is_empty() { c.text(d, x + 14.0 + kw + 18.0, y, Face::R12, if on { col::TEXT } else { col::DIM }, Align::Left); }
    }
    // how many more there are past the top and the bottom
    if hi < n { c.text(&format!("+{}", n - hi), x + w - 10.0, top + 14.0, Face::R12, col::DIM, Align::Right); }
    if lo > 0 { c.text(&format!("+{lo}"), x + w - 10.0, top + h - 8.0, Face::R12, col::DIM, Align::Right); }
}


/// A controller's command menu (View + Menu, `pad.rs`): a box per open level, each submenu right of its parent
/// beside its entry, the chosen entry boxed in cyan; the deepest level says what each entry does.
pub(super) fn draw_pad_menu(c: &mut Canvas, app: &App) {
    const ROW: f32 = 20.0;
    let levels = app.pad.menu_levels();
    let (mut x, mut top): (f32, f32) = (VX0, 70.0);
    for (li, (items, cur)) in levels.iter().enumerate() {
        let deepest = li + 1 == levels.len();
        let title = if li == 0 { "MENU" } else { levels[li - 1].0[levels[li - 1].1].name() };
        let nw = items.iter().map(|i| c.measure(i.name(), Face::B13)).fold(0.0f32, f32::max);
        let aw = if deepest { items.iter().map(|i| c.measure(i.about(), Face::R12)).fold(0.0f32, f32::max) } else { 0.0 };
        let w = (nw + if aw > 0.0 { aw + 18.0 } else { 0.0 } + 28.0 + if items.iter().any(|i| matches!(i, crate::pad::Item::Sub(..))) { 16.0 } else { 0.0 }).max(c.measure(title, Face::R12) + 28.0);
        let h = items.len() as f32 * ROW + 34.0;
        let t = top.min(H as f32 - 50.0 - h).max(12.0);
        c.bar(x, t, w, h, col::BG);
        c.stroke_rect(x, t, w, h, col::BOX_DIM);
        c.text(title, x + 14.0, t + 14.0, Face::R12, col::DIM, Align::Left);
        for (i, it) in items.iter().enumerate() {
            let y = t + 26.0 + i as f32 * ROW + ROW / 2.0;
            let on = i == *cur;
            if on {
                c.bar_a(x + 4.0, y - ROW / 2.0, w - 8.0, ROW, col::CYAN, if deepest { 0.15 } else { 0.07 });
                if deepest { c.stroke_rect(x + 4.0, y - ROW / 2.0, w - 8.0, ROW, col::CYAN); }
            }
            let kc = if on { col::TEXT } else { col::DIM };
            c.text(it.name(), x + 14.0, y, Face::B13, kc, Align::Left);
            if let crate::pad::Item::Sub(..) = it { let ax = x + w - 14.0; c.triangle([(ax, y - 4.0), (ax, y + 4.0), (ax + 5.0, y)], kc); }
            if aw > 0.0 { c.text(it.about(), x + 14.0 + nw + 18.0, y, Face::R12, kc, Align::Left); }
        }
        // the next level opens beside the chosen entry
        top = t + *cur as f32 * ROW;
        x += w + 6.0;
    }
    let hint = "pad menu · ↑↓ pick · → or A open / do it · ← or B back · MENU close";
    c.rect(0.0, 686.0, W as f32, 28.0, col::BG);
    two_level(c, hint, 24.0, 700.0, 1.0, false);
}

/// A cross popup (`pad::Cross`): a title in the middle, four arms of choices round it, each laid out the way its
/// D-pad direction points (the first nearest the middle), all shown at once; the arm in use bright, its choice
/// boxed in cyan. The screen behind is dimmed.
pub(super) fn draw_pad_cross(c: &mut Canvas, app: &App) {
    let Some(cr) = app.pad.cross else { return };
    let (title, arms) = crate::pad::cross_arms(app, cr.kind);
    let (cx, cy) = (640.0f32, 320.0f32);
    const IH: f32 = 24.0; const GAP: f32 = 4.0; const PADW: f32 = 18.0;
    c.rect_a(0.0, 0.0, W as f32, H as f32, col::BG, 0.72);
    let tw = c.measure(&title, Face::B13) + 28.0;
    let (bw, bh) = (tw.max(70.0), 30.0);
    c.bar(cx - bw / 2.0, cy - bh / 2.0, bw, bh, col::BG);
    c.stroke_rect(cx - bw / 2.0, cy - bh / 2.0, bw, bh, if cr.arm.is_none() { col::CYAN } else { col::BOX_DIM });
    c.text(&title, cx, cy, Face::B13, col::TEXT, Align::Center);
    for (a, (name, items)) in arms.iter().enumerate() {
        let on = cr.arm == Some(a);
        let ws: Vec<f32> = items.iter().map(|t| c.measure(t, Face::B13) + PADW).collect();
        let colw = ws.iter().copied().fold(0.0f32, f32::max);
        // each choice's box: (x, y, w) with y its middle
        let boxes: Vec<(f32, f32, f32)> = match a {
            0 => (0..items.len()).map(|i| (cx - colw / 2.0, cy - bh / 2.0 - GAP - IH / 2.0 - i as f32 * (IH + GAP), colw)).collect(),
            2 => (0..items.len()).map(|i| (cx - colw / 2.0, cy + bh / 2.0 + GAP + IH / 2.0 + i as f32 * (IH + GAP), colw)).collect(),
            1 => { let mut x = cx + bw / 2.0 + GAP; ws.iter().map(|w| { let b = (x, cy, *w); x += w + GAP; b }).collect() }
            _ => { let mut x = cx - bw / 2.0 - GAP; ws.iter().map(|w| { x -= w; let b = (x, cy, *w); x -= GAP; b }).collect() }
        };
        for (i, ((x, y, w), t)) in boxes.iter().zip(items).enumerate() {
            let chosen = on && i == cr.idx;
            c.bar(*x, y - IH / 2.0, *w, IH, col::BG);
            if chosen { c.bar_a(*x, y - IH / 2.0, *w, IH, col::CYAN, 0.18); c.stroke_rect(*x, y - IH / 2.0, *w, IH, col::CYAN); }
            else { c.stroke_rect(*x, y - IH / 2.0, *w, IH, if on { col::BOX_DIM } else { 0x262626 }); }
            c.text(t, x + w / 2.0, *y, Face::B13, if chosen { col::TEXT } else if on { col::DIM } else { 0x505050 }, Align::Center);
        }
        // the arm's name past its last choice
        if !name.is_empty() {
            let (lx, ly, lw) = *boxes.last().unwrap();
            let nc = if on { col::DIM } else { 0x505050 };
            match a {
                0 => { c.text(name, cx, ly - IH / 2.0 - 10.0, Face::R12, nc, Align::Center); }
                2 => { c.text(name, cx, ly + IH / 2.0 + 12.0, Face::R12, nc, Align::Center); }
                1 => { c.text(name, lx + lw + 10.0, ly, Face::R12, nc, Align::Left); }
                _ => { c.text(name, lx - 10.0, ly, Face::R12, nc, Align::Right); }
            }
        }
    }
    let hint = if cr.held.is_some() { "pad · ↑→↓← choose · again: the next one · let go: do it · B cancel" }
        else { "pad · ↑→↓← choose · again: the next one · A do it · B cancel" };
    c.rect(0.0, 686.0, W as f32, 28.0, col::BG);
    two_level(c, hint, 24.0, 700.0, 1.0, false);
}

/// A MIDI note as a column shows it (root C): its degree, then its octave in lavender. Returns its width.
pub(super) fn note_tag(c: &mut Canvas, x: f32, y: f32, midi: u8) -> f32 {
    let m = midi as i32;
    let w = c.text(NAMES[pc_of(m) as usize], x, y, Face::B12, col::TEXT, Align::Left);
    w + c.text(&oct_of(m).to_string(), x + w, y, Face::B12, col::OCT, Align::Left)
}
