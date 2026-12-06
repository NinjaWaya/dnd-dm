//! Printable exports. HTML is used because every OS can print it (and save
//! it as PDF) from a browser without extra dependencies.

use crate::expr::fmt_bonus;
use crate::library::Library;
use crate::model::Creature;
use crate::sheet::Sheet;
use std::fmt::Write as _;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

fn para(s: &str) -> String {
    s.split("\n\n").map(|p| format!("<p>{}</p>", esc(p.trim()).replace('\n', "<br>"))).collect()
}

const CSS: &str = r#"
:root { --ink:#1b1b1b; --line:#8a7d6a; --soft:#f3ecdc; }
* { box-sizing:border-box; }
body { font-family: Georgia, 'Times New Roman', serif; color:var(--ink); margin:0; padding:24px; background:#fff; }
h1 { margin:0; font-size:28px; letter-spacing:1px; }
h2 { font-size:14px; text-transform:uppercase; letter-spacing:2px; border-bottom:2px solid var(--line); margin:18px 0 8px; padding-bottom:2px; }
h3 { font-size:13px; margin:10px 0 2px; }
.sub { color:#555; font-size:13px; }
.grid { display:grid; gap:12px; }
.cols3 { grid-template-columns: 1fr 1fr 1fr; }
.cols2 { grid-template-columns: 1fr 1fr; }
.box { border:1.5px solid var(--line); border-radius:8px; padding:8px 10px; background:#fff; }
.stat { text-align:center; }
.stat .big { font-size:26px; font-weight:bold; }
.stat .small { font-size:11px; text-transform:uppercase; letter-spacing:1px; color:#555; }
.abilities { display:grid; grid-template-columns: repeat(6, 1fr); gap:8px; }
table { width:100%; border-collapse:collapse; font-size:12.5px; }
td, th { padding:2px 4px; border-bottom:1px solid #ddd; text-align:left; vertical-align:top; }
th { background:var(--soft); font-size:11px; text-transform:uppercase; letter-spacing:1px; }
.dot { display:inline-block; width:9px; height:9px; border:1px solid var(--ink); border-radius:50%; margin-right:4px; }
.dot.on { background:var(--ink); }
.note { color:#7a4b00; font-size:11px; }
.feat { font-size:12.5px; margin-bottom:6px; }
.feat b { display:block; }
p { margin:4px 0; }
.warn { color:#a00; font-size:12px; }
@media print { body { padding:0; } .nobreak { break-inside:avoid; } @page { margin:12mm; } }
"#;

/// Printable stat block for a creature.
pub fn creature_html(c: &Creature) -> String {
    let mut h = String::new();
    let _ = write!(h, "<!doctype html><html><head><meta charset=\"utf-8\"><title>{}</title><style>{CSS}</style></head><body>", esc(&c.name));
    let speed: Vec<String> = c.speed.iter().map(|(k, v)| if k == "walk" { format!("{v} ft.") } else { format!("{k} {v} ft.") }).collect();
    let _ = write!(
        h,
        "<h1>{}</h1><div class=\"sub\">{} {}, {}</div><div class=\"box\" style=\"margin-top:8px\"><b>Armor Class</b> {} {}<br><b>Hit Points</b> {} {}<br><b>Speed</b> {}</div>",
        esc(&c.name),
        esc(&c.size),
        esc(&c.kind),
        esc(&c.alignment),
        c.ac,
        if c.ac_note.is_empty() { String::new() } else { format!("({})", esc(&c.ac_note)) },
        c.hp,
        if c.hp_formula.is_empty() { String::new() } else { format!("({})", esc(&c.hp_formula)) },
        speed.join(", ")
    );
    h.push_str("<div class=\"abilities\" style=\"margin-top:8px\">");
    for (k, v) in c.abilities.iter() {
        let _ = write!(h, "<div class=\"box stat\"><div class=\"small\">{}</div><div class=\"big\">{}</div><div>{}</div></div>", k.to_uppercase(), v, fmt_bonus(crate::model::ability_mod(v) as i64));
    }
    h.push_str("</div><div class=\"sub\" style=\"margin-top:8px\">");
    if !c.saves.is_empty() {
        let v: Vec<String> = c.saves.iter().map(|(k, v)| format!("{} {}", k.to_uppercase(), fmt_bonus(*v as i64))).collect();
        let _ = write!(h, "<b>Saving Throws</b> {}<br>", v.join(", "));
    }
    if !c.skills.is_empty() {
        let v: Vec<String> = c.skills.iter().map(|(k, v)| format!("{} {}", k, fmt_bonus(*v as i64))).collect();
        let _ = write!(h, "<b>Skills</b> {}<br>", esc(&v.join(", ")));
    }
    for (label, list) in [
        ("Damage Vulnerabilities", &c.damage_vulnerabilities),
        ("Damage Resistances", &c.damage_resistances),
        ("Damage Immunities", &c.damage_immunities),
        ("Condition Immunities", &c.condition_immunities),
        ("Senses", &c.senses),
        ("Languages", &c.languages),
    ] {
        if !list.is_empty() {
            let _ = write!(h, "<b>{label}</b> {}<br>", esc(&list.join(", ")));
        }
    }
    let _ = write!(h, "<b>Challenge</b> {} ({} XP) &nbsp; <b>Proficiency Bonus</b> {}</div>", esc(&c.cr), c.xp, fmt_bonus(c.proficiency_bonus() as i64));
    for (title, list) in [
        ("Traits", &c.traits),
        ("Actions", &c.actions),
        ("Bonus Actions", &c.bonus_actions),
        ("Reactions", &c.reactions),
        ("Legendary Actions", &c.legendary_actions),
    ] {
        if list.is_empty() {
            continue;
        }
        let _ = write!(h, "<h2>{title}</h2>");
        for f in list {
            let atk = f
                .attack
                .as_ref()
                .map(|a| format!(" <i>{} to hit, {}, {} {} damage{}</i>", fmt_bonus(a.to_hit as i64), esc(&a.reach), esc(&a.damage), esc(&a.damage_type), if a.extra.is_empty() { String::new() } else { format!(", {}", esc(&a.extra)) }))
                .unwrap_or_default();
            let _ = write!(h, "<div class=\"feat\"><b>{}</b>{}{}</div>", esc(&f.name), atk, para(&f.description));
        }
    }
    if !c.description.is_empty() {
        let _ = write!(h, "<h2>Description</h2>{}", para(&c.description));
    }
    h.push_str("</body></html>");
    h
}

/// "1st level spells", "Cantrips", for headings.
fn level_heading(level: u32) -> String {
    if level == 0 {
        "Cantrips".into()
    } else {
        format!("{} spells", crate::model::ordinal_level(level).replace("-level", " level"))
    }
}

/// The spells a character has (known, prepared and granted), by level then
/// name, each with how it is held: "prepared", "always prepared" or "".
pub(crate) fn character_spells<'a>(s: &Sheet, lib: &'a Library) -> Vec<(&'a crate::model::Spell, &'static str)> {
    let mut ids: Vec<&String> = s.spells_known.iter().chain(&s.spells_prepared).chain(&s.spells_granted).collect();
    ids.sort();
    ids.dedup();
    let mut out: Vec<(&crate::model::Spell, &'static str)> = ids
        .into_iter()
        .filter_map(|id| lib.spells.get(id))
        .map(|sp| {
            let how = if s.spells_granted.contains(&sp.id) {
                "always prepared"
            } else if s.spells_prepared.contains(&sp.id) {
                "prepared"
            } else {
                ""
            };
            (sp, how)
        })
        .collect();
    out.sort_by(|a, b| a.0.level.cmp(&b.0.level).then(a.0.name.cmp(&b.0.name)));
    out
}

/// The spells for the cheat sheet: the ones the character has, then for a
/// class that prepares from its whole list (cleric, druid, paladin) every
/// spell on it they can cast now, marked "can prepare".
fn cheat_sheet_spells<'a>(s: &Sheet, lib: &'a Library) -> Vec<(&'a crate::model::Spell, &'static str)> {
    let mut out = character_spells(s, lib);
    for sp in lib.spells.values().filter(|sp| !sp.hidden && sp.level > 0) {
        let preparable = s.spellcasting.iter().any(|b| b.spell_limit.is_none() && sp.level <= b.max_spell_level && crate::play::on_list(lib, b, sp));
        if preparable && !out.iter().any(|(have, _)| have.id == sp.id) {
            out.push((sp, "can prepare"));
        }
    }
    out.sort_by(|a, b| a.0.level.cmp(&b.0.level).then(a.0.name.cmp(&b.0.name)));
    out
}

/// The features in the order the character gets them: by level, and in the
/// sheet's order (species, background, class, feats) within a level.
fn features_by_level(s: &Sheet) -> Vec<&crate::sheet::FeatureLine> {
    let mut list: Vec<&crate::sheet::FeatureLine> = s.features.iter().filter(|f| !f.answered_choice()).collect();
    list.sort_by_key(|f| f.level);
    list
}

/// " · 2 uses, back after a short rest", or nothing.
fn uses_note(f: &crate::sheet::FeatureLine) -> String {
    f.uses.map(|u| format!(" &middot; {u} use{}, back after a {}", if u == 1 { "" } else { "s" }, esc(&f.recharge.replace('_', " ")))).unwrap_or_default()
}

/// The cheat sheet on its own, to put after a sheet: a heading, every
/// feature in full in level order, then every spell the character has or
/// can prepare, by level, with its whole description.
pub fn cheat_sheet(s: &Sheet, lib: &Library) -> String {
    let mut h = String::new();
    let _ = write!(
        h,
        "<h1>{} &mdash; cheat sheet</h1><div class=\"sub\">{} &middot; {} &middot; Level {}</div>",
        esc(&s.name),
        esc(&s.species),
        esc(&s.class_line),
        s.level
    );

    // what the character resists, and the spells feats and traits give with their own ability
    let defenses = defenses_line(s);
    if !defenses.is_empty() {
        let _ = write!(h, "<h2>Defenses</h2><p>{}</p>", esc(&defenses));
    }
    if !s.granted_casting.is_empty() {
        h.push_str("<h2>Spells from feats &amp; traits</h2>");
        for g in &s.granted_casting {
            h.push_str(&granted_casting_html(g, lib));
        }
    }

    // every feature and feat, in the order the character gets them
    if !s.features.is_empty() {
        h.push_str("<h2>Features &amp; traits</h2>");
    }
    for f in features_by_level(s) {
        let _ = write!(h, "<div class=\"feat nobreak\"><b>{} <span class=\"sub\">({}{})</span></b>{}</div>", esc(&f.name), esc(&f.source), uses_note(f), para(&f.description));
    }

    // spells, by level, in full
    let mut level = u32::MAX;
    for (sp, how) in cheat_sheet_spells(s, lib) {
        if sp.level != level {
            level = sp.level;
            let _ = write!(h, "<h2>{}</h2>", level_heading(level));
        }
        let mut facts: Vec<String> = Vec::new();
        if !sp.school.is_empty() {
            facts.push(sp.school.clone());
        }
        for p in [&sp.casting_time, &sp.range, &sp.components, &sp.duration] {
            if !p.is_empty() {
                facts.push(p.clone());
            }
        }
        if sp.concentration {
            facts.push("concentration".into());
        }
        if sp.ritual {
            facts.push("ritual".into());
        }
        let held = if how.is_empty() { String::new() } else { format!(" <span class=\"sub\">({how})</span>") };
        let _ = write!(h, "<div class=\"feat nobreak\"><b>{}{held}</b><div class=\"sub\">{}</div>{}", esc(&sp.name), esc(&facts.join(" · ")), para(&sp.description));
        if !sp.higher_levels.is_empty() {
            let _ = write!(h, "<p><i>At higher levels.</i> {}</p>", esc(&sp.higher_levels));
        }
        h.push_str("</div>");
    }
    h
}

/// "Resistances: fire. Immunities: poison." for the sheet's damage defenses
/// (empty when it has none).
pub fn defenses_line(s: &Sheet) -> String {
    let mut parts = Vec::new();
    for (label, list) in [("Resistances", &s.damage_resistances), ("Immunities", &s.damage_immunities), ("Vulnerabilities", &s.damage_vulnerabilities)] {
        if !list.is_empty() {
            parts.push(format!("{label}: {}.", list.join(", ")));
        }
    }
    parts.join(" ")
}

/// One feat's or trait's spells with what they're cast with: "Fey Touched.
/// Intelligence (spell save DC 13, +5 to hit): misty step, sleep."
pub fn granted_casting_text(g: &crate::sheet::GrantedCasting, lib: &Library) -> String {
    let names: Vec<String> = g.spells.iter().map(|id| lib.spells.get(id).map(|sp| sp.name.to_lowercase()).unwrap_or_else(|| id.replace('_', " "))).collect();
    format!(
        "{} (spell save DC {}, {} to hit): {}",
        crate::sheet::ability_name(&g.ability),
        g.save_dc,
        fmt_bonus(g.attack_bonus as i64),
        names.join(", ")
    )
}

fn granted_casting_html(g: &crate::sheet::GrantedCasting, lib: &Library) -> String {
    format!("<p class=\"trait\"><b>{}.</b> {}</p>", esc(&g.source), esc(&granted_casting_text(g, lib)))
}

/// The average of a damage roll like "1d8 + 3" (rounded down, at least 1),
/// if it reads.
fn average(dice: &str) -> Option<i32> {
    let t = dice.replace(' ', "");
    if t.is_empty() {
        return None;
    }
    // twice the average, to keep the halves of the dice
    let mut twice = 0i32;
    let mut sign = 1;
    let mut part = String::new();
    let take = |part: &str, sign: i32| -> Option<i32> {
        if part.is_empty() {
            return Some(0);
        }
        let v = match part.split_once('d') {
            Some((n, d)) => {
                let n: i32 = if n.is_empty() { 1 } else { n.parse().ok()? };
                let d: i32 = d.parse().ok()?;
                n * (d + 1)
            }
            None => part.parse::<i32>().ok()? * 2,
        };
        Some(sign * v)
    };
    for c in t.chars() {
        if c == '+' || c == '-' {
            twice += take(&part, sign)?;
            part.clear();
            sign = if c == '-' { -1 } else { 1 };
        } else {
            part.push(c);
        }
    }
    twice += take(&part, sign)?;
    Some((twice / 2).max(1))
}

const STAT_CSS: &str = r#"
* { box-sizing:border-box; }
body { margin:0; padding:24px; background:#fff; color:#000; font-family: 'Noto Sans', 'Helvetica Neue', Arial, sans-serif; font-size:14px; }
.block { max-width:780px; background:#fdf1dc; padding:10px 14px 14px; border-top:4px solid #e69a28; border-bottom:4px solid #e69a28; box-shadow:0 0 6px #ccc; }
.name { font-family: Georgia, 'Times New Roman', serif; font-variant:small-caps; font-weight:bold; font-size:26px; color:#7a200d; margin:0; }
.kind { font-style:italic; margin-bottom:4px; }
.rule { height:5px; margin:8px 0; background:linear-gradient(10deg, #922610 50%, transparent 52%), linear-gradient(-10deg, #922610 50%, transparent 52%); background-size:50% 100%; background-position:left, right; background-repeat:no-repeat; }
.prop { color:#7a200d; margin:2px 0; }
.prop span { color:#000; }
table.ab { width:100%; text-align:center; color:#7a200d; border-collapse:collapse; margin:4px 0; }
table.ab td { color:#000; }
h3 { font-family: Georgia, 'Times New Roman', serif; font-variant:small-caps; font-weight:normal; font-size:21px; color:#7a200d; border-bottom:1px solid #7a200d; margin:14px 0 6px; }
p { margin:6px 0; }
.trait b { font-style:italic; }
.spells { margin:2px 0 2px 14px; }
/* traits and actions in two columns, as a long SRD stat block, so more fits on a page */
.cols { column-count:2; column-gap:26px; column-rule:1px solid #e3c79a; }
.cols p, .cols .spells { break-inside:avoid; }
.cols h3 { break-after:avoid; }
.cols > :first-child { margin-top:0; }
@media print { body { padding:0; } .block { box-shadow:none; } @page { margin:12mm; } }
"#;

/// "Long rest" from "long rest", "Dex" from "dex".
fn titlecase(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// One trait, action or reaction line of a stat block: its name (with its
/// uses), then what it does.
fn stat_line(f: &crate::sheet::FeatureLine) -> String {
    let uses = f.uses.map(|u| format!(" ({u}/{})", titlecase(&f.recharge.replace('_', " ")))).unwrap_or_default();
    format!("<p class=\"trait\"><b>{}{uses}.</b> {}</p>", esc(&f.name), esc(&f.description).replace("\n\n", " ").replace('\n', " "))
}

/// True for a trait whose whole effect the stat block's top lines already
/// give (Hellish Resistance under Damage Resistances, Flight under Speed): all
/// its modifiers are damage defenses, speeds, darkvision or skill, save and
/// language proficiencies; or it has none and only states a speed or
/// darkvision the character has. One with uses, picks or spells always stays.
fn said_above(f: &crate::sheet::FeatureLine, s: &Sheet) -> bool {
    if f.uses.is_some() || !f.options.is_empty() || f.spell_choice.is_some() || !f.spells.is_empty() {
        return false;
    }
    let text = f.description.to_lowercase();
    let sentences = text.trim_end_matches('.').split(". ").count();
    let source = format!("{}: {}", f.source, f.name);
    let mods: Vec<&crate::sheet::ModifierTrace> = s.trace.iter().filter(|t| t.source == source).collect();
    if !mods.is_empty() {
        // one sentence, all of it numbers above: "You have resistance to fire damage." A
        // condition or disease immunity (the poisoned condition) isn't shown above, so it stays
        const SHOWN: [&str; 8] = ["resistance.", "immunity.", "vulnerability.", "speed", "darkvision", "proficiency.skill.", "proficiency.save.", "proficiency.language."];
        return sentences == 1
            && !text.contains("condition")
            && !text.contains("disease")
            && mods.iter().all(|t| !["note", "advantage", "disadvantage"].contains(&t.op.as_str()) && SHOWN.iter().any(|p| t.target.starts_with(p)));
    }
    // no modifiers: a trait that only states a speed ("a flying speed of 50 feet") or darkvision
    let speed = s.speeds.keys().filter(|m| m.as_str() != "walk").any(|m| {
        let word = match m.as_str() {
            "fly" => "flying",
            "swim" => "swimming",
            "climb" => "climbing",
            "burrow" => "burrowing",
            other => other,
        };
        text.contains(&format!("{word} speed"))
    });
    let sight = s.darkvision > 0 && text.contains("darkvision");
    // a longer one says more than the number above
    sentences <= 2 && (speed || sight)
}

/// The character as a stat block in the style of the SRD's monsters: the
/// numbers at the top, then traits, actions, bonus actions and reactions.
pub fn stat_block_html(s: &Sheet, lib: &Library) -> String {
    let mut h = String::new();
    let _ = write!(h, "<!doctype html><html><head><meta charset=\"utf-8\"><title>{} - Stat Block</title><style>{STAT_CSS}</style></head><body><div class=\"block\">", esc(&s.name));
    let size = if s.size.is_empty() { "Medium".to_string() } else { s.size.clone() };
    let alignment = if s.alignment.is_empty() { "any alignment".to_string() } else { s.alignment.to_lowercase() };
    // "Elf (High)" reads "high elf", as the SRD names subraces
    let species = match s.species.split_once(" (") {
        Some((race, sub)) => format!("{} {}", sub.trim_end_matches(')'), race),
        None => s.species.clone(),
    };
    // the class line has the level in it; a multiclassed one gets the total too
    let classes = if s.class_line.contains('/') { format!("{} (level {})", s.class_line, s.level) } else { s.class_line.clone() };
    let _ = write!(
        h,
        "<div class=\"name\">{}</div><div class=\"kind\">{} humanoid ({}), {}</div><div class=\"kind\">{}</div><div class=\"rule\"></div>",
        esc(&s.name),
        esc(&size),
        esc(&species.to_lowercase()),
        esc(&alignment),
        esc(&classes)
    );

    // armor class (with the armor worn), hit points (with the hit dice), speed
    let worn: Vec<String> = s.inventory.iter().filter(|i| i.equipped && (i.kind == "armor" || i.kind == "shield")).map(|i| i.name.to_lowercase()).collect();
    let ac_note = if worn.is_empty() { String::new() } else { format!(" ({})", esc(&worn.join(", "))) };
    let dice: Vec<String> = s.hit_dice.iter().map(|(d, n)| format!("{n}{d}")).collect();
    let con = s.ability_mods.get("con").copied().unwrap_or(0) * s.level as i32;
    let hp_note = match (dice.is_empty(), con) {
        (true, _) => String::new(),
        (false, 0) => format!(" ({})", dice.join(" + ")),
        (false, c) => format!(" ({} {} {})", dice.join(" + "), if c < 0 { "-" } else { "+" }, c.abs()),
    };
    let mut speed = vec![format!("{} ft.", s.speed)];
    speed.extend(s.speeds.iter().filter(|(k, _)| k.as_str() != "walk").map(|(k, v)| format!("{k} {v} ft.")));
    let _ = write!(h, "<div class=\"prop\"><b>Armor Class</b> <span>{}{ac_note}</span></div>", s.ac);
    let _ = write!(h, "<div class=\"prop\"><b>Hit Points</b> <span>{}{hp_note}</span></div>", s.hp_max);
    let _ = write!(h, "<div class=\"prop\"><b>Speed</b> <span>{}</span></div>", esc(&speed.join(", ")));
    h.push_str("<div class=\"rule\"></div><table class=\"ab\"><tr>");
    for k in crate::model::ABILITY_KEYS {
        let _ = write!(h, "<th>{}</th>", k.to_uppercase());
    }
    h.push_str("</tr><tr>");
    for (_, v) in s.abilities.iter() {
        let _ = write!(h, "<td>{v} ({})</td>", fmt_bonus(crate::model::ability_mod(v) as i64));
    }
    h.push_str("</tr></table><div class=\"rule\"></div>");

    // saves and skills the character is proficient in, senses, languages
    let saves: Vec<String> = s.saves.iter().filter(|x| x.proficient).map(|x| format!("{} {}", titlecase(&x.key), fmt_bonus(x.bonus as i64))).collect();
    if !saves.is_empty() {
        let _ = write!(h, "<div class=\"prop\"><b>Saving Throws</b> <span>{}</span></div>", esc(&saves.join(", ")));
    }
    let skills: Vec<String> = s.skills.iter().filter(|x| x.proficient).map(|x| format!("{} {}", x.name, fmt_bonus(x.bonus as i64))).collect();
    if !skills.is_empty() {
        let _ = write!(h, "<div class=\"prop\"><b>Skills</b> <span>{}</span></div>", esc(&skills.join(", ")));
    }
    for (label, list) in [("Damage Vulnerabilities", &s.damage_vulnerabilities), ("Damage Resistances", &s.damage_resistances), ("Damage Immunities", &s.damage_immunities)] {
        if !list.is_empty() {
            let _ = write!(h, "<div class=\"prop\"><b>{label}</b> <span>{}</span></div>", esc(&list.join(", ")).to_lowercase());
        }
    }
    let mut senses: Vec<String> = Vec::new();
    if s.darkvision > 0 {
        senses.push(format!("darkvision {} ft.", s.darkvision));
    }
    senses.push(format!("passive Perception {}", s.passive_perception));
    let _ = write!(h, "<div class=\"prop\"><b>Senses</b> <span>{}</span></div>", esc(&senses.join(", ")));
    let languages = if s.proficiencies.languages.is_empty() { "&mdash;".to_string() } else { esc(&s.proficiencies.languages.join(", ")) };
    let _ = write!(h, "<div class=\"prop\"><b>Languages</b> <span>{languages}</span></div>");
    let _ = write!(h, "<div class=\"prop\"><b>Proficiency Bonus</b> <span>{}</span></div><div class=\"rule\"></div>", fmt_bonus(s.proficiency_bonus as i64));
    // everything below the numbers sits in two columns
    h.push_str("<div class=\"cols\">");

    // traits: only what the Action Economy sheet lists besides actions, bonus actions and reactions,
    // its free actions and combat features (`action = "free"` or `"passive"`); features that
    // don't matter in a fight are left out. A choice shows as the option picked, and the
    // spellcasting features give way to the spellcasting trait below
    let casting = |n: &str| ["spellcasting", "pact magic", "spellbook"].contains(&n.to_lowercase().as_str()) && !s.spellcasting.is_empty();
    for f in s.features.iter().filter(|f| ["passive", "free"].contains(&f.action.as_str()) && f.options.is_empty() && !casting(&f.name) && !said_above(f, s)) {
        h.push_str(&stat_line(f));
    }
    // spellcasting, as a monster's: ability, DC and attack, then the spells by level with their slots
    if let Some(b) = s.spellcasting.first() {
        let classes: Vec<String> = s.spellcasting.iter().map(|b| b.class_name.to_lowercase()).collect();
        let _ = write!(
            h,
            "<p class=\"trait\"><b>Spellcasting.</b> {} is a {} spellcaster. Its spellcasting ability is {} (spell save DC {}, {} to hit with spell attacks). {} has the following {} spells:</p>",
            esc(&s.name),
            crate::model::ordinal_level(s.level),
            crate::sheet::ability_name(&b.ability),
            b.save_dc,
            fmt_bonus(b.attack_bonus as i64),
            esc(&s.name),
            esc(&classes.join(" and "))
        );
        let spells = character_spells(s, lib);
        let mut levels: Vec<u32> = spells.iter().map(|(sp, _)| sp.level).collect();
        levels.dedup();
        for level in levels {
            let names: Vec<String> = spells.iter().filter(|(sp, _)| sp.level == level).map(|(sp, how)| if *how == "always prepared" { format!("{}*", sp.name.to_lowercase()) } else { sp.name.to_lowercase() }).collect();
            let label = if level == 0 {
                "Cantrips (at will)".to_string()
            } else {
                let slots = s.spell_slots.get(level as usize - 1).copied().unwrap_or(0);
                format!("{} ({slots} slot{})", crate::model::ordinal_level(level).replace("-level", " level"), if slots == 1 { "" } else { "s" })
            };
            let _ = write!(h, "<div class=\"spells\">{label}: <i>{}</i></div>", esc(&names.join(", ")));
        }
        if spells.iter().any(|(_, how)| *how == "always prepared") {
            h.push_str("<div class=\"spells\">*always prepared</div>");
        }
    }

    // spells from feats and traits, each with the ability it casts with
    for g in &s.granted_casting {
        h.push_str(&granted_casting_html(g, lib));
    }

    // actions: the attacks, then features that take an action
    h.push_str("<h3>Actions</h3>");
    for a in &s.attacks {
        let range = a.range.trim();
        let (kind, reach) = if let Some((melee, ranged)) = range.split_once(" or ") {
            ("Melee or Ranged Weapon Attack", format!("reach {melee} or range {ranged}"))
        } else if range.contains('/') {
            ("Ranged Weapon Attack", format!("range {range}"))
        } else {
            ("Melee Weapon Attack", format!("reach {}", if range.is_empty() { "5 ft." } else { range }))
        };
        // "7 (1d8 + 3)"; a flat number stands on its own, as a monster's does
        let hit = match average(&a.damage) {
            Some(avg) if a.damage.contains('d') => format!("{avg} ({})", a.damage),
            _ => a.damage.clone(),
        };
        let _ = write!(
            h,
            "<p class=\"trait\"><b>{}.</b> <i>{kind}:</i> {} to hit, {}, one target. <i>Hit:</i> {} {} damage.</p>",
            esc(&a.name),
            fmt_bonus(a.bonus as i64),
            esc(&reach),
            esc(&hit),
            esc(&a.damage_type)
        );
    }
    for f in s.features.iter().filter(|f| f.action == "action") {
        h.push_str(&stat_line(f));
    }
    for (kind, title) in [("bonus_action", "Bonus Actions"), ("reaction", "Reactions")] {
        let list: Vec<_> = s.features.iter().filter(|f| f.action == kind).collect();
        if list.is_empty() {
            continue;
        }
        let _ = write!(h, "<h3>{title}</h3>");
        for f in list {
            h.push_str(&stat_line(f));
        }
    }
    h.push_str("</div></div></body></html>");
    h
}

#[cfg(test)]
mod stat_block_tests {
    use super::average;

    #[test]
    fn damage_averages_read_like_a_monster_s() {
        assert_eq!(average("1d8 + 3"), Some(7));
        assert_eq!(average("2d6"), Some(7));
        assert_eq!(average("1d4"), Some(2));
        assert_eq!(average("1d6 - 1"), Some(2));
        assert_eq!(average("1"), Some(1));
        assert_eq!(average("a lot"), None);
    }

    #[test]
    fn the_stat_block_keeps_the_action_economy_features_and_the_resistances() {
        use crate::sheet::{FeatureLine, GrantedCasting, Sheet};
        let f = |name: &str, action: &str| FeatureLine { name: name.into(), action: action.into(), description: format!("{name} text"), ..Default::default() };
        let s = Sheet {
            name: "Zara".into(),
            features: vec![f("Military Rank", ""), f("Danger Sense", "passive"), f("Action Surge", "free"), f("Rage", "bonus_action"), f("Second Wind", "action"), f("Shield Master", "reaction")],
            damage_resistances: vec!["Fire".into(), "Slashing (while raging)".into()],
            damage_immunities: vec!["Poison".into()],
            granted_casting: vec![GrantedCasting { source: "Fey Touched".into(), ability: "cha".into(), save_dc: 13, attack_bonus: 5, spells: vec!["misty_step".into()], ..Default::default() }],
            ..Default::default()
        };
        let block = super::stat_block_html(&s, &crate::library::Library::new());
        // what the Action Economy sheet lists, and nothing that doesn't matter in a fight
        for want in ["Danger Sense.", "Action Surge.", "Rage.", "Second Wind.", "Shield Master."] {
            assert!(block.contains(want), "no {want}");
        }
        assert!(!block.contains("Military Rank"), "a feature with no action is left out");
        assert!(block.contains("<b>Damage Resistances</b> <span>fire, slashing (while raging)</span>"));
        assert!(block.contains("<b>Damage Immunities</b> <span>poison</span>"));
        assert!(block.contains("<b>Fey Touched.</b> Charisma (spell save DC 13, +5 to hit): misty step"));

        // traits the top lines already give are left out: a resistance, a flying speed
        let trait_of = |name: &str, text: &str| FeatureLine { name: name.into(), source: "Tiefling".into(), action: "passive".into(), description: text.into(), ..Default::default() };
        let mut s = s;
        s.features = vec![
            trait_of("Hellish Resistance", "You have resistance to fire damage."),
            trait_of("Flight", "You have a flying speed of 50 feet. You can't use it while wearing medium or heavy armor."),
            trait_of("Danger Sense", "Advantage on Dexterity saving throws against effects you can see."),
        ];
        s.speeds.insert("fly".into(), 50);
        s.trace = vec![
            crate::sheet::ModifierTrace { target: "resistance.fire".into(), op: "grant".into(), source: "Tiefling: Hellish Resistance".into(), applied: true, ..Default::default() },
            crate::sheet::ModifierTrace { target: "save.dex".into(), op: "advantage".into(), source: "Tiefling: Danger Sense".into(), applied: true, ..Default::default() },
        ];
        let block = super::stat_block_html(&s, &crate::library::Library::new());
        assert!(!block.contains("Hellish Resistance") && !block.contains("Flight."), "said above already");
        assert!(block.contains("Danger Sense."), "advantage isn't shown above, so it stays");
        assert!(block.contains("fly 50"), "the flying speed is in the Speed line: {}", &block[block.find("Speed").unwrap()..][..80]);
    }
}
