//! A printable character sheet laid out like the usual three-page 5E sheet:
//! the sheet itself (abilities down the left, armor class and hit points in
//! the middle, personality and features on the right), a page for the
//! character's looks, story and features in full, and a spell page.
//!
//! It is drawn from scratch as HTML, like the other exports, so no PDF is
//! needed: every OS can print it, or save it as a PDF from the print screen.
//! Boxes the character leaves empty stay empty, to be written in by hand.

use crate::expr::fmt_bonus;
use crate::library::Library;
use crate::model::Character;
use crate::sheet::Sheet;
use std::fmt::Write as _;

const ABILITIES: [(&str, &str); 6] = [("str", "Strength"), ("dex", "Dexterity"), ("con", "Constitution"), ("int", "Intelligence"), ("wis", "Wisdom"), ("cha", "Charisma")];

/// How many lines each spell level has on the printed sheet (cantrips first).
const SPELL_LINES: [usize; 10] = [8, 12, 13, 13, 13, 9, 9, 9, 7, 7];

const CSS: &str = r#"
@page { size: letter; margin: 0.3in; }
* { box-sizing: border-box; }
body { margin: 0; font-family: 'Helvetica Neue', Helvetica, Arial, sans-serif; color: #111; background: #fff; }
.page { width: 7.9in; margin: 0 auto; break-after: page; page-break-after: always; }
.page:last-child { break-after: auto; page-break-after: auto; }
@media screen {
  body { background: #d9d9d9; padding: 16px 0; }
  .page { background: #fff; padding: 0.3in; width: 8.5in; margin: 0 auto 16px; box-shadow: 0 2px 8px rgba(0,0,0,.25); }
}
.lab { font-size: 7.5px; font-weight: bold; text-transform: uppercase; letter-spacing: .3px; text-align: center; }
.grey { background: #e6e6e6; border-radius: 8px; padding: 6px; }
.box { background: #fff; border: 1.5px solid #111; border-radius: 8px; padding: 4px 6px; }
.box > .lab { margin-top: 3px; }
.stack > * + * { margin-top: 7px; }
.text { font-size: 9px; line-height: 1.3; min-height: 12px; }
.text p { margin: 0 0 4px; }

.top { display: grid; grid-template-columns: 2.5in 1fr; gap: 10px; align-items: end; margin-bottom: 9px; }
.namebox { border: 1.5px solid #111; border-radius: 8px 0 0 8px; padding: 6px 10px 3px; }
.namebox .val { font-size: 19px; font-weight: bold; border-bottom: 1px solid #999; min-height: 26px; }
.namebox .lab { text-align: left; margin-top: 2px; }
.meta { border: 1.5px solid #111; border-radius: 8px; display: grid; grid-template-columns: repeat(3, 1fr); gap: 3px 10px; padding: 6px 10px; }
.field .val { border-bottom: 1px solid #999; font-size: 10.5px; min-height: 16px; padding: 1px 2px 0; }
.field .lab { text-align: left; font-weight: normal; font-size: 7px; }

.cols { display: grid; grid-template-columns: 1fr 1fr 1fr; gap: 10px; align-items: start; }
.split { display: grid; grid-template-columns: 0.8in 1fr; gap: 7px; }
.abil { background: #e6e6e6; border-radius: 8px; padding: 5px 5px 0; }
.ab { background: #fff; border: 1.5px solid #111; border-radius: 8px; text-align: center; padding: 3px 0 0; margin-bottom: 14px; position: relative; height: 0.92in; }
.ab .lab { font-size: 7px; }
.ab .mod { font-size: 24px; font-weight: bold; line-height: 1.5; }
.ab .score { position: absolute; bottom: -9px; left: 50%; transform: translateX(-50%); background: #fff; border: 1.5px solid #111; border-radius: 50%; min-width: 36px; padding: 2px 4px; font-size: 11px; font-weight: bold; }
.pill { display: flex; align-items: center; border: 1.5px solid #111; border-radius: 6px; background: #fff; }
.pill .num { width: 32px; min-height: 26px; line-height: 26px; border-right: 1.5px solid #111; font-weight: bold; font-size: 13px; text-align: center; flex: none; }
.pill .lab { flex: 1; text-align: left; padding: 0 6px; }
.rows .r { display: flex; align-items: center; font-size: 9px; line-height: 13.5px; gap: 4px; }
.dot { width: 8px; height: 8px; border: 1px solid #111; border-radius: 50%; flex: none; background: #fff; }
.dot.on { background: #111; }
.dot.ex { background: radial-gradient(circle, #fff 0 1.5px, #111 2px); }
.r .b { width: 22px; border-bottom: 1px solid #999; text-align: center; flex: none; font-weight: bold; }
.r .k { color: #777; font-size: 7.5px; }
.r .n { flex: 1; }

.trio { display: grid; grid-template-columns: repeat(3, 1fr); gap: 6px; }
.shield { background: #fff; border: 1.5px solid #111; border-radius: 6px 6px 45% 45%; text-align: center; padding: 3px 2px 10px; }
.shield .big, .wide .big { font-size: 20px; font-weight: bold; line-height: 1.3; }
.hp { background: #fff; border: 1.5px solid #111; border-radius: 8px 8px 0 0; padding: 3px 6px; }
.hp .max { font-size: 8px; color: #444; border-bottom: 1px solid #999; padding-bottom: 1px; }
.hp .big, .temp .big { font-size: 22px; text-align: center; font-weight: bold; min-height: 32px; line-height: 32px; }
.temp { background: #fff; border: 1.5px solid #111; border-top: none; border-radius: 0 0 8px 8px; padding: 2px 6px; }
.pair { display: grid; grid-template-columns: 1fr 1fr; gap: 6px; }
.mini { background: #fff; border: 1.5px solid #111; border-radius: 8px; padding: 3px 6px; min-height: 0.78in; display: flex; flex-direction: column; justify-content: space-between; }
.mini .t { font-size: 8px; color: #444; border-bottom: 1px solid #999; }
.mini .big { font-size: 15px; font-weight: bold; text-align: center; }
.saves { font-size: 7.5px; font-weight: bold; text-transform: uppercase; }
.saves div { display: flex; align-items: center; justify-content: flex-end; gap: 3px; margin: 2px 0; }

table.atk { width: 100%; border-collapse: separate; border-spacing: 0 3px; font-size: 9px; }
table.atk th { font-size: 6.5px; text-transform: uppercase; text-align: left; color: #555; font-weight: bold; padding: 0 3px; }
table.atk td { background: #e6e6e6; padding: 2px 4px; height: 17px; }
.equip { display: grid; grid-template-columns: 0.55in 1fr; gap: 6px; }
.coin { display: flex; align-items: center; border: 1.5px solid #111; border-radius: 6px; margin-bottom: 4px; font-size: 9px; overflow: hidden; }
.coin b { width: 22px; text-align: center; border-right: 1.5px solid #111; font-size: 7.5px; padding: 3px 0; flex: none; }
.coin span { flex: 1; text-align: center; }
.persona .box { min-height: 0.72in; }
.page.full { min-height: 10.3in; display: flex; flex-direction: column; }
.page.full > .cols, .page.full > .cols2 { flex: 1; align-items: stretch; }
.fill { display: flex; flex-direction: column; }
.fill > .grow { flex: 1; }
.box.grow { display: flex; flex-direction: column; min-height: 1.4in; }
.med { min-height: 3.4in; }
.box.grow > .text, .box.grow > .list, .box.grow > .equip { flex: 1; }
.list { font-size: 9px; line-height: 1.35; margin: 0; padding: 0; list-style: none; }
.list li { border-bottom: 1px solid #ddd; }

.top2 .meta { grid-template-columns: repeat(3, 1fr); }
.cols2 { display: grid; grid-template-columns: 1fr 1fr; gap: 10px; align-items: start; }
.feat { font-size: 9px; line-height: 1.3; margin-bottom: 5px; break-inside: avoid; }
.feat b { font-size: 9.5px; }
.feat .src { color: #666; font-size: 8px; }

.sphead .meta { grid-template-columns: repeat(3, 1fr); text-align: center; }
.sphead .wide .lab { font-weight: bold; }
.spcols { display: grid; grid-template-columns: 1fr 1fr 1fr; gap: 10px; align-items: start; }
.lvl { border: 1.5px solid #111; border-radius: 8px; margin-bottom: 8px; overflow: hidden; break-inside: avoid; }
.lvl .h { display: flex; align-items: center; gap: 5px; background: #e6e6e6; padding: 3px 5px; }
.lvl .num { font-size: 17px; font-weight: bold; width: 26px; height: 26px; line-height: 24px; text-align: center; border: 1.5px solid #111; border-radius: 5px; background: #fff; flex: none; }
.lvl .slot { flex: 1; text-align: center; }
.lvl .slot .v { background: #fff; border: 1px solid #111; border-radius: 4px; font-size: 10px; font-weight: bold; min-height: 15px; }
.lvl .slot .lab { font-size: 6px; font-weight: normal; }
.lvl .h .lab.cantrips { flex: 1; text-align: left; font-size: 9px; }
.sp { display: flex; gap: 4px; align-items: center; border-bottom: 1px solid #bbb; font-size: 9px; min-height: 15px; margin: 0 6px; }
.sp:last-child { border-bottom: none; }
"#;

fn esc(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

/// Text as it was written: blank lines start paragraphs, single ones break lines.
fn paras(s: &str) -> String {
    s.trim().split("\n\n").filter(|p| !p.trim().is_empty()).map(|p| format!("<p>{}</p>", esc(p.trim()).replace('\n', "<br>"))).collect()
}

/// A labelled value with a line under it, as in the sheet's header.
fn field(value: &str, label: &str) -> String {
    format!("<div class=\"field\"><div class=\"val\">{}</div><div class=\"lab\">{label}</div></div>", esc(value))
}

/// A box with its label under the text, as the sheet has them.
fn text_box(class: &str, body: &str, label: &str) -> String {
    format!("<div class=\"box {class}\"><div class=\"text\">{body}</div><div class=\"lab\">{label}</div></div>")
}

fn header(h: &mut String, name: &str, fields: &[(String, &str)]) {
    let _ = write!(h, "<div class=\"top\"><div class=\"namebox\"><div class=\"val\">{}</div><div class=\"lab\">Character Name</div></div><div class=\"meta\">", esc(name));
    for (v, l) in fields {
        h.push_str(&field(v, l));
    }
    h.push_str("</div></div>");
}

fn dots(on: u32) -> String {
    (0..3).map(|i| if i < on { "<span class=\"dot on\"></span>" } else { "<span class=\"dot\"></span>" }).collect()
}

/// The features, one line each with where they come from and their uses.
fn feature_lines(s: &Sheet) -> Vec<String> {
    s.features
        .iter()
        .map(|x| {
            let mut notes: Vec<String> = Vec::new();
            if !x.source.is_empty() {
                notes.push(x.source.clone());
            }
            if let Some(u) = x.uses {
                notes.push(format!("{u}/{}", if x.recharge.is_empty() { "rest".to_string() } else { x.recharge.replace('_', " ") }));
            }
            let picked = if x.chosen.is_empty() { String::new() } else { format!(": {}", x.chosen.join(", ")) };
            let notes = if notes.is_empty() { String::new() } else { format!(" <span class=\"k\">({})</span>", esc(&notes.join("; "))) };
            format!("<b>{}</b>{}{notes}", esc(&x.name), esc(&picked))
        })
        .collect()
}

fn page_one(h: &mut String, s: &Sheet, ch: Option<&Character>) {
    h.push_str("<div class=\"page full\">");
    header(
        h,
        &s.name,
        &[
            (s.class_line.clone(), "Class &amp; Level"),
            (s.background.clone(), "Background"),
            (s.player.clone(), "Player Name"),
            (s.species.clone(), "Race"),
            (s.alignment.clone(), "Alignment"),
            (match s.next_level_xp {
                Some(n) => format!("{} / {n}", s.xp),
                None => s.xp.to_string(),
            }, "Experience Points"),
        ],
    );
    h.push_str("<div class=\"cols\">");

    // left: abilities, inspiration, proficiency, saving throws, skills
    h.push_str("<div class=\"stack fill\"><div class=\"split\"><div class=\"abil\">");
    for (key, long) in ABILITIES {
        let score = s.abilities.get(key).unwrap_or(10);
        let m = s.ability_mods.get(key).copied().unwrap_or_else(|| crate::model::ability_mod(score));
        let _ = write!(h, "<div class=\"ab\"><div class=\"lab\">{long}</div><div class=\"mod\">{}</div><div class=\"score\">{score}</div></div>", fmt_bonus(m as i64));
    }
    h.push_str("</div><div class=\"stack\">");
    let _ = write!(h, "<div class=\"pill\"><div class=\"num\">{}</div><div class=\"lab\">Inspiration</div></div>", if s.inspiration { "&#10003;" } else { "" });
    let _ = write!(h, "<div class=\"pill\"><div class=\"num\">{}</div><div class=\"lab\">Proficiency Bonus</div></div>", fmt_bonus(s.proficiency_bonus as i64));
    h.push_str("<div class=\"box rows\">");
    for (key, long) in ABILITIES {
        let (bonus, prof) = s.saves.iter().find(|x| x.key == key).map(|x| (x.bonus, x.proficient)).unwrap_or((0, false));
        let _ = write!(h, "<div class=\"r\"><span class=\"dot{}\"></span><span class=\"b\">{}</span><span class=\"n\">{long}</span></div>", if prof { " on" } else { "" }, fmt_bonus(bonus as i64));
    }
    h.push_str("<div class=\"lab\">Saving Throws</div></div><div class=\"box rows\">");
    let mut skills: Vec<&crate::sheet::SkillLine> = s.skills.iter().collect();
    skills.sort_by(|a, b| a.name.cmp(&b.name));
    for sk in skills {
        let dot = if sk.expertise { " ex" } else if sk.proficient { " on" } else { "" };
        let _ = write!(h, "<div class=\"r\"><span class=\"dot{dot}\"></span><span class=\"b\">{}</span><span class=\"n\">{} <span class=\"k\">({})</span></span></div>", fmt_bonus(sk.bonus as i64), esc(&sk.name), esc(&sk.ability.to_uppercase()));
    }
    h.push_str("<div class=\"lab\">Skills</div></div></div></div>");
    let _ = write!(h, "<div class=\"pill\"><div class=\"num\">{}</div><div class=\"lab\">Passive Wisdom (Perception)</div></div>", s.passive_perception);
    let p = &s.proficiencies;
    let mut lines: Vec<String> = Vec::new();
    for (label, list) in [("Armor", &p.armor), ("Weapons", &p.weapons), ("Tools", &p.tools), ("Languages", &p.languages)] {
        if !list.is_empty() {
            lines.push(format!("<b>{label}:</b> {}", esc(&list.join(", ").replace('_', " "))));
        }
    }
    if s.darkvision > 0 {
        lines.push(format!("<b>Senses:</b> darkvision {} ft, passive Investigation {}, passive Insight {}", s.darkvision, s.passive_investigation, s.passive_insight));
    }
    let speeds: Vec<String> = s.speeds.iter().filter(|(k, _)| k.as_str() != "walk").map(|(k, v)| format!("{k} {v} ft")).collect();
    if !speeds.is_empty() {
        lines.push(format!("<b>Speeds:</b> {}", esc(&speeds.join(", "))));
    }
    h.push_str(&text_box("grow", &lines.iter().map(|l| format!("<p>{l}</p>")).collect::<String>(), "Other Proficiencies &amp; Languages"));
    h.push_str("</div>");

    // middle: armor class, hit points, hit dice, death saves, attacks, equipment
    h.push_str("<div class=\"stack fill\"><div class=\"grey stack\"><div class=\"trio\">");
    let _ = write!(h, "<div class=\"shield\"><div class=\"big\">{}</div><div class=\"lab\">Armor Class</div></div>", s.ac);
    let _ = write!(h, "<div class=\"shield\"><div class=\"big\">{}</div><div class=\"lab\">Initiative</div></div>", fmt_bonus(s.initiative as i64));
    let _ = write!(h, "<div class=\"shield\"><div class=\"big\">{}</div><div class=\"lab\">Speed</div></div>", s.speed);
    h.push_str("</div><div>");
    let _ = write!(h, "<div class=\"hp\"><div class=\"max\">Hit Point Maximum <b>{}</b></div><div class=\"big\">{}</div><div class=\"lab\">Current Hit Points</div></div>", s.hp_max, s.hp_current);
    let _ = write!(h, "<div class=\"temp\"><div class=\"big\">{}</div><div class=\"lab\">Temporary Hit Points</div></div>", if s.hp_temp > 0 { s.hp_temp.to_string() } else { String::new() });
    h.push_str("</div><div class=\"pair\">");
    let total: Vec<String> = s.hit_dice.iter().map(|(d, n)| format!("{n}{d}")).collect();
    let left: Vec<String> = s.hit_dice.iter().map(|(d, n)| format!("{}{d}", n.saturating_sub(s.hit_dice_used.get(d).copied().unwrap_or(0)))).collect();
    let _ = write!(h, "<div class=\"mini\"><div class=\"t\">Total {}</div><div class=\"big\">{}</div><div class=\"lab\">Hit Dice</div></div>", esc(&total.join(" + ")), esc(&left.join(" + ")));
    let _ = write!(
        h,
        "<div class=\"mini\"><div class=\"saves\"><div>Successes {}</div><div>Failures {}</div></div><div class=\"lab\">Death Saves</div></div>",
        dots(s.death_saves.successes.min(3)),
        dots(s.death_saves.failures.min(3))
    );
    h.push_str("</div></div>");

    h.push_str("<div class=\"box\"><table class=\"atk\"><tr><th>Name</th><th>Atk Bonus</th><th>Damage/Type</th></tr>");
    for a in &s.attacks {
        let _ = write!(h, "<tr><td>{}</td><td>{}</td><td>{} {}</td></tr>", esc(&a.name), fmt_bonus(a.bonus as i64), esc(&a.damage), esc(&a.damage_type));
    }
    for _ in s.attacks.len()..3 {
        h.push_str("<tr><td></td><td></td><td></td></tr>");
    }
    h.push_str("</table><div class=\"text\">");
    for a in s.attacks.iter().filter(|a| !a.range.trim().is_empty() || !a.properties.is_empty()) {
        let mut bits: Vec<String> = Vec::new();
        if !a.range.trim().is_empty() {
            bits.push(format!("range {}", a.range.trim()));
        }
        bits.extend(a.properties.iter().map(|p| p.replace('_', " ")));
        let _ = write!(h, "<p>{}: {}</p>", esc(&a.name), esc(&bits.join(", ")));
    }
    for b in &s.spellcasting {
        let _ = write!(h, "<p>{} spells: save DC {}, {} to hit</p>", esc(&b.class_name), b.save_dc, fmt_bonus(b.attack_bonus as i64));
    }
    h.push_str("</div><div class=\"lab\">Attacks &amp; Spellcasting</div></div>");

    let c = &s.currency;
    h.push_str("<div class=\"box grow\"><div class=\"equip\"><div>");
    for (name, n) in [("CP", c.cp), ("SP", c.sp), ("EP", c.ep), ("GP", c.gp), ("PP", c.pp)] {
        let _ = write!(h, "<div class=\"coin\"><b>{name}</b><span>{n}</span></div>");
    }
    h.push_str("</div><ul class=\"list\">");
    for i in s.inventory.iter().filter(|i| !i.hidden) {
        let mut line = if i.qty == 1 { esc(&i.name) } else { format!("{} &times;{}", esc(&i.name), i.qty) };
        if i.equipped {
            line.push_str(" <span class=\"k\">(equipped)</span>");
        }
        if i.attuned {
            line.push_str(" <span class=\"k\">(attuned)</span>");
        }
        let _ = write!(h, "<li>{line}</li>");
    }
    if !s.inventory.is_empty() {
        let _ = write!(h, "<li class=\"k\">Carrying {} / {} lb</li>", s.total_weight, s.carrying_capacity);
    }
    h.push_str("</ul></div><div class=\"lab\">Equipment</div></div></div>");

    // right: personality, ideals, bonds, flaws, features
    h.push_str("<div class=\"stack fill\"><div class=\"grey stack persona\">");
    let get = |f: fn(&Character) -> &String| ch.map(|c| paras(f(c))).unwrap_or_default();
    h.push_str(&text_box("", &get(|c| &c.personality), "Personality Traits"));
    h.push_str(&text_box("", &get(|c| &c.ideals), "Ideals"));
    h.push_str(&text_box("", &get(|c| &c.bonds), "Bonds"));
    h.push_str(&text_box("", &get(|c| &c.flaws), "Flaws"));
    h.push_str("</div>");
    let feats: String = feature_lines(s).into_iter().map(|l| format!("<li>{l}</li>")).collect();
    let _ = write!(h, "<div class=\"box grow\"><ul class=\"list\">{feats}</ul><div class=\"lab\">Features &amp; Traits</div></div>");
    h.push_str("</div></div></div>");
}

fn page_two(h: &mut String, s: &Sheet, ch: Option<&Character>) {
    h.push_str("<div class=\"page full\">");
    let speeds = std::iter::once(format!("{} ft", s.speed)).chain(s.speeds.iter().filter(|(k, _)| k.as_str() != "walk").map(|(k, v)| format!("{k} {v} ft"))).collect::<Vec<_>>().join(", ");
    header(
        h,
        &s.name,
        &[
            (s.size.clone(), "Size"),
            (s.level.to_string(), "Level"),
            (speeds, "Speed"),
            (if s.darkvision > 0 { format!("{} ft", s.darkvision) } else { String::new() }, "Darkvision"),
            (s.conditions.join(", ").replace('_', " "), "Conditions"),
            (if s.exhaustion > 0 { s.exhaustion.to_string() } else { String::new() }, "Exhaustion"),
        ],
    );
    h.push_str("<div class=\"cols2\"><div class=\"stack fill\">");
    h.push_str(&text_box("med", &ch.map(|c| paras(&c.appearance)).unwrap_or_default(), "Character Appearance"));
    h.push_str(&text_box("grow", &ch.map(|c| paras(&c.backstory)).unwrap_or_default(), "Character Backstory"));
    h.push_str("</div><div class=\"stack fill\">");
    h.push_str(&text_box("", "", "Allies &amp; Organizations"));
    let mut full = String::new();
    for x in &s.features {
        let src = if x.source.is_empty() { String::new() } else { format!(" <span class=\"src\">{}</span>", esc(&x.source)) };
        let picked = if x.chosen.is_empty() { String::new() } else { format!("<p><i>{}</i></p>", esc(&x.chosen.join(", "))) };
        let _ = write!(full, "<div class=\"feat\"><b>{}</b>{src}{picked}{}</div>", esc(&x.name), paras(&x.description));
    }
    h.push_str(&text_box("grow", &full, "Additional Features &amp; Traits"));
    let attuned: Vec<String> = s.inventory.iter().filter(|i| i.attuned && !i.hidden).map(|i| format!("<p>{} (attuned)</p>", esc(&i.name))).collect();
    h.push_str(&text_box("", &attuned.concat(), "Treasure"));
    h.push_str("</div></div></div>");
}

fn page_three(h: &mut String, s: &Sheet, ch: Option<&Character>, lib: &Library) {
    let join = |v: Vec<String>| {
        let mut seen: Vec<String> = Vec::new();
        for x in v {
            if !seen.contains(&x) {
                seen.push(x);
            }
        }
        seen.join(" / ")
    };
    h.push_str("<div class=\"page\"><div class=\"top sphead\"><div class=\"namebox\">");
    let _ = write!(h, "<div class=\"val\">{}</div><div class=\"lab\">Spellcasting Class</div></div><div class=\"meta\">", esc(&join(s.spellcasting.iter().map(|b| b.class_name.clone()).collect())));
    for (v, l) in [
        (join(s.spellcasting.iter().map(|b| b.ability.to_uppercase()).collect()), "Spellcasting Ability"),
        (join(s.spellcasting.iter().map(|b| b.save_dc.to_string()).collect()), "Spell Save DC"),
        (join(s.spellcasting.iter().map(|b| fmt_bonus(b.attack_bonus as i64)).collect()), "Spell Attack Bonus"),
    ] {
        let _ = write!(h, "<div class=\"wide\"><div class=\"big\">{}</div><div class=\"lab\">{l}</div></div>", esc(&v));
    }
    h.push_str("</div></div>");

    // the spells by level then name, and whether each is ready to cast
    let mut ids: Vec<&String> = s.spells_known.iter().chain(&s.spells_prepared).chain(&s.spells_granted).collect();
    ids.sort();
    ids.dedup();
    let prepares = s.spellcasting.iter().any(|b| b.prepared_max.is_some());
    let mut spells: Vec<(u32, String, bool)> = ids
        .into_iter()
        .map(|id| {
            let ready = !prepares || s.spells_prepared.contains(id) || s.spells_granted.contains(id);
            match lib.spells.get(id) {
                Some(sp) => (sp.level, sp.name.clone(), ready),
                None => (0, id.replace('_', " "), ready),
            }
        })
        .collect();
    spells.sort();

    let level_box = |h: &mut String, level: usize| {
        let here: Vec<&(u32, String, bool)> = spells.iter().filter(|x| x.0 as usize == level).collect();
        let _ = write!(h, "<div class=\"lvl\"><div class=\"h\"><div class=\"num\">{level}</div>");
        if level == 0 {
            h.push_str("<div class=\"lab cantrips\">Cantrips</div>");
        } else {
            let n = s.spell_slots.get(level - 1).copied().unwrap_or(0);
            let used = s.spell_slots_used.get(level - 1).copied().unwrap_or(0).min(n);
            let pact = s.pact_slots.filter(|(n, l)| *l as usize == level && *n > 0).map(|(n, _)| n);
            let pact_used = pact.map(|p| ch.map(|c| c.spells.pact_slots_used).unwrap_or(0).min(p)).unwrap_or(0);
            let total = match (n, pact) {
                (0, None) => String::new(),
                (0, Some(p)) => format!("{p} pact"),
                (n, Some(p)) => format!("{n} + {p} pact"),
                (n, None) => n.to_string(),
            };
            let spent = if total.is_empty() || used + pact_used == 0 { String::new() } else { (used + pact_used).to_string() };
            let _ = write!(h, "<div class=\"slot\"><div class=\"v\">{total}</div><div class=\"lab\">Slots Total</div></div><div class=\"slot\"><div class=\"v\">{spent}</div><div class=\"lab\">Slots Expended</div></div>");
        }
        h.push_str("</div>");
        for (_, name, ready) in &here {
            let dot = if level == 0 { String::new() } else { format!("<span class=\"dot{}\"></span>", if *ready { " on" } else { "" }) };
            let _ = write!(h, "<div class=\"sp\">{dot}{}</div>", esc(name));
        }
        for _ in here.len()..SPELL_LINES[level] {
            let dot = if level == 0 { "" } else { "<span class=\"dot\"></span>" };
            let _ = write!(h, "<div class=\"sp\">{dot}</div>");
        }
        h.push_str("</div>");
    };
    h.push_str("<div class=\"spcols\">");
    for column in [&[0usize, 1, 2][..], &[3, 4, 5], &[6, 7, 8, 9]] {
        h.push_str("<div>");
        for &level in column {
            level_box(h, level);
        }
        h.push_str("</div>");
    }
    h.push_str("</div></div>");
}

/// The character on a sheet laid out like the usual three-page 5E character
/// sheet. `ch` gives what the worked-out sheet doesn't have: personality,
/// ideals, bonds, flaws, appearance and backstory. The spell page is left
/// out for a character who casts no spells.
pub fn classic_sheet_html(s: &Sheet, ch: Option<&Character>, lib: &Library) -> String {
    let mut h = String::new();
    let _ = write!(h, "<!doctype html><html><head><meta charset=\"utf-8\"><meta name=\"viewport\" content=\"width=device-width\"><title>{} - Character Sheet</title><style>{CSS}</style></head><body>", esc(&s.name));
    page_one(&mut h, s, ch);
    page_two(&mut h, s, ch);
    if !s.spellcasting.is_empty() || !s.spells_known.is_empty() || !s.spells_granted.is_empty() {
        page_three(&mut h, s, ch, lib);
    }
    h.push_str("</body></html>");
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sheet_has_the_pdf_boxes_and_the_character_in_them() {
        let mut s = Sheet { name: "Mira <Vale>".into(), class_line: "Wizard 3".into(), ac: 13, hp_max: 17, hp_current: 12, ..Default::default() };
        let ch = Character { personality: "Curious.\n\nToo curious.".into(), bonds: "My spellbook".into(), ..Default::default() };
        let lib = Library::new();
        let html = classic_sheet_html(&s, Some(&ch), &lib);
        for label in ["Character Name", "Class &amp; Level", "Saving Throws", "Skills", "Armor Class", "Hit Point Maximum", "Death Saves", "Attacks &amp; Spellcasting", "Equipment", "Personality Traits", "Bonds", "Features &amp; Traits", "Character Backstory"] {
            assert!(html.contains(label), "no {label}");
        }
        assert!(html.contains("Mira &lt;Vale&gt;") && html.contains("Wizard 3") && html.contains("<p>Too curious.</p>"));
        assert!(!html.contains("Spellcasting Class"), "no spell page without spells");
        s.spells_known.push("magic_missile".into());
        let html = classic_sheet_html(&s, None, &lib);
        assert!(html.contains("Spellcasting Class") && html.contains("magic missile"));
        assert_eq!(html.matches("<div class=\"page").count(), 3);
    }
}
