//! Player-made characters. A player builds a character in their app (between
//! sessions) and uploads it; the server never trusts the upload and rebuilds
//! a clean character from only the choices a player is allowed to make.

use crate::api::BuilderOptions;
use crate::library::Library;
use crate::model::*;
use std::collections::BTreeMap;

/// Longest free-text field a player may upload.
const TEXT_LIMIT: usize = 4000;
/// Campaign notes grow session by session, so they may be much longer.
const NOTES_LIMIT: usize = 100_000;

/// Everything the player app needs to offer the choices: the visible species,
/// classes, subclasses, backgrounds and feats, item names for starting gear,
/// plus the rules tables.
pub fn builder_options(lib: &Library, start_level: u32) -> BuilderOptions {
    BuilderOptions {
        species: lib.species.values().filter(|s| !s.hidden).cloned().collect(),
        classes: lib.classes.values().filter(|c| !c.hidden).cloned().collect(),
        subclasses: lib.subclasses.values().filter(|c| !c.hidden).cloned().collect(),
        backgrounds: lib.backgrounds.values().filter(|b| !b.hidden).cloned().collect(),
        feats: lib.feats.values().filter(|f| !f.hidden).cloned().collect(),
        items: item_names(lib),
        rules: lib.rules.clone(),
        start_level: start_level.clamp(1, 20),
        spells: lib.spells.values().filter(|s| !s.hidden).cloned().collect(),
        item_entries: lib.items.values().filter(|i| !i.hidden).cloned().collect(),
        // only for entries players may see: a hidden entry's id stays with the DM
        settings: lib.settings.iter().filter(|((k, id), _)| *k != Kind::Creature && lib.get(*k, id).map(|e| !e.hidden()).unwrap_or(false)).map(|((k, id), s)| (format!("{}:{id}", k.folder()), s.clone())).collect(),
    }
}

/// Class options (fighting styles, invocations, metamagic, ancestries...)
/// are feats tagged `option`: they are picked through the feature that
/// offers them, never as a general feat at an ability score improvement.
pub fn is_option_feat(f: &Feat) -> bool {
    f.tags.iter().any(|t| t == "option")
}

/// A feature's `options` that offers any general feat (the variant human's
/// feat); `"feat:lucky,skilled"` offers only the feats named.
pub const ANY_FEAT: &str = "feat";

/// Whether a feature's choice (`options`) may pick `f`: a feat carrying the
/// tag, any general feat for [`ANY_FEAT`], or one of the feats listed after
/// `"feat:"`. Several tags may be given, `"skill_choice,tool_choice"`.
pub fn option_allows(options: &str, f: &Feat) -> bool {
    if f.hidden {
        return false;
    }
    if options == ANY_FEAT {
        return !is_option_feat(f);
    }
    if let Some(list) = options.strip_prefix("feat:") {
        return list.split(',').any(|id| id.trim() == f.id);
    }
    options.split(',').map(str::trim).any(|o| f.tags.iter().any(|t| t == o))
}

/// The feats a feature's choice may pick from, by name.
pub fn feature_options<'a>(lib: &'a Library, options: &str) -> Vec<&'a Feat> {
    let mut v: Vec<&Feat> = lib.feats.values().filter(|f| option_allows(options, f)).collect();
    v.sort_by_key(|f| f.name.to_lowercase());
    v
}

/// Options of the feature named `feature` that would give only proficiencies
/// (skills, tools, languages) the character already has from something else:
/// a wasted pick, which the builder shows in red and won't take. What the
/// feature's own picks give doesn't count, so a pick never blocks itself.
pub fn already_have(lib: &Library, ch: &Character, feature: &str, options: &[&Feat]) -> Vec<String> {
    let profs = |f: &Feat| -> Vec<String> { f.modifiers.iter().filter(|m| m.op == ModOp::Grant && m.target.starts_with("proficiency.")).map(|m| norm_key(&m.target)).collect() };
    if !options.iter().any(|f| !profs(f).is_empty()) {
        return Vec::new();
    }
    let mut without = ch.clone();
    without.choices.remove(feature);
    let s = crate::sheet::derive(&without, lib);
    let have = |target: &str| -> bool {
        if let Some(k) = target.strip_prefix("proficiency.skill.") {
            s.skills.iter().any(|x| x.key == k && x.proficient)
        } else if let Some(t) = target.strip_prefix("proficiency.tool.") {
            s.proficiencies.tools.iter().any(|x| norm_key(x) == t)
        } else if let Some(l) = target.strip_prefix("proficiency.language.") {
            s.proficiencies.languages.iter().any(|x| norm_key(x) == l)
        } else {
            false
        }
    };
    options.iter().filter(|f| { let p = profs(f); !p.is_empty() && p.iter().all(|t| have(t)) }).map(|f| f.id.clone()).collect()
}

fn norm_key(s: &str) -> String {
    s.trim().to_lowercase().replace([' ', '-'], "_")
}

/// The option tags of the flexible ability increase some species offer as a
/// pair of picks: "+2 to one ability" (pick 1) and "+1 to an ability" (pick
/// up to 3). Together they give +2 and +1 to two different abilities, or +1
/// to three different ones, never both.
pub const PLUS_TWO: &str = "ability_plus_two";
pub const PLUS_ONE: &str = "ability_plus_one_any";

/// The abilities the picked options raise ("str", "dex", ...).
fn raised_abilities(lib: &Library, ids: &[String]) -> Vec<String> {
    ids.iter()
        .filter_map(|id| lib.feats.get(id))
        .flat_map(|f| f.modifiers.iter().filter_map(|m| m.target.strip_prefix("ability.").map(|a| a.to_string())))
        .collect()
}

/// For a feature that offers picks: how many it allows now, and how many
/// more it needs, given what the character has chosen. A plain feature
/// allows its own number and needs all of them. The +2 and +1 of a species'
/// flexible ability increase (same source) depend on each other: with a +2
/// picked the +1 allows and needs one; with two or more +1s the +2 allows
/// none; the +2 itself is never needed, as three +1s can stand for it.
pub fn pick_limit(features: &[crate::sheet::FeatureLine], choices: &BTreeMap<String, Vec<String>>, f: &crate::sheet::FeatureLine) -> (u32, u32) {
    let count = |name: &str| choices.get(name).map(|v| v.len() as u32).unwrap_or(0);
    let partner = |tag: &str| features.iter().find(|o| o.options == tag && o.source == f.source && o.picks > 0);
    let picked = count(&f.name);
    if f.options == PLUS_TWO {
        if let Some(one) = partner(PLUS_ONE) {
            let limit = if count(&one.name) >= 2 { 0 } else { f.picks.min(1) };
            return (limit, 0);
        }
    } else if f.options == PLUS_ONE {
        if let Some(two) = partner(PLUS_TWO) {
            let limit = if count(&two.name) > 0 { 1 } else { f.picks };
            return (limit, limit.saturating_sub(picked));
        }
    }
    (f.picks, f.picks.saturating_sub(picked))
}

/// Options of a feature that are closed off by what else is chosen: a +1
/// to the ability the paired +2 already raises (and the other way round).
pub fn blocked_options(lib: &Library, features: &[crate::sheet::FeatureLine], choices: &BTreeMap<String, Vec<String>>, f: &crate::sheet::FeatureLine) -> Vec<String> {
    let other = match f.options.as_str() {
        PLUS_TWO => PLUS_ONE,
        PLUS_ONE => PLUS_TWO,
        _ => return Vec::new(),
    };
    let Some(p) = features.iter().find(|o| o.options == other && o.source == f.source) else { return Vec::new() };
    let taken = raised_abilities(lib, choices.get(&p.name).map(|v| v.as_slice()).unwrap_or(&[]));
    feature_options(lib, &f.options).into_iter().filter(|o| raised_abilities(lib, std::slice::from_ref(&o.id)).iter().any(|a| taken.contains(a))).map(|o| o.id.clone()).collect()
}

/// "a subclass", "an Arcane Tradition".
pub fn a_or_an(word: &str) -> String {
    let vowel = word.trim_start().chars().next().map(|c| "aeiouAEIOU".contains(c)).unwrap_or(false);
    format!("{} {word}", if vowel { "an" } else { "a" })
}

/// Skills a character has without a class pick, (skill key, where from):
/// the background's, then any a race trait, feature, option or feat grants.
pub fn granted_skills(lib: &Library, ch: &Character, sheet: &crate::sheet::Sheet) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    if let Some(bg) = lib.backgrounds.get(&ch.background) {
        for k in &bg.skill_proficiencies {
            let k = k.trim().to_lowercase().replace([' ', '-'], "_");
            if !out.iter().any(|(x, _)| *x == k) {
                out.push((k, bg.name.clone()));
            }
        }
    }
    for t in sheet.trace.iter().filter(|t| t.applied && t.op == "grant") {
        if let Some(k) = t.target.strip_prefix("proficiency.skill.") {
            if !out.iter().any(|(x, _)| x == k) {
                // a pick's line names the skill: "Skilled: Arcana" is from Skilled
                let name = lib.rules.skill(k).map(|s| s.name.clone()).unwrap_or_default();
                let from = match t.source.rsplit_once(": ") {
                    Some((head, tail)) if !name.is_empty() && tail.eq_ignore_ascii_case(&name) => head.to_string(),
                    _ => t.source.clone(),
                };
                out.push((k.to_string(), from));
            }
        }
    }
    out
}

/// The spells a feature's spell choice lets the player pick, by name.
pub fn spell_choice_options<'a>(lib: &'a Library, choice: &SpellChoice) -> Vec<&'a Spell> {
    let mut v: Vec<&Spell> = lib.spells.values().filter(|s| choice.allows(s)).collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

/// The character text field a background suggestion table fills.
pub fn suggestion_field<'a>(ch: &'a mut Character, fills: &str) -> Option<&'a mut String> {
    Some(match fills {
        "personality" => &mut ch.personality,
        "ideals" => &mut ch.ideals,
        "bonds" => &mut ch.bonds,
        "flaws" => &mut ch.flaws,
        "backstory" => &mut ch.backstory,
        "notes" => &mut ch.notes,
        _ => return None,
    })
}

/// A background list whose pick is kept in `Character.background_picks`
/// under the list's name instead of in a text field: the ones meant for the
/// backstory (a criminal's specialty, an outlander's origin), so the player
/// can write a backstory without losing the pick.
pub fn kept_apart(fills: &str) -> bool {
    fills == "backstory"
}

/// Friendly name of a suggestion target field.
pub fn suggestion_field_label(fills: &str) -> &'static str {
    match fills {
        "personality" => "Personality",
        "ideals" => "Ideals",
        "bonds" => "Bonds",
        "flaws" => "Flaws",
        "backstory" => "Backstory",
        "notes" => "Notes",
        _ => "",
    }
}

/// True when the field already holds this suggestion (one per line).
pub fn has_suggestion(ch: &Character, fills: &str, line: &str) -> bool {
    let mut c = ch.clone();
    suggestion_field(&mut c, fills).map(|f| f.lines().any(|l| l.trim() == line.trim())).unwrap_or(false)
}

/// Add a suggestion to its field on a new line, or take it out again if
/// it's already there.
pub fn toggle_suggestion(ch: &mut Character, fills: &str, line: &str) {
    let Some(field) = suggestion_field(ch, fills) else { return };
    let line = line.trim();
    if field.lines().any(|l| l.trim() == line) {
        *field = field.lines().filter(|l| l.trim() != line).collect::<Vec<_>>().join("\n");
    } else {
        if !field.trim().is_empty() {
            field.push('\n');
        }
        field.push_str(line);
    }
}

/// One pick per suggestion table: put `line` in the field in place of any
/// other line from the same table (`options`, plus `also`, such as the
/// player's own text for it), or take it out if it is the one there now.
/// Whatever else the field holds stays.
pub fn pick_suggestion(ch: &mut Character, fills: &str, options: &[String], also: &[&str], line: &str) {
    let Some(field) = suggestion_field(ch, fills) else { return };
    let line = line.trim();
    let was_on = field.lines().any(|l| l.trim() == line);
    let ours = |l: &str| {
        let l = l.trim();
        !l.is_empty() && (options.iter().any(|o| o.trim() == l) || also.iter().any(|o| o.trim() == l))
    };
    let mut kept: Vec<&str> = field.lines().filter(|l| !ours(l) && l.trim() != line).collect();
    if !was_on && !line.is_empty() {
        kept.push(line);
    }
    *field = kept.join("\n");
}

/// The line of this table the field holds now, if any.
pub fn picked_suggestion<'a>(ch: &Character, fills: &str, options: &'a [String]) -> Option<&'a String> {
    options.iter().find(|o| has_suggestion(ch, fills, o))
}

/// A starting-equipment entry that names a kind of weapon rather than one
/// weapon ("a martial weapon", "two simple melee weapons"): the player picks
/// which one. Its words as the content has them (also the free-text item's
/// name until picked), and the category and kind a pick must have.
#[derive(Debug, Clone, PartialEq)]
pub struct WeaponSlot {
    pub text: String,
    /// `simple` or `martial`; `None` for any.
    pub category: Option<String>,
    /// `melee` or `ranged`; `None` for either.
    pub kind: Option<String>,
}

impl WeaponSlot {
    /// "a martial weapon", "a simple melee weapon", "a weapon".
    pub fn describe(&self) -> String {
        let words: Vec<&str> = [self.category.as_deref(), self.kind.as_deref(), Some("weapon")].into_iter().flatten().collect();
        a_or_an(&words.join(" "))
    }

    /// Whether a library item is a weapon this entry allows.
    pub fn fits(&self, item: &Item) -> bool {
        let Some(w) = &item.weapon else { return false };
        !item.hidden && self.category.as_ref().map(|c| w.category.eq_ignore_ascii_case(c)).unwrap_or(true) && self.kind.as_ref().map(|k| w.kind.eq_ignore_ascii_case(k)).unwrap_or(true)
    }
}

/// The words of a free-text starting item as a kind of weapon, if they are one.
pub fn weapon_slot(text: &str) -> Option<WeaponSlot> {
    let t = text.trim().to_lowercase();
    if !t.contains("weapon") {
        return None;
    }
    let category = ["martial", "simple"].into_iter().find(|c| t.contains(c)).map(String::from);
    let kind = ["melee", "ranged"].into_iter().find(|k| t.contains(k)).map(String::from);
    Some(WeaponSlot { text: text.trim().to_string(), category, kind })
}

/// One slot per weapon the player picks for the chosen starting equipment,
/// in order ("two martial weapons" is two slots).
pub fn weapon_slots(lines: &[String], choices: &[usize], items: &BTreeMap<String, String>) -> Vec<WeaponSlot> {
    let mut out = Vec::new();
    for (i, line) in lines.iter().enumerate() {
        let options = gear_options(line, items);
        let Some(opt) = options.get(choices.get(i).copied().unwrap_or(0)).or(options.first()) else { continue };
        for g in opt.items.iter().filter(|g| g.item.is_none() && g.coins.is_none()) {
            if let Some(slot) = weapon_slot(&g.text) {
                out.extend((0..g.qty.max(1)).map(|_| slot.clone()));
            }
        }
    }
    out
}

/// The weapons a slot allows, by name.
pub fn weapon_options<'a>(lib: &'a Library, slot: &WeaponSlot) -> Vec<&'a Item> {
    let mut v: Vec<&Item> = lib.items.values().filter(|i| slot.fits(i)).collect();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

/// Put the weapons the player picked (one id per slot, blank = not picked)
/// in place of the words they stand for: "martial weapon" becomes a
/// longsword. A pick that isn't that kind of weapon is refused.
pub fn swap_in_weapons(lib: &Library, inv: &mut Vec<InventoryItem>, slots: &[WeaponSlot], picks: &[String]) -> Result<(), String> {
    for (slot, id) in slots.iter().zip(picks).filter(|(_, id)| !id.trim().is_empty()) {
        let item = lib.items.get(id.trim()).filter(|i| slot.fits(i)).ok_or_else(|| format!("'{id}' is not {}", slot.describe()))?;
        if let Some(n) = inv.iter().position(|x| x.custom && x.item == slot.text) {
            if inv[n].qty <= 1 {
                inv.remove(n);
            } else {
                inv[n].qty -= 1;
            }
        }
        match inv.iter_mut().find(|x| !x.custom && x.item == item.id) {
            Some(have) => have.qty += 1,
            None => inv.push(InventoryItem { item: item.id.clone(), qty: 1, ..Default::default() }),
        }
    }
    Ok(())
}

/// Starting equipment comes ready to use: from `from` on in the inventory,
/// every weapon is equipped, and the first body armor and the first shield
/// unless the character already wears one. Packs, tools and free-text items
/// are left as they are.
pub fn equip_starting_gear(lib: &Library, inv: &mut [InventoryItem], from: usize) {
    let worn = |inv: &[InventoryItem], shield: bool| {
        inv.iter().any(|i| i.equipped && !i.custom && lib.items.get(&i.item).and_then(|x| x.armor.as_ref()).map(|a| (a.category == "shield") == shield).unwrap_or(false))
    };
    for n in from..inv.len() {
        if inv[n].custom {
            continue;
        }
        let Some(item) = lib.items.get(&inv[n].item) else { continue };
        let equip = if item.weapon.is_some() {
            true
        } else if let Some(a) = &item.armor {
            !worn(inv, a.category == "shield")
        } else {
            false
        };
        if equip {
            inv[n].equipped = true;
        }
    }
}

/// Visible items, id -> name.
pub fn item_names(lib: &Library) -> BTreeMap<String, String> {
    lib.items.values().filter(|i| !i.hidden).map(|i| (i.id.clone(), i.name.clone())).collect()
}

/// The reverse of [`builder_options`]: a small library good enough to derive
/// a preview sheet on the player's device.
pub fn library_from_options(o: &BuilderOptions) -> Library {
    let mut lib = Library::new();
    lib.rules = o.rules.clone();
    for s in &o.species {
        lib.insert(Entry::Species(s.clone()), None);
    }
    for c in &o.classes {
        lib.insert(Entry::Class(c.clone()), None);
    }
    for c in &o.subclasses {
        lib.insert(Entry::Subclass(c.clone()), None);
    }
    for b in &o.backgrounds {
        lib.insert(Entry::Background(b.clone()), None);
    }
    for f in &o.feats {
        lib.insert(Entry::Feat(f.clone()), None);
    }
    for s in &o.spells {
        lib.insert(Entry::Spell(s.clone()), None);
    }
    for i in &o.item_entries {
        lib.insert(Entry::Item(i.clone()), None);
    }
    for (key, s) in &o.settings {
        if let Some((kind, id)) = key.split_once(':').and_then(|(k, id)| Kind::from_folder(k).map(|k| (k, id))) {
            lib.settings.insert((kind, id.to_string()), s.clone());
        }
    }
    lib
}

fn clean_text(s: &str, limit: usize) -> String {
    s.trim().chars().filter(|c| !c.is_control() || *c == '\n').take(limit).collect()
}

/// Skills a class lets a new character choose from (every skill when the
/// class does not restrict them).
pub fn skill_options(class: &Class, rules: &Rules) -> Vec<String> {
    if class.skill_choices.from.is_empty() {
        rules.skills.iter().map(|s| s.key.clone()).collect()
    } else {
        class.skill_choices.from.clone()
    }
}

fn same_numbers(a: &[i32], b: &[i32]) -> bool {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    a.sort();
    b.sort();
    a == b
}

/// Languages a race and background give outright: (language, where from).
pub fn fixed_languages(species: Option<&Species>, background: Option<&Background>) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = Vec::new();
    for (langs, from) in [species.map(|s| (&s.languages, &s.name)), background.map(|b| (&b.languages, &b.name))].into_iter().flatten() {
        for l in langs {
            if !out.iter().any(|(x, _)| x.eq_ignore_ascii_case(l)) {
                out.push((l.clone(), from.clone()));
            }
        }
    }
    out
}

/// One entry per language the player may choose, naming what gives it:
/// the race's extra languages (its `language_choices`, or an "Extra
/// Language" trait in older content), then the background's.
pub fn language_slots(species: Option<&Species>, background: Option<&Background>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(s) = species {
        let n = if s.language_choices > 0 { s.language_choices } else { s.traits.iter().filter(|t| t.name.trim().eq_ignore_ascii_case("extra language")).count() as u32 };
        out.extend((0..n).map(|_| s.name.clone()));
    }
    if let Some(b) = background {
        out.extend((0..b.language_choices).map(|_| b.name.clone()));
    }
    out
}

/// The languages a player picked, checked: each one the campaign knows
/// (spelled its way), none they already speak, no more than they may pick.
/// Blank picks (not chosen yet) are skipped.
pub fn chosen_languages(rules: &Rules, species: Option<&Species>, background: Option<&Background>, picked: &[String]) -> Result<Vec<String>, String> {
    let fixed = fixed_languages(species, background);
    let room = language_slots(species, background).len();
    let mut out: Vec<String> = Vec::new();
    for l in picked.iter().map(|l| l.trim()).filter(|l| !l.is_empty()) {
        let known = rules.languages.iter().find(|x| x.eq_ignore_ascii_case(l)).ok_or_else(|| format!("'{l}' is not a language you can pick"))?;
        if fixed.iter().any(|(x, _)| x.eq_ignore_ascii_case(known)) || out.contains(known) {
            return Err(format!("you already speak {known}"));
        }
        out.push(known.clone());
    }
    if out.len() > room {
        return Err(format!("you may choose {room} language(s)"));
    }
    Ok(out)
}

/// A tool proficiency the player chooses: what gives it, a short label
/// ("a musical instrument") and the tools it may be.
#[derive(Debug, Clone, PartialEq)]
pub struct ToolSlot {
    pub from: String,
    pub label: String,
    pub options: Vec<String>,
}

/// How a line of tool proficiencies reads: a tool given outright (spelled
/// the campaign's way when it knows it), or a number of picks from a group
/// ("three musical instruments of your choice", "one type of artisan's
/// tools or one musical instrument") or from a list ("one of smith's tools,
/// brewer's supplies or mason's tools").
pub enum ToolLine {
    Fixed(String),
    Choice { count: u32, label: String, options: Vec<String> },
}

/// "a, b or c".
fn or_list(items: &[String]) -> String {
    match items.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        _ => items.join(""),
    }
}

pub fn read_tool_line(rules: &Rules, text: &str) -> ToolLine {
    let t = text.trim().to_lowercase().replace('’', "'");
    let first = t.split_whitespace().next().unwrap_or("");
    let count = match first {
        "one" | "a" | "an" | "any" => 1,
        "two" => 2,
        "three" => 3,
        "four" => 4,
        _ => 0,
    };
    if count > 0 || t.contains("of your choice") {
        let count = count.max(1);
        let mut groups: Vec<(&str, &str)> = Vec::new();
        for (word, group, label) in [("artisan", "artisan", "artisan's tools"), ("instrument", "instrument", "a musical instrument"), ("gaming", "gaming", "a gaming set")] {
            if t.contains(word) {
                groups.push((group, label));
            }
        }
        let options: Vec<String> = if groups.is_empty() {
            // a list of named tools
            rules.tools.iter().filter(|x| t.contains(&x.name.to_lowercase())).map(|x| x.name.clone()).collect()
        } else {
            rules.tools.iter().filter(|x| groups.iter().any(|(g, _)| *g == x.group)).map(|x| x.name.clone()).collect()
        };
        if !options.is_empty() {
            let label = if groups.is_empty() { or_list(&options) } else { groups.iter().map(|(_, l)| *l).collect::<Vec<_>>().join(" or ") };
            return ToolLine::Choice { count, label, options };
        }
    }
    let known = rules.tools.iter().find(|x| x.name.to_lowercase() == t).map(|x| x.name.clone());
    ToolLine::Fixed(known.unwrap_or_else(|| text.trim().to_string()))
}

/// Tools a race, class and background give outright, (tool, where from),
/// and one slot per tool the player chooses, in that order.
pub fn tool_grants(rules: &Rules, species: Option<&Species>, class: Option<&Class>, background: Option<&Background>) -> (Vec<(String, String)>, Vec<ToolSlot>) {
    tool_grants_with(rules, species, class, None, background)
}

/// [`tool_grants`] for a multiclassed character: the second class adds only
/// the tools multiclassing into it gives (a rogue's thieves' tools), after
/// the others, so the picks of a single-class draft keep their places.
pub fn tool_grants_with(rules: &Rules, species: Option<&Species>, class: Option<&Class>, second: Option<&Class>, background: Option<&Background>) -> (Vec<(String, String)>, Vec<ToolSlot>) {
    let mut fixed: Vec<(String, String)> = Vec::new();
    let mut slots: Vec<ToolSlot> = Vec::new();
    // older content keeps a race's tool in a "Tool Proficiency" trait:
    // "...one artisan's tool of your choice: smith's tools, brewer's supplies or mason's tools."
    let from_traits: Vec<String> = species
        .filter(|s| s.tool_proficiencies.is_empty())
        .map(|s| {
            s.traits
                .iter()
                .filter(|t| t.name.to_lowercase().contains("tool proficiency"))
                .filter_map(|t| t.description.split_once(':').map(|(_, list)| format!("one of {}", list.trim().trim_end_matches('.'))))
                .collect()
        })
        .unwrap_or_default();
    let species_tools = species.map(|s| if s.tool_proficiencies.is_empty() { &from_traits } else { &s.tool_proficiencies });
    let sources = [
        species.zip(species_tools).map(|(s, t)| (t, &s.name)),
        class.map(|c| (&c.tool_proficiencies, &c.name)),
        background.map(|b| (&b.tool_proficiencies, &b.name)),
        second.map(|c| (&c.multiclass.tools, &c.name)),
    ];
    for (lines, from) in sources.into_iter().flatten() {
        for line in lines {
            match read_tool_line(rules, line) {
                ToolLine::Fixed(name) => {
                    if !fixed.iter().any(|(x, _)| x.eq_ignore_ascii_case(&name)) {
                        fixed.push((name, from.clone()));
                    }
                }
                ToolLine::Choice { count, label, options } => {
                    for _ in 0..count {
                        slots.push(ToolSlot { from: from.clone(), label: label.clone(), options: options.clone() });
                    }
                }
            }
        }
    }
    (fixed, slots)
}

/// The tools a player picked, one per slot in order, checked: each one the
/// slot allows, not one they already have, none twice. Blank picks (not
/// chosen yet) are skipped.
pub fn chosen_tools(rules: &Rules, species: Option<&Species>, class: Option<&Class>, second: Option<&Class>, background: Option<&Background>, picked: &[String]) -> Result<Vec<String>, String> {
    let (fixed, slots) = tool_grants_with(rules, species, class, second, background);
    if picked.len() > slots.len() && picked.iter().skip(slots.len()).any(|p| !p.trim().is_empty()) {
        return Err(format!("you may choose {} tool(s)", slots.len()));
    }
    let mut out: Vec<String> = Vec::new();
    for (slot, p) in slots.iter().zip(picked) {
        let p = p.trim();
        if p.is_empty() {
            continue;
        }
        let tool = slot.options.iter().find(|o| o.eq_ignore_ascii_case(p)).ok_or_else(|| format!("'{p}' isn't one of {} (from {})", slot.label, slot.from))?;
        if fixed.iter().any(|(x, _)| x.eq_ignore_ascii_case(tool)) || out.contains(tool) {
            return Err(format!("you already have {tool}"));
        }
        out.push(tool.clone());
    }
    Ok(out)
}

/// The hit die result a level gives when nothing was rolled or entered:
/// half the die, plus one (d8: 5).
pub fn hit_die_average(die: u32) -> u32 {
    die / 2 + 1
}

/// A hit point roll for one level after the first: never below the average.
pub fn roll_level_hit_points(die: u32, rng: &mut crate::Rng) -> u32 {
    rng.roll_die(die.max(1)).max(hit_die_average(die))
}

/// The per-level hit die results a player sent, checked: one entry per
/// level up to `level` (index 0 is 1st level, which always takes the whole
/// die), each from the average to the die (anything lower counts as the
/// average). Empty (every level at the average) stays
/// empty; a missing level takes the average.
pub fn level_hit_points(class: &Class, level: u32, sent: &[u32]) -> Result<Vec<u32>, String> {
    let die = class.hit_die.max(1);
    if sent.iter().skip(1).all(|r| *r == 0) || level <= 1 {
        return Ok(Vec::new());
    }
    let mut out = vec![die];
    for lvl in 1..level as usize {
        let r = sent.get(lvl).copied().unwrap_or(0);
        // never under the average (0 means the average)
        let r = r.max(hit_die_average(die));
        if r > die {
            return Err(format!("hit points for level {}: 1 to {} on a d{die}", lvl + 1, die));
        }
        out.push(r);
    }
    Ok(out)
}

/// [`level_hit_points`] for a class taken later (multiclassing): every level,
/// its first too, is the average or a number from the average to the die.
/// Empty (all averages) stays empty.
pub fn later_class_hit_points(class: &Class, level: u32, sent: &[u32]) -> Result<Vec<u32>, String> {
    let die = class.hit_die.max(1);
    if sent.iter().all(|r| *r == 0) {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for lvl in 0..level as usize {
        let r = sent.get(lvl).copied().unwrap_or(0).max(hit_die_average(die));
        if r > die {
            return Err(format!("{} hit points for its level {}: up to {die} on a d{die}", class.name, lvl + 1));
        }
        out.push(r);
    }
    Ok(out)
}

/// Lowest and highest base score a player may set with the standard array.
pub const SCORE_MIN: i32 = 3;
pub const SCORE_MAX: i32 = 20;

/// Check the ability scores against the chosen method. `rolled` is the set
/// the server rolled for this device (empty = not rolled yet). `Ok` or a
/// sentence the player can act on.
pub fn check_abilities(a: &Abilities, method: &str, rules: &Rules, rolled: &[i32]) -> Result<(), String> {
    let scores: Vec<i32> = a.iter().map(|(_, v)| v).collect();
    match method {
        // starts from the standard array; each score may then be set freely
        "standard_array" => {
            if scores.iter().any(|s| !(SCORE_MIN..=SCORE_MAX).contains(s)) {
                return Err(format!("scores must be {SCORE_MIN} to {SCORE_MAX}"));
            }
        }
        "point_buy" => {
            let pb = &rules.point_buy;
            if scores.iter().any(|s| *s < pb.min || *s > pb.max) {
                return Err(format!("point-buy scores must be {} to {}", pb.min, pb.max));
            }
            match rules.point_buy_cost(&scores) {
                Some(cost) if cost <= pb.budget => {}
                Some(cost) => return Err(format!("that costs {cost} points; the budget is {}", pb.budget)),
                None => return Err("those scores are not on the point-buy table".into()),
            }
        }
        "rolled" => {
            if rolled.len() != 6 {
                return Err("roll your scores first (the DM's server rolls them)".into());
            }
            if !same_numbers(&scores, rolled) {
                return Err(format!("use each of your rolls {rolled:?} exactly once"));
            }
        }
        _ => return Err("pick standard array, point buy or rolled".into()),
    }
    Ok(())
}

/// The levels (up to `level`) at which this class improves an ability or takes a feat.
pub fn improvement_levels(class: &Class, level: u32) -> Vec<u32> {
    let mut v: Vec<u32> = class.asi_levels.iter().copied().filter(|l| *l <= level).collect();
    v.sort();
    v.dedup();
    v
}

/// Why these ability scores don't meet a class's multiclass prerequisite
/// ("Strength 13 or Dexterity 13", "Dexterity 13 and Wisdom 13"), or `None`
/// when they do (or the class has none). Under the SRD a character needs the
/// prerequisite of their current class and of the new one.
pub fn multiclass_failure(class: &Class, scores: &Abilities) -> Option<String> {
    let text = class.multiclass_prerequisite.trim();
    if text.is_empty() {
        return None;
    }
    // the same reading of the text as the DM's rules check
    let mut env = crate::expr::Env::new();
    for k in ABILITY_KEYS {
        env.set(k, scores.get(k).unwrap_or(0) as f64);
    }
    match crate::expr::eval_cond(&crate::requirements::multiclass_formula(text), &env) {
        Ok(false) => Some(format!("{} needs {text} to multiclass", class.name)),
        _ => None,
    }
}

/// Skills a class lets a character choose, and how many: all of its skill
/// choices as the first class, its multiclass ones (if any) otherwise.
pub fn class_skill_picks(class: &Class, first: bool, rules: &Rules) -> (usize, Vec<String>) {
    let n = if first { class.skill_choices.count } else { class.multiclass.skills };
    (n as usize, skill_options(class, rules))
}

/// Whether skill picks can be shared out between the classes' choices:
/// each pick from a class that may choose it, no class over its count.
pub fn skills_fit(picks: &[String], classes: &[(usize, Vec<String>)]) -> bool {
    // a small matching: try each pick against the classes with room left
    fn place(i: usize, picks: &[String], classes: &[(usize, Vec<String>)], room: &mut Vec<usize>) -> bool {
        if i == picks.len() {
            return true;
        }
        for c in 0..classes.len() {
            if room[c] > 0 && classes[c].1.contains(&picks[i]) {
                room[c] -= 1;
                if place(i + 1, picks, classes, room) {
                    return true;
                }
                room[c] += 1;
            }
        }
        false
    }
    let mut room: Vec<usize> = classes.iter().map(|(n, _)| *n).collect();
    place(0, picks, classes, &mut room)
}

/// Subclasses a character of this class and level must choose from (empty
/// when the class has not reached its subclass level, or has none).
pub fn subclass_options<'a>(class: &Class, level: u32, all: impl Iterator<Item = &'a Subclass>) -> Vec<&'a Subclass> {
    if class.subclass_level == 0 || level < class.subclass_level {
        return Vec::new();
    }
    all.filter(|s| s.class == class.id && !s.hidden).collect()
}

// ---------------------------------------------------------------- gear

/// One thing in a starting-equipment option.
#[derive(Debug, Clone, PartialEq)]
pub struct GearItem {
    /// The words from the content file, without the quantity.
    pub text: String,
    /// Library item id when the words name a known item.
    pub item: Option<String>,
    pub qty: u32,
    /// Set (to `gp`, `sp`...) when this is money rather than an item.
    pub coins: Option<String>,
}

/// One way to take a line of starting equipment ("chain mail" *or* "leather armor + longbow").
#[derive(Debug, Clone, PartialEq)]
pub struct GearOption {
    pub label: String,
    pub items: Vec<GearItem>,
}

/// Starting-equipment lines for a class and background, in a fixed order.
pub fn gear_lines(class: &Class, background: Option<&Background>) -> Vec<String> {
    let mut v = class.starting_equipment.clone();
    if let Some(b) = background {
        v.extend(b.starting_equipment.iter().cloned());
    }
    v
}

fn split_all(parts: Vec<String>, sep: &str) -> Vec<String> {
    parts.iter().flat_map(|p| p.split(sep).map(|s| s.trim().to_string()).collect::<Vec<_>>()).filter(|s| !s.is_empty()).collect()
}

fn resolve_item(text: &str, items: &BTreeMap<String, String>) -> Option<String> {
    let lower = text.trim().to_lowercase();
    let slug = Character::slug(&lower);
    let hit = |l: &str, s: &str| items.iter().find(|(id, name)| id.as_str() == s || name.to_lowercase() == l).map(|(id, _)| id.clone());
    hit(&lower, &slug).or_else(|| {
        let (l, s) = (lower.strip_suffix('s')?, slug.strip_suffix('s').unwrap_or(&slug));
        hit(l, s)
    })
}

fn gear_item(text: &str, items: &BTreeMap<String, String>) -> GearItem {
    let text = text.trim().trim_matches(',').trim();
    let text = text.strip_prefix("and ").unwrap_or(text).trim();
    let (first, rest) = text.split_once(' ').unwrap_or((text, ""));
    let words = [("a", 1), ("an", 1), ("one", 1), ("two", 2), ("three", 3), ("four", 4), ("five", 5), ("six", 6), ("ten", 10), ("twenty", 20)];
    let qty = first.parse::<u32>().ok().or_else(|| words.iter().find(|(w, _)| *w == first.to_lowercase()).map(|(_, n)| *n));
    let (qty, name) = match qty {
        Some(n) if !rest.trim().is_empty() => (n.clamp(1, 9999), rest.trim()),
        _ => (1, text),
    };
    let coin = name.to_lowercase();
    if first.parse::<u32>().is_ok() && ["cp", "sp", "ep", "gp", "pp"].contains(&coin.as_str()) {
        return GearItem { text: name.to_string(), item: None, qty, coins: Some(coin) };
    }
    // "two handaxes" is two of an item; "two martial weapons" stays words for the DM to settle
    match resolve_item(name, items) {
        Some(id) => GearItem { text: name.to_string(), item: Some(id), qty, coins: None },
        None => match resolve_item(text, items) {
            Some(id) => GearItem { text: text.to_string(), item: Some(id), qty: 1, coins: None },
            None => GearItem { text: name.to_string(), item: None, qty, coins: None },
        },
    }
}

/// One starting-equipment option in words, library ids turned into item
/// names: "2 Handaxe + Explorer's Pack".
pub fn gear_option_text(o: &GearOption, items: &BTreeMap<String, String>) -> String {
    o.items
        .iter()
        .map(|g| {
            let name = g.item.as_ref().and_then(|id| items.get(id)).cloned().unwrap_or_else(|| g.text.clone());
            if g.qty > 1 || g.coins.is_some() {
                format!("{} {name}", g.qty)
            } else {
                name
            }
        })
        .collect::<Vec<_>>()
        .join(" + ")
}

/// The ways one starting-equipment line can be taken. Options are separated
/// by "or"; the things inside an option by "+", "and" or commas. Words that
/// name a library item (by id or name) become that item, anything else is
/// kept as a free-text item for the DM to settle.
pub fn gear_options(line: &str, items: &BTreeMap<String, String>) -> Vec<GearOption> {
    // "A, B or C" is a three-way choice; without an "or" the commas list things you get together
    let choice = line.contains(" or ");
    let mut options = vec![line.replace(", or ", " or ")];
    if choice {
        options = split_all(split_all(options, " or "), ", ");
    }
    let seps: &[&str] = if choice { &[" + ", " and "] } else { &[" + ", " and ", ", "] };
    options
        .into_iter()
        .map(|label| {
            let mut parts = vec![label.clone()];
            for sep in seps {
                parts = split_all(parts, sep);
            }
            GearOption { items: parts.iter().map(|p| gear_item(p, items)).collect(), label }
        })
        .collect()
}

/// Build the starting inventory and money. `choices[i]` picks the option of
/// line `i` (missing or out of range = the first).
pub fn starting_gear(lines: &[String], choices: &[usize], items: &BTreeMap<String, String>) -> (Vec<InventoryItem>, Currency) {
    let mut inv: Vec<InventoryItem> = Vec::new();
    let mut money = Currency::default();
    for (i, line) in lines.iter().enumerate() {
        let options = gear_options(line, items);
        let Some(opt) = options.get(choices.get(i).copied().unwrap_or(0)).or(options.first()) else { continue };
        for g in &opt.items {
            if let Some(c) = &g.coins {
                match c.as_str() {
                    "cp" => money.cp += g.qty,
                    "sp" => money.sp += g.qty,
                    "ep" => money.ep += g.qty,
                    "pp" => money.pp += g.qty,
                    _ => money.gp += g.qty,
                }
                continue;
            }
            let (key, custom) = match &g.item {
                Some(id) => (id.clone(), false),
                None => (g.text.clone(), true),
            };
            if let Some(have) = inv.iter_mut().find(|x| x.item == key && x.custom == custom) {
                have.qty += g.qty;
            } else {
                inv.push(InventoryItem { item: key, name: if custom { g.text.clone() } else { String::new() }, qty: g.qty, custom, ..Default::default() });
            }
        }
    }
    (inv, money)
}

// ---------------------------------------------------------------- upload

/// What the server knows about an upload besides the character itself.
#[derive(Debug, Clone, Default)]
pub struct UploadContext<'a> {
    /// The campaign's default level, used when the upload names none.
    pub start_level: u32,
    /// Ability scores the server rolled for this device (empty = none).
    pub rolled: &'a [i32],
    /// Starting-equipment choice per line, see [`starting_gear`].
    pub gear: &'a [usize],
    /// The weapon picked for each "a martial weapon" in that equipment, see
    /// [`weapon_slots`] (blank = not picked: it stays as words).
    pub weapons: &'a [String],
    /// Id of the character this upload replaces; its id may be reused.
    pub replacing: Option<&'a str>,
}

/// Turn a player's upload into a character the campaign can accept: the
/// level the player picked (1 to 20, or the campaign's default), known species / class / subclass / background,
/// legal ability scores, skills and improvements, gear from the class's own
/// starting equipment, and nothing a player may not grant themselves
/// (modifiers, extra items, XP, DM notes). The id is unique in `campaign`.
pub fn prepare_player_character(lib: &Library, campaign: &Campaign, player: &str, up: &Character, cx: &UploadContext) -> Result<Character, String> {
    // one class, or several (multiclassing): each one known, at least 1st level
    let ups: Vec<&ClassLevel> = up.classes.iter().filter(|c| !c.class.is_empty()).collect();
    let name = clean_text(&up.name, 60).replace('\n', " ");
    if name.is_empty() {
        return Err("give your character a name".into());
    }
    let species = lib.species.get(&up.species).filter(|s| !s.hidden).ok_or("pick a race")?;
    if ups.is_empty() {
        return Err("pick a class".into());
    }
    let mut classes: Vec<&Class> = Vec::new();
    for u in &ups {
        let c = lib.classes.get(&u.class).filter(|c| !c.hidden).ok_or("pick a class")?;
        if classes.iter().any(|x| x.id == c.id) {
            return Err(format!("{} is chosen twice", c.name));
        }
        classes.push(c);
    }
    let class = classes[0];
    // a single class takes the level the player picked (or the campaign's); classes share it out
    let class_levels: Vec<u32> = if ups.len() == 1 {
        vec![ups[0].level.max(0)].into_iter().map(|l| if l == 0 { cx.start_level } else { l }).map(|l| l.clamp(1, 20)).collect()
    } else {
        ups.iter().map(|u| u.level).collect()
    };
    if class_levels.iter().any(|l| *l == 0) {
        return Err("each class needs at least one level".into());
    }
    let level: u32 = class_levels.iter().sum();
    if level > 20 {
        return Err("a character can't go past 20th level".into());
    }
    let background = if up.background.is_empty() { None } else { Some(lib.backgrounds.get(&up.background).filter(|b| !b.hidden).ok_or("that background is not available")?) };
    check_abilities(&up.base_abilities, &up.ability_method, &lib.rules, cx.rolled)?;

    let mut subclasses: Vec<Option<String>> = Vec::new();
    for (i, c) in classes.iter().enumerate() {
        let subs = subclass_options(c, class_levels[i], lib.subclasses.values());
        subclasses.push(if subs.is_empty() {
            None
        } else {
            let want = ups[i].subclass.clone().unwrap_or_default();
            Some(subs.iter().find(|s| s.id == want).ok_or_else(|| format!("pick {} for your {}", a_or_an(if c.subclass_label.is_empty() { "subclass" } else { &c.subclass_label }), c.name))?.id.clone())
        });
    }

    // skills: the first class's choices, plus what multiclassing into each other class gives
    let picks: Vec<(usize, Vec<String>)> = classes.iter().enumerate().map(|(i, c)| class_skill_picks(c, i == 0, &lib.rules)).collect();
    let mut skills: Vec<String> = Vec::new();
    for s in &up.skill_proficiencies {
        if lib.rules.skill(s).is_none() || !picks.iter().any(|(_, from)| from.contains(s)) {
            return Err(format!("{} can't choose the skill '{s}'", classes.iter().map(|c| c.name.as_str()).collect::<Vec<_>>().join(" / ")));
        }
        if !skills.contains(s) {
            skills.push(s.clone());
        }
    }
    if !skills_fit(&skills, &picks) {
        let counts: Vec<String> = classes.iter().zip(&picks).map(|(c, (n, _))| format!("{} {n}", c.name)).collect();
        return Err(format!("too many skills, or from the wrong class: you choose {}", counts.join(", ")));
    }

    // improvements: at each class's own levels; one per class and level
    let mut advancements: Vec<Advancement> = Vec::new();
    for a in &up.advancements {
        let ci = if a.class.is_empty() { 0 } else { classes.iter().position(|c| c.id == a.class).ok_or_else(|| format!("no improvement from '{}'", a.class))? };
        let levels = improvement_levels(classes[ci], class_levels[ci]);
        let key = if ci == 0 { String::new() } else { classes[ci].id.clone() };
        if !levels.contains(&a.level) || advancements.iter().any(|x| x.level == a.level && x.class == key) {
            return Err(format!("no improvement is due at {} level {}", classes[ci].name, a.level));
        }
        let adv = match &a.feat {
            Some(f) => {
                let feat = lib.feats.get(f).filter(|x| !x.hidden && !is_option_feat(x)).ok_or("that feat is not available")?;
                if !a.ability_increases.is_empty() {
                    return Err(format!("level {}: take the feat or the ability increase, not both", a.level));
                }
                Advancement { level: a.level, class: key, feat: Some(feat.id.clone()), ..Default::default() }
            }
            None => {
                let ok = a.ability_increases.iter().all(|(k, v)| ABILITY_KEYS.contains(&k.as_str()) && (1..=2).contains(v));
                if !ok || a.ability_increases.values().sum::<i32>() != 2 {
                    return Err(format!("level {}: raise one ability by 2 or two abilities by 1", a.level));
                }
                Advancement { level: a.level, class: key, ability_increases: a.ability_increases.clone(), feat: None }
            }
        };
        advancements.push(adv);
    }
    advancements.sort_by(|a, b| a.class.cmp(&b.class).then(a.level.cmp(&b.level)));

    let base = {
        let s = Character::slug(&name);
        if s.is_empty() {
            "character".to_string()
        } else {
            s
        }
    };
    let mut id = base.clone();
    let mut n = 2;
    while campaign.character(&id).is_some() && cx.replacing != Some(id.as_str()) {
        id = format!("{base}_{n}");
        n += 1;
    }

    let mut ch = Character::new(id, name);
    ch.player = player.to_string();
    ch.species = species.id.clone();
    ch.background = background.map(|b| b.id.clone()).unwrap_or_default();
    // the languages their race and background let them choose
    ch.languages = chosen_languages(&lib.rules, Some(species), background, &up.languages)?;
    // and the tools they let them choose
    ch.tool_proficiencies = chosen_tools(&lib.rules, Some(species), Some(class), classes.get(1).copied(), background, &up.tool_proficiencies)?;
    // each class with its own levels and hit die; the first class's 1st level takes the whole die
    ch.classes = Vec::new();
    for (i, c) in classes.iter().enumerate() {
        // a later class's 1st level is an ordinary level: average or rolled, not the whole die
        let hp_rolls = if i == 0 { level_hit_points(c, class_levels[i], &ups[i].hp_rolls)? } else { later_class_hit_points(c, class_levels[i], &ups[i].hp_rolls)? };
        ch.classes.push(ClassLevel { class: c.id.clone(), subclass: subclasses[i].clone(), level: class_levels[i], hp_rolls });
    }
    ch.base_abilities = up.base_abilities;
    ch.ability_method = up.ability_method.clone();
    ch.skill_proficiencies = skills;
    ch.advancements = advancements;
    // choices: only for features this character has, only from that
    // feature's own options, and no more picks than it allows. A pick can
    // bring choices of its own (a background's feat, then that feat's
    // skills; Magic Initiate's class, then its spells), so look again until
    // nothing new turns up.
    let mut checked: Vec<String> = Vec::new();
    for _ in 0..6 {
        let sheet = crate::sheet::derive(&ch, lib);
        let mut more = false;
        let fresh: Vec<_> = sheet.features.iter().filter(|f| !f.options.is_empty() && !checked.contains(&f.name)).collect();
        for f in fresh {
            checked.push(f.name.clone());
            more = true;
            let mut picked: Vec<String> = Vec::new();
            for id in up.choices.get(&f.name).map(|v| v.as_slice()).unwrap_or(&[]) {
                let ok = lib.feats.get(id).map(|x| option_allows(&f.options, x)).unwrap_or(false);
                if !ok {
                    return Err(format!("{}: '{id}' is not one of its options", f.name));
                }
                if !picked.contains(id) {
                    picked.push(id.clone());
                }
            }
            // a species' +2 and +1 limit each other: +2 and +1, or three +1s
            let (limit, _) = pick_limit(&sheet.features, &up.choices, f);
            if picked.len() as u32 > limit {
                return Err(format!("{}: pick at most {limit}", f.name));
            }
            let blocked = blocked_options(lib, &sheet.features, &up.choices, f);
            if let Some(id) = picked.iter().find(|id| blocked.contains(id)) {
                return Err(format!("{}: '{id}' raises the same ability as the other increase", f.name));
            }
            if !picked.is_empty() {
                ch.choices.insert(f.name.clone(), picked);
            }
        }
        // spells a feature lets them pick (the high elf's cantrip)
        let fresh: Vec<_> = sheet.features.iter().filter(|f| f.options.is_empty() && f.spell_choice.is_some() && !checked.contains(&f.name)).collect();
        for f in fresh {
            let Some(sc) = &f.spell_choice else { continue };
            checked.push(f.name.clone());
            let mut picked: Vec<String> = Vec::new();
            for id in up.choices.get(&f.name).map(|v| v.as_slice()).unwrap_or(&[]) {
                if !lib.spells.get(id).map(|s| sc.allows(s)).unwrap_or(false) {
                    return Err(format!("{}: '{id}' is not {}", f.name, sc.describe()));
                }
                if !picked.contains(id) {
                    picked.push(id.clone());
                }
            }
            if picked.len() as u32 > sc.count {
                return Err(format!("{}: pick at most {}", f.name, sc.count));
            }
            if !picked.is_empty() {
                ch.choices.insert(f.name.clone(), picked);
            }
        }
        if !more {
            break;
        }
    }
    // expertise: from skills they are proficient in (after the picks above,
    // which can give skills), no more than their features allow
    let sheet = crate::sheet::derive(&ch, lib);
    let mut expertise: Vec<String> = Vec::new();
    for k in up.expertise.iter().map(|k| k.trim()).filter(|k| !k.is_empty()) {
        if !sheet.skills.iter().any(|s| s.key == k && s.trained) {
            return Err(format!("expertise in '{k}' needs proficiency in that skill"));
        }
        if !expertise.iter().any(|e| e == k) {
            expertise.push(k.to_string());
        }
    }
    if expertise.len() as u32 > sheet.expertise_picks {
        return Err(format!("you may pick {} skill(s) for expertise", sheet.expertise_picks));
    }
    ch.expertise = expertise;
    ch.xp = lib.rules.xp_thresholds.get(level as usize - 1).copied().unwrap_or(0);
    let lines = gear_lines(class, background);
    let names = item_names(lib);
    let (inventory, currency) = starting_gear(&lines, cx.gear, &names);
    ch.inventory = inventory;
    // the weapons picked for "a martial weapon" and the like
    swap_in_weapons(lib, &mut ch.inventory, &weapon_slots(&lines, cx.gear, &names), cx.weapons)?;
    // ready to use at the start of the game: weapons in hand, armor on
    equip_starting_gear(lib, &mut ch.inventory, 0);
    ch.currency = currency;
    ch.alignment = clean_text(&up.alignment, 40).replace('\n', " ");
    ch.appearance = clean_text(&up.appearance, TEXT_LIMIT);
    ch.personality = clean_text(&up.personality, TEXT_LIMIT);
    ch.ideals = clean_text(&up.ideals, TEXT_LIMIT);
    ch.bonds = clean_text(&up.bonds, TEXT_LIMIT);
    ch.flaws = clean_text(&up.flaws, TEXT_LIMIT);
    ch.backstory = clean_text(&up.backstory, TEXT_LIMIT);
    // picks from the background's own lists (a criminal's specialty): only
    // for lists that background has, one short line each
    for t in background.map(|b| b.suggestions.as_slice()).unwrap_or(&[]).iter().filter(|t| kept_apart(&t.fills)) {
        if let Some(v) = up.background_picks.get(&t.name) {
            let v = clean_text(v, 200).replace('\n', " ");
            if !v.trim().is_empty() {
                ch.background_picks.insert(t.name.clone(), v);
            }
        }
    }
    ch.notes = clean_text(&up.notes, NOTES_LIMIT);
    ch.hp.current = crate::sheet::derive(&ch, lib).hp_max;
    // the DM may allow rule breaks for everyone, or for the character being rebuilt
    let old = cx.replacing.and_then(|r| campaign.character(r));
    let free = campaign.settings.allow_rule_breaks || old.map(|c| c.allow_rule_breaks).unwrap_or(false);
    ch.allow_rule_breaks = old.map(|c| c.allow_rule_breaks).unwrap_or(false);
    // multiclassing: the scores (with race bonuses and improvements) must meet
    // the prerequisite of every class, the first one too
    if classes.len() > 1 && !free {
        let scores = crate::sheet::derive(&ch, lib).abilities;
        if let Some(why) = classes.iter().find_map(|c| multiclass_failure(c, &scores)) {
            return Err(why);
        }
    }
    // spells: the ones the class lets them learn, then what they prepared
    crate::play::choose_spells(lib, &mut ch, &up.spells.known, false, free)?;
    let sheet = crate::sheet::derive(&ch, lib);
    let available = crate::play::spells_available(lib, &ch, &sheet);
    let room: i32 = sheet.spellcasting.iter().filter_map(|b| b.prepared_max).sum();
    for p in &up.spells.prepared {
        let leveled = lib.spells.get(p).map(|s| s.level > 0).unwrap_or(false);
        if leveled && available.contains(p) && !ch.spells.prepared.contains(p) && (ch.spells.prepared.len() as i32) < room {
            ch.spells.prepared.push(p.clone());
        }
    }
    // a player may only take what the character qualifies for
    if !free {
        use crate::requirements::Area;
        if let Some(p) = crate::requirements::check(lib, &ch).into_iter().find(|p| matches!(p.area, Area::Choice | Area::Feat | Area::Spell)) {
            return Err(format!("{} (ask your DM to allow it)", p.message));
        }
    }
    Ok(ch)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_species_gives_plus_two_and_plus_one_or_three_plus_ones() {
        use crate::sheet::FeatureLine;
        let mut lib = Library::new();
        for (tag, n, prefix) in [(PLUS_TWO, 2, "two"), (PLUS_ONE, 1, "one")] {
            for a in ["str", "dex", "con"] {
                let id = format!("{prefix}_{a}");
                let modifiers = vec![Modifier { target: format!("ability.{a}"), value: n.to_string(), ..Default::default() }];
                lib.feats.insert(id.clone(), Feat { id, name: format!("+{n} {a}"), tags: vec!["option".into(), tag.into()], modifiers, ..Default::default() });
            }
        }
        let line = |name: &str, tag: &str, picks: u32| FeatureLine { name: name.into(), source: "Giff".into(), options: tag.into(), picks, ..Default::default() };
        let features = vec![line("ASI +2", PLUS_TWO, 1), line("ASI +1", PLUS_ONE, 3), line("Fighting Style", "fighting_style", 1)];
        let mut choices: BTreeMap<String, Vec<String>> = BTreeMap::new();
        let v = |ids: &[&str]| ids.iter().map(|s| s.to_string()).collect::<Vec<_>>();

        // nothing yet: +2 optional, three +1s needed
        assert_eq!(pick_limit(&features, &choices, &features[0]), (1, 0));
        assert_eq!(pick_limit(&features, &choices, &features[1]), (3, 3));
        // a +2: the +1 allows and needs one, not on the same ability
        choices.insert("ASI +2".into(), v(&["two_str"]));
        assert_eq!(pick_limit(&features, &choices, &features[1]), (1, 1));
        assert_eq!(blocked_options(&lib, &features, &choices, &features[1]), v(&["one_str"]));
        choices.insert("ASI +1".into(), v(&["one_dex"]));
        assert_eq!(pick_limit(&features, &choices, &features[1]), (1, 0), "+2 and +1: done");
        // three +1s: no +2
        choices.remove("ASI +2");
        choices.insert("ASI +1".into(), v(&["one_str", "one_dex", "one_con"]));
        assert_eq!(pick_limit(&features, &choices, &features[0]), (0, 0));
        assert_eq!(pick_limit(&features, &choices, &features[1]), (3, 0), "three +1s: done");
        // other features keep their own count
        assert_eq!(pick_limit(&features, &choices, &features[2]), (1, 1));
    }

    fn lib() -> Library {
        let mut lib = Library::new();
        lib.insert(Entry::Species(Species { id: "elf".into(), name: "Elf".into(), speed: 30, ..Default::default() }), None);
        lib.insert(Entry::Species(Species { id: "lich".into(), name: "Lich".into(), hidden: true, ..Default::default() }), None);
        lib.insert(
            Entry::Class(Class {
                id: "rogue".into(),
                name: "Rogue".into(),
                hit_die: 8,
                subclass_level: 3,
                asi_levels: vec![4, 8],
                skill_choices: SkillChoice { count: 2, from: vec!["stealth".into(), "acrobatics".into(), "deception".into()] },
                starting_equipment: vec!["rapier or shortsword".into(), "shortbow + 20 arrows, or two daggers".into(), "burglar's pack and thieves' tools".into(), "15 gp".into()],
                ..Default::default()
            }),
            None,
        );
        lib.insert(Entry::Subclass(Subclass { id: "thief".into(), name: "Thief".into(), class: "rogue".into(), ..Default::default() }), None);
        lib.insert(Entry::Feat(Feat { id: "lucky".into(), name: "Lucky".into(), ..Default::default() }), None);
        for (id, name) in [("rapier", "Rapier"), ("shortsword", "Shortsword"), ("shortbow", "Shortbow"), ("arrow", "Arrow"), ("dagger", "Dagger"), ("thieves_tools", "Thieves' Tools")] {
            lib.insert(Entry::Item(Item { id: id.into(), name: name.into(), ..Default::default() }), None);
        }
        lib
    }

    fn upload() -> Character {
        let mut c = Character::new("", "  Thia Moonwhisper ");
        c.species = "elf".into();
        c.classes = vec![ClassLevel { class: "rogue".into(), level: 0, ..Default::default() }];
        c.base_abilities = Abilities { str: 8, dex: 15, con: 13, int: 12, wis: 10, cha: 14 };
        c.ability_method = "standard_array".into();
        c.skill_proficiencies = vec!["stealth".into(), "deception".into()];
        c
    }

    fn cx(level: u32) -> UploadContext<'static> {
        UploadContext { start_level: level, ..Default::default() }
    }

    #[test]
    fn upload_is_rebuilt_from_allowed_choices_only() {
        let lib = lib();
        let mut camp = Campaign::new("T");
        let mut up = upload();
        up.dm_notes = "I am secretly a god".into();
        up.xp = 300_000;
        up.modifiers = vec![Modifier::new("ac", ModOp::Add, "10")];
        up.feats = vec!["lucky".into()];
        up.inventory = vec![InventoryItem { item: "vorpal_sword".into(), qty: 1, ..Default::default() }];
        up.hp.max_override = Some(999);
        let ch = prepare_player_character(&lib, &camp, "Sam", &up, &cx(1)).unwrap();
        assert_eq!(ch.id, "thia_moonwhisper");
        assert_eq!(ch.name, "Thia Moonwhisper");
        assert_eq!(ch.player, "Sam");
        assert_eq!(ch.total_level(), 1);
        assert!(ch.modifiers.is_empty() && ch.feats.is_empty() && ch.dm_notes.is_empty());
        assert!(!ch.inventory.iter().any(|i| i.item == "vorpal_sword"));
        assert_eq!(ch.xp, 0);
        assert_eq!(ch.hp.max_override, None);
        assert_eq!(ch.hp.current, 9, "d8 + con 13");
        // a second upload with the same name gets its own id, unless it replaces the first
        camp.characters.push(ch);
        assert_eq!(prepare_player_character(&lib, &camp, "Kim", &upload(), &cx(1)).unwrap().id, "thia_moonwhisper_2");
        let again = UploadContext { start_level: 1, replacing: Some("thia_moonwhisper"), ..Default::default() };
        assert_eq!(prepare_player_character(&lib, &camp, "Sam", &upload(), &again).unwrap().id, "thia_moonwhisper");
    }

    #[test]
    fn feature_choices_are_checked() {
        let mut lib = lib();
        let mut rogue = lib.classes.get("rogue").unwrap().clone();
        rogue.features.push(Feature { name: "Knack".into(), level: 1, options: "knack".into(), choose: "1".into(), ..Default::default() });
        lib.insert(Entry::Class(rogue), None);
        let tagged = |id: &str| Feat { id: id.into(), name: id.into(), tags: vec!["option".into(), "knack".into()], ..Default::default() };
        lib.insert(Entry::Feat(tagged("quick")), None);
        lib.insert(Entry::Feat(tagged("sly")), None);
        let camp = Campaign::new("T");
        let with = |picks: &[&str]| {
            let mut up = upload();
            up.choices.insert("Knack".into(), picks.iter().map(|s| s.to_string()).collect());
            up.choices.insert("Not a feature".into(), vec!["quick".into()]);
            prepare_player_character(&lib, &camp, "Sam", &up, &cx(1))
        };
        let ch = with(&["quick"]).unwrap();
        assert_eq!(ch.choices.get("Knack"), Some(&vec!["quick".to_string()]));
        assert!(!ch.choices.contains_key("Not a feature"), "picks for features the character lacks are dropped");
        assert!(with(&["quick", "sly"]).is_err(), "too many picks");
        assert!(with(&["lucky"]).is_err(), "a feat without the tag is not an option");
        // an option feat can't be taken as a general feat at an improvement
        let mut up = upload();
        up.advancements = vec![Advancement { level: 4, feat: Some("quick".into()), ..Default::default() }];
        assert!(prepare_player_character(&lib, &camp, "Sam", &up, &cx(4)).is_err());
    }

    #[test]
    fn background_picks_are_kept_for_that_backgrounds_lists_only() {
        let mut lib = lib();
        let table = |name: &str, fills: &str| SuggestionTable { name: name.into(), fills: fills.into(), pick: 1, options: vec!["Burglar".into(), "Fence".into()] };
        lib.insert(Entry::Background(Background { id: "criminal".into(), name: "Criminal".into(), suggestions: vec![table("Criminal specialty", "backstory"), table("Flaw", "flaws")], ..Default::default() }), None);
        let camp = Campaign::new("T");
        let mut up = upload();
        up.background = "criminal".into();
        up.backstory = "Grew up in the docks.".into();
        up.background_picks.insert("Criminal specialty".into(), "Burglar".into());
        up.background_picks.insert("Flaw".into(), "not a list kept apart".into());
        up.background_picks.insert("Made up".into(), "not one of its lists".into());
        let ch = prepare_player_character(&lib, &camp, "Sam", &up, &cx(1)).unwrap();
        assert_eq!(ch.backstory, "Grew up in the docks.");
        assert_eq!(ch.background_picks.len(), 1, "{:?}", ch.background_picks);
        assert_eq!(ch.background_picks.get("Criminal specialty").map(|s| s.as_str()), Some("Burglar"));
    }

    #[test]
    fn expertise_is_checked() {
        let mut lib = lib();
        let mut rogue = lib.classes.get("rogue").unwrap().clone();
        rogue.features.push(Feature { name: "Expertise".into(), level: 1, expertise: "if(class.rogue.level >= 6, 4, 2)".into(), ..Default::default() });
        lib.insert(Entry::Class(rogue), None);
        let camp = Campaign::new("T");
        let with = |picks: &[&str]| {
            let mut up = upload();
            up.expertise = picks.iter().map(|s| s.to_string()).collect();
            prepare_player_character(&lib, &camp, "Sam", &up, &cx(1))
        };
        let ch = with(&["stealth", "deception"]).unwrap();
        assert_eq!(ch.expertise, vec!["stealth".to_string(), "deception".to_string()]);
        let s = crate::sheet::derive(&ch, &lib);
        assert_eq!(s.expertise_picks, 2);
        assert!(s.skills.iter().find(|k| k.key == "stealth").unwrap().expertise);
        assert!(with(&["acrobatics"]).is_err(), "not proficient in it");
        let mut up = upload();
        up.skill_proficiencies = vec!["stealth".into(), "deception".into(), "acrobatics".into()];
        up.expertise = vec!["stealth".into(), "deception".into(), "acrobatics".into()];
        assert!(prepare_player_character(&lib, &camp, "Sam", &up, &cx(1)).is_err(), "too many");
        // four at 6th level
        let mut ch = ch;
        ch.classes[0].level = 6;
        assert_eq!(crate::sheet::derive(&ch, &lib).expertise_picks, 4);
    }

    #[test]
    fn spell_choices_are_checked() {
        let mut lib = lib();
        let mut rogue = lib.classes.get("rogue").unwrap().clone();
        rogue.features.push(Feature { name: "Cantrip".into(), level: 1, spell_choice: Some(SpellChoice { count: 1, list: "wizard".into(), level: 0, ..Default::default() }), ..Default::default() });
        lib.insert(Entry::Class(rogue), None);
        let spell = |id: &str, level: u32, class: &str| Spell { id: id.into(), name: id.into(), level, classes: vec![class.into()], ..Default::default() };
        lib.insert(Entry::Spell(spell("fire_bolt", 0, "wizard")), None);
        lib.insert(Entry::Spell(spell("light", 0, "wizard")), None);
        lib.insert(Entry::Spell(spell("guidance", 0, "cleric")), None);
        lib.insert(Entry::Spell(spell("shield", 1, "wizard")), None);
        let camp = Campaign::new("T");
        let with = |picks: &[&str]| {
            let mut up = upload();
            up.choices.insert("Cantrip".into(), picks.iter().map(|s| s.to_string()).collect());
            prepare_player_character(&lib, &camp, "Sam", &up, &cx(1))
        };
        let ch = with(&["fire_bolt"]).unwrap();
        assert_eq!(ch.choices.get("Cantrip"), Some(&vec!["fire_bolt".to_string()]));
        assert!(crate::sheet::derive(&ch, &lib).spells_granted.contains(&"fire_bolt".to_string()));
        assert!(with(&["fire_bolt", "light"]).is_err(), "too many picks");
        assert!(with(&["guidance"]).is_err(), "another class's list");
        assert!(with(&["shield"]).is_err(), "not a cantrip");
    }

    #[test]
    fn a_feats_own_picks_are_checked_however_deep() {
        // a race's feat (Magic Initiate), its class (Wizard), then that class's cantrip
        let mut lib = lib();
        let mut elf = lib.species.get("elf").unwrap().clone();
        elf.traits.push(Feature { name: "Elf Feat".into(), options: ANY_FEAT.into(), ..Default::default() });
        lib.insert(Entry::Species(elf), None);
        let cantrip = Feature { name: "MI cantrip".into(), spell_choice: Some(SpellChoice { count: 1, level: 0, list: "wizard".into(), ..Default::default() }), ..Default::default() };
        lib.insert(Entry::Feat(Feat { id: "magic_initiate".into(), name: "Magic Initiate".into(), features: vec![Feature { name: "Magic Initiate".into(), options: "mi_class".into(), ..Default::default() }], ..Default::default() }), None);
        lib.insert(Entry::Feat(Feat { id: "mi_wizard".into(), name: "Wizard".into(), tags: vec!["option".into(), "mi_class".into()], features: vec![cantrip], ..Default::default() }), None);
        lib.insert(Entry::Spell(Spell { id: "fire_bolt".into(), name: "Fire Bolt".into(), classes: vec!["wizard".into()], ..Default::default() }), None);
        lib.insert(Entry::Spell(Spell { id: "guidance".into(), name: "Guidance".into(), classes: vec!["cleric".into()], ..Default::default() }), None);
        let camp = Campaign::new("T");
        let with = |cantrip: &str| {
            let mut up = upload();
            up.choices.insert("Elf Feat".into(), vec!["magic_initiate".into()]);
            up.choices.insert("Magic Initiate".into(), vec!["mi_wizard".into()]);
            up.choices.insert("MI cantrip".into(), vec![cantrip.into()]);
            prepare_player_character(&lib, &camp, "Sam", &up, &cx(1))
        };
        let ch = with("fire_bolt").unwrap();
        assert_eq!(ch.choices.get("MI cantrip"), Some(&vec!["fire_bolt".to_string()]), "kept: {:?}", ch.choices);
        assert_eq!(ch.choices.get("Magic Initiate"), Some(&vec!["mi_wizard".to_string()]));
        assert!(with("guidance").is_err(), "not on the class the feat picked");
    }

    #[test]
    fn illegal_choices_are_refused() {
        let lib = lib();
        let camp = Campaign::new("T");
        let bad = |f: &dyn Fn(&mut Character)| {
            let mut c = upload();
            f(&mut c);
            prepare_player_character(&lib, &camp, "Sam", &c, &cx(1)).is_err()
        };
        assert!(bad(&|c| c.name = "  ".into()));
        assert!(bad(&|c| c.species = "lich".into()), "hidden content is not for players");
        assert!(bad(&|c| c.classes.clear()));
        assert!(bad(&|c| c.background = "noble".into()));
        assert!(bad(&|c| c.base_abilities.str = 21), "above 20");
        assert!(bad(&|c| c.skill_proficiencies = vec!["arcana".into()]), "not a rogue skill here");
        assert!(bad(&|c| c.skill_proficiencies = vec!["stealth".into(), "deception".into(), "acrobatics".into()]));
        assert!(bad(&|c| {
            c.ability_method = "point_buy".into();
            c.base_abilities = Abilities { str: 15, dex: 15, con: 15, int: 15, wis: 15, cha: 15 };
        }));
        assert!(!bad(&|c| {
            c.ability_method = "point_buy".into();
            c.base_abilities = Abilities { str: 15, dex: 15, con: 15, int: 8, wis: 8, cha: 8 };
        }));
        assert!(bad(&|c| c.ability_method = "manual".into()));
        assert!(bad(&|c| c.advancements = vec![Advancement { level: 4, feat: Some("lucky".into()), ..Default::default() }]), "level 1 has no improvement");
    }

    #[test]
    fn rolled_scores_must_be_the_servers_rolls() {
        let lib = lib();
        let camp = Campaign::new("T");
        let mut up = upload();
        up.ability_method = "rolled".into();
        up.base_abilities = Abilities { str: 18, dex: 18, con: 18, int: 18, wis: 18, cha: 18 };
        assert!(prepare_player_character(&lib, &camp, "Sam", &up, &cx(1)).is_err(), "nothing rolled yet");
        let rolls = [16, 9, 12, 14, 11, 13];
        let with = UploadContext { start_level: 1, rolled: &rolls, ..Default::default() };
        assert!(prepare_player_character(&lib, &camp, "Sam", &up, &with).is_err(), "made-up numbers");
        up.base_abilities = Abilities { str: 9, dex: 16, con: 14, int: 12, wis: 11, cha: 13 };
        assert!(prepare_player_character(&lib, &camp, "Sam", &up, &with).is_ok());
    }

    #[test]
    fn higher_start_level_needs_subclass_and_takes_improvements() {
        let lib = lib();
        let camp = Campaign::new("T");
        let mut up = upload();
        assert!(prepare_player_character(&lib, &camp, "Sam", &up, &cx(5)).is_err(), "level 5 rogue needs a subclass");
        up.classes[0].subclass = Some("thief".into());
        up.advancements = vec![Advancement { level: 4, ability_increases: [("dex".to_string(), 2)].into_iter().collect(), feat: None, ..Default::default() }];
        let ch = prepare_player_character(&lib, &camp, "Sam", &up, &cx(5)).unwrap();
        assert_eq!(ch.total_level(), 5);
        assert_eq!(ch.classes[0].subclass.as_deref(), Some("thief"));
        assert_eq!(crate::sheet::derive(&ch, &lib).abilities.dex, 17);
        assert_eq!(ch.xp, lib.rules.xp_thresholds[4]);
        // a feat instead, and nonsense is refused
        up.advancements = vec![Advancement { level: 4, feat: Some("lucky".into()), ..Default::default() }];
        assert!(prepare_player_character(&lib, &camp, "Sam", &up, &cx(5)).is_ok());
        up.advancements = vec![Advancement { level: 4, ability_increases: [("dex".to_string(), 5)].into_iter().collect(), feat: None, ..Default::default() }];
        assert!(prepare_player_character(&lib, &camp, "Sam", &up, &cx(5)).is_err());
        up.advancements = vec![Advancement { level: 8, feat: Some("lucky".into()), ..Default::default() }];
        assert!(prepare_player_character(&lib, &camp, "Sam", &up, &cx(5)).is_err(), "level 8 is not reached");
    }

    #[test]
    fn tools_come_fixed_or_chosen() {
        let rules = Rules::default();
        assert_eq!(rules.tools.len(), 17 + 4 + 10 + 8, "the SRD's tools");
        let dwarf = Species { name: "Dwarf".into(), tool_proficiencies: vec!["one of smith's tools, brewer's supplies or mason's tools".into()], ..Default::default() };
        let monk = Class { name: "Monk".into(), tool_proficiencies: vec!["one type of artisan's tools or one musical instrument".into()], ..Default::default() };
        let bard = Class { name: "Bard".into(), tool_proficiencies: vec!["three musical instruments of your choice".into()], ..Default::default() };
        let criminal = Background { name: "Criminal".into(), tool_proficiencies: vec!["one type of gaming set".into(), "thieves' tools".into()], ..Default::default() };
        let (fixed, slots) = tool_grants(&rules, Some(&dwarf), Some(&monk), Some(&criminal));
        assert_eq!(fixed, vec![("Thieves' tools".to_string(), "Criminal".to_string())]);
        assert_eq!(slots.iter().map(|s| (s.from.as_str(), s.options.len())).collect::<Vec<_>>(), vec![("Dwarf", 3), ("Monk", 17 + 10), ("Criminal", 4)]);
        assert_eq!(slots[1].label, "artisan's tools or a musical instrument");
        assert_eq!(tool_grants(&rules, None, Some(&bard), None).1.len(), 3, "three instruments");
        let pick = |v: &[&str]| chosen_tools(&rules, Some(&dwarf), Some(&monk), None, Some(&criminal), &v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(pick(&["smith's tools", "Lute", ""]).unwrap(), vec!["Smith's tools", "Lute"]);
        assert!(pick(&["Lute"]).is_err(), "a lute isn't a dwarf's tool");
        assert!(pick(&["Mason's tools", "Mason's tools"]).is_err(), "not twice");
        assert!(pick(&["", "", "", "Drum"]).is_err(), "only three picks");
        // a race with only the trait text
        let old = Species { name: "Dwarf".into(), traits: vec![Feature { name: "Tool Proficiency".into(), description: "Proficiency with one artisan's tool of your choice: smith's tools, brewer's supplies or mason's tools.".into(), ..Default::default() }], ..Default::default() };
        assert_eq!(tool_grants(&rules, Some(&old), None, None).1[0].options.len(), 3);
    }

    #[test]
    fn languages_come_fixed_or_chosen() {
        let rules = Rules::default();
        let elf = Species { name: "Elf (High)".into(), languages: vec!["Common".into(), "Elvish".into()], language_choices: 1, ..Default::default() };
        let acolyte = Background { name: "Acolyte".into(), language_choices: 2, ..Default::default() };
        assert_eq!(fixed_languages(Some(&elf), Some(&acolyte)), vec![("Common".to_string(), "Elf (High)".to_string()), ("Elvish".to_string(), "Elf (High)".to_string())]);
        assert_eq!(language_slots(Some(&elf), Some(&acolyte)), vec!["Elf (High)", "Acolyte", "Acolyte"]);
        let pick = |v: &[&str]| chosen_languages(&rules, Some(&elf), Some(&acolyte), &v.iter().map(|s| s.to_string()).collect::<Vec<_>>());
        assert_eq!(pick(&["draconic", "", "Deep Speech"]).unwrap(), vec!["Draconic", "Deep Speech"], "spelled the campaign's way; blanks skipped");
        assert!(pick(&["Elvish"]).is_err(), "already spoken");
        assert!(pick(&["Klingon"]).is_err(), "not a language here");
        assert!(pick(&["Giant", "Orc", "Sylvan", "Goblin"]).is_err(), "only three picks");
        // older content: an "Extra Language" trait still counts as one pick
        let human = Species { name: "Human".into(), traits: vec![Feature { name: "Extra Language".into(), ..Default::default() }], ..Default::default() };
        assert_eq!(language_slots(Some(&human), None).len(), 1);
    }

    #[test]
    fn level_hit_points_are_kept_when_legal() {
        let lib = lib();
        let camp = Campaign::new("T");
        let mut up = upload();
        up.classes[0].level = 3;
        up.classes[0].subclass = Some("thief".into());
        // rogue d8, con 13 (+1): 8+1, then 8+1 and 2+1, but a 2 is under the average (5) and counts as 5
        up.classes[0].hp_rolls = vec![0, 8, 2];
        let ch = prepare_player_character(&lib, &camp, "Sam", &up, &cx(1)).unwrap();
        assert_eq!(ch.classes[0].hp_rolls, vec![8, 8, 5]);
        assert_eq!(crate::sheet::derive(&ch, &lib).hp_max, 9 + 9 + 6);
        // nothing sent: the average (5 on a d8) for every level after the first
        up.classes[0].hp_rolls.clear();
        let ch = prepare_player_character(&lib, &camp, "Sam", &up, &cx(1)).unwrap();
        assert_eq!(crate::sheet::derive(&ch, &lib).hp_max, 9 + 6 + 6);
        up.classes[0].hp_rolls = vec![0, 9, 4];
        assert!(prepare_player_character(&lib, &camp, "Sam", &up, &cx(1)).is_err(), "a 9 on a d8");
        // a roll never comes out under the average
        let mut rng = crate::Rng::seeded(7);
        assert!((0..200).all(|_| (5..=8).contains(&roll_level_hit_points(8, &mut rng))));
    }

    #[test]
    fn standard_array_scores_may_be_set_from_3_to_20() {
        let rules = crate::model::Rules::default();
        let ok = Abilities { str: 20, dex: 3, con: 15, int: 15, wis: 10, cha: 8 };
        assert!(check_abilities(&ok, "standard_array", &rules, &[]).is_ok());
        let low = Abilities { dex: 2, ..ok };
        assert!(check_abilities(&low, "standard_array", &rules, &[]).is_err());
        let high = Abilities { str: 21, ..ok };
        assert!(check_abilities(&high, "standard_array", &rules, &[]).is_err());
    }

    #[test]
    fn one_pick_per_suggestion_list() {
        let opts: Vec<String> = vec!["Forester".into(), "Trapper".into(), "Pilgrim".into()];
        let mut ch = Character::new("x", "X");
        ch.backstory = "Born in a storm".into();
        pick_suggestion(&mut ch, "backstory", &opts, &[], "Forester");
        pick_suggestion(&mut ch, "backstory", &opts, &[], "Trapper");
        assert_eq!(ch.backstory, "Born in a storm\nTrapper", "the new idea replaces the old; other text stays");
        assert_eq!(picked_suggestion(&ch, "backstory", &opts).map(|s| s.as_str()), Some("Trapper"));
        pick_suggestion(&mut ch, "backstory", &opts, &[], "Trapper");
        assert_eq!(ch.backstory, "Born in a storm", "tapped again: cleared");
        // the player's own text counts as this list's pick
        ch.backstory.push_str("\nRaised by wolves");
        pick_suggestion(&mut ch, "backstory", &opts, &["Raised by wolves"], "Pilgrim");
        assert_eq!(ch.backstory, "Born in a storm\nPilgrim");
    }

    #[test]
    fn the_players_level_pick_beats_the_campaign_default() {
        let lib = lib();
        let camp = Campaign::new("T");
        let mut up = upload();
        up.classes[0].level = 3;
        up.classes[0].subclass = Some("thief".into());
        assert_eq!(prepare_player_character(&lib, &camp, "Sam", &up, &cx(1)).unwrap().total_level(), 3);
        up.classes[0].level = 99;
        assert_eq!(prepare_player_character(&lib, &camp, "Sam", &up, &cx(1)).unwrap().total_level(), 20, "at most 20");
        up.classes[0].level = 0;
        up.classes[0].subclass = None;
        assert_eq!(prepare_player_character(&lib, &camp, "Sam", &up, &cx(1)).unwrap().total_level(), 1, "no pick: the default");
    }

    #[test]
    fn starting_gear_comes_from_the_class_lines() {
        let lib = lib();
        let camp = Campaign::new("T");
        let names = item_names(&lib);
        let opts = gear_options("shortbow + 20 arrows, or two daggers", &names);
        assert_eq!(opts.len(), 2);
        assert_eq!(opts[0].items.len(), 2);
        assert_eq!((opts[0].items[1].item.as_deref(), opts[0].items[1].qty), (Some("arrow"), 20));
        assert_eq!((opts[1].items[0].item.as_deref(), opts[1].items[0].qty), (Some("dagger"), 2));

        // "A, B or C" offers three things; a plain comma list gives them all
        let three = gear_options("rapier, shortsword or dagger", &names);
        assert_eq!(three.iter().map(|o| o.items.len()).collect::<Vec<_>>(), vec![1, 1, 1]);
        let all = gear_options("rapier, two daggers, and thieves' tools", &names);
        assert_eq!(all.len(), 1);
        assert_eq!(all[0].items.iter().map(|g| g.item.as_deref()).collect::<Vec<_>>(), vec![Some("rapier"), Some("dagger"), Some("thieves_tools")]);

        // rapier / two daggers / pack + tools / money
        let gear = [0usize, 1, 0, 0];
        let with = UploadContext { start_level: 1, gear: &gear, ..Default::default() };
        let ch = prepare_player_character(&lib, &camp, "Sam", &upload(), &with).unwrap();
        let has = |id: &str| ch.inventory.iter().find(|i| i.item == id).map(|i| (i.qty, i.custom));
        assert_eq!(has("rapier"), Some((1, false)));
        assert_eq!(has("shortsword"), None);
        assert_eq!(has("dagger"), Some((2, false)));
        assert_eq!(has("thieves_tools"), Some((1, false)));
        assert_eq!(has("burglar's pack"), Some((1, true)), "unknown things are kept as words: {:?}", ch.inventory);
        assert_eq!(ch.currency.gp, 15);
        // a silly choice index falls back to the first option
        let silly = [9usize];
        let with = UploadContext { start_level: 1, gear: &silly, ..Default::default() };
        assert!(prepare_player_character(&lib, &camp, "Sam", &upload(), &with).unwrap().inventory.iter().any(|i| i.item == "rapier"));
    }
}
