//! Homebrew content kept on the device: TOML files in the same format as the
//! DM app's packs (docs/CONTENT_FORMAT.md), added on top of the list the
//! builder works from, so characters can use them away from any DM.

use dnd_core::api::BuilderOptions;
use dnd_core::{Kind, Library};
use std::path::{Path, PathBuf};

/// Every `.toml` under `dir`, with the kind its folder gives it (if any).
fn files(dir: &Path, kind: Option<Kind>, out: &mut Vec<(PathBuf, Option<Kind>)>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir).into_iter().flatten().flatten().collect();
    entries.sort_by_key(|e| e.file_name());
    for e in entries {
        let path = e.path();
        let name = e.file_name().to_string_lossy().to_string();
        if name.starts_with('.') || name.starts_with('_') {
            continue;
        }
        if path.is_dir() {
            files(&path, Kind::from_folder(&name).or(kind), out);
        } else if path.extension().map(|x| x == "toml").unwrap_or(false) && name != "pack.toml" && name != "rules.toml" {
            out.push((path, kind));
        }
    }
}

/// What is in the folder: the names of its files and folders, as the player imported them.
pub fn list(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir).into_iter().flatten().flatten().map(|e| e.file_name().to_string_lossy().to_string()).filter(|n| !n.starts_with('.')).collect();
    names.sort();
    names
}

/// Changes whenever a file in the folder is added, removed or rewritten.
pub fn stamp(dir: &Path) -> u64 {
    let mut all = Vec::new();
    files(dir, None, &mut all);
    let mut h: u64 = 0xcbf29ce484222325;
    let mut eat = |bytes: &[u8]| {
        for b in bytes {
            h ^= *b as u64;
            h = h.wrapping_mul(0x100000001b3);
        }
    };
    for (path, _) in all {
        eat(path.to_string_lossy().as_bytes());
        if let Ok(m) = std::fs::metadata(&path) {
            eat(&m.len().to_le_bytes());
            let t = m.modified().ok().and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok()).map(|d| d.as_millis() as u64).unwrap_or(0);
            eat(&t.to_le_bytes());
        }
    }
    h
}

/// A file outside the content folders with no `kind` key: its kind, when it
/// holds a list named after one (`[[spells]]`, `[[items]]`...).
fn guess_kind(path: &Path) -> Option<Kind> {
    let table: toml::Table = toml::from_str(&std::fs::read_to_string(path).ok()?).ok()?;
    if table.contains_key("kind") {
        return None;
    }
    Kind::ALL.into_iter().find(|k| table.get(k.folder()).map(|v| v.is_array()).unwrap_or(false))
}

/// `base` with the homebrew in `dir` added (an entry with the id of a base
/// entry replaces it), and what could not be read.
pub fn merge(base: &BuilderOptions, dir: &Path) -> (BuilderOptions, Vec<String>) {
    let mut all = Vec::new();
    files(dir, None, &mut all);
    if all.is_empty() {
        return (base.clone(), Vec::new());
    }
    let mut lib: Library = dnd_core::builder::library_from_options(base);
    let known = lib.warnings.len();
    let short = |p: &Path| p.strip_prefix(dir).unwrap_or(p).display().to_string();
    for (path, kind) in &all {
        let kind = kind.or_else(|| guess_kind(path));
        if let Err(e) = lib.load_file(path, kind) {
            lib.warnings.push(format!("{}: {e:#}", short(path)));
        }
    }
    // the setting each pack.toml gives its files (homebrew/STRIX/pack.toml...)
    lib.settings_from_folder(dir);
    lib.link_class_lists();
    let prefix = format!("{}{}", dir.display(), std::path::MAIN_SEPARATOR);
    let warnings = lib.warnings[known..].iter().map(|w| w.replace(&prefix, "")).collect();
    (dnd_core::builder::builder_options(&lib, base.start_level.max(1)), warnings)
}

fn copy_tree(src: &Path, dst: &Path) -> std::io::Result<usize> {
    if src.is_dir() {
        std::fs::create_dir_all(dst)?;
        let mut n = 0;
        for e in std::fs::read_dir(src)?.flatten() {
            n += copy_tree(&e.path(), &dst.join(e.file_name()))?;
        }
        Ok(n)
    } else if src.extension().map(|x| x == "toml").unwrap_or(false) {
        std::fs::copy(src, dst)?;
        Ok(1)
    } else {
        Ok(0)
    }
}

/// Copy a `.toml` file, or a folder of them, into the homebrew folder.
/// Returns how many files came in.
pub fn import(dir: &Path, src: &Path) -> std::io::Result<usize> {
    let Some(name) = src.file_name() else { return Ok(0) };
    std::fs::create_dir_all(dir)?;
    copy_tree(src, &dir.join(name))
}

/// Remove one imported file or folder (a name from [`list`]).
pub fn remove(dir: &Path, name: &str) {
    if name.is_empty() || name.contains(['/', '\\']) || name.starts_with('.') {
        return;
    }
    let path = dir.join(name);
    if path.is_dir() {
        let _ = std::fs::remove_dir_all(path);
    } else {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn homebrew_files_join_the_builder() {
        let dir = std::env::temp_dir().join(format!("dnd-player-homebrew-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("species")).unwrap();
        // in a content folder; loose with a kind; loose with a list; and one that is not content
        std::fs::write(dir.join("species/moonfolk.toml"), "id = \"moonfolk\"\nname = \"Moonfolk\"\n").unwrap();
        std::fs::write(dir.join("starborn.toml"), "kind = \"species\"\nid = \"starborn\"\nname = \"Starborn\"\n").unwrap();
        std::fs::write(dir.join("more.toml"), "[[backgrounds]]\nid = \"stargazer\"\nname = \"Stargazer\"\n").unwrap();
        std::fs::write(dir.join("notes.toml"), "hello = 1\n").unwrap();

        let base = BuilderOptions { start_level: 1, ..Default::default() };
        let (merged, warnings) = merge(&base, &dir);
        let species: Vec<&str> = merged.species.iter().map(|s| s.id.as_str()).collect();
        assert_eq!(species, vec!["moonfolk", "starborn"]);
        assert_eq!(merged.backgrounds.len(), 1);
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].starts_with("notes.toml"), "{warnings:?}");

        let before = stamp(&dir);
        remove(&dir, "starborn.toml");
        assert_ne!(before, stamp(&dir));
        assert_eq!(merge(&base, &dir).0.species.len(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_book_folder_on_the_phone_keeps_its_setting() {
        let dir = std::env::temp_dir().join(format!("dnd-player-setting-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("homebrew/STRIX/backgrounds")).unwrap();
        // as an imported homebrew.zip lands: a book folder with its pack.toml, and a loose file
        std::fs::write(dir.join("homebrew/STRIX/pack.toml"), "name = \"Strixhaven\"\nsetting = \"Strixhaven\"\n").unwrap();
        std::fs::write(dir.join("homebrew/STRIX/backgrounds/student.toml"), "id = \"student\"\nname = \"Student\"\n").unwrap();
        std::fs::write(dir.join("homebrew/farmer.toml"), "kind = \"background\"\nid = \"farmer\"\nname = \"Farmer\"\n").unwrap();
        let base = BuilderOptions { start_level: 1, ..Default::default() };
        let (merged, _) = merge(&base, &dir);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(merged.setting(Kind::Background, "student"), "Strixhaven");
        assert_eq!(merged.setting(Kind::Background, "farmer"), "");
    }
}
