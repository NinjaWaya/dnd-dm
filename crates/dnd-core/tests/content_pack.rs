//! Loads the real `content/` pack shipped with the repo and builds a few
//! characters from it, so a broken TOML file fails CI instead of a session.

use dnd_core::model::*;
use dnd_core::{derive, Library};
use std::path::PathBuf;

fn content_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../content")
}

#[test]
fn base_pack_loads_without_warnings() {
    let lib = Library::load_packs(&[content_dir()]);
    assert!(lib.warnings.is_empty(), "{:#?}", lib.warnings);
    // the pack carries Wizards' attribution statements word for word, the same text the apps show
    assert_eq!(lib.packs[0].license.trim(), dnd_core::SRD_ATTRIBUTION);
    // the SRD only: anything from other books belongs in a homebrew pack
    assert!(lib.species.len() >= 11);
    assert_eq!(lib.classes.len(), 12);
    assert!(lib.subclasses.len() >= 12);
    assert!(lib.items.len() >= 170);
    assert!(lib.spells.len() >= 320);
    assert!(lib.creatures.len() >= 9);
    assert_eq!(lib.rules.skills.len(), 18);
}

#[test]
fn starting_equipment_comes_equipped() {
    let lib = Library::load_packs(&[content_dir()]);
    let camp = Campaign::new("T");
    let mut up = Character::new("", "Bran");
    up.species = "human".into();
    up.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    up.base_abilities = Abilities { str: 15, dex: 14, con: 13, int: 12, wis: 10, cha: 8 };
    up.ability_method = "standard_array".into();
    up.skill_proficiencies = vec!["athletics".into(), "perception".into()];
    // the first option of every line: chain mail, a martial weapon + shield, a light crossbow, a dungeoneer's pack
    let cx = dnd_core::builder::UploadContext { start_level: 1, gear: &[0, 0, 0, 0], ..Default::default() };
    let ch = dnd_core::builder::prepare_player_character(&lib, &camp, "Sam", &up, &cx).unwrap();
    let on = |id: &str| ch.inventory.iter().find(|i| i.item == id).map(|i| i.equipped);
    assert_eq!(on("chain_mail"), Some(true));
    assert_eq!(on("shield"), Some(true));
    assert_eq!(on("light_crossbow"), Some(true));
    assert_eq!(on("dungeoneers_pack").or(on("dungeoneer_s_pack")).unwrap_or(false), false, "{:?}", ch.inventory);
    let s = derive(&ch, &lib);
    assert_eq!(s.ac, 18, "chain mail 16 + shield 2");
    assert!(s.attacks.iter().any(|a| a.name == "Light Crossbow"), "{:?}", s.attacks.iter().map(|a| &a.name).collect::<Vec<_>>());
}

#[test]
fn a_character_exports_as_a_5e_sheet_a_cheat_sheet_and_a_stat_block() {
    let lib = Library::load_packs(&[content_dir()]);
    let mut ch = Character::new("vex", "Vex");
    ch.species = "elf".into();
    ch.classes = vec![ClassLevel { class: "wizard".into(), subclass: Some("evocation".into()), level: 3, ..Default::default() }];
    ch.base_abilities = Abilities { str: 10, dex: 14, con: 13, int: 15, wis: 12, cha: 8 };
    ch.spells.known = vec!["fire_bolt".into(), "magic_missile".into(), "shield".into()];
    ch.spells.prepared = vec!["magic_missile".into()];
    ch.inventory = vec![InventoryItem { item: "dagger".into(), qty: 1, equipped: true, ..Default::default() }];
    let s = derive(&ch, &lib);
    let sheet = dnd_core::classic_sheet::classic_sheet_html(&s, Some(&ch), None, &lib);
    let cheat = dnd_core::classic_sheet::classic_sheet_with_cheat_sheet_html(&s, Some(&ch), None, &lib);
    let block = dnd_core::export::stat_block_html(&s, &lib);
    // the cheat sheet is the sheet and more: features and spells in full
    assert!(cheat.len() > sheet.len() && cheat.contains("cheat sheet") && cheat.contains("1st level spells"));
    assert!(cheat.contains(&lib.spells["magic_missile"].description[..40]), "a spell's description");
    // the stat block reads like a monster's
    for part in ["Armor Class", "Hit Points", "Saving Throws", "Senses", "passive Perception", "Spellcasting.", "Cantrips (at will)", "1st level (", "<h3>Actions</h3>", "Melee or Ranged Weapon Attack:", "to hit, reach 5 ft."] {
        assert!(block.contains(part), "missing {part:?}");
    }
    assert!(block.contains("(3d6"), "hit points with their dice: {}", &block[block.find("Hit Points").unwrap()..][..80]);
    if let Ok(dir) = std::env::var("DND_EXPORT_SAMPLES") {
        let dir = std::path::PathBuf::from(dir);
        std::fs::write(dir.join("sheet.html"), &sheet).unwrap();
        std::fs::write(dir.join("cheat.html"), &cheat).unwrap();
        std::fs::write(dir.join("stat_block.html"), &block).unwrap();
    }
}

#[test]
fn a_player_can_multiclass_by_the_srd_rules() {
    use dnd_core::builder::{multiclass_failure, prepare_player_character, UploadContext};
    let lib = Library::load_packs(&[content_dir()]);
    let camp = Campaign::new("T");
    let base = |classes: Vec<ClassLevel>, scores: Abilities, skills: &[&str]| {
        let mut up = Character::new("", "Vex");
        up.species = "human".into(); // +1 to every score
        up.classes = classes;
        up.base_abilities = scores;
        up.ability_method = "standard_array".into();
        up.skill_proficiencies = skills.iter().map(|s| s.to_string()).collect();
        up
    };
    let cl = |class: &str, level: u32, sub: Option<&str>| ClassLevel { class: class.into(), level, subclass: sub.map(String::from), ..Default::default() };
    let fighter_rogue = |skills: &[&str]| base(vec![cl("fighter", 3, Some("champion")), cl("rogue", 2, None)], Abilities { str: 15, dex: 14, con: 13, int: 12, wis: 10, cha: 8 }, skills);
    let cx = UploadContext { start_level: 1, ..Default::default() };

    // Fighter 3 / Rogue 2: the levels add up, each class keeps its own
    let ch = prepare_player_character(&lib, &camp, "Sam", &fighter_rogue(&["athletics", "perception", "stealth"]), &cx).unwrap();
    assert_eq!(ch.classes.iter().map(|c| (c.class.as_str(), c.level)).collect::<Vec<_>>(), vec![("fighter", 3), ("rogue", 2)]);
    let s = derive(&ch, &lib);
    assert_eq!(s.level, 5);
    // hit points: d10 whole, two fighter averages (6), two rogue averages (5); Con 14 (+2) each level
    assert_eq!(s.hp_max, (10 + 2) + 2 * (6 + 2) + 2 * (5 + 2));
    // the rogue adds only light armor and thieves' tools; saving throws stay the fighter's
    assert!(s.proficiencies.tools.iter().any(|t| t.contains("thieves")), "{:?}", s.proficiencies.tools);
    assert!(s.saves.iter().filter(|x| x.proficient).map(|x| x.key.as_str()).eq(["str", "con"]));
    // skills: two from the fighter, one from the rogue; not two from the rogue
    assert!(prepare_player_character(&lib, &camp, "Sam", &fighter_rogue(&["athletics", "stealth", "deception"]), &cx).is_err(), "the rogue gives one skill");

    // Wizard 1 / Fighter 1: multiclassing into fighter gives no heavy armor
    let wf = base(vec![cl("wizard", 1, None), cl("fighter", 1, None)], Abilities { str: 13, dex: 14, con: 13, int: 15, wis: 10, cha: 8 }, &["arcana", "history"]);
    let ch = prepare_player_character(&lib, &camp, "Sam", &wf, &cx).unwrap();
    let armor = derive(&ch, &lib).proficiencies.armor;
    assert!(armor.contains(&"medium".to_string()) && armor.contains(&"shields".to_string()) && !armor.contains(&"heavy".to_string()), "{armor:?}");

    // prerequisites: both classes' (a fighter with Int 9 can't take wizard levels)
    let low = base(vec![cl("fighter", 1, None), cl("wizard", 1, None)], Abilities { str: 15, dex: 14, con: 13, int: 8, wis: 10, cha: 12 }, &["athletics", "perception"]);
    let err = prepare_player_character(&lib, &camp, "Sam", &low, &cx).unwrap_err();
    assert!(err.contains("Wizard needs Intelligence 13"), "{err}");
    assert!(multiclass_failure(&lib.classes["monk"], &Abilities { str: 10, dex: 13, con: 10, int: 10, wis: 12, cha: 10 }).is_some(), "monk needs Dex and Wis");
    assert!(multiclass_failure(&lib.classes["fighter"], &Abilities { str: 9, dex: 13, con: 10, int: 10, wis: 10, cha: 10 }).is_none(), "fighter needs Str or Dex");
    // the DM may let the rules be broken
    let mut lenient = Campaign::new("T");
    lenient.settings.allow_rule_breaks = true;
    assert!(prepare_player_character(&lib, &lenient, "Sam", &low, &cx).is_ok());

    // improvements come from each class at its own levels: Fighter 4 and Rogue 4 both have one
    let mut eight = base(vec![cl("fighter", 4, Some("champion")), cl("rogue", 4, Some("thief"))], Abilities { str: 15, dex: 14, con: 13, int: 12, wis: 10, cha: 8 }, &["athletics", "perception", "stealth"]);
    let plus = |k: &str| [(k.to_string(), 2)].into_iter().collect();
    eight.advancements = vec![
        Advancement { level: 4, ability_increases: plus("str"), ..Default::default() },
        Advancement { level: 4, class: "rogue".into(), ability_increases: plus("dex"), ..Default::default() },
    ];
    let ch = prepare_player_character(&lib, &camp, "Sam", &eight, &cx).unwrap();
    assert_eq!(ch.advancements.len(), 2);
    assert_eq!(derive(&ch, &lib).abilities.dex, 14 + 1 + 2);
    // a second class's hit points: from the average up, its 1st level too
    let mut rolled = fighter_rogue(&["athletics", "perception", "stealth"]);
    rolled.classes[1].hp_rolls = vec![8, 3];
    let ch = prepare_player_character(&lib, &camp, "Sam", &rolled, &cx).unwrap();
    assert_eq!(ch.classes[1].hp_rolls, vec![8, 5], "a 3 on a d8 counts as the average");
}

#[test]
fn the_player_picks_the_weapon_for_a_martial_weapon() {
    use dnd_core::builder::{prepare_player_character, weapon_slots, gear_lines, item_names, UploadContext};
    let lib = Library::load_packs(&[content_dir()]);
    let camp = Campaign::new("T");
    let mut up = Character::new("", "Bran");
    up.species = "human".into();
    up.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    up.base_abilities = Abilities { str: 15, dex: 14, con: 13, int: 12, wis: 10, cha: 8 };
    up.ability_method = "standard_array".into();
    up.skill_proficiencies = vec!["athletics".into(), "perception".into()];
    let fighter = &lib.classes["fighter"];
    // "martial weapon + shield": one slot, a martial weapon
    let slots = weapon_slots(&gear_lines(fighter, None), &[0, 0, 0, 0], &item_names(&lib));
    assert_eq!(slots.len(), 1, "{slots:?}");
    assert_eq!(slots[0].describe(), "a martial weapon");
    let longsword = vec!["longsword".to_string()];
    let cx = UploadContext { start_level: 1, gear: &[0, 0, 0, 0], weapons: &longsword, ..Default::default() };
    let ch = prepare_player_character(&lib, &camp, "Sam", &up, &cx).unwrap();
    assert!(ch.inventory.iter().any(|i| i.item == "longsword" && i.equipped && !i.custom), "{:?}", ch.inventory);
    assert!(!ch.inventory.iter().any(|i| i.custom && i.item.contains("weapon")), "the words are gone: {:?}", ch.inventory);
    assert!(derive(&ch, &lib).attacks.iter().any(|a| a.name == "Longsword"));
    // a dagger is a simple weapon: refused for this slot
    let dagger = vec!["dagger".to_string()];
    assert!(prepare_player_character(&lib, &camp, "Sam", &up, &UploadContext { weapons: &dagger, ..cx.clone() }).is_err());
    // nothing picked: the words stay, as before
    assert!(prepare_player_character(&lib, &camp, "Sam", &up, &UploadContext { weapons: &[], ..cx.clone() }).unwrap().inventory.iter().any(|i| i.custom && i.item.contains("weapon")));
    // "two martial weapons": two slots, two weapons
    let two = vec!["battleaxe".to_string(), "warhammer".to_string()];
    let cx2 = UploadContext { start_level: 1, gear: &[0, 1, 0, 0], weapons: &two, ..Default::default() };
    assert_eq!(weapon_slots(&gear_lines(fighter, None), &[0, 1, 0, 0], &item_names(&lib)).len(), 2);
    let ch = prepare_player_character(&lib, &camp, "Sam", &up, &cx2).unwrap();
    assert!(["battleaxe", "warhammer"].iter().all(|id| ch.inventory.iter().any(|i| i.item == *id && i.equipped)), "{:?}", ch.inventory);
}

#[test]
fn fight_costs_are_spelled_right_and_reach_the_sheet() {
    let lib = Library::load_packs(&[content_dir()]);
    let ok = |a: &str| ["", "action", "bonus_action", "reaction", "free", "passive"].contains(&a);
    let features = lib.classes.values().flat_map(|c| c.features.iter()).chain(lib.subclasses.values().flat_map(|s| s.features.iter())).chain(lib.species.values().flat_map(|s| s.traits.iter()));
    for f in features {
        assert!(ok(&f.action), "{}: action = '{}'", f.name, f.action);
    }
    for f in lib.feats.values() {
        assert!(ok(&f.action), "{}: action = '{}'", f.name, f.action);
    }
    // a 2nd-level rogue: Cunning Action is a bonus action; Uncanny Dodge (5th) not yet
    let mut ch = Character::new("r", "R");
    ch.classes = vec![ClassLevel { class: "rogue".into(), level: 2, ..Default::default() }];
    let s = derive(&ch, &lib);
    assert_eq!(s.features.iter().find(|f| f.name == "Cunning Action").map(|f| f.action.as_str()), Some("bonus_action"));
    assert!(!s.features.iter().any(|f| f.name == "Uncanny Dodge"));
    // used without an action, but still on the Combat tab
    assert_eq!(s.features.iter().find(|f| f.name == "Sneak Attack").map(|f| f.action.as_str()), Some("free"));
    // always at work in a fight: a half-orc's Savage Attacks
    let mut ho = Character::new("h", "H");
    ho.species = "half_orc".into();
    ho.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    let s2 = derive(&ho, &lib);
    assert_eq!(s2.features.iter().find(|f| f.name == "Savage Attacks").map(|f| f.action.as_str()), Some("passive"));
    // a picked option keeps its cost: a fighter's Protection style is a reaction
    let mut ft = Character::new("f", "F");
    ft.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    let protection = lib.feats.values().find(|f| f.name == "Protection").unwrap();
    let style = lib.classes["fighter"].features.iter().find(|f| f.options == protection.tags.iter().find(|t| *t != "option").cloned().unwrap_or_default()).unwrap();
    ft.choices.insert(style.name.clone(), vec![protection.id.clone()]);
    let s = derive(&ft, &lib);
    assert!(s.features.iter().any(|f| f.name.ends_with("Protection") && f.action == "reaction"), "{:?}", s.features.iter().map(|f| (&f.name, &f.action)).collect::<Vec<_>>());
}

#[test]
fn every_class_has_a_subclass_and_every_reference_resolves() {
    let lib = Library::load_packs(&[content_dir()]);
    for c in lib.classes.values() {
        assert!(lib.subclasses.values().any(|s| s.class == c.id), "{} has no subclass", c.id);
        for f in &c.features {
            assert!(f.level >= 1 && f.level <= 20, "{}: {}", c.id, f.name);
        }
    }
    let mut features: Vec<(String, &Feature)> = Vec::new();
    for c in lib.classes.values() {
        features.extend(c.features.iter().map(|f| (c.id.clone(), f)));
    }
    for s in lib.subclasses.values() {
        assert!(lib.classes.contains_key(&s.class), "{}: unknown class {}", s.id, s.class);
        features.extend(s.features.iter().map(|f| (s.id.clone(), f)));
    }
    for s in lib.species.values() {
        features.extend(s.traits.iter().map(|f| (s.id.clone(), f)));
    }
    for (owner, f) in &features {
        for sp in &f.spells {
            assert!(lib.spells.contains_key(sp), "{owner}: {} grants unknown spell {sp}", f.name);
        }
        if !f.options.is_empty() {
            assert!(lib.feats.values().any(|x| x.tags.contains(&f.options)), "{owner}: {} has no '{}' options", f.name, f.options);
        }
    }
    for feat in lib.feats.values() {
        for sp in &feat.spells {
            assert!(lib.spells.contains_key(sp), "feat {} grants unknown spell {sp}", feat.id);
        }
    }
    // every spell sits on at least one class list, and every list id is a class or subclass
    for s in lib.spells.values() {
        assert!(!s.classes.is_empty(), "{} is on no class list", s.id);
        for c in &s.classes {
            assert!(lib.classes.contains_key(c) || lib.subclasses.contains_key(c), "{}: unknown list {c}", s.id);
        }
    }
}

#[test]
fn choices_and_granted_spells_work_on_real_characters() {
    let lib = Library::load_packs(&[content_dir()]);

    // half-elf: picked +1s and skills apply; too many picks warn
    let mut ch = Character::new("h", "H");
    ch.species = "half_elf".into();
    ch.classes = vec![ClassLevel { class: "bard".into(), level: 1, ..Default::default() }];
    ch.choices.insert("Ability Score Increase".into(), vec!["ability_plus_dex".into(), "ability_plus_con".into()]);
    ch.choices.insert("Skill Versatility".into(), vec!["skill_stealth".into(), "skill_arcana".into()]);
    let s = derive(&ch, &lib);
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
    assert_eq!((s.abilities.cha, s.abilities.dex, s.abilities.con, s.abilities.str), (12, 11, 11, 10));
    assert!(s.skills.iter().find(|k| k.key == "stealth").unwrap().proficient);
    let line = s.features.iter().find(|f| f.name == "Ability Score Increase").unwrap();
    assert_eq!((line.options.as_str(), line.picks, line.chosen.len()), ("ability_plus_one", 2, 2));
    ch.choices.get_mut("Skill Versatility").unwrap().push("skill_history".into());
    assert!(derive(&ch, &lib).warnings.iter().any(|w| w.contains("Skill Versatility")));

    // life cleric 5: domain spells up to 3rd level are granted and castable without preparing
    let mut cl = Character::new("c", "C");
    cl.species = "human".into();
    cl.classes = vec![ClassLevel { class: "cleric".into(), subclass: Some("life_domain".into()), level: 5, ..Default::default() }];
    let s = derive(&cl, &lib);
    assert!(s.spells_granted.contains(&"revivify".to_string()));
    let avail = dnd_core::play::spells_available(&lib, &cl, &s);
    assert!(avail.contains(&"revivify".to_string()) && !avail.contains(&"death_ward".to_string()));

    // fiend warlock: patron spells are on its list to learn, plain warlocks can't
    let mut wl = Character::new("w", "W");
    wl.classes = vec![ClassLevel { class: "warlock".into(), subclass: Some("fiend".into()), level: 1, ..Default::default() }];
    assert!(dnd_core::play::choose_spells(&lib, &mut wl, &["burning_hands".into()], false, false).is_ok());
    wl.classes[0].subclass = None;
    wl.spells.known.clear();
    assert!(dnd_core::play::choose_spells(&lib, &mut wl, &["burning_hands".into()], false, false).is_err());

    // tiefling: racial spells unlock by character level
    let mut tf = Character::new("t", "T");
    tf.species = "tiefling".into();
    tf.classes = vec![ClassLevel { class: "fighter".into(), level: 3, ..Default::default() }];
    let s = derive(&tf, &lib);
    assert!(s.spells_granted.contains(&"hellish_rebuke".to_string()) && !s.spells_granted.contains(&"darkness".to_string()));

    // high elf: picks one wizard cantrip, granted like racial magic
    let mut el = Character::new("e", "E");
    el.species = "elf".into();
    el.classes = vec![ClassLevel { class: "fighter".into(), level: 1, ..Default::default() }];
    let s = derive(&el, &lib);
    let line = s.features.iter().find(|f| f.name == "Cantrip").unwrap();
    assert_eq!((line.picks, line.spell_choice.as_ref().map(|c| c.list.as_str())), (1, Some("wizard")));
    el.choices.insert("Cantrip".into(), vec!["fire_bolt".into()]);
    let s = derive(&el, &lib);
    assert!(s.spells_granted.contains(&"fire_bolt".to_string()) && s.warnings.is_empty(), "{:?}", s.warnings);
    // skills that come without a class pick, with where they come from
    el.background = "acolyte".into();
    let s = derive(&el, &lib);
    let given = dnd_core::builder::granted_skills(&lib, &el, &s);
    let keys: Vec<&str> = given.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(keys, vec!["insight", "religion", "perception"], "{given:?}");
    assert_eq!(given[0].1, "Acolyte");
    assert!(given[2].1.starts_with("Elf (High)"), "{given:?}");
    let mut ho = Character::new("h", "H");
    ho.species = "half_orc".into();
    let s = derive(&ho, &lib);
    assert!(dnd_core::builder::granted_skills(&lib, &ho, &s).iter().any(|(k, _)| k == "intimidation"));
    el.background.clear();
    // not a wizard cantrip: not granted, and flagged
    el.choices.insert("Cantrip".into(), vec!["guidance".into()]);
    let s = derive(&el, &lib);
    assert!(!s.spells_granted.contains(&"guidance".to_string()) && !s.warnings.is_empty());

    // monk unarmored defense + movement, barbarian unarmored defense
    let mut mk = Character::new("m", "M");
    mk.classes = vec![ClassLevel { class: "monk".into(), level: 6, ..Default::default() }];
    mk.base_abilities = Abilities { str: 10, dex: 16, con: 12, int: 10, wis: 16, cha: 8 };
    let s = derive(&mk, &lib);
    assert_eq!(s.ac, 16);
    assert_eq!(s.speed, 45);
}

#[test]
fn dwarf_fighter_sheet() {
    let lib = Library::load_packs(&[content_dir()]);
    let mut ch = Character::new("bruenor", "Bruenor");
    ch.species = "dwarf".into();
    ch.background = "acolyte".into();
    ch.classes = vec![ClassLevel { class: "fighter".into(), subclass: Some("champion".into()), level: 4, ..Default::default() }];
    ch.choices.insert("Fighting Style".into(), vec!["style_defense".into()]);
    ch.base_abilities = Abilities { str: 16, dex: 12, con: 14, int: 8, wis: 10, cha: 10 };
    ch.skill_proficiencies = vec!["perception".into(), "survival".into()];
    ch.advancements = vec![Advancement { level: 4, ability_increases: [("str".to_string(), 2)].into_iter().collect(), feat: None, ..Default::default() }];
    ch.inventory = vec![
        InventoryItem { item: "chain_mail".into(), equipped: true, qty: 1, ..Default::default() },
        InventoryItem { item: "shield".into(), equipped: true, qty: 1, ..Default::default() },
        InventoryItem { item: "longsword".into(), equipped: true, qty: 1, ..Default::default() },
        InventoryItem { item: "handaxe".into(), equipped: true, qty: 2, ..Default::default() },
        InventoryItem { item: "ring_of_protection".into(), equipped: true, attuned: true, qty: 1, ..Default::default() },
    ];
    let s = derive(&ch, &lib);
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
    assert_eq!(s.abilities.str, 18); // 16 + 2 ASI
    assert_eq!(s.abilities.con, 16); // dwarf +2
    assert_eq!(s.abilities.wis, 11); // hill dwarf +1
    assert_eq!(s.proficiency_bonus, 2);
    // chain mail 16 + shield 2 + Defense 1 + ring 1
    assert_eq!(s.ac, 20);
    // L1 10+3, L2..4 (6+3)*3 = 40, + Dwarven Toughness 4 = 44
    assert_eq!(s.hp_max, 44);
    assert_eq!(s.speed, 25);
    let sword = s.attacks.iter().find(|a| a.name == "Longsword").unwrap();
    assert_eq!(sword.bonus, 6); // +4 str +2 pb
    assert_eq!(sword.damage, "1d8 + 4");
    let str_save = s.saves.iter().find(|x| x.key == "str").unwrap();
    assert_eq!(str_save.bonus, 7); // +4 +2 prof +1 ring
    assert!(str_save.proficient);
    let insight = s.skills.iter().find(|x| x.key == "insight").unwrap();
    assert!(insight.proficient); // from the acolyte background
    assert_eq!(insight.bonus, 2); // wis 11 -> +0, +2 prof
    assert!(s.features.iter().any(|f| f.name == "Improved Critical"));
    assert!(s.features.iter().any(|f| f.name == "Action Surge" && f.uses == Some(1)));
    assert!(s.proficiencies.weapons.contains(&"martial".to_string()));
    assert!(s.proficiencies.languages.contains(&"Dwarvish".to_string()));
}

#[test]
fn elf_wizard_spellcasting() {
    let lib = Library::load_packs(&[content_dir()]);
    let mut ch = Character::new("aria", "Aria");
    ch.species = "elf".into();
    ch.background = "acolyte".into();
    ch.classes = vec![ClassLevel { class: "wizard".into(), subclass: Some("evocation".into()), level: 5, ..Default::default() }];
    ch.base_abilities = Abilities { str: 8, dex: 14, con: 13, int: 16, wis: 12, cha: 10 };
    ch.inventory = vec![InventoryItem { item: "dagger".into(), equipped: true, qty: 1, ..Default::default() }];
    let s = derive(&ch, &lib);
    assert!(s.warnings.is_empty(), "{:?}", s.warnings);
    assert_eq!(s.abilities.int, 17);
    assert_eq!(s.proficiency_bonus, 3);
    let sc = &s.spellcasting[0];
    assert_eq!(sc.attack_bonus, 6);
    assert_eq!(sc.save_dc, 14);
    assert_eq!(sc.prepared_max, Some(8)); // 3 + 5
    assert_eq!(sc.cantrips_known, 4);
    assert_eq!(s.spell_slots, vec![4, 3, 2, 0, 0, 0, 0, 0, 0]);
    // dex 16 -> +3; dagger finesse uses dex; proficient via class list
    let dagger = s.attacks.iter().find(|a| a.name == "Dagger").unwrap();
    assert_eq!(dagger.bonus, 6);
    // HP: 6+1 + (4+1)*4 = 27
    assert_eq!(s.hp_max, 27);
    assert_eq!(s.ac, 13);
    let perception = s.skills.iter().find(|x| x.key == "perception").unwrap();
    assert!(perception.proficient); // Keen Senses grant
    assert_eq!(s.darkvision, 60);
    assert!(s.features.iter().any(|f| f.name == "Sculpt Spells"));
}

#[test]
fn creatures_become_combatants() {
    let mut world = dnd_core::World::new(vec![content_dir()]);
    let c = world.combatant_from_creature("ogre", None).unwrap();
    assert_eq!(c.hp, 59);
    assert_eq!(c.ac, 11);
    assert_eq!(c.size, "Large");
    world.campaign.encounter.combatants.push(c);
    let c2 = world.combatant_from_creature("ogre", None).unwrap();
    assert_eq!(c2.id, "ogre_2");
    let html = dnd_core::export::creature_html(world.library.creatures.get("giant_spider").unwrap());
    assert!(html.contains("Spider Climb"));
}

/// A homebrew pack with one class: a half caster that rounds up (casts from
/// 1st level) and names its own spell list, the way a homebrew artificer does.
fn homebrew_tinker_pack() -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("dnd-core-test-tinker-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("classes")).unwrap();
    std::fs::write(
        dir.join("classes/tinker.toml"),
        r#"id = "tinker"
name = "Tinker"
hit_die = 8
primary_abilities = ["int"]
saving_throws = ["con", "int"]
subclass_level = 3
description = "A homebrew half caster for the tests."

[spellcasting]
ability = "int"
progression = "half_up"
prepared = "max(1, int_mod + floor(class.tinker.level / 2))"
cantrips_known = [2, 2, 2, 2, 2, 2, 2, 2, 2, 3]
list = ["mending", "cure_wounds", "fly"]
"#,
    )
    .unwrap();
    dir
}

#[test]
fn homebrew_half_caster_rounds_up_and_brings_its_own_list() {
    let pack = homebrew_tinker_pack();
    let lib = Library::load_packs(&[content_dir(), pack.clone()]);
    assert!(lib.warnings.is_empty(), "{:?}", lib.warnings);
    let mut ch = Character::new("a", "A");
    ch.species = "dwarf".into();
    ch.base_abilities = Abilities { str: 10, dex: 14, con: 14, int: 16, wis: 10, cha: 8 };
    for (lvl, slots) in [(1u32, vec![2, 0, 0]), (3, vec![3, 0, 0]), (5, vec![4, 2, 0]), (9, vec![4, 3, 2])] {
        ch.classes = vec![ClassLevel { class: "tinker".into(), level: lvl, ..Default::default() }];
        let s = derive(&ch, &lib);
        assert!(s.warnings.is_empty(), "{:?}", s.warnings);
        assert_eq!(&s.spell_slots[..3], &slots[..], "level {lvl}");
    }
    let s = derive(&ch, &lib);
    assert_eq!(s.spellcasting[0].prepared_max, Some(3 + 4)); // int 16 -> +3, half of 9 = 4
    // the class's `list` puts it on those spells' lists, and nowhere else
    let list: Vec<&str> = lib.spells_for_class("tinker").iter().map(|s| s.id.as_str()).collect();
    assert_eq!(list.len(), 3, "{list:?}");
    for id in ["mending", "cure_wounds", "fly"] {
        assert!(list.contains(&id), "{id} missing from {list:?}");
    }
    assert!(lib.spells["cure_wounds"].classes.contains(&"cleric".to_string()), "the spell keeps its own lists");
    assert!(dnd_core::play::spells_available(&lib, &ch, &s).contains(&"cure_wounds".to_string()));
    // the base pack on its own never names the homebrew class
    let base = Library::load_packs(&[content_dir()]);
    assert!(!base.spells["cure_wounds"].classes.contains(&"tinker".to_string()));
    let _ = std::fs::remove_dir_all(pack);
}

#[test]
fn a_class_list_naming_a_missing_spell_is_reported() {
    let dir = std::env::temp_dir().join(format!("dnd-core-test-badlist-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("classes")).unwrap();
    std::fs::write(
        dir.join("classes/odd.toml"),
        "id = \"odd\"\nname = \"Odd\"\nhit_die = 6\n\n[spellcasting]\nability = \"cha\"\nlist = [\"no_such_spell\"]\n",
    )
    .unwrap();
    let lib = Library::load_packs(&[content_dir(), dir.clone()]);
    assert!(lib.warnings.iter().any(|w| w.contains("no_such_spell")), "{:?}", lib.warnings);
    let _ = std::fs::remove_dir_all(dir);
}

#[test]
fn everything_a_player_can_pick_explains_itself() {
    let lib = Library::load_packs(&[content_dir()]);
    for kind in [Kind::Species, Kind::Class, Kind::Subclass, Kind::Background, Kind::Feat, Kind::Item, Kind::Spell] {
        for (id, name) in lib.list(kind) {
            let text = dnd_core::describe::describe(&lib, kind, &id).unwrap_or_default();
            assert!(text.len() > 15, "{kind:?} {name} has no real explanation: {text:?}");
        }
    }
    for b in lib.backgrounds.values() {
        let fills: Vec<&str> = b.suggestions.iter().map(|t| t.fills.as_str()).collect();
        for want in ["personality", "ideals", "bonds", "flaws"] {
            assert!(fills.contains(&want), "{} has no {want} suggestions", b.id);
        }
        for t in &b.suggestions {
            assert!(dnd_core::builder::suggestion_field_label(&t.fills) != "", "{}: bad fills {}", b.id, t.fills);
            assert!(t.options.len() >= 6, "{}: {} has only {} options", b.id, t.name, t.options.len());
        }
    }
    // picking a suggestion fills the field; picking it again takes it out
    let mut ch = Character::new("x", "X");
    dnd_core::builder::toggle_suggestion(&mut ch, "ideals", "Tradition. Keep the rites. (Lawful)");
    dnd_core::builder::toggle_suggestion(&mut ch, "ideals", "Mercy. Help. (Good)");
    assert_eq!(ch.ideals.lines().count(), 2);
    dnd_core::builder::toggle_suggestion(&mut ch, "ideals", "Tradition. Keep the rites. (Lawful)");
    assert_eq!(ch.ideals, "Mercy. Help. (Good)");
}

#[test]
fn rule_checks_flag_what_a_character_does_not_qualify_for() {
    use dnd_core::requirements::{check, Area};
    let lib = Library::load_packs(&[content_dir()]);
    let mut ch = Character::new("w", "W");
    ch.species = "tiefling".into();
    ch.base_abilities = Abilities { str: 8, dex: 14, con: 13, int: 10, wis: 12, cha: 15 };
    ch.classes = vec![ClassLevel { class: "warlock".into(), subclass: Some("fiend".into()), level: 3, ..Default::default() }];
    ch.choices.insert("Eldritch Invocations".into(), vec!["inv_thirsting_blade".into()]);
    ch.choices.insert("Pact Boon".into(), vec!["pact_blade".into()]);
    let p = check(&lib, &ch);
    assert!(p.iter().any(|x| x.area == Area::Choice && x.key == "inv_thirsting_blade" && x.message.contains("5th level")), "{p:#?}");
    ch.classes[0].level = 5;
    assert!(!check(&lib, &ch).iter().any(|x| x.key == "inv_thirsting_blade"), "qualifies at 5 with the blade pact");

    // a subclass too early, a spell too high, and a multiclass without the scores
    let mut f = Character::new("f", "F");
    f.base_abilities = Abilities { str: 15, dex: 10, con: 14, int: 8, wis: 10, cha: 10 };
    f.classes = vec![ClassLevel { class: "fighter".into(), subclass: Some("champion".into()), level: 1, ..Default::default() }];
    assert!(check(&lib, &f).iter().any(|x| x.area == Area::Subclass));
    f.classes.push(ClassLevel { class: "wizard".into(), level: 1, ..Default::default() });
    f.spells.known = vec!["fireball".into()];
    let p = check(&lib, &f);
    assert!(p.iter().any(|x| x.area == Area::Class && x.key == "wizard"), "{p:#?}");
    assert!(p.iter().any(|x| x.area == Area::Spell && x.key == "fireball"), "{p:#?}");

    // spells: locked for the player unless the DM allows rule breaks
    let mut wiz = Character::new("z", "Z");
    wiz.classes = vec![ClassLevel { class: "wizard".into(), level: 1, ..Default::default() }];
    assert!(dnd_core::play::choose_spells(&lib, &mut wiz, &["fireball".into()], false, false).is_err());
    assert!(dnd_core::play::choose_spells(&lib, &mut wiz, &["fireball".into()], false, true).is_ok());
}

#[test]
fn players_cannot_upload_rule_breaks_unless_the_dm_allows() {
    use dnd_core::builder::{prepare_player_character, UploadContext};
    let lib = Library::load_packs(&[content_dir()]);
    let mut camp = Campaign::new("T");
    let mut up = Character::new("", "Hexblade");
    up.species = "human".into();
    up.ability_method = "standard_array".into();
    up.base_abilities = Abilities { str: 10, dex: 13, con: 14, int: 8, wis: 12, cha: 15 };
    up.classes = vec![ClassLevel { class: "warlock".into(), subclass: Some("fiend".into()), level: 5, ..Default::default() }];
    up.choices.insert("Eldritch Invocations".into(), vec!["inv_thirsting_blade".into()]);
    up.choices.insert("Pact Boon".into(), vec!["pact_chain".into()]);
    let cx = UploadContext { start_level: 5, ..Default::default() };
    let e = prepare_player_character(&lib, &camp, "Sam", &up, &cx).unwrap_err();
    assert!(e.contains("Thirsting Blade") && e.contains("DM"), "{e}");
    camp.settings.allow_rule_breaks = true;
    let ch = prepare_player_character(&lib, &camp, "Sam", &up, &cx).unwrap();
    assert_eq!(ch.choices.get("Eldritch Invocations"), Some(&vec!["inv_thirsting_blade".to_string()]));
}

#[test]
fn the_dead_stay_dead_until_magic_brings_them_back() {
    let mut w = dnd_core::World::new(vec![content_dir()]);
    for (id, class) in [("ash", "cleric"), ("bo", "fighter")] {
        let mut ch = Character::new(id, id);
        ch.species = "human".into();
        ch.base_abilities = Abilities { str: 14, dex: 10, con: 14, int: 10, wis: 16, cha: 10 };
        ch.classes = vec![ClassLevel { class: class.into(), level: 5, ..Default::default() }];
        ch.hp.current = 30;
        w.campaign.characters.push(ch);
        let mut c = w.combatant_from_character(id).unwrap();
        c.visible = true;
        w.campaign.encounter.combatants.push(c);
    }
    // bo goes down and fails three death saves
    {
        let bo = w.campaign.character_mut("bo").unwrap();
        bo.hp.current = 0;
        bo.death_saves.failures = 3;
    }
    w.sync_combatant_from_pc("bo");
    assert!(w.campaign.character("bo").unwrap().is_dead());
    assert!(w.rest("bo", true).unwrap_err().contains("dead"));
    assert!(w.rest("bo", false).unwrap_err().contains("dead"));
    assert!(w.spend_hit_die("bo", "d10").is_err());
    assert!(w.death_save("bo").is_err());
    let token = w.pc_combatant("bo").unwrap();
    assert_eq!(w.heal(&token, 10), 0, "healing does nothing for the dead");
    // a player's own sheet can't heal them either
    let mut patch = dnd_core::api::PlayerPatch::default();
    patch.hp = Some(HitPoints { current: 20, ..Default::default() });
    patch.death_saves = Some(DeathSaves::default());
    w.campaign.character_mut("bo").unwrap().apply_player_patch(patch);
    assert!(w.campaign.character("bo").unwrap().is_dead());
    // at 0 HP but alive: no long rest either
    w.campaign.character_mut("ash").unwrap().hp.current = 0;
    assert!(w.rest("ash", true).unwrap_err().contains("at least 1 hit point"));
    w.campaign.character_mut("ash").unwrap().hp.current = 30;
    // revivify brings bo back with 1 hit point
    w.campaign.character_mut("ash").unwrap().spells.prepared = vec!["revivify".into()];
    let r = w.pc_cast("ash", "revivify", 3, &[token.clone()], dnd_core::play::RollMode::Normal).unwrap();
    assert!(r.text.contains("returns to life"), "{}", r.text);
    let bo = w.campaign.character("bo").unwrap();
    assert!(!bo.is_dead() && bo.hp.current == 1);
    assert!(w.rest("bo", true).is_ok(), "alive again, so resting works");
}

#[test]
fn a_campaign_can_leave_out_a_pack_inside_a_pack() {
    // homebrew/ with a book inside it that has its own pack.toml
    let root = std::env::temp_dir().join(format!("dnd-packs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let hb = root.join("homebrew");
    std::fs::create_dir_all(hb.join("BOOK/feats")).unwrap();
    std::fs::create_dir_all(hb.join("feats")).unwrap();
    std::fs::write(hb.join("pack.toml"), "name = \"Homebrew\"\n").unwrap();
    std::fs::write(hb.join("BOOK/pack.toml"), "name = \"A Book\"\n").unwrap();
    std::fs::write(hb.join("BOOK/feats/lucky_star.toml"), "id = \"lucky_star\"\nname = \"Lucky Star\"\ndescription = \"x\"\n").unwrap();
    std::fs::write(hb.join("feats/own_feat.toml"), "id = \"own_feat\"\nname = \"Own Feat\"\ndescription = \"x\"\n").unwrap();
    let lib = Library::load_packs(&[content_dir(), hb.clone()]);
    let _ = std::fs::remove_dir_all(&root);

    let ids: Vec<&str> = lib.packs.iter().map(|p| p.id.as_str()).collect();
    assert_eq!(ids, ["content", "homebrew", "homebrew/BOOK"]);
    assert!(lib.packs[2].nested && !lib.packs[1].nested);
    assert_eq!(lib.pack_of(Kind::Feat, "lucky_star").map(|p| p.name.as_str()), Some("A Book"));
    assert_eq!(lib.pack_of(Kind::Feat, "own_feat").map(|p| p.id.as_str()), Some("homebrew"));

    let mut ch = Character::new("a", "A");
    ch.species = "human".into();
    ch.feats = vec!["lucky_star".into(), "own_feat".into()];
    let flag = |off: &[&str]| dnd_core::requirements::from_excluded_packs(&lib, &ch, &off.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    assert!(flag(&[]).is_empty());
    assert_eq!(flag(&["homebrew/BOOK"]), ["Feat: Lucky Star (A Book)"]);
    // leaving out the outer pack leaves out the book inside it too
    assert_eq!(flag(&["homebrew"]).len(), 2);
    assert_eq!(flag(&["content"]), [format!("Race: Human ({})", lib.packs[0].name)]);
}

#[test]
fn a_packs_setting_reaches_the_player_app_with_its_entries() {
    let root = std::env::temp_dir().join(format!("dnd-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let hb = root.join("homebrew");
    std::fs::create_dir_all(hb.join("SPACE/species")).unwrap();
    std::fs::create_dir_all(hb.join("SPACE/feats")).unwrap();
    std::fs::write(hb.join("SPACE/pack.toml"), "name = \"Space book\"\nsetting = \"Spelljammer\"\n").unwrap();
    std::fs::write(hb.join("SPACE/species/giff.toml"), "id = \"giff\"\nname = \"Giff\"\n").unwrap();
    std::fs::write(hb.join("SPACE/feats/secret.toml"), "id = \"secret\"\nname = \"Secret\"\nhidden = true\n").unwrap();
    let lib = Library::load_packs(&[content_dir(), hb.clone()]);
    let _ = std::fs::remove_dir_all(&root);

    assert_eq!(lib.setting_of(Kind::Species, "giff"), "Spelljammer");
    assert_eq!(lib.setting_of(Kind::Species, "human"), "");
    let opts = dnd_core::builder::builder_options(&lib, 1);
    assert_eq!(opts.setting(Kind::Species, "giff"), "Spelljammer");
    // a hidden entry's id never goes to players
    assert!(!opts.settings.keys().any(|k| k.contains("secret")), "{:?}", opts.settings);
    // the phone rebuilds a library from the options it was sent, settings and all
    let back = dnd_core::builder::library_from_options(&opts);
    assert_eq!(back.setting_of(Kind::Species, "giff"), "Spelljammer");
}
