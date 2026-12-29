use super::*;

/// The voice a song text line goes into: the last one's, or what it hides (after a "hidden" line).
/// A time in song text (16ths) as `Tk`, to the nearest. `old`: text from before exact time (no `TK_LINE` in it), which
/// kept times to 1/10000 of a 16th (a triplet's 2.857142… as 2.8571): a number with at most four decimals that close
/// to an exact tick or tuplet time (a multiple of `TK` / 2520) is that time.
pub fn text_tk(x: &str, old: bool) -> Option<Tk> {
    let v = x.parse::<f64>().ok().filter(|v| v.abs() < 1e6)?;           // (no time is anywhere near: no overflow)
    let k = key(v);
    let short = old && x.split_once('.').is_none_or(|(_, d)| d.len() <= 4);
    let s = round_to(k, TK / 2520);
    Some(if short && (k - s).abs() <= 4 { s } else { k })
}
pub(super) fn tks(it: std::str::SplitWhitespace, old: bool) -> Option<Vec<Tk>> { it.map(|x| text_tk(x, old)).collect() }
/// The line song text (and a session) starts with since times are exact: older builds skip it as unknown.
pub const TK_LINE: &str = "tk 63000";
/// Is this text from before exact time (no `TK_LINE`)?
pub fn old_text(text: &str) -> bool { !text.lines().any(|l| l.trim() == TK_LINE) }
pub(super) fn tgt(song: &mut Song, hid: bool) -> Option<&mut Voice> {
    let v = song.patterns.last_mut()?.last_mut()?;
    if hid { v.hidden.as_deref_mut() } else { Some(v) }
}
impl Song {
    pub fn to_text(&self) -> String {
        use std::fmt::Write;
        let mut s = format!("tracker 1\n{TK_LINE}\n");
        let _ = writeln!(s, "bpm {}", self.bpm);
        if self.beats_per_bar != 4 || self.ticks != 4 { let _ = writeln!(s, "meter {} {}", self.beats_per_bar, self.ticks); }
        if self.transpose != 0 { let _ = writeln!(s, "transpose {}", self.transpose); }
        if self.bars_shown != 1 { let _ = writeln!(s, "shown {}", self.bars_shown); }
        if !self.score_set.is_auto() { let _ = writeln!(s, "score {}", self.score_set.tokens()); }
        match self.loop_range { Some((a, b)) => { let _ = writeln!(s, "loop {a} {b}"); } None => s.push_str("loop -\n") }
        s.push_str("seq");
        for p in &self.seq { let _ = write!(s, " {p}"); }
        s.push('\n');
        for (i, m) in self.marks.iter().enumerate().filter(|(i, m)| !m.is_none() && *i < self.seq.len()) { let _ = writeln!(s, "mark {i} {}", m.tokens().join(" ")); }
        if self.sections != [FIRST_SECTION] {
            for x in &self.sections { let _ = writeln!(s, "section {} {}{}", x.start, x.color, if x.fold { " fold" } else { "" }); }
        }
        for t in &self.tracks {
            let _ = write!(s, "track {} {} {}", t.scale, t.root, t.ch);
            if let TrackKind::Cc(n) = t.kind { let _ = write!(s, " cc {n}"); }
            if t.is_tempo() { s.push_str(" tempo"); }
            if t.mute { s.push_str(" mute"); }
            if t.solo { s.push_str(" solo"); }
            if t.sound != 0 { let _ = write!(s, " sound {}", SOUNDS[t.sound as usize % SOUNDS.len()]); }
            if !t.name.is_empty() { let _ = write!(s, " name {}", t.name); }
            let (dv, dl) = self.note_defaults(t.ch);            // only where they differ from the instrument's own
            if t.vel != dv { let _ = write!(s, " vel {}", t.vel); }
            if t.len != dl { let _ = write!(s, " len {}", t.len); }
            s.push('\n');
        }
        for v in &self.views {
            s.push_str("view");
            for c in v { let _ = write!(s, " {}", c + 1); }
            s.push('\n');
        }
        for ((ch, k), v) in &self.sound_set {
            if *ch == MASTER_CH { let _ = writeln!(s, "set master {k} {v}"); } else { let _ = writeln!(s, "set {ch} {k} {v}"); }
        }
        for (ch, k) in &self.sound_locks {
            if *ch == MASTER_CH { let _ = writeln!(s, "lock master {k}"); } else { let _ = writeln!(s, "lock {ch} {k}"); }
        }
        for (ch, path) in &self.multis { let _ = writeln!(s, "multi {ch} {}", name_out(path)); }
        for (ch, chain) in &self.plugins { plug_lines(&mut s, *ch, chain); }
        for p in &self.patterns {
            // "pattern meter 5": a bar in its own meter (older builds read it in the song's)
            match p.first().map(|v| v.end).filter(|e| *e != self.bar_end()) {
                Some(e) => { let _ = writeln!(s, "pattern meter {}", e / (4 * TK)); }
                None => s.push_str("pattern\n"),
            }
            fn body(s: &mut String, v: &Voice) {
                s.push_str("rows");
                // times in 16ths, lengths in % of a whole note (read back onto the same `Tk`: exact)
                for r in &v.rows { let _ = write!(s, " {}", time_of(*r)); }
                s.push('\n');
                for sp in &v.splits { let _ = writeln!(s, "split {} {} {}", time_of(sp.t0), time_of(sp.t1), sp.n); }
                for (a, b) in &v.links { let _ = writeln!(s, "link {} {}", time_of(*a), time_of(*b)); }
                for (k, n) in &v.notes {
                    let _ = write!(s, "note {} {} {} {} {}", time_of(*k), n.midi, n.vel, pct_of_len(n.len), time_of(n.off));
                    for fx in &n.fx { let _ = write!(s, " {} {}", fx.kind.code(), fx.val); }
                    s.push('\n');
                }
                for (k, p) in &v.points { let _ = writeln!(s, "point {} {} {}", time_of(*k), p.val, p.smooth); }
            }
            for v in p {
                s.push_str("voice\n");
                body(&mut s, v);
                // what a shorter bar hides, after "hidden <its end>"
                if let Some(h) = v.hidden.as_deref().filter(|h| !(h.rows.is_empty() && h.notes.is_empty() && h.points.is_empty() && h.splits.is_empty() && h.links.is_empty())) { let _ = writeln!(s, "hidden {}", time_of(h.end)); body(&mut s, h); }
            }
        }
        s
    }

    /// Reads what `to_text` wrote. Returns None for anything that isn't a valid song.
    pub fn from_text(text: &str) -> Option<Song> { Song::read(text, MAX_PAT) }
    /// The same with patterns up to number `max_pat` (the RHY page has more of them than a song).
    pub fn read(text: &str, max_pat: usize) -> Option<Song> {
        let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
        if lines.next()? != "tracker 1" { return None; }
        let old = old_text(text);
        let mut song = Song { tracks: vec![], patterns: vec![], seq: vec![], loop_range: None, bpm: 120.0, beats_per_bar: 4, ticks: 4, plugins: BTreeMap::new(), sound_set: BTreeMap::new(), sound_locks: Default::default(), multis: BTreeMap::new(), views: vec![], sections: vec![], transpose: 0, bars_shown: 1, score_set: Default::default(), marks: vec![] };
        let mut pat_beats: Vec<Option<u32>> = vec![];   // each pattern's own meter, if it has one
        let mut hid = false;   // the lines after "hidden" (in a voice) are what a shorter bar hid
        fn nums(it: std::str::SplitWhitespace) -> Option<Vec<f64>> { it.map(|x| x.parse::<f64>().ok().filter(|v| v.is_finite())).collect() }
        for line in lines {
            let mut it = line.split_whitespace();
            let word = it.next()?;
            match word {
                "bpm" => song.bpm = it.next()?.parse().ok()?,
                "meter" => {
                    song.beats_per_bar = it.next()?.parse::<u32>().ok().filter(|b| (1..=7).contains(b))?;
                    if let Some(t) = it.next() { song.ticks = t.parse::<u32>().ok().filter(|t| (1..=9).contains(t))?; }
                }
                "mark" => {
                    // a slot past any real sequence is passed over (a list that long isn't kept), not the whole song
                    let s: usize = it.next()?.parse().ok()?;
                    if s < 1 << 16 { let m = song.mark_mut(s); for t in it { m.read(t); } }
                }
                "score" => song.score_set = ScoreSet::read(it),
                "shown" => song.bars_shown = it.next()?.parse::<u32>().ok()?.clamp(1, MAX_SHOWN),
                "transpose" => song.transpose = it.next()?.parse::<i32>().ok()?.clamp(-MAX_TRANSPOSE, MAX_TRANSPOSE),
                "loop" => {
                    let a = it.next()?;
                    song.loop_range = if a == "-" { None } else { Some((a.parse().ok()?, it.next()?.parse().ok()?)) };
                }
                "seq" => song.seq = it.map(|x| x.parse::<usize>().ok()).collect::<Option<_>>()?,
                "section" => {
                    let start = it.next()?.parse().ok()?;
                    let color = it.next()?.parse::<u8>().ok()? % SECTION_COLORS;
                    song.sections.push(Section { start, color, fold: it.next() == Some("fold") });
                }
                "track" => {
                    let mut w: Vec<&str> = it.collect();
                    // "name GTR-L": its own name
                    let name = match w.iter().position(|x| *x == "name") {
                        Some(i) => { let n = clean_name(w.get(i + 1).copied().unwrap_or("")); w.drain(i..(i + 2).min(w.len())); n }
                        None => String::new(),
                    };
                    // "sound guitar": a built-in sound (a name this build doesn't know: none)
                    let sound = match w.iter().position(|x| *x == "sound") {
                        Some(i) => { let name = w.get(i + 1).copied().unwrap_or(""); w.drain(i..(i + 2).min(w.len())); SOUNDS.iter().position(|s| *s == name).unwrap_or(0) as u8 }
                        None => 0,
                    };
                    // "vel 40 len 25": what a new note gets with no note above
                    let mut num = |word: &str| -> Option<f64> {
                        let i = w.iter().position(|x| *x == word)?;
                        let v = w.get(i + 1).and_then(|x| x.parse::<f64>().ok());
                        w.drain(i..(i + 2).min(w.len()));
                        v.filter(|v| v.is_finite())
                    };
                    // none: the instrument's own, once the plugins are read (-1 until then)
                    let vel = num("vel").map_or(-1, |v| (v.round() as i32).clamp(1, 100));
                    let len = num("len").map_or(-1.0, |v| v.clamp(0.5, 100.0));
                    let (mute, solo, tempo) = (w.contains(&"mute"), w.contains(&"solo"), w.contains(&"tempo"));
                    let w: Vec<&str> = w.into_iter().filter(|x| *x != "mute" && *x != "solo" && *x != "tempo").collect();
                    let (head, kind) = match w.iter().position(|x| *x == "cc") {
                        Some(i) => (&w[..i], TrackKind::Cc(w.get(i + 1)?.parse::<u8>().ok()?.min(127))),
                        None => (&w[..], if tempo { TrackKind::Tempo } else { TrackKind::Notes }),
                    };
                    let v: Vec<i64> = head.iter().map(|x| x.parse().ok()).collect::<Option<_>>()?;
                    if !(2..=3).contains(&v.len()) || v[0] < 0 || v[0] as usize >= SCALES.len() { return None; }
                    let ch = v.get(2).copied().unwrap_or(song.tracks.len() as i64).clamp(0, 15) as u8;
                    song.tracks.push(Track { scale: v[0] as usize, root: v[1].rem_euclid(12) as i32, ch, kind, mute, solo, sound, name, vel, len });
                }
                "multi" => {
                    let ch = it.next()?.parse::<u8>().ok().filter(|c| *c < 16)?;
                    let p = name_in(rest(line, 2));
                    if !p.is_empty() { song.multis.insert(ch, p); }
                }
                "lock" => {
                    let ch = it.next()?;
                    let ch = if ch == "master" { MASTER_CH } else { ch.parse::<u8>().ok().filter(|c| *c < 16)? };
                    let k = it.next()?;
                    if k.contains('.') { song.sound_locks.insert((ch, k.to_string())); }
                }
                "set" => {
                    let ch = it.next()?;
                    let ch = if ch == "master" { MASTER_CH } else { ch.parse::<u8>().ok().filter(|c| *c < 16)? };
                    let (k, v) = (it.next()?, it.next()?.parse::<f32>().ok().filter(|v| v.is_finite())?);
                    song.sound_set.insert((ch, k.to_string()), v);
                }
                // an Audio Unit: "plugin 0 aumu:Pt9q:Mdrt Pianoteq 9", then its preset and settings by slot
                "plugin" | "plugpreset" | "plugparam" | "plugstate" | "plugbypass" | "plugfile" | "pluglock" | "plugcalled" => plug_line(&mut song.plugins, line, MASTER_CH)?,    // 16: the master's effects
                "view" => song.views.push(it.map(|x| x.parse::<usize>().ok().filter(|c| *c >= 1).map(|c| c - 1)).collect::<Option<_>>()?),
                "pattern" => {
                    if song.patterns.len() > max_pat { return None; }     // more than the app makes: not a song of ours
                    song.patterns.push(Pattern::default());
                    pat_beats.push(if it.next() == Some("meter") { it.next().and_then(|b| b.parse::<u32>().ok()).filter(|b| (1..=7).contains(b)) } else { None });
                }
                "voice" => { hid = false; song.patterns.last_mut()?.push(Voice { rows: vec![], splits: vec![], notes: BTreeMap::new(), points: BTreeMap::new(), links: vec![], end: STEPS as Tk * TK, grid: TK, hidden: None }) }
                "hidden" => {
                    let end = key(it.next()?.parse::<f64>().ok().filter(|e| e.is_finite() && (0.0..=28.0).contains(e))?);
                    hid = true;
                    song.patterns.last_mut()?.last_mut()?.hidden = Some(Box::new(empty_voice(end, TK)));
                }
                "rows" => { let mut r: Vec<Tk> = tks(it, old)?; r.dedup(); tgt(&mut song, hid)?.rows = r }
                "split" => {
                    let w: Vec<&str> = it.collect();
                    if w.len() != 3 { return None; }
                    let n = w[2].parse::<f64>().ok().filter(|v| v.is_finite())? as u32;
                    tgt(&mut song, hid)?.splits.push(Split { t0: text_tk(w[0], old)?, t1: text_tk(w[1], old)?, n });
                }
                "note" => {
                    let w: Vec<&str> = it.collect();
                    if w.len() < 5 || !(w.len() - 5).is_multiple_of(2) { return None; }
                    let v: Vec<f64> = w[..5].iter().map(|x| x.parse::<f64>().ok().filter(|v| v.is_finite())).collect::<Option<_>>()?;
                    let mut fx = vec![];
                    for pair in w[5..].chunks(2) {
                        let kind = FxKind::from_code(pair[0])?;
                        let (lo, hi) = kind.range();
                        if fx.len() < MAX_FX { fx.push(Fx { kind, val: pair[1].parse::<i32>().ok()?.clamp(lo, hi) }); }
                    }
                    let n = Note { midi: (v[1] as i32).clamp(BLANK, 127), vel: (v[2] as i32).clamp(0, 100), len: len_of_pct(v[3].clamp(0.0, pct_of_len(MAX_LEN))), off: text_tk(w[4], old)?.clamp(-NUDGE_LIMIT, NUDGE_LIMIT), fx };
                    tgt(&mut song, hid)?.notes.insert(text_tk(w[0], old)?, n);
                }
                "link" => {
                    let v: Vec<Tk> = tks(it, old)?;
                    if v.len() != 2 || v[1] <= v[0] { return None; }
                    tgt(&mut song, hid)?.links.push((v[0], v[1]));
                }
                "point" => {
                    let v: Vec<f64> = nums(it)?;
                    if v.len() != 3 { return None; }
                    let p = Point { val: (v[1] as i32).clamp(0, TEMPO_MAX), // its column's range below (`clamp_points`)
                        smooth: (v[2] as i32).clamp(0, 100) };
                    tgt(&mut song, hid)?.points.insert(text_tk(line.split_whitespace().nth(1)?, old)?, p);
                }
                _ => {} // unknown lines from a newer version are skipped
            }
        }
        // sanity: everything the editor indexes into must exist
        let nt = song.tracks.len();
        if nt == 0 || nt > MAX_TRACKS || song.seq.is_empty() || song.patterns.is_empty() { return None; }
        if song.seq.iter().any(|p| *p >= song.patterns.len()) { return None; }
        if !song.views.is_empty() { song.views = song.views(); }   // only columns that exist, each once, seven at most
        let grid = song.grid();
        for (pi, p) in song.patterns.iter_mut().enumerate() {
            let end = pat_beats.get(pi).copied().flatten().unwrap_or(song.beats_per_bar) as Tk * 4 * TK;
            for v in p.iter_mut() {
                v.end = end; v.grid = grid;
                if v.rows.is_empty() || v.rows.windows(2).any(|w| w[1] <= w[0]) { return None; }
                v.whole(0);
                v.whole_links();
                // what is hidden: past the bar, and not empty
                if let Some(h) = v.hidden.as_mut() {
                    h.grid = grid;
                    let he = h.end;
                    h.rows.retain(|r| *r >= end && *r < he);
                    h.rows.sort();
                    h.rows.dedup();
                    h.whole(end);
                }
                if v.hidden.as_ref().is_some_and(|h| h.end <= end || (h.rows.is_empty() && h.notes.is_empty() && h.points.is_empty() && h.splits.is_empty() && h.links.is_empty())) { v.hidden = None; }
            }
        }
        if song.patterns.iter().any(|p| p.len() != nt || p.iter().any(|v| v.rows.is_empty() || v.rows.iter().any(|r| !(0..v.end).contains(r)) || v.rows.windows(2).any(|w| w[1] <= w[0]))) { return None; }
        if let Some((a, b)) = song.loop_range { if a > b || b >= song.seq.len() { song.loop_range = None; } }
        if !(20.0..=300.0).contains(&song.bpm) { song.bpm = 120.0; }
        song.clamp_points();
        song.fix_sections();
        song.fix_marks();
        for i in 0..song.tracks.len() {
            let (dv, dl) = song.note_defaults(song.tracks[i].ch);
            let t = &mut song.tracks[i];
            if t.vel < 0 { t.vel = dv; }
            if t.len < 0.0 { t.len = dl; }
        }
        song.settle_rows();
        Some(song)
    }
}


// Audio Unit ids and names in song text. An id is one word: a space is written "_", a real "_" "%5F", "%" "%25".
// A name is the rest of its line, spaces inside kept as they are; "%" and spaces at its ends are escaped, since
// lines are trimmed when read.
pub(super) fn id_out(id: &str) -> String { id.replace('%', "%25").replace('_', "%5F").replace(' ', "_") }
pub(super) fn id_in(w: &str) -> String { w.replace('_', " ").replace("%5F", "_").replace("%25", "%") }
pub(super) fn name_out(n: &str) -> String {
    let e = n.replace('%', "%25");
    let lead = e.len() - e.trim_start().len();
    let trail = e.len() - e.trim_end().len();
    if e.trim().is_empty() { return "%20".repeat(e.len()); }
    format!("{}{}{}", "%20".repeat(lead), e.trim(), "%20".repeat(trail))
}
pub(super) fn name_in(w: &str) -> String { w.replace("%20", " ").replace("%25", "%") }
/// A line with its first `n` words taken off (the spaces between the rest kept).
pub(super) fn rest(line: &str, n: usize) -> &str {
    let mut l = line.trim_start();
    for _ in 0..n { l = l.find(char::is_whitespace).map_or("", |i| l[i..].trim_start()); }
    l
}

/// A chain of Audio Units as text: "plugin 0 aumu:Pt9q:Mdrt Pianoteq 9", then its state, preset and settings by place.
pub(crate) fn plug_lines(s: &mut String, ch: u8, chain: &[Plug]) {
    use std::fmt::Write;
    for (i, p) in chain.iter().enumerate() {
        let _ = writeln!(s, "plugin {ch} {} {}", id_out(&p.id), name_out(&p.name));
        if !p.state.is_empty() { let _ = writeln!(s, "plugstate {ch} {i} {}", p.state); }
        if !p.called.is_empty() { let _ = writeln!(s, "plugcalled {ch} {i} {}", name_out(&p.called)); }
        if p.bypass { let _ = writeln!(s, "plugbypass {ch} {i}"); }
        if let Some(n) = p.preset { let _ = writeln!(s, "plugpreset {ch} {i} {n}"); }
        if !p.file.is_empty() { let _ = writeln!(s, "plugfile {ch} {i} {}", name_out(&p.file)); }
        for (k, v) in &p.params { let _ = writeln!(s, "plugparam {ch} {i} {v} {}", name_out(k)); }
        for k in &p.locks { let _ = writeln!(s, "pluglock {ch} {i} {}", name_out(k)); }
    }
}

/// One line of it, into the chains (channels up to `max`); None: it makes no sense.
pub(crate) fn plug_line(plugins: &mut BTreeMap<u8, Vec<Plug>>, line: &str, max: u8) -> Option<()> {
    let mut it = line.split_whitespace();
    let word = it.next()?;
    let ch = it.next()?.parse::<u8>().ok()?;
    if word == "plugin" {
        if ch > max { return None; }
        let id = id_in(it.next()?);
        if id.split(':').count() == 3 { plugins.entry(ch).or_default().push(Plug::new(&id, &name_in(rest(line, 3)))); }
        return Some(());
    }
    let slot = it.next()?.parse::<usize>().ok()?;
    let Some(p) = plugins.get_mut(&ch).and_then(|c| c.get_mut(slot)) else { return Some(()) };
    match word {
        "plugbypass" => p.bypass = !p.is_instrument(),
        "plugpreset" => p.preset = it.next()?.parse().ok(),
        "plugfile" => p.file = name_in(rest(line, 3)),
        "plugcalled" => p.called = name_in(rest(line, 3)),
        "pluglock" => { let k = name_in(rest(line, 3)); if !k.is_empty() && !p.locks.contains(&k) { p.locks.push(k); } }
        "plugstate" => p.state = it.next()?.chars().filter(|c| c.is_ascii_hexdigit()).collect(),
        "plugparam" => { let v = it.next()?.parse::<f32>().ok().filter(|v| v.is_finite())?; p.params.push((name_in(rest(line, 4)), v)); }
        _ => return None,
    }
    Some(())
}
