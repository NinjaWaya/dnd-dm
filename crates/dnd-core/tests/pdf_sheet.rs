//! Fills the fillable PDF character sheet with a character and reads the
//! values back. The PDF is not part of the project (it is git-ignored), so
//! without it there is nothing to check and the test passes.

use dnd_core::model::*;
use dnd_core::{derive, pdf_sheet, Library};
use std::path::PathBuf;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

#[test]
fn a_character_fills_the_pdf_sheet() {
    let Some(path) = pdf_sheet::find_template(&[root()]) else {
        eprintln!("no {} beside the project: skipped", pdf_sheet::TEMPLATE_FILE);
        return;
    };
    let template = std::fs::read(path).unwrap();
    let lib = Library::load_packs(&[root().join("content")]);
    let mut ch = Character::new("vex", "Vex Ilphukiir");
    ch.player = "Sam".into();
    ch.species = "elf".into();
    ch.background = "sage".into();
    ch.alignment = "Chaotic Good".into();
    ch.xp = 900;
    ch.classes = vec![ClassLevel { class: "wizard".into(), subclass: Some("evocation".into()), level: 3, ..Default::default() }];
    ch.base_abilities = Abilities { str: 10, dex: 14, con: 13, int: 15, wis: 12, cha: 8 };
    ch.skill_proficiencies = vec!["arcana".into(), "history".into()];
    ch.spells.known = vec!["fire_bolt".into(), "light".into(), "magic_missile".into(), "shield".into(), "detect_magic".into(), "misty_step".into()];
    ch.spells.prepared = vec!["magic_missile".into(), "misty_step".into()];
    ch.spells.slots_used = vec![1];
    ch.inventory = vec![
        InventoryItem { item: "dagger".into(), qty: 2, equipped: true, ..Default::default() },
        InventoryItem { item: "quarterstaff".into(), qty: 1, equipped: true, ..Default::default() },
        InventoryItem { item: "light_crossbow".into(), qty: 1, equipped: true, ..Default::default() },
        InventoryItem { item: "shortsword".into(), qty: 1, equipped: true, ..Default::default() },
    ];
    ch.currency.gp = 25;
    ch.personality = "I use polysyllabic words that convey the impression of great erudition.".into();
    ch.ideals = "Knowledge. The path to power and self-improvement is through knowledge.".into();
    ch.bonds = "I have an ancient text that holds terrible secrets that must not fall into the wrong hands.".into();
    ch.flaws = "I overlook obvious solutions in favor of complicated ones \u{2014} always.".into();
    ch.appearance = "Tall, silver hair, ink-stained fingers.".into();
    ch.backstory = "Raised in the library of Candlekeep.\n\nLeft to find the missing volume.".into();
    ch.death_saves.successes = 2;
    let s = derive(&ch, &lib);

    let filled = pdf_sheet::fill(&template, &s, Some(&ch), &lib).unwrap();
    let v = pdf_sheet::read_values(&filled.pdf).unwrap();
    let get = |k: &str| v.get(k).cloned().unwrap_or_default();
    assert_eq!(get("CharacterName"), "Vex Ilphukiir");
    assert_eq!(get("CharacterName 2"), "Vex Ilphukiir");
    assert_eq!(get("ClassLevel"), s.class_line);
    assert_eq!(get("Race"), s.species);
    assert_eq!(get("PlayerName"), "Sam");
    assert_eq!(get("Alignment"), "Chaotic Good");
    assert_eq!(get("XP"), "900");
    assert_eq!(get("INT"), s.abilities.int.to_string());
    assert_eq!(get("INTmod"), format!("+{}", s.ability_mods["int"]));
    assert_eq!(get("AC"), s.ac.to_string());
    assert_eq!(get("HPMax"), s.hp_max.to_string());
    assert_eq!(get("HDTotal"), "3d6");
    assert_eq!(get("ProfBonus"), "+2");
    assert_eq!(get("GP"), "25");
    assert_eq!(get("Arcana"), format!("+{}", s.skills.iter().find(|x| x.key == "arcana").unwrap().bonus));
    // arcana and history are ticked, and the wizard's two saving throws
    for tick in ["Check Box 25", "Check Box 28", "Check Box 20", "Check Box 21", "Check Box 12", "Check Box 13"] {
        assert_eq!(get(tick), "Yes", "{tick}");
    }
    assert_eq!(get("Check Box 23"), "", "acrobatics is not");
    assert_eq!(get("Check Box 14"), "", "two death saves, not three");
    // three attacks have a row; the fourth goes in the box under them
    assert_eq!(get("Wpn Name"), s.attacks[0].name);
    assert!(s.attacks.len() > 3 && get("AttacksSpellcasting").contains(&s.attacks[3].name), "{}", get("AttacksSpellcasting"));
    assert!(get("Equipment").contains("Dagger x2 (equipped)"), "{}", get("Equipment"));
    assert!(get("Features and Traits").contains("Arcane Recovery"), "{}", get("Features and Traits"));
    assert!(get("ProficienciesLang").contains("Languages:"));
    assert!(get("PersonalityTraits").starts_with("I use polysyllabic"));
    assert!(get("Flaws").contains('\u{2014}'), "text beyond plain letters keeps its letters");
    assert!(get("Backstory").starts_with("Appearance: Tall") && get("Backstory").contains("Candlekeep"));
    // the spell page: its heading, the slots, and the spells on the lines of their level
    assert_eq!(get("Spellcasting Class 2"), "Wizard");
    assert_eq!(get("SpellcastingAbility 2"), "INT");
    assert_eq!(get("SpellSaveDC  2"), s.spellcasting[0].save_dc.to_string());
    assert_eq!(get("Spells 1014"), "Fire Bolt", "the first cantrip line");
    assert_eq!(get("Spells 1016"), "Light");
    assert_eq!(get("SlotsTotal 19"), "4");
    assert_eq!(get("SlotsRemaining 19"), "1", "the box labelled slots expended");
    assert_eq!(get("Spells 1015"), "Detect Magic", "the first line of level 1");
    assert_eq!(get("Spells 1023"), "Magic Missile");
    assert_eq!(get("Check Box 309"), "Yes", "magic missile is prepared");
    assert_eq!(get("Check Box 251"), "", "detect magic is not");
    assert_eq!(get("SlotsTotal 20"), "2");
    assert_eq!(get("Spells 1046"), "Misty Step", "the first line of level 2");
    assert_eq!(get("Check Box 313"), "Yes");
    assert!(filled.left_out.is_empty(), "{:?}", filled.left_out);
    assert!(filled.filled > 60, "{}", filled.filled);

    if let Ok(dir) = std::env::var("DND_EXPORT_SAMPLES") {
        std::fs::write(PathBuf::from(dir).join("sheet_filled.pdf"), &filled.pdf).unwrap();
        for (k, val) in &v {
            println!("{k} = {val:?}");
        }
    }
}

/// A character with far more than the sheet has room for still fills it:
/// lists run on into the next box, and what fits nowhere is named.
#[test]
fn a_big_character_fills_what_fits_and_names_the_rest() {
    let Some(path) = pdf_sheet::find_template(&[root()]) else { return };
    let template = std::fs::read(path).unwrap();
    let lib = Library::load_packs(&[root().join("content")]);
    let mut ch = Character::new("old", "Elminster Aumar of Shadowdale, the Old Mage");
    ch.species = "human".into();
    ch.classes = vec![ClassLevel { class: "wizard".into(), subclass: Some("evocation".into()), level: 17, ..Default::default() }, ClassLevel { class: "warlock".into(), level: 3, ..Default::default() }];
    ch.base_abilities = Abilities { str: 10, dex: 14, con: 13, int: 18, wis: 12, cha: 14 };
    // every wizard spell there is
    let mut spells: Vec<&Spell> = lib.spells.values().filter(|s| s.classes.iter().any(|c| c == "wizard")).collect();
    spells.sort_by(|a, b| a.level.cmp(&b.level).then(a.name.cmp(&b.name)));
    ch.spells.known = spells.iter().map(|s| s.id.clone()).collect();
    ch.spells.prepared = spells.iter().step_by(3).map(|s| s.id.clone()).collect();
    ch.inventory = lib.items.keys().take(60).map(|id| InventoryItem { item: id.clone(), qty: 3, ..Default::default() }).collect();
    ch.backstory = "Born in Athalantar, the Kingdom of the Stag, he saw his village burned by a dragon-riding magelord. ".repeat(60);
    ch.personality = "Wry, patient, and fond of his pipe. ".repeat(12);
    let s = derive(&ch, &lib);
    let filled = pdf_sheet::fill(&template, &s, Some(&ch), &lib).unwrap();
    let v = pdf_sheet::read_values(&filled.pdf).unwrap();
    assert!(v["Treasure"].lines().count() > 3, "equipment runs on into the treasure box");
    assert!(v.contains_key("Spells 101013"), "a 9th level spell on the last line of the page");
    assert!(v["SlotsTotal 20"].contains("pact"), "the warlock's slots beside the wizard's: {}", v["SlotsTotal 20"]);
    assert!(filled.left_out.iter().any(|x| x.contains("backstory")), "{:?}", filled.left_out);
    if let Ok(dir) = std::env::var("DND_EXPORT_SAMPLES") {
        std::fs::write(PathBuf::from(dir).join("sheet_filled_big.pdf"), &filled.pdf).unwrap();
        println!("left out: {:?}", filled.left_out);
        for k in ["ClassLevel", "SlotsTotal 20", "SlotsRemaining 20", "Spells 1033", "Features and Traits", "Feat+Traits"] {
            println!("{k} = {:?}", v.get(k));
        }
    }
}
