use super::*;
use crate::app::CursorAt;


/// `pre`: during a pre-roll, the 16ths of it still to come.
/// The status line: always shown (2026-11-21: it no longer fades).
pub(super) fn status_line(c: &mut Canvas, app: &App, pre: Option<f64>, now: Option<f64>) { let geo = Geo::slot(&app.song, app.view_slot());
    let fade = 1.0f32;
    if app.pad.view_held() || app.pad.page_held() {          // a controller's View / LB held: what the D-pad does now
        let st = if app.pad.view_held() { "pad · ←→ pattern · ↑↓ view · MENU commands · tapped: help" }
            else { "pad · ←→↑↓ pages · with A B LT RT: the whole chord · tapped: link" };
        two_level(c, st, 24.0, 700.0, 1.0, false);
        return;
    }
    if let Some(t) = app.tour_text() {                        // the first launch's tour: the line is its
        c.text(&t, 24.0, 700.0, Face::B13, col::CYAN, Align::Left);
        return;
    }
    if fade <= 0.0 { return; }
    let slot = app.view_slot();
    let mut st = format!("seq {} · pat {}", slot_no(slot), pat_no(app.song.seq[slot]));
    if app.inner.is_some() { st = format!("bar {}", rhythm::bar_no(slot)); }       // RHY
    let marks = app.song.mark(slot);
    if !marks.is_none() { st += &format!(" · {}", marks.describe()); }
    if app.inner.is_none() && app.focus == Focus::Sequence && app.seq_field.is_none() && app.seq_cur < app.song.seq.len() && !app.player.playing { st += " · {B} repeats and jumps"; }
    if seam(app).is_some() { st += " · split view ({V})"; }
    if app.layout != Layout::Columns && app.inner.is_none() { st += &format!(" · {} view ({{V}})", app.layout.label()); }
    if app.focus != Focus::Pattern {                          // a mute / solo done from here: say so here too
        if let Some((_, m)) = app.ms_msg.as_ref().filter(|(at, _)| *at == app.last_key_at) { st += &format!(" · {m}"); }
    }
    if app.focus == Focus::Pattern {
        let t = &app.song.tracks[app.cur_v];
        st += &if app.inner.is_some() { format!(" · at {}", fmt_t(geo, app.row_time())) } else { format!(" · col {} {} ch {} · at {}", app.cur_v + 1, app.song.track_name(app.cur_v), t.ch + 1, fmt_t(geo, app.row_time())) };
        let ms = app.ms_msg.as_ref().filter(|(at, _)| *at == app.last_key_at);
        if let Some((_, m)) = ms { st += &format!(" · {m}"); }
        else if t.mute { st += " · muted" } else if t.solo { st += " · solo" } else if !app.song.audible(app.cur_v) { st += " · silent (other solo)" }
        let (ga, gb) = app.group(app.cur_v, app.row_time());
        if gb > ga { st += &format!(" · chord {}–{}", ga + 1, gb + 1); }
        if app.perform {
            let stops = if app.ring == 0 { "{SPACE} stops".to_string() } else { format!("{} each", crate::app::RING[app.ring].1) };
            st += &if app.pad.active { format!(" · PLAY MODE · A the column · B all · X again · Y back · {} · X+Y edit", stops.replace("{SPACE}", "MENU")) }
                   else { format!(" · PLAY MODE · {{D}} the column · {{X}} all · {{C}} again · {{F}} back · {stops} · {{H}} edit") };
        }
        if app.pat_anchor.is_some() {
            st += " · {D} {X} {C} {B} + move edit all selected · {X}+{D} delete · {A} chord";
        } else if t.is_tempo() {
            st += if app.song.tempo_col() == Some(app.cur_v) { " · tempo" } else { " · tempo (muted, or another tempo column plays)" };
            st += &match app.point_at() {
                Some(p) => format!(" · {} bpm · ramp {}% · {{D}}+arrows bpm · {{C}}+arrows ramp into the next point", p.val, p.smooth),
                None => " · {D} adds a tempo point".to_string(),
            };
        } else if t.pedal() {
            st += " · pedal";
            st += &match app.point_at() {
                Some(p) => format!(" · {} {} · {{D}}+arrows value (127 down, 0 up, between: half)", p.val, if p.val == 0 { "up" } else if p.val >= 127 { "down" } else { "half" }),
                None => " · {D} adds a pedal point".to_string(),
            };
        } else if let Some(cc) = t.cc() {
            st += &format!(" · cc {cc}");
            if let Some((s, p)) = app.cc_target(app.cur_v) { st += &format!(" → {s} {}", crate::sound::long_name(p)); }
            st += &match app.point_at() {
                Some(p) => format!(" · value {} · smooth {}% · {{D}}+arrows value · {{C}}+arrows smoothing", p.val, p.smooth),
                None => " · {D} adds a point on the line".to_string(),
            };
        } else if let (Some(i), Some(n)) = (app.cur_fx, app.note_at()) {
            st += &match n.fx.get(i) {
                Some(f) => format!(" · fx {}: {} {} · {} · {{X}}+{{D}} delete", i + 1, f.kind.name(), match f.kind {
                    FxKind::Ret => format!("{} hits over the note", f.val),
                    FxKind::Cha => format!("plays {}% of the time", f.val),
                    FxKind::Scl => format!("{} from here on", SCALES[f.val.clamp(0, SCALES.len() as i32 - 1) as usize].0),
                    FxKind::Key => format!("{} from here on", ROOTS[f.val.rem_euclid(12) as usize]),
                    FxKind::Ton => { let (r, s) = ton_parts(f.val); format!("{} {} from here on", ROOTS[r as usize], SCALES[s].0) }
                    FxKind::Bnd => format!("bends {:+} semitones, then holds", f.val),
                    FxKind::Gls => format!("glides in from {:+} semitones", f.val),
                    FxKind::Pm => format!("palm muted {}% (built-in sounds)", f.val),
                    FxKind::Ded => "a dead note: a muffled chk (built-in sounds)".into(),
                    FxKind::Rol => format!("a roll: {} hits a 16th, swelling", f.val),
                    FxKind::Arp => if f.val >= 0 { format!("the chord rolled up, {} ms a note", f.val) } else { format!("the chord rolled down, {} ms a note", -f.val) },
                    FxKind::Ped => format!("the pedal lifts here, down again {} ms later", f.val),
                    FxKind::Xfd => format!("fades in over {:.1} s as the notes before it fade out (built-in sounds)", f.val as f32 / 10.0),
                    FxKind::Art => {
                        let plays = app.col_arts(app.cur_v).contains(&(f.val.max(0) as u8));
                        format!("{}{}", crate::sound::art(f.val).1, if plays { "" } else { " (not on this instrument: plays plain)" })
                    }
                }, if f.kind == FxKind::Ton { "{D}+←→ root · ↑↓ scale · {D} tapped: the kinds" } else { "{D}+←→ value · ↑↓ ±10 · {D} tapped: the kinds" }),
                None => " · fx: {D} adds one · {F} tapped: pick its kind".to_string(),
            };
        } else { match app.note_at() {
            Some(n) => {
                let t = app.track_at(app.cur_v, app.cur_s());
                let shift = app.song.shift_of(app.cur_v);
                let p = n.midi + t.root + shift;
                let sends = if n.is_blank() { String::new() }
                    else if (0..=127).contains(&p) { format!(" · sends {}", spell(n.midi, p, t.root + shift, t.scale)) }
                    else { " · not sent (past 0–127)".into() };
                // the symbols on: the note in numbers too, while they are learnt
                let plain = if app.signs && !n.is_blank() { format!(" · note {} {}", NAMES[pc_of(n.midi) as usize], oct_of(n.midi)) } else { String::new() };
                st += &format!("{plain}{sends} · vel {}% · len {}%", n.vel, { let l = pct_of_len(n.len); if (l - l.round()).abs() < 0.05 { format!("{:.0}", l) } else { format!("{:.1}", l) } });
                if app.is_drum_col(app.cur_v) && !n.is_blank() { st += &format!(" · {}", crate::sound::drum_name(p.clamp(0, 127) as u8)); }
                if n.off != 0 { st += &format!(" · nudge {:+.2}", time_of(n.off)); }
            }
            None => st += " · empty",
        } }
        match app.pending_oct {
            Some(d) if d > 0 => st += " · + next note an octave up",
            Some(_) => st += " · - next note an octave down",
            None => {}
        }
        if app.pat_anchor.is_some() {
            let ((a, b), nc) = (app.row_sel(), app.sel_cols().len());
            st += &if nc == 1 { format!(" · {} rows selected", b - a + 1) } else { format!(" · {} rows × {nc} columns selected", b - a + 1) };
        }
        if !t.points() && app.inner.is_none() { let ta = app.track_at(app.cur_v, app.cur_s()); st += &format!(" · {} {}", ROOTS[ta.root as usize], SCALES[ta.scale].0); }
    } else if app.inner.is_some() && app.focus == Focus::Sequence {
        st = rhythm::status(app);
    } else if let Some(f) = app.seq_field {
        let staff_text = if f == Field::Staff { staff_hint(app) } else { String::new() };
        st += match f {
            Field::Staff => &staff_text,
            Field::Mode => " · {D}+←→ change play mode",
            Field::Beats => " · {D}+←→ ±1 beat · {D}+↑↓ ±4",
            Field::Bpm => if app.shell.bpm_editable { " · {D}+←→ ±1 bpm · {D}+↑↓ ±10 (when stopped)" } else { " · tempo follows the host" },
            Field::Meter => " · {D}+←→ this bar's beats, 1–7 (its pattern, wherever it plays) · {D}+↑↓ every bar (when stopped; fewer hide the last beats, more bring them back)",
            Field::Ticks => if app.tick_exact { " · {D}+←→ ticks a beat, 1–9 (when stopped; notes keep their time, nudged where needed · undo takes it back)" }
                else { " · {D}+←→ ticks a beat, 1–9 (when stopped; notes move to the nearest tick, no nudge · undo takes it back)" },
            Field::Snap => " · {D}+arrows: new ticks snap notes to the nearest one, or keep them exact (nudged)",
            Field::Listen => " · {D}+←→ what ENTER plays: the chord · every note on the tick · all sounding",
            Field::Advance => " · {D}+←→ where the cursor goes after ENTER: stay · next note · next in the column",
            Field::Follow => " · {D}+←→ the screen follows playback, or stays",
            Field::Hold => if app.player.hold { " · hold on: a note lasting until its own row of the next bar, the same pitch there again, rings on over the loop · {D}+←→ strike every note" }
                else { " · hold off: every note struck again at each pass · {D}+←→ held chords ring on over the loop ({Y})" },
            Field::Cue => if app.player.cue.on() { " · cue on: playback goes round each bar until {G} or your MIDI cue (picked on SETUP, {F}+8), then is at once on the loop's next one · {D}+←→ off" }
                else { " · cue off · {D}+←→ each bar goes round until {G} or a touch on a MIDI instrument, then the loop's next one ({F}+{Y})" },
            Field::Perform => " · {D}+←→ edit mode or play mode ({H}): in play mode {D} plays the cursor's column, {X} every column, each going on to the next note",
            Field::Ring => if app.ring == 0 { " · play mode's notes ring on until their written end, their column's next note or {SPACE} · {D}+←→ stop each 0.25 s … 8 s after you let go" }
                else { " · play mode's notes stop by themselves this long after you let go (sooner at their written end, or at {SPACE}) · {D}+←→ how long · {BKSP} they ring on" },
            Field::Score => " · {D}+←→ the song as a piano score over the lower half: the bars around the cursor, the cursor and the playhead on it",
            Field::ScoreKey => if app.score_written { " · the score as written, the global transpose not counted · {D}+←→ as heard" } else { " · the score as heard, the global transpose counted · {D}+←→ as written" },
            Field::Signs => if app.signs { " · symbols: solid = the degree, ripples = the octave, a galaxy = the velocity · the numbers stay down here · {D}+←→ numbers again" }
                else { " · numbers · {D}+←→ degrees, octaves and velocities as symbols" },
            Field::Names => " · {D}+←→ each note's name as heard (D5, Cb3: root, key fx and transpose in), written where its fx go; drum columns keep theirs, the cursor's column too while it is on its fx",
            Field::Shown => " · {D}+arrows how many bars the screen shows one under the other (1–4; mono and harmonic: in each of their six places) · {BKSP} one",
            Field::Transpose => " · {D}+←→ transpose the song ±1 semitone · {D}+↑↓ ±12 (up to ±24) · {BKSP} none · on top of roots and key fx; drum columns stay",
        };
    } else if app.focus == Focus::Tracks {
        st = if let Some((l, s)) = app.trk.view {
            let nv = app.song.views().len();
            if l >= nv { "views · {D} adds a view".into() }
            else if s >= app.song.views()[l].len() { format!("view {} · {{D}} adds a column", l + 1) }
            else { format!("view {} · {{D}}+arrows another column · {{V}}+←→ move it · {{X}}+{{D}} take it out · ENTER show it", l + 1) }
        } else if app.trk.cur >= app.song.tracks.len() { "tracks · {D} adds a column".into() }
        else if app.trk.field == TrkField::Name {
            format!("tracks · col {} name · {{D}}+←→ letter · {{D}}+↑↓ change it · BKSP automatic · ESC back", app.trk.cur + 1)
        } else {
            format!("tracks · col {} · {{D}}+←→ change · {{V}}+↑↓ move the column · {{X}}+{{D}} delete it · ESC back", app.trk.cur + 1) };
    } else if app.focus == Focus::Mixer {
        let (ch, _, ps) = app.mix_current();
        let key = match crate::sound::strip_rows(ch, ps).get(app.mix.row) { Some(crate::sound::MixRow::Param(i, _)) if crate::rig::rig_of(ch).is_some() => ps[*i].key, _ => "" };
        st = if key == "on" { "mixer · {D} on / off · off: its plugins are not loaded, it plays nothing · ESC back".into() }
            else if key == "main" { "mixer · {D} on / off · off: past the main mixer's reverb and the master's effects · ESC back".into() }
            else if matches!(crate::sound::strip_rows(app.mix_current().0, app.mix_current().2).get(app.mix.row), Some(crate::sound::MixRow::Mute | crate::sound::MixRow::Solo)) {
            "mixer · {D} on / off (every column of the channel) · {F}+{M} mute · {F}+{N} solo on any row · ESC back".into()
        } else { "mixer · ←→ strip · ↑↓ row · {D}+←→ change · {D}+↑↓ ×10 · BKSP default · ENTER test note · ESC back".into() };
    } else if app.focus == Focus::Capture {
        st = match app.cap.param {
            None => "sample · ↑↓ instrument · {D} picks it (several: captured together, one sound) · → the settings · ESC back".into(),
            Some(crate::app::CAP_GO) => if app.cap_busy() { "sample · {D} or BKSP stops the capture (nothing is kept)".into() } else { "sample · {D} captures the instruments picked (or the one under the list's cursor) · ENTER hears it".into() },
            Some(_) => "sample · arrows setting · {D}+←→ change · {D}+↑↓ ×10 (notes an octave) · {D} the next choice · BKSP default · ENTER hears it · ← the list".into(),
        };
    } else if app.focus == Focus::Setup {
        st = if app.player.cue.learning() { "setup · touch the key, pad or pedal that is to give the cue · ENTER never mind".into() }
            else if app.setup.as_ref().and_then(|s| s.rows.get(app.setup_row)).is_some_and(|r| r.key == "cue") { "setup · ENTER or {D}, then touch your instrument: that is the cue · {D}+arrows pick it from the list · ESC back".into() }
            else { "setup · ↑↓ setting · {D}+←→ or {D}+↑↓ choose (applied when {D} is let go) · ESC back".into() };
    } else if app.rig_here().is_some() && (matches!(app.rig_row(), crate::app::RigRow::Inst) && app.snd.param.is_none() || matches!(app.rig_row(), crate::app::RigRow::Set(_))) {
        let hear = "{ENTER} test note · {ESC} back";
        st = match app.rig_row() {
            crate::app::RigRow::Set(i) => match crate::rig::RIG_PARAMS[i].key {
                "on" => format!("{{D}} on / off · off: its plugins are not loaded, it plays nothing · {hear}"),
                "main" => format!("{{D}} on / off · off: past the main mixer's reverb and the master's effects · {hear}"),
                "reverb" => format!("how much goes into the main mixer's reverb · {{D}}+←→ change · {{BKSP}} default · {hear}"),
                "duck" if !app.rigs[app.rig_here().unwrap_or(0)].can_duck() => format!("for the Valhalla effects: their reverb drops at each new note, comes back on a held one · none is on here · {hear}"),
                "duck" => format!("the Valhalla effects drop this far at each new note, come back on a held one · {{D}} on / off · {{D}}+arrows change · {hear}"),
                "stepwait" => format!("a slurred step, up to a tone, waits this long for the fingers to settle · {{D}} on / off · {{D}}+arrows change · {hear}"),
                "movewait" => format!("notes that come while the fingers are still moving wait this long, clean changes don't · {{D}} on / off · {{D}}+arrows change · {hear}"),
                "wait" => format!("a slurred leap, a third or more, waits this long for the fingers to settle · {{D}} on / off · {{D}}+arrows change · {hear}"),
                "mute" => format!("{{D}} on / off · {hear}"),
                "transpose" => format!("{{D}}+←→ a semitone · {{D}}+↑↓ an octave · {{BKSP}} none · {hear}"),
                _ => format!("{{D}}+←→ change · {{D}}+↑↓ ×10 · {{BKSP}} default · {hear}"),
            },
            _ if app.rigs[app.rig_here().unwrap_or(0)].own.on => format!("→ or {{D}} the sounds · {{D}}+arrows another instrument · ↑↓ rows · {hear}"),
            _ => format!("→ its settings · {{D}} its window · {{D}}+arrows another one · ↑↓ rows · {hear}"),
        };
    } else if app.rig_here().is_some_and(|k| app.rigs[k].own.on) && matches!(app.rig_row(), crate::app::RigRow::Inst) {
        let phrase = if app.shell.rigs.get(crate::rig::EWI).is_some_and(|e| e.round()) { "{ENTER} stops the phrase" } else { "{ENTER} a phrase goes round" };
        st = match app.rig_page.own_at {
            None => format!("arrows another sound · {{I}} its settings · {{U}} {{P}} family · {phrase} · {{A}} star it · {{D}} next star · {{BKSP}} as it came"),
            Some(0) => format!("which phrase · {{D}}+←→ change · {phrase} · blowing stops it too · ↑ the sounds · ESC back"),
            Some(crate::app::OWN_MINE) => "on: what you change in this sound stays with it, for when you come back to it · off: it starts as it came · {D} on / off · {O} the sounds".into(),
            Some(crate::app::OWN_ALL) => "every setting you changed goes along to every sound · one alone: {A} on it · {D} on / off · {O} the sounds".into(),
            Some(i) if crate::app::OWN_ROWS[i].0 == "d_mode" => format!("echoes for any sound · {{D}}+←→ the kind · {{D}}+↑↓ one after the other · {{BKSP}} the sound's · {{A}} keep it for every sound · {phrase}"),
            Some(i) if crate::app::OWN_ROWS[i].0 == crate::delays::SECOND => format!("a patch more, on top of the first · {{D}}+←→ the kind · {{D}}+↑↓ one after the other · {{BKSP}} the sound's · {{A}} keep it for every sound · {phrase}"),
            Some(i) if crate::app::OWN_ROWS[i].0 == "d2_way" => format!("in a row: the second repeats the first's echoes too · side by side: both repeat the note · {{D}}+←→ change · {phrase}"),
            Some(i) if matches!(crate::app::OWN_ROWS[i].0, "wave" | "o3_wave") => format!("{} · {{D}}+←→ the kind · {{D}}+↑↓ one after the other · {{BKSP}} the sound's · {{A}} keep it for every sound · {phrase} · {{O}} the sounds",
                if crate::app::OWN_ROWS[i].0 == "wave" { "what the breath opens" } else { "beside the first, by SECOND LEVEL" }),
            Some(_) => format!("{{D}}+←→ change · {{D}}+↑↓ ×10 · {{BKSP}} the sound's · {{A}} keep it for every sound · {phrase} · {{O}} the sounds"),
        };
    } else if matches!(app.focus, Focus::Sounds | Focus::Rig(_)) {
        let au_on_row = app.snd_current().1 == crate::sound::AU && app.chain(app.snd_current().0).and_then(|c| c.get(app.snd.au.0)).is_some_and(|p| app.snd.au.1 + 1 < p.head_rows());
        let on_plug = app.plug_here().is_some();
        st = if app.snd.plug == Some(crate::app::ADD_FX) { "add an effect · ←→ choose one · {D} puts it in · {D}+arrows the list · ↑↓ rows · ESC back".into() }
            else if on_plug && app.snd.param.is_none() { "effect · → its page · {D}+arrows another one · {D} its window · BKSP take it out · ESC back".into() }
            else if on_plug && app.plug_here().and_then(|(c, s)| app.plug_panel(c, s)).is_some() { "effect · arrows: setting to setting · {D}+←→ change · {D}+↑↓ ×10 · {D} a switch / its window · BKSP the preset's · {A} lock it · ← the list".into() }
            else if on_plug && app.snd.fx_list { "effect · ↑↓ ←→ setting · {D}+←→ change · {D}+↑↓ ×10 · {D} a switch / its window · BKSP the preset's · {A} lock it · ↑ its face · ← the list".into() }
            else if on_plug { "effect · arrows: control to control · {D}+←→ change · {D}+↑↓ ×10 · {D} a switch / its window · BKSP the preset's · {A} lock it · ↓ all settings · ← the list".into() }
            else if app.snd.test_at == Some(0) { "test note · {D}+←→ a semitone · {D}+↑↓ an octave · BKSP auto · ENTER plays it · ↓ back".into() }
            else if app.snd.test_at == Some(1) { "test velocity · {D}+←→ 1 · {D}+↑↓ 10 · BKSP 110 · ENTER plays it · ↓ back".into() }
            else if app.snd.test_at.is_some() { "ENTER plays · {D} test note / the pattern's row at its cursor (as ENTER there) · BKSP test note · ↓ back".into() }
            else if app.snd.browse.is_some() { if app.snd.browse.as_ref().is_some_and(|b| b.confirm.is_some()) { "move it? · ←→ no / yes · {D} or ENTER does it · ESC no".into() }
                else if app.browse_view().is_some_and(|(b, l, _, _)| l.get(b.at).is_some_and(|e| crate::multis::in_trash(&e.rel))) { "trash · ↑↓ instrument · ←→ pack · ENTER hear · {D} keep it · {X}+{D} restore it into Captured · ESC the one before".into() } else { "multisamples · ↑↓ instrument · ←→ pack · ENTER hear · {D} keep it · {X}+{D} to the trash · ESC the one before · BKSP none".into() } }
            else if app.snd.param.and_then(|i| app.snd_current().2.get(i)).is_some_and(|p| p.key == crate::sound::MULTI_KEY) { "multisample · {D} browse · {D}+↑↓ next instrument · {D}+←→ next pack · BKSP none · ENTER test note · ESC back".into() }
            else if app.snd.param.is_some() && au_on_row { "plugin · {D} on / off (off: the sound goes past it) · ENTER test note".into() }
            else if app.snd.param.is_some() && app.snd_current().1 == crate::sound::AU { "plugin · {D}+←→ change · {D}+↑↓ ×10 · {D} its window · BKSP the plugin's · {A} lock it · ENTER test note".into() }
            else if app.snd.param.is_some() && app.snd.param.and_then(|i| app.snd_current().2.get(i)).is_some_and(crate::sound::is_on_switch) { "sounds · {D} on / off · ENTER test note · ESC back".into() }
            else if app.snd.param.is_some() { "sounds · {D}+←→ change · {D}+↑↓ ×10 · BKSP default · {A} lock it · ENTER test note · ESC back".into() }
            else if app.snd_current().1 == crate::sound::AU { "sounds · ↑↓ instrument · → its plugins · ENTER test note · ESC back".into() }
            else { "sounds · ↑↓ instrument · → its settings · BKSP all to defaults · ENTER test note · ESC back".into() };
    } else if app.focus == Focus::Files {
        st = match app.files.entry().map(|e| e.kind) {
            None => "files · {D} do it · Cmd+S saves from anywhere".into(),
            Some(EntryKind::Song) => "files · {D} load · {D}+move rename · {Z} copy · {X}+{D} to .trash · {S} sort · ESC back".into(),
            Some(_) => "files · {D} or → open · ← up · {S} sort · ESC back".into(),
        };
    } else if app.seq_cur == app.song.seq.len() { st = "seq · {D} adds a new pattern".into(); }
    if let Some((a, b)) = app.song.loop_range { st += &format!(" · loop {}–{}", slot_no(a), slot_no(b)); }
    if app.player.playing && app.inner.is_none() {
        match pre {
            // count the beats down (4, 3, 2, 1) so a pre-roll from the previous bar is visible too
            Some(left) => st += &format!(" · ▶ pre-roll {}", ((left / 4.0).ceil() as i64).max(1)),
            None if app.player.waits() => {
                let (s, (a, b)) = (now.and_then(|t| app.player.now_playing(t)).map_or(app.view_slot(), |e| e.slot), app.cue_range());
                st += &if a == b { format!(" · ▶ {} round and round", slot_no(s)) } else { format!(" · ▶ {} until the cue, then {}", slot_no(s), slot_no(app.player.cue_next(&app.song, s))) };
                if a != b && matches!(app.focus, Focus::Pattern | Focus::Sequence) { st += " · {G} cue"; }
            }
            None => st += if app.follow { " · ▶ playing (follow)" } else { " · ▶ playing" },
        }
    }
    // the key letters as the keys that do those jobs now (help page remaps)
    let st = fit_line(c, &app.hint(&st), RIGHT - 24.0);
    two_level(c, &st, 24.0, 700.0, fade, false);
    // the right-hand reminder only where the line leaves it room
    let tail = app.hint("{TAB} area · {/} help");
    let tail = tail.as_str();
    if 24.0 + c.measure(&st, Face::R12) + 24.0 < RIGHT - c.measure(tail, Face::R12) { two_level(c, tail, RIGHT, 700.0, fade, true); }

}

/// The status line in two levels: what things are (labels, words) dim, what they are now (numbers, notes, names
/// with a digit, a root and its scale) and the keys to press bright; the `·` between them dimmer still.
pub(super) fn two_level(c: &mut Canvas, text: &str, x: f32, y: f32, fade: f32, right: bool) {
    const LO: Color = 0x6a6a6a; const HI: Color = 0xc8c8c8; const SEP: Color = 0x3a3a3a;
    let space = c.measure(" ", Face::R12);
    let words: Vec<&str> = text.split(' ').collect();
    let total: f32 = words.iter().map(|w| c.measure(w, Face::R12)).sum::<f32>() + space * (words.len().saturating_sub(1)) as f32;
    let mut px = if right { x - total } else { x };
    let mut root = false;   // the word after a root (C, F#, Bb …), if a scale name, is bright too
    for w in words {
        let bare = w.trim_matches(|ch: char| "()[],:".contains(ch));
        let is_root = bare.len() <= 2 && bare.starts_with(|ch: char| ('A'..='G').contains(&ch)) && bare.chars().skip(1).all(|ch| ch == '#' || ch == 'b');
        let key = !bare.is_empty() && (bare.chars().all(|ch| ch.is_ascii_uppercase()) || bare.contains('+') || bare.chars().any(|ch| "←→↑↓▶/×".contains(ch)));
        let scale = root && SCALES.iter().any(|(s, _)| s.split(' ').next() == Some(bare));
        let bright = scale || is_root || key || bare.chars().any(|ch| ch.is_ascii_digit());
        let colour = if w == "·" { SEP } else if bright { HI } else { LO };
        px += c.text(w, px, y, Face::R12, dim(colour, fade), Align::Left) + space;
        root = is_root && !root;
    }
}

/// A " · " line made to fit `w` px (R12): the key hints go first (from the end), then the other pieces from the
/// end (never the first, nor what plays), then the last one left is cut with "…".
pub fn fit_line(c: &Canvas, line: &str, w: f32) -> String {
    let mut parts: Vec<&str> = line.split(" · ").collect();
    let width = |p: &[&str]| c.measure(&p.join(" · "), Face::R12);
    let hint = |p: &str| p.contains('+') || p.chars().any(|ch| "←→↑↓".contains(ch))
        || p.split(' ').next().is_some_and(|w| w.len() == 1 && w.chars().all(|ch| ch.is_ascii_uppercase()));
    while width(&parts) > w {
        let drop = parts.iter().rposition(|p| hint(p)).filter(|i| *i > 0)
            .or_else(|| parts.iter().rposition(|p| !p.starts_with('▶')).filter(|i| *i > 0));
        match drop { Some(i) => { parts.remove(i); } None => break }
    }
    let mut out = parts.join(" · ");
    while c.measure(&out, Face::R12) > w && out.chars().count() > 1 { out.pop(); while out.ends_with(' ') { out.pop(); } if c.measure(&format!("{out}…"), Face::R12) <= w { out.push('…'); break; } }
    out
}
/// Text cut to `w` px in `face`, with "…" when it had to be.
pub fn clip_text(c: &Canvas, t: &str, face: Face, w: f32) -> String {
    if c.measure(t, face) <= w { return t.to_string(); }
    let mut out: String = t.to_string();
    while !out.is_empty() && c.measure(&format!("{out}…"), face) > w { out.pop(); }
    format!("{}…", out.trim_end())
}

/// A page's title (TRACKS, SOUNDS …): larger than the labels under it, its letters spaced.
pub(super) fn page_title(c: &mut Canvas, t: &str, x: f32, y: f32) {
    let mut px = x;
    for ch in t.chars() { px += c.text(&ch.to_string(), px, y, Face::B16, col::TEXT, Align::Left) + 2.5; }
}

// ----- piano strip (A0..C8) -----
pub(super) const P_LO: i32 = 21; pub(super) const P_HI: i32 = 108;
pub(super) const P_X: f32 = 24.0; const P_W: f32 = W as f32 - 48.0; const P_Y: f32 = 606.0; const P_H: f32 = 74.0; const P_BH: f32 = 44.0;
pub(super) const P_BAND: f32 = P_H / 4.0; // top quarter: MIDI notes sent
pub(super) fn is_black(m: i32) -> bool { [1, 3, 6, 8, 10].contains(&pc_of(m)) }

/// A piano key's left edge (white keys) or centre (black keys), and the white key width.
pub fn piano_key(m: i32) -> (f32, f32) {
    let whites: Vec<i32> = (P_LO..=P_HI).filter(|m| !is_black(*m)).collect();
    let wk = P_W / whites.len() as f32;
    let w = if is_black(m) { m + 1 } else { m };
    (P_X + whites.iter().position(|x| *x == w).unwrap_or(0) as f32 * wk, wk)
}
/// Where the top band (absolute MIDI notes) and the rest of the key (the note numbers) are, in screen px.
pub const PIANO_Y: f32 = P_Y; pub const PIANO_H: f32 = P_H; pub const PIANO_BH: f32 = P_BH;

/// A colour to fill a light key with: one near the key's own and pale (channel 16's grey, 11's mint, the SL88's
/// blue) deeper, or it would pass for the key.
fn deep(cl: Color) -> Color {
    let f = |s: u32| (cl >> s) & 255;
    let (r, g, b) = (f(16), f(8), f(0));
    let near: u32 = [16, 8, 0].into_iter().map(|s| f(s).abs_diff((col::KEY_WHITE >> s) & 255)).sum();
    if near >= 130 || r.max(g).max(b) - r.min(g).min(b) >= 110 { return cl; }   // (a strong hue stands out as it is)
    let d = |v: u32| v * 5 / 8;
    d(r) << 16 | d(g) << 8 | d(b)
}
/// A track's part of a piano key: its colour, how strongly it is filled (0: not), and whether it is outlined (played next;
/// faint: only by play mode's B).
struct KeyMark { m: i32, track: Option<usize>, cl: Color, fill: f32, next: Option<CursorAt> }

/// Two views per track in its colour: the whole key shows the note's number as if the root were C
/// (relative), the top quarter the absolute MIDI note sent (the number moved up by the root).
/// The shape says when: filled = sounding now, dark with an outline = on the cursor's tick (played next), faintly filled = written
/// to last past the cursor (edit mode). The track's number is on its key.
pub(super) fn draw_piano(c: &mut Canvas, app: &App, now: f64) {
    super::touches::aurora(c, app, P_Y - 2.0, now);
    let whites: Vec<i32> = (P_LO..=P_HI).filter(|m| !is_black(*m)).collect();
    let wk = P_W / whites.len() as f32;
    let key_x = |m: i32| piano_key(m).0;
    let mut marks: Vec<KeyMark> = vec![];   // relative: the whole key, a part a track
    let mut abs: Vec<KeyMark> = vec![];     // absolute: the top quarter, a part a colour
    fn add(l: &mut Vec<KeyMark>, k: KeyMark) {
        match l.iter_mut().find(|o| o.m == k.m && o.track == k.track && o.cl == k.cl) {
            Some(o) => { o.fill = o.fill.max(k.fill); if o.next != Some(CursorAt::Column) { o.next = k.next.or(o.next); } }
            None => l.push(k),
        }
    }
    for s in &app.player.sounding {
        if now >= s.t0 && now <= s.t1 {
            let fill = if app.player.playing { 0.45 + 0.55 * s.vel as f32 / 100.0 } else { 1.0 };
            add(&mut marks, KeyMark { m: s.rel, track: Some(s.track).filter(|t| *t < app.song.tracks.len()), cl: col::TRACK[s.ch as usize % 16], fill, next: None });
        }
    }
    for (ch, m) in app.player.sent_notes() { add(&mut abs, KeyMark { m: *m as i32, track: None, cl: col::TRACK[*ch as usize % 16], fill: 1.0, next: None }); }
    let written = if !app.player.playing && app.rig_here().is_none() { app.cursor_notes() } else { vec![] };
    for n in &written {
        let (fill, next) = if n.at == CursorAt::Held { (0.4, None) } else { (0.0, Some(n.at)) };
        let cl = track_color(app, n.track);
        add(&mut marks, KeyMark { m: n.rel, track: Some(n.track), cl, fill, next });
        add(&mut abs, KeyMark { m: n.sent, track: None, cl, fill, next });
    }
    // a rig's page: the keys down on its instrument, as they sound
    if let Some((k, e)) = app.rig_here().and_then(|k| Some((k, app.shell.rigs.get(k)?))) {
        for n in e.down() { add(&mut marks, KeyMark { m: n as i32 + app.rigs[k].transpose, track: None, cl: col::RIG[k], fill: 1.0, next: None }); }
    }
    marks.sort_by_key(|k| k.track);
    // light keys and black ones, shaded (`shade`), so the notes stand out; in the paper theme picked so they come out the same way round
    let (kw, kb, sep, lab) = if app.paper { (0x0c0c0c, 0xd8d8d8, 0x3a3a3a, 0x505050) } else { (col::KEY_WHITE, col::KEY_BLACK, 0x000000, 0x5a5a5a) };
    let (hi, lo) = if app.paper { (0x000000, 0xffffff) } else { (0xffffff, 0x000000) };
    let light = |m: i32| !app.paper && !is_black(m);         // a track's colour is too pale to write or draw a line with here
    // a key's front corners are round (the top quarter ends inside the key)
    const FOOT: f32 = 2.5;
    let foot = |h: f32| if h > P_BAND { [0.0, 0.0, FOOT, FOOT] } else { [0.0; 4] };
    // one part: its fill, inside its outline with a gap when it has both (on a light key the outline is round a dark ground)
    let part = |c: &mut Canvas, k: &KeyMark, x: f32, y: f32, w: f32, h: f32, soft: f32| {
        let Some(next) = k.next else { c.round(x, y, w, h, foot(h), if light(k.m) { deep(k.cl) } else { k.cl }, k.fill * soft); return };
        if light(k.m) { c.round(x, y, w, h, foot(h), col::KEY_NEXT, 1.0); }
        if k.fill > 0.0 { c.bar_a(x + 3.0, y + 3.0, w - 6.0, h - 6.0, k.cl, k.fill * soft); }
        let (a, l) = if next == CursorAt::Column { (1.0, 2.0) } else { (0.6, 1.5) };
        c.outline(x, y, w, h, FOOT, l, (f32::MAX, f32::MAX), k.cl, a);
    };
    let band = |c: &mut Canvas, m: i32, x: f32, w: f32, base: Color| {
        let l: Vec<&KeyMark> = abs.iter().filter(|e| e.m == m).collect();
        if l.is_empty() { return; }
        let sw = w / l.len() as f32;
        c.rect(x, P_Y, w, P_BAND, base);
        for (i, e) in l.iter().enumerate() { part(c, e, x + i as f32 * sw, P_Y, sw, P_BAND, 1.0); }
        c.rect(x, P_Y + P_BAND, w, 1.0, sep);
    };
    // `low`: the middle of the numbers' lowest line
    let numbers = app.inner.is_none();                       // (RHY has one column)
    let paint = |c: &mut Canvas, m: i32, x: f32, w: f32, h: f32, base: Color, low: f32| {
        c.round(x, P_Y, w, h, foot(h), base, 1.0);
        let l: Vec<&KeyMark> = marks.iter().filter(|e| e.m == m).collect();
        if l.is_empty() { return; }
        let sw = w / l.len() as f32;
        for (i, e) in l.iter().enumerate() { part(c, e, x + i as f32 * sw, P_Y, sw, h, 0.95); }
        if !numbers { return; }
        let mut ns: Vec<(usize, &KeyMark)> = l.iter().filter_map(|e| Some((e.track? + 1, *e))).collect();
        // on a bright fill dark, else in the track's colour (a light key faintly filled: dark; the paper theme's dark keys: light, as its colours are dark)
        let ink = |e: &KeyMark| if e.fill > 0.4 || (light(m) && e.next.is_none()) || (app.paper && base == kb) { 0x080808 } else { e.cl };
        if ns.iter().all(|(n, _)| c.measure(&n.to_string(), Face::B9) <= sw) {
            for (i, e) in l.iter().enumerate() { if let Some(t) = e.track { c.text(&(t + 1).to_string(), x + (i as f32 + 0.5) * sw, low, Face::B9, ink(e), Align::Center); } }
        } else {
            // too narrow side by side: one above the other on a dark ground, two lines, the cursor's first, "+" for the rest
            ns.sort_by_key(|(n, _)| *n != app.cur_v + 1);
            let lines = ns.len().min(2);
            c.rect(x + 1.0, low - 4.5 - (lines - 1) as f32 * 9.0, w - 2.0, lines as f32 * 9.0, if light(m) { col::KEY_NEXT } else { base });
            for i in 0..lines {
                let more = ns.len() > 2 && i == 1;
                let (t, cl) = if more { ("+".to_string(), 0x9a9a9a) } else { (ns[i].0.to_string(), if app.paper && base == kb { 0x080808 } else { ns[i].1.cl }) };
                c.text(&t, x + w / 2.0, low - (lines - 1 - i) as f32 * 9.0, Face::B9, cl, Align::Center);
            }
        }
    };
    // a key's depth: light on its left edge, and its front lip, gone while it is down (it sounds) or marked as next
    let shade = |c: &mut Canvas, m: i32, x: f32, w: f32, h: f32| {
        let flat = marks.iter().any(|k| k.m == m && (k.fill > 0.4 || k.next.is_some()));
        if is_black(m) {
            c.rect_a(x + w + 1.0, P_Y, 2.0, h + 1.0, lo, 0.25);   // its shadow on the next white key
            if !flat { c.rect_a(x, P_Y, 1.0, h - 5.0, hi, 0.2); c.rect_a(x, P_Y + h - 5.0, w, 1.0, hi, 0.45); c.round(x, P_Y + h - 4.0, w, 4.0, foot(h), hi, 0.12); }
        } else {
            for (j, a) in [0.35, 0.2, 0.1].into_iter().enumerate() { c.rect_a(x, P_Y + j as f32 * 2.0, w, 2.0, lo, a); }
            if !flat { c.rect_a(x, P_Y, 1.0, h - 4.0, hi, 0.18); c.rect_a(x, P_Y + h - 5.0, w, 1.0, hi, 0.3); c.round(x, P_Y + h - 4.0, w, 4.0, foot(h), lo, 0.35); }
        }
    };
    for (i, m) in whites.iter().enumerate() {
        let x = P_X + i as f32 * wk;
        paint(c, *m, x, wk - 1.0, P_H, kw, P_Y + P_H - 17.0);
        band(c, *m, x, wk - 1.0, kw);
        shade(c, *m, x, wk - 1.0, P_H);
        if pc_of(*m) == 0 { c.text(&format!("C{}", oct_of(*m)), x + wk / 2.0, P_Y + P_H - 9.0, Face::B9, lab, Align::Center); }
    }
    for m in P_LO..=P_HI {
        if !is_black(m) { continue; }
        let bw = wk * 0.62; let x = key_x(m) - bw / 2.0 - 0.5;
        c.round(x - 1.0, P_Y, bw + 2.0, P_BH + 1.0, [0.0, 0.0, FOOT + 1.0, FOOT + 1.0], sep, 1.0);
        paint(c, m, x, bw, P_BH, kb, P_Y + P_BH - 8.0);
        band(c, m, x, bw, kb);
        shade(c, m, x, bw, P_BH);
    }
    super::touches::felt(c, P_X, P_Y - 2.0, P_W, 2.0);
    // a multisample's zones and velocity layers (SOUNDS on the multi sound, its browser)
    super::multi::piano_overlay(c, app);
    if app.focus == Focus::Pattern {
        // the note at the cursor: a filled marker over its number's key, an outlined one over the MIDI note sent; smaller
        // ones over the rest of its chord group
        let mid = |m: i32| if is_black(m) { key_x(m) } else { key_x(m) + wk / 2.0 };
        let hat = |c: &mut Canvas, n: i32, p: i32, cl: Color, s: f32| {
            if (P_LO..=P_HI).contains(&p) && p != n {
                let (xm, y0, y1, o) = (mid(p), P_Y - 3.0 - 1.5 * s, P_Y - 3.0, s + 0.5);
                c.line(xm - o, y0, xm + o, y0, 1.4, cl); c.line(xm - o, y0, xm, y1, 1.4, cl); c.line(xm + o, y0, xm, y1, 1.4, cl);
            }
            if (P_LO..=P_HI).contains(&n) { let xm = mid(n); c.triangle([(xm - s, P_Y - 3.0 - 1.5 * s), (xm + s, P_Y - 3.0 - 1.5 * s), (xm, P_Y - 3.0)], cl); }
        };
        for n in written.iter().filter(|n| n.at == CursorAt::Column && n.track != app.cur_v) { hat(c, n.rel, n.sent, track_color(app, n.track), 3.0); }
        if let (Some(n), Some(p)) = (app.note_at().filter(|_| !app.perform || app.song.audible(app.cur_v)), app.sent_pitch()) {
            hat(c, n.midi, p, track_color(app, app.cur_v), 4.0);
        }
    }
}

/// The STAFF field's hint: the staves now, the cursor's staff's octave, the keys.
fn staff_hint(app: &App) -> String {
    let set = app.song.score_set;
    let plan = app.score_plan();
    let n = plan.clefs.len();
    let names: Vec<&str> = plan.clefs.iter().map(|c| if *c == crate::score::Clef::Treble { "treble" } else { "bass" }).collect();
    let now = if set.layout == StaffLayout::Auto { format!("staves auto ({})", names.join(" + ")) } else { set.layout.label().to_string() };
    let st = app.score_staff();
    let which = if n > 1 { if st == 0 { "the upper staff" } else { "the lower staff" } } else { "the staff" };
    format!(" · {now} · {which} {} · {{D}}+←→ staves · {{D}}+↑↓ its octave · {{BKSP}} auto",
        crate::app::octave_words(set.oct[st]))
}
