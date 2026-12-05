//! The Action Economy export: one sheet to keep beside you in a fight, with
//! what the character can do on a turn sorted by what it costs. At the top
//! are armor class, initiative, speed, hit points and spellcasting (ability,
//! modifier, save DC and attack). Under that come actions (weapon attacks,
//! features and spells), bonus actions, reactions, free actions, and the
//! always-on features that matter in combat.

use crate::expr::fmt_bonus;
use crate::library::Library;
use crate::model::Spell;
use crate::sheet::{FeatureLine, Sheet};
use std::fmt::Write as _;

const CSS: &str = r#"
@page { size: letter; margin: 0.4in; }
* { box-sizing: border-box; }
body { margin: 0; font-family: 'Helvetica Neue', Helvetica, Arial, sans-serif; color: #111; background: #fff; font-size: 10px; }
@media screen { body { background: #d9d9d9; padding: 16px 0; } .page { background: #fff; width: 8.5in; margin: 0 auto; padding: 0.4in; box-shadow: 0 2px 8px rgba(0,0,0,.25); } }
h1 { font-size: 20px; margin: 0; }
.sub { color: #555; font-size: 9.5px; }
.stats { display: flex; flex-wrap: wrap; gap: 6px; margin: 8px 0 10px; }
.stat { border: 1.5px solid #111; border-radius: 8px; padding: 3px 8px; text-align: center; min-width: 0.8in; }
.stat .v { font-size: 17px; font-weight: bold; }
.stat .l { font-size: 7px; font-weight: bold; text-transform: uppercase; letter-spacing: .3px; }
.stat.cast { text-align: left; flex: 1; min-width: 2.4in; }
.stat.cast .v { font-size: 11px; line-height: 1.5; }
.cols { column-count: 2; column-gap: 18px; }
h2 { font-size: 11px; text-transform: uppercase; letter-spacing: 1.5px; background: #111; color: #fff; padding: 2px 6px; border-radius: 4px; margin: 0 0 5px; break-after: avoid; }
.sec { margin-bottom: 10px; }
.item { margin-bottom: 6px; break-inside: avoid; line-height: 1.35; }
.item b { font-size: 10.5px; }
.item p { margin: 1px 0; }
.box { display: inline-block; width: 9px; height: 9px; border: 1px solid #111; border-radius: 2px; margin-left: 2px; vertical-align: -1px; }
table { width: 100%; border-collapse: collapse; margin-bottom: 6px; break-inside: avoid; }
th { font-size: 7px; text-transform: uppercase; text-align: left; color: #555; border-bottom: 1px solid #111; padding: 1px 3px; }
td { padding: 2px 3px; border-bottom: 1px solid #ddd; vertical-align: top; }
.spells { margin: 0 0 6px; break-inside: avoid; }
.spells .lv { font-weight: bold; }
.basic { color: #444; font-style: italic; margin-bottom: 4px; }
.none { color: #888; font-style: italic; }
"#;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn para(s: &str) -> String {
    s.split("\n\n").filter(|p| !p.trim().is_empty()).map(|p| format!("<p>{}</p>", esc(p.trim()).replace('\n', "<br>"))).collect()
}

/// A feature in full, with a box to tick for each use (or the count, when
/// there are too many to tick).
fn feature(f: &FeatureLine, all: &[FeatureLine]) -> String {
    // "Channel Divinity: Turn Undead" spends Channel Divinity's uses
    let shared = || f.name.split_once(':').and_then(|(parent, _)| all.iter().find(|p| p.name == parent.trim() && p.uses.is_some()));
    let (uses, recharge) = match (f.uses, shared()) {
        (Some(n), _) => (Some(n), f.recharge.clone()),
        (None, Some(p)) => (p.uses, p.recharge.clone()),
        (None, None) => (None, String::new()),
    };
    let uses = match uses {
        Some(n) if (1..=10).contains(&n) => format!(" {} <span class=\"sub\">/ {}</span>", "<span class=\"box\"></span>".repeat(n as usize), esc(&recharge.replace('_', " "))),
        Some(n) => format!(" <span class=\"sub\">({n} / {})</span>", esc(&recharge.replace('_', " "))),
        None => String::new(),
    };
    format!("<div class=\"item\"><b>{}</b> <span class=\"sub\">{}</span>{uses}{}</div>", esc(&f.name), esc(&f.source), para(&f.description))
}

/// What a spell costs to cast: "action", "bonus_action", "reaction", or
/// None for one that takes longer (a minute or more) and so isn't for a fight.
fn spell_cost(sp: &Spell) -> Option<&'static str> {
    let t = sp.casting_time.to_lowercase();
    if t.contains("bonus action") {
        Some("bonus_action")
    } else if t.contains("reaction") {
        Some("reaction")
    } else if t.contains("action") || t.is_empty() {
        Some("action")
    } else {
        None
    }
}

/// The spells cast with one kind of action, by level: each name with its
/// range, and C (concentration) or R (ritual); a reaction's trigger too.
fn spell_list(spells: &[(&Spell, &'static str)], cost: &str) -> String {
    let list: Vec<&Spell> = spells.iter().map(|(sp, _)| *sp).filter(|sp| spell_cost(sp) == Some(cost)).collect();
    let mut h = String::new();
    let mut levels: Vec<u32> = list.iter().map(|sp| sp.level).collect();
    levels.dedup();
    for level in levels {
        let names: Vec<String> = list
            .iter()
            .filter(|sp| sp.level == level)
            .map(|sp| {
                let mut tags: Vec<String> = Vec::new();
                if !sp.range.is_empty() {
                    tags.push(sp.range.clone());
                }
                if sp.concentration {
                    tags.push("C".into());
                }
                if sp.ritual {
                    tags.push("R".into());
                }
                let trigger = sp.casting_time.split_once(", ").map(|(_, w)| format!(", {w}")).unwrap_or_default();
                format!("{} <span class=\"sub\">({}{})</span>", esc(&sp.name), esc(&tags.join(", ")), esc(&trigger))
            })
            .collect();
        let label = if level == 0 { "Cantrips".to_string() } else { crate::model::ordinal_level(level).replace("-level", " level") };
        let _ = write!(h, "<div class=\"spells\"><span class=\"lv\">{label}:</span> {}</div>", names.join("; "));
    }
    h
}

/// The Action Economy sheet, as a page to print.
pub fn action_economy_html(s: &Sheet, lib: &Library) -> String {
    let mut h = String::new();
    let _ = write!(h, "<!doctype html><html><head><meta charset=\"utf-8\"><title>{} - Action Economy</title><style>{CSS}</style></head><body><div class=\"page\">", esc(&s.name));
    let _ = write!(h, "<h1>{} &mdash; Action Economy</h1><div class=\"sub\">{} &middot; {} &middot; Level {}</div>", esc(&s.name), esc(&s.species), esc(&s.class_line), s.level);

    // the numbers a fight needs
    h.push_str("<div class=\"stats\">");
    let mut speed = vec![format!("{} ft", s.speed)];
    speed.extend(s.speeds.iter().filter(|(k, _)| k.as_str() != "walk").map(|(k, v)| format!("{k} {v}")));
    for (v, l) in [
        (s.ac.to_string(), "Armor Class"),
        (fmt_bonus(s.initiative as i64), "Initiative"),
        (speed.join(", "), "Speed"),
        (s.hp_max.to_string(), "Hit Points"),
        (fmt_bonus(s.proficiency_bonus as i64), "Proficiency"),
    ] {
        let _ = write!(h, "<div class=\"stat\"><div class=\"v\">{}</div><div class=\"l\">{l}</div></div>", esc(&v));
    }
    if !s.spellcasting.is_empty() {
        let lines: Vec<String> = s
            .spellcasting
            .iter()
            .map(|b| {
                let m = s.ability_mods.get(&b.ability).copied().unwrap_or(0);
                format!("<b>{}</b>: {} {} &middot; save DC <b>{}</b> &middot; spell attack <b>{}</b>", esc(&b.class_name), crate::sheet::ability_name(&b.ability), fmt_bonus(m as i64), b.save_dc, fmt_bonus(b.attack_bonus as i64))
            })
            .collect();
        let slots: Vec<String> = s.spell_slots.iter().enumerate().filter(|(_, n)| **n > 0).map(|(i, n)| format!("{} {n}", crate::model::ordinal_level(i as u32 + 1).replace("-level", ""))).collect();
        let slots = if slots.is_empty() { String::new() } else { format!("<br>Slots: {}", esc(&slots.join(" · "))) };
        let _ = write!(h, "<div class=\"stat cast\"><div class=\"v\">{}{slots}</div><div class=\"l\">Spellcasting</div></div>", lines.join("<br>"));
    }
    h.push_str("</div><div class=\"cols\">");

    let spells = crate::export::character_spells(s, lib);
    let feats = |kind: &str| s.features.iter().filter(|f| f.action == kind).map(|f| feature(f, &s.features)).collect::<String>();
    let section = |h: &mut String, title: &str, basic: &str, body: String| {
        let _ = write!(h, "<div class=\"sec\"><h2>{title}</h2><div class=\"basic\">{basic}</div>{}</div>", if body.is_empty() { "<div class=\"none\">Nothing of the character's own yet.</div>".to_string() } else { body });
    };

    // actions: the weapons first, then features, then spells
    let mut body = String::new();
    if !s.attacks.is_empty() {
        body.push_str("<table><tr><th>Weapon</th><th>To hit</th><th>Damage</th><th>Range / properties</th></tr>");
        for a in &s.attacks {
            let mut bits: Vec<String> = Vec::new();
            if !a.range.trim().is_empty() {
                bits.push(a.range.trim().to_string());
            }
            bits.extend(a.properties.iter().map(|p| p.replace('_', " ")));
            let _ = write!(body, "<tr><td><b>{}</b></td><td>{}</td><td>{} {}</td><td>{}</td></tr>", esc(&a.name), fmt_bonus(a.bonus as i64), esc(&a.damage), esc(&a.damage_type), esc(&bits.join(", ")));
        }
        body.push_str("</table>");
    }
    body.push_str(&feats("action"));
    body.push_str(&spell_list(&spells, "action"));
    section(&mut h, "Actions", "Attack, Cast a Spell, Dash, Disengage, Dodge, Help, Hide, Ready, Search, Use an Object, Grapple or Shove (in place of one attack).", body);

    let body = feats("bonus_action") + &spell_list(&spells, "bonus_action");
    section(&mut h, "Bonus actions", "One per turn, only when something gives you one.", body);

    let body = feats("reaction") + &spell_list(&spells, "reaction");
    section(&mut h, "Reactions", "One per round. Opportunity Attack: one melee attack when a creature you can see leaves your reach.", body);

    section(&mut h, "Free actions", "On your turn: talk briefly, and handle one object (draw a weapon, open a door).", feats("free"));

    section(&mut h, "Combat features", "Always on: what changes your attacks, defenses and moves.", feats("passive"));

    h.push_str("</div></div></body></html>");
    h
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sheet::{AttackLine, SpellcastingBlock};

    #[test]
    fn the_action_economy_sorts_what_the_character_can_do_by_what_it_costs() {
        let mut lib = Library::new();
        for (id, name, time) in [("bless", "Bless", "1 action"), ("healing_word", "Healing Word", "1 bonus action"), ("shield", "Shield", "1 reaction, which you take when you are hit"), ("augury", "Augury", "1 minute")] {
            lib.spells.insert(id.into(), Spell { id: id.into(), name: name.into(), level: 1, casting_time: time.into(), range: "60 feet".into(), ..Default::default() });
        }
        let f = |name: &str, action: &str| FeatureLine { name: name.into(), source: "Cleric 2".into(), action: action.into(), description: format!("{name} does a thing."), ..Default::default() };
        let mut s = Sheet { name: "Ada".into(), ac: 18, speed: 30, ..Default::default() };
        s.features = vec![f("Channel Divinity", "action"), f("Cunning Action", "bonus_action"), f("Warding Flare", "reaction"), f("Heavy Armor Master", "passive"), f("Darkvision", "")];
        s.features[0].uses = Some(2);
        s.attacks.push(AttackLine { name: "Mace".into(), bonus: 5, damage: "1d6 + 3".into(), damage_type: "bludgeoning".into(), ..Default::default() });
        s.spellcasting.push(SpellcastingBlock { class_name: "Cleric".into(), ability: "wis".into(), save_dc: 13, attack_bonus: 5, ..Default::default() });
        s.ability_mods.insert("wis".into(), 3);
        s.spells_prepared = vec!["bless".into(), "healing_word".into(), "shield".into(), "augury".into()];
        let html = action_economy_html(&s, &lib);
        let at = |t: &str| html.find(t).unwrap_or_else(|| panic!("{t} missing"));
        assert!(at("Armor Class") < at("Actions</h2>") && html.contains("Wisdom +3") && html.contains("save DC <b>13</b>"));
        assert!(at("Actions</h2>") < at("Mace") && at("Mace") < at("Channel Divinity") && at("Channel Divinity") < at("Bless"));
        assert!(at("Bonus actions</h2>") < at("Cunning Action") && at("Cunning Action") < at("Healing Word"));
        assert!(at("Reactions</h2>") < at("Warding Flare") && at("Warding Flare") < at("Shield") && html.contains("when you are hit"));
        assert!(at("Combat features</h2>") < at("Heavy Armor Master"));
        assert!(!html.contains("Augury") && !html.contains("Darkvision"), "no rituals that take minutes, no features with no use in a fight");
        assert_eq!(html.matches("class=\"box\"").count(), 2, "a box to tick for each use");
    }
}
