//! Presets kept as files by the plugin (2026-11-27): the Valhalla plugins report none to a host, their preset browser
//! reads `.vpreset` files instead (`/Library/Application Support/Valhalla DSP, LLC/<plugin>/Presets/…`, one XML element
//! whose attributes are the plugin's own setting names with their 0..1 values). The tracker reads the same files, so
//! PRESET walks them; nothing of them is copied into the program or the repository.

use std::path::{Path, PathBuf};

/// One preset file.
#[derive(Clone, Debug, PartialEq)]
pub struct FilePreset {
    /// Its place under the presets folder, without the extension ("Factory/ECHOES/Dotted/Dotted Eighth"): what a song
    /// keeps (`Plug.file`).
    pub path: String,
    /// The folder it is grouped by (the popup's tabs: "ECHOES", "Richard Devine"), the folders under that ("Dotted"),
    /// its name; numbering ("09-Shimmer") taken off.
    pub tab: String,
    pub sub: String,
    pub name: String,
    /// Each setting by the plugin's name, 0..1 of its range.
    pub values: Vec<(String, f32)>,
}

/// The groups (tabs) in the order the presets come.
pub fn tabs(files: &[FilePreset]) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for f in files { if !out.contains(&f.tab) { out.push(f.tab.clone()); } }
    out
}

/// Where a plugin's preset files are: Valhalla's (its manufacturer code `oDin`) under its name, for all users, then
/// this user's. Other plugins: none.
pub fn roots(id: &str, name: &str) -> Vec<PathBuf> {
    if !id.ends_with(":oDin") || name.is_empty() || name.contains('/') { return vec![]; }
    let mut out = vec![PathBuf::from("/Library/Application Support/Valhalla DSP, LLC").join(name).join("Presets")];
    if let Some(home) = std::env::var_os("HOME") {
        out.push(PathBuf::from(home).join("Library/Application Support/Valhalla DSP, LLC").join(name).join("Presets"));
    }
    out
}

/// Every preset file under `roots` (a path found twice: the first), in the order the folders and names sort.
pub fn read(roots: &[PathBuf]) -> Vec<FilePreset> {
    let mut out: Vec<FilePreset> = vec![];
    for root in roots {
        let mut files = vec![];
        walk(root, &mut files, 0);
        for f in files {
            let Ok(rel) = f.strip_prefix(root) else { continue };
            let rel = rel.with_extension("");
            let Some(path) = rel.to_str().map(|s| s.replace(std::path::MAIN_SEPARATOR, "/")) else { continue };
            if path.contains(char::is_control) { continue; }        // a name a song line can't hold
            if out.iter().any(|p| p.path == path) { continue; }
            let Ok(text) = std::fs::read_to_string(&f) else { continue };
            if let Some(p) = preset(&path, &text) { out.push(p); }
        }
    }
    out.sort_by_cached_key(|p| order(&p.path));
    out
}

fn walk(dir: &Path, out: &mut Vec<PathBuf>, depth: usize) {
    if depth > 6 { return; }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        if p.is_dir() { walk(&p, out, depth + 1); } else if p.extension().is_some_and(|x| x == "vpreset") { out.push(p); }
    }
}

/// How paths sort: folder by folder, Factory before Designer before the rest, case left out, numbers by value.
fn order(path: &str) -> Vec<(u8, String)> {
    path.split('/').map(|c| {
        let first = match c { "Factory" => 0, "Designer" => 1, _ => 2 };
        (first, c.to_lowercase())
    }).collect()
}

/// A folder's name as shown: "09-Shimmer" → "Shimmer", "A-Small" stays.
fn shown(c: &str) -> String {
    match c.split_once('-') { Some((n, rest)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) && !rest.is_empty() => rest.into(), _ => c.into() }
}

/// A preset from its path and its file's text (None: not a preset file).
pub fn preset(path: &str, text: &str) -> Option<FilePreset> {
    let values = vpreset(text)?;
    let parts: Vec<&str> = path.split('/').collect();
    let name = (*parts.last()?).to_string();
    let dirs = &parts[..parts.len() - 1];
    // grouped by the folder under Factory / Designer (a file right in one of those: by that one)
    let (tab, sub) = match dirs {
        [] => (String::new(), String::new()),
        [one] => (shown(one), String::new()),
        [_, tab, rest @ ..] => (shown(tab), rest.iter().map(|c| shown(c)).collect::<Vec<_>>().join(" / ")),
    };
    Some(FilePreset { path: path.into(), tab, sub, name, values })
}

/// A `.vpreset`'s settings: the attributes of its element but its own (pluginVersion, presetName), numbers only.
pub fn vpreset(text: &str) -> Option<Vec<(String, f32)>> {
    let start = text.find('<').map(|i| if text[i..].starts_with("<?") { text[i..].find("?>").map_or(i, |j| i + j + 2) } else { i })?;
    let rest = &text[start..];
    let open = rest.find('<')?;
    let end = rest[open..].find('>')? + open;
    let el = &rest[open + 1..end];
    let mut out = vec![];
    let mut s = el.split_once(char::is_whitespace)?.1;
    while let Some(eq) = s.find("=\"") {
        let key = s[..eq].trim();
        let after = &s[eq + 2..];
        let close = after.find('"')?;
        let val = &after[..close];
        s = &after[close + 1..];
        if matches!(key, "pluginVersion" | "presetName") || key.is_empty() { continue; }
        if let Ok(v) = val.parse::<f32>() { if v.is_finite() { out.push((key.to_string(), v)); } }
    }
    (!out.is_empty()).then_some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = r#"<?xml version="1.0" encoding="UTF-8"?>

<ValhallaSupermassive pluginVersion="2.0.0" presetName="Echo" Mix="1.0"
                      DelaySync="0.5" Mode="0.625" Reserved1="0.0"/>
"#;

    #[test]
    fn a_vpreset_reads_as_its_settings() {
        assert_eq!(vpreset(ONE).unwrap(), vec![("Mix".into(), 1.0), ("DelaySync".into(), 0.5), ("Mode".into(), 0.625), ("Reserved1".into(), 0.0)]);
        assert!(vpreset("not a preset").is_none());
        let p = preset("Factory/09-Shimmer/02-Classic/Medium Shimmer", ONE).unwrap();
        assert_eq!((p.tab.as_str(), p.sub.as_str(), p.name.as_str()), ("Shimmer", "Classic", "Medium Shimmer"));
        let p = preset("Factory/Default", ONE).unwrap();
        assert_eq!((p.tab.as_str(), p.sub.as_str()), ("Factory", ""));
        let p = preset("Designer/Richard Devine/BoxTiles", ONE).unwrap();
        assert_eq!((p.tab.as_str(), p.sub.as_str()), ("Richard Devine", ""));
        assert_eq!(shown("A-Small"), "A-Small");
    }

    #[test]
    fn files_under_the_roots_sort_factory_first() {
        let dir = std::env::temp_dir().join(format!("tracker-vpresets-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for f in ["Designer/Ann/b.vpreset", "Factory/ECHOES/Dotted/z.vpreset", "Factory/ECHOES/Dotted/a.vpreset", "Factory/REVERBS/x.vpreset"] {
            let p = dir.join(f);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, ONE).unwrap();
        }
        std::fs::write(dir.join("Factory/notes.txt"), "x").unwrap();
        let got: Vec<String> = read(&[dir.clone(), dir.clone()]).into_iter().map(|p| p.path).collect();
        assert_eq!(got, ["Factory/ECHOES/Dotted/a", "Factory/ECHOES/Dotted/z", "Factory/REVERBS/x", "Designer/Ann/b"]);
        let _ = std::fs::remove_dir_all(&dir);
        assert!(roots("aufx:dcBS:DcPg", "BigSky").is_empty(), "only Valhalla's");
    }
}
