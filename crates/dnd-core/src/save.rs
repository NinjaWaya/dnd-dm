//! Saving and loading campaigns. A save is a folder:
//! ```text
//! saves/<campaign>/campaign.toml
//! saves/<campaign>/characters/<id>.toml
//! saves/<campaign>/maps/<id>.toml        (every map but the one in play,
//!                                         which is in campaign.toml)
//! ```
//! Everything is TOML so it can be edited by hand or kept in git.

use crate::model::{Campaign, Character, MapState};
use crate::setting::Setting;
use anyhow::{Context, Result};
use std::path::{Path, PathBuf};

pub fn save_character(ch: &Character, path: &Path) -> Result<()> {
    let text = toml::to_string_pretty(ch)?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

pub fn load_character(path: &Path) -> Result<Character> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut ch: Character = toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    if ch.id.is_empty() {
        ch.id = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    }
    Ok(ch)
}

/// Save the whole campaign into `dir`, replacing the character files.
pub fn save_campaign(camp: &mut Campaign, dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    camp.saved = chrono::Local::now().to_rfc3339();
    let text = toml::to_string_pretty(&*camp)?;
    std::fs::write(dir.join("campaign.toml"), text)?;
    let chars_dir = dir.join("characters");
    std::fs::create_dir_all(&chars_dir)?;
    // remove characters that no longer exist
    if let Ok(rd) = std::fs::read_dir(&chars_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.extension().map(|x| x == "toml").unwrap_or(false) {
                let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                if !camp.characters.iter().any(|c| c.id == stem) {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
    }
    for ch in &camp.characters {
        save_character(ch, &chars_dir.join(format!("{}.toml", ch.id)))?;
    }
    let maps_dir = dir.join("maps");
    if !camp.maps.is_empty() || maps_dir.is_dir() {
        std::fs::create_dir_all(&maps_dir)?;
        if let Ok(rd) = std::fs::read_dir(&maps_dir) {
            for e in rd.flatten() {
                let p = e.path();
                let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                if p.extension().map(|x| x == "toml").unwrap_or(false) && !camp.maps.iter().any(|m| m.id == stem) {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
        for m in &camp.maps {
            save_map(m, &maps_dir.join(format!("{}.toml", m.id)))?;
        }
    }
    Ok(())
}

pub fn save_map(map: &MapState, path: &Path) -> Result<()> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, toml::to_string_pretty(map)?).with_context(|| format!("writing {}", path.display()))?;
    Ok(())
}

pub fn load_map(path: &Path) -> Result<MapState> {
    let text = std::fs::read_to_string(path).with_context(|| format!("reading {}", path.display()))?;
    let mut m: MapState = toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    m.id = path.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
    m.normalize();
    Ok(m)
}

pub fn load_campaign(dir: &Path) -> Result<Campaign> {
    let text = std::fs::read_to_string(dir.join("campaign.toml")).with_context(|| format!("reading {}", dir.display()))?;
    let mut camp: Campaign = toml::from_str(&text).context("parsing campaign.toml")?;
    let chars_dir = dir.join("characters");
    if chars_dir.is_dir() {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&chars_dir)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false))
            .collect();
        paths.sort();
        for p in paths {
            match load_character(&p) {
                Ok(ch) => camp.characters.push(ch),
                Err(e) => camp.log(format!("failed to load {}: {e:#}", p.display())),
            }
        }
    }
    camp.map.normalize();
    let maps_dir = dir.join("maps");
    if maps_dir.is_dir() {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&maps_dir)?.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false)).collect();
        paths.sort();
        for p in paths {
            match load_map(&p) {
                Ok(m) if m.id != camp.map.id => camp.maps.push(m),
                Ok(_) => {}
                Err(e) => camp.log(format!("failed to load {}: {e:#}", p.display())),
            }
        }
    }
    if camp.map.id.is_empty() {
        camp.map.id = camp.unique_map_id(&camp.map.name.clone());
    }
    Ok(camp)
}

/// Campaign folders under `saves_dir`, newest first.
pub fn list_campaigns(saves_dir: &Path) -> Vec<(String, PathBuf, String)> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(saves_dir) {
        for e in rd.flatten() {
            let p = e.path();
            if p.join("campaign.toml").is_file() {
                let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let saved = std::fs::read_to_string(p.join("campaign.toml"))
                    .ok()
                    .and_then(|t| toml::from_str::<Campaign>(&t).ok())
                    .map(|c| c.saved)
                    .unwrap_or_default();
                out.push((name, p, saved));
            }
        }
    }
    out.sort_by(|a, b| b.2.cmp(&a.2));
    out
}

// ---- settings ------------------------------------------------------------

/// Write `text` to `path` unless the file already says exactly that, so an
/// autosave doesn't touch setting files nobody changed.
fn write_if_changed(path: &Path, text: &str) -> Result<()> {
    if std::fs::read_to_string(path).map(|t| t == text).unwrap_or(false) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(path, text).with_context(|| format!("writing {}", path.display()))
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct EntitiesFile {
    #[serde(default)]
    entities: Vec<crate::setting::Entity>,
}

#[derive(serde::Serialize, serde::Deserialize, Default)]
struct TimelineFile {
    #[serde(default)]
    events: Vec<crate::setting::TimelineEvent>,
}

/// Save a setting into its folder: `setting.toml`, `entities.toml`,
/// `timeline.toml` and `maps/<id>.toml`. Map pictures are left alone.
pub fn save_setting(s: &Setting, dir: &Path) -> Result<()> {
    std::fs::create_dir_all(dir)?;
    write_if_changed(&dir.join("setting.toml"), &toml::to_string_pretty(s)?)?;
    let entities = dir.join("entities.toml");
    if !s.entities.is_empty() || entities.is_file() {
        write_if_changed(&entities, &toml::to_string_pretty(&EntitiesFile { entities: s.entities.clone() })?)?;
    }
    let timeline = dir.join("timeline.toml");
    if !s.timeline.is_empty() || timeline.is_file() {
        let mut events = s.timeline.clone();
        events.sort_by_key(|e| s.calendar.ordinal(&e.date));
        write_if_changed(&timeline, &toml::to_string_pretty(&TimelineFile { events })?)?;
    }
    let maps_dir = dir.join("maps");
    if !s.maps.is_empty() || maps_dir.is_dir() {
        std::fs::create_dir_all(&maps_dir)?;
        if let Ok(rd) = std::fs::read_dir(&maps_dir) {
            for e in rd.flatten() {
                let p = e.path();
                let stem = p.file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                if p.extension().map(|x| x == "toml").unwrap_or(false) && !s.maps.iter().any(|m| m.id == stem) {
                    let _ = std::fs::remove_file(&p);
                }
            }
        }
        for m in &s.maps {
            write_if_changed(&maps_dir.join(format!("{}.toml", m.id)), &toml::to_string_pretty(m)?)?;
        }
    }
    Ok(())
}

pub fn load_setting(dir: &Path) -> Result<Setting> {
    let path = dir.join("setting.toml");
    let text = std::fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let mut s: Setting = toml::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    s.id = dir.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let entities = dir.join("entities.toml");
    if entities.is_file() {
        let text = std::fs::read_to_string(&entities)?;
        s.entities = toml::from_str::<EntitiesFile>(&text).with_context(|| format!("parsing {}", entities.display()))?.entities;
    }
    let timeline = dir.join("timeline.toml");
    if timeline.is_file() {
        let text = std::fs::read_to_string(&timeline)?;
        s.timeline = toml::from_str::<TimelineFile>(&text).with_context(|| format!("parsing {}", timeline.display()))?.events;
    }
    let maps_dir = dir.join("maps");
    if maps_dir.is_dir() {
        let mut paths: Vec<PathBuf> = std::fs::read_dir(&maps_dir)?.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false)).collect();
        paths.sort();
        for p in paths {
            let text = std::fs::read_to_string(&p)?;
            let mut m: crate::setting::SettingMap = toml::from_str(&text).with_context(|| format!("parsing {}", p.display()))?;
            m.id = p.file_stem().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
            s.maps.push(m);
        }
    }
    Ok(s)
}

/// Setting folders under `dir` as (id, name), by name.
pub fn list_settings(dir: &Path) -> Vec<(String, String)> {
    let mut out = Vec::new();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for e in rd.flatten() {
            let p = e.path();
            let file = p.join("setting.toml");
            if file.is_file() {
                let id = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
                let name = std::fs::read_to_string(&file).ok().and_then(|t| toml::from_str::<Setting>(&t).ok()).map(|s| s.name).filter(|n| !n.is_empty()).unwrap_or_else(|| id.clone());
                out.push((id, name));
            }
        }
    }
    out.sort_by_key(|a| a.1.to_lowercase());
    out
}

/// Copy a setting folder, pictures and all, to `to` (which must not exist).
pub fn copy_setting(from: &Path, to: &Path) -> Result<()> {
    if to.exists() {
        anyhow::bail!("{} already exists", to.display());
    }
    fn copy(from: &Path, to: &Path) -> Result<()> {
        std::fs::create_dir_all(to)?;
        for e in std::fs::read_dir(from)?.flatten() {
            let p = e.path();
            let dest = to.join(e.file_name());
            if p.is_dir() {
                copy(&p, &dest)?;
            } else {
                std::fs::copy(&p, &dest).with_context(|| format!("copying {}", p.display()))?;
            }
        }
        Ok(())
    }
    copy(from, to)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn roundtrip() {
        let dir = std::env::temp_dir().join(format!("dnd-dm-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut camp = Campaign::new("Test");
        let mut ch = Character::new("ann", "Ann");
        ch.classes.push(ClassLevel { class: "wizard".into(), level: 2, ..Default::default() });
        ch.modifiers.push(Modifier::new("ac", ModOp::Add, "1"));
        camp.characters.push(ch);
        camp.encounter.combatants.push(Combatant { id: "gob".into(), name: "Goblin".into(), hp: 7, hp_max: 7, pos: Some(crate::grid::Pos::new(1, 2)), ..Default::default() });
        camp.log("hello");
        // two maps: the party is in the cellar, the goblin waits there when they leave
        camp.map.name = "Cellar".into();
        camp.map.set_tile(0, 0, tile::ROCK);
        camp.encounter.combatants.push(Combatant { id: "ann".into(), name: "Ann".into(), kind: CombatantKind::Pc { id: "ann".into() }, pos: Some(crate::grid::Pos::new(3, 3)), ..Default::default() });
        let mut woods = MapState::new("Dark Woods", 12, 10);
        woods.start = Some(crate::grid::Pos::new(2, 2));
        let woods_id = camp.add_map(woods);
        assert_eq!(woods_id, "dark_woods");
        save_campaign(&mut camp, &dir).unwrap();
        assert!(dir.join("maps/dark_woods.toml").is_file());
        let mut loaded = load_campaign(&dir).unwrap();
        assert_eq!(loaded.map.id, "cellar");
        assert_eq!(loaded.maps.len(), 1);
        assert!(loaded.switch_map("dark_woods", |_| 1));
        assert_eq!(loaded.map.name, "Dark Woods");
        assert_eq!(loaded.encounter.combatants.len(), 1, "only the player character travels");
        assert_eq!(loaded.encounter.combatants[0].pos, Some(crate::grid::Pos::new(2, 2)));
        assert_eq!(loaded.maps[0].parked.len(), 1, "the goblin stays in the cellar");
        save_campaign(&mut loaded, &dir).unwrap();
        assert!(dir.join("maps/cellar.toml").is_file() && !dir.join("maps/dark_woods.toml").exists());
        let mut loaded = load_campaign(&dir).unwrap();
        assert!(loaded.switch_map("cellar", |_| 1));
        assert!(loaded.map.solid(0, 0));
        assert_eq!(loaded.name, "Test");
        assert_eq!(loaded.characters.len(), 1);
        assert_eq!(loaded.characters[0].classes[0].level, 2);
        assert_eq!(loaded.encounter.find("gob").unwrap().pos, Some(crate::grid::Pos::new(1, 2)));
        assert!(loaded.log.iter().any(|l| l.text == "hello"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_setting_round_trips_through_its_folder() {
        use crate::setting::*;
        let root = std::env::temp_dir().join(format!("dnd-dm-setting-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let dir = root.join("ashen-reach");
        let mut s = Setting::new("The Ashen Reach");
        s.terms.session = "Chapter".into();
        s.entities.push(Entity { id: "npc-varra".into(), kind: "npc".into(), name: "Captain Varra Holt".into(), visibility: Visibility::Lore, ..Default::default() });
        let late = s.calendar.first_day(1042);
        let early = s.calendar.first_day(1);
        s.timeline.push(TimelineEvent { id: "late".into(), title: "Late".into(), date: late, kind: "planned".into(), visibility: Visibility::Dm, campaign: "webb".into(), session: None, entities: vec![], description: String::new() });
        s.timeline.push(TimelineEvent { id: "early".into(), title: "Early".into(), date: early, kind: "history".into(), visibility: Visibility::Lore, campaign: String::new(), session: None, entities: vec![], description: String::new() });
        s.maps.push(SettingMap { id: "reach".into(), name: "The Reach".into(), image: "maps/reach.png".into(), ..Default::default() });
        save_setting(&s, &dir).unwrap();
        std::fs::write(dir.join("maps/reach.png"), b"picture").unwrap();
        let loaded = load_setting(&dir).unwrap();
        assert_eq!(loaded.id, "ashen-reach");
        assert_eq!(loaded.terms.session, "Chapter");
        assert_eq!(loaded.entities, s.entities);
        assert_eq!(loaded.timeline.iter().map(|e| e.id.as_str()).collect::<Vec<_>>(), ["early", "late"], "saved in date order");
        assert_eq!(loaded.maps[0].id, "reach");
        assert_eq!(list_settings(&root), vec![("ashen-reach".to_string(), "The Ashen Reach".to_string())]);
        copy_setting(&dir, &root.join("ashen-reach-2")).unwrap();
        assert!(root.join("ashen-reach-2/maps/reach.png").is_file());
        assert!(copy_setting(&dir, &root.join("ashen-reach-2")).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}
