//! Campaigns saved by earlier versions still open with everything in them.
//!
//! A field added to `Character`, `Campaign` or `MapState` without
//! `#[serde(default)]` (or a renamed or retyped field) makes old save files
//! fail to parse. `load_campaign` doesn't stop for a bad character file: it
//! leaves that character out with only a log line, and the next save (the DM
//! app saves on exit) deletes the file. This test fails first instead.
//!
//! Each folder in `tests/saves/` is a campaign written by an older build,
//! named `<date>-<commit>`. Never edit one to make this test pass: make the
//! new code read it. When the format changes on purpose, add a new folder
//! next to the old ones (docs/DEVELOPING.md, "PR checks").

use dnd_core::{derive, save, Library};
use std::path::{Path, PathBuf};

fn saves_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/saves")
}

fn content_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

/// File stems of the `.toml` files in `dir`, sorted (empty if `dir` is missing).
fn toml_stems(dir: &Path) -> Vec<String> {
    let mut out: Vec<String> = std::fs::read_dir(dir)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false))
                .filter_map(|p| p.file_stem().map(|s| s.to_string_lossy().to_string()))
                .collect()
        })
        .unwrap_or_default();
    out.sort();
    out
}

fn fixtures() -> Vec<PathBuf> {
    let mut out: Vec<PathBuf> = std::fs::read_dir(saves_dir())
        .expect("tests/saves is missing")
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.join("campaign.toml").is_file())
        .collect();
    out.sort();
    assert!(!out.is_empty(), "no campaign folders in {}", saves_dir().display());
    out
}

fn load_failures(camp: &dnd_core::Campaign) -> Vec<String> {
    camp.log.iter().filter(|l| l.text.starts_with("failed to load")).map(|l| l.text.clone()).collect()
}

#[test]
fn old_campaign_saves_load_with_every_character_and_map() {
    let lib = Library::load_packs(&[content_dir()]);
    for dir in fixtures() {
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        let camp = save::load_campaign(&dir).unwrap_or_else(|e| panic!("{name}: campaign.toml no longer loads: {e:#}"));
        let failures = load_failures(&camp);
        assert!(failures.is_empty(), "{name}: files an older build wrote no longer load:\n{failures:#?}");

        let mut chars: Vec<String> = camp.characters.iter().map(|c| c.id.clone()).collect();
        chars.sort();
        assert_eq!(chars, toml_stems(&dir.join("characters")), "{name}: characters lost on load");

        // the map in play lives in campaign.toml; a copy of it in maps/ is skipped
        let shelf: Vec<String> = toml_stems(&dir.join("maps")).into_iter().filter(|id| *id != camp.map.id).collect();
        let mut maps: Vec<String> = camp.maps.iter().map(|m| m.id.clone()).collect();
        maps.sort();
        assert_eq!(maps, shelf, "{name}: maps lost on load");

        // the sheet still builds (a panic here would take the DM app down)
        for c in &camp.characters {
            let sheet = derive(c, &lib);
            assert!(sheet.hp_max > 0, "{name}: {} has no hit points", c.id);
        }
    }
}

#[test]
fn old_campaign_saves_survive_a_save_and_reload() {
    for dir in fixtures() {
        let name = dir.file_name().unwrap().to_string_lossy().to_string();
        let mut camp = save::load_campaign(&dir).unwrap();
        let out = std::env::temp_dir().join(format!("dnd-core-old-saves-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&out);
        save::save_campaign(&mut camp, &out).unwrap();
        let again = save::load_campaign(&out).unwrap();
        let _ = std::fs::remove_dir_all(&out);

        assert!(load_failures(&again).is_empty(), "{name}: {:#?}", load_failures(&again));
        let ids = |c: &dnd_core::Campaign| {
            let mut v: Vec<String> = c.characters.iter().map(|c| c.id.clone()).collect();
            v.sort();
            v
        };
        assert_eq!(ids(&again), ids(&camp), "{name}: characters lost after saving");
        assert_eq!(again.maps.len(), camp.maps.len(), "{name}: maps lost after saving");
        assert_eq!(again.map.id, camp.map.id, "{name}: the map in play changed");
    }
}
