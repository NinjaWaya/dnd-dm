//! Character builder. Between sessions a player makes a character here; the
//! draft is kept on the device, so it can be worked on away from the table.
//! Once it is finished it goes to the DM's server by itself, straight away
//! when connected or when the device next joins (`PlayerApp::auto_send`).

use crate::app::PlayerApp;
use crate::client::Cmd;
use crate::theme;
use dnd_core::api::BuilderOptions;
use dnd_core::sheet::ability_name;
use dnd_core::{builder, Advancement, Character, ClassLevel, Library, Sheet, ABILITY_KEYS};

/// The builder's tabs, in the order a new player goes through them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CreateTab {
    #[default]
    Background,
    Race,
    Class,
    Stats,
    Spells,
    Gear,
    Finish,
}

impl CreateTab {
    pub const ALL: [CreateTab; 7] = [CreateTab::Background, CreateTab::Race, CreateTab::Class, CreateTab::Stats, CreateTab::Spells, CreateTab::Gear, CreateTab::Finish];

    pub fn label(self) -> &'static str {
        match self {
            CreateTab::Background => "Background",
            CreateTab::Race => "Race",
            CreateTab::Class => "Class",
            CreateTab::Stats => "Stats",
            CreateTab::Spells => "Spells",
            CreateTab::Gear => "Gear",
            CreateTab::Finish => "Finish",
        }
    }

    fn index(self) -> usize {
        Self::ALL.iter().position(|t| *t == self).unwrap_or(0)
    }

    /// `DND_PLAYER_CREATE_TAB=race` and so on (screenshots).
    pub fn from_name(s: &str) -> Option<CreateTab> {
        Self::ALL.into_iter().find(|t| t.label().eq_ignore_ascii_case(s.trim()))
    }
}

/// What each builder tab still needs, counted as the form runs, for the tab strip.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TabStatus {
    /// Picks still open on each tab (by `CreateTab::index`).
    pub open: [usize; 7],
    /// The tab's main choice is made and nothing is open on it: shows a tick.
    pub done: [bool; 7],
    /// The character has spells, from a class, race or feature: the Spells tab shows.
    pub has_spells: bool,
    /// The form has counted at least once (before that, nothing is known).
    pub counted: bool,
}

impl TabStatus {
    /// The tabs to show, in order (Spells only for a character with spells).
    pub fn tabs(&self) -> Vec<CreateTab> {
        CreateTab::ALL.into_iter().filter(|t| *t != CreateTab::Spells || self.has_spells || !self.counted).collect()
    }
}

/// Where the draft keeps its starting-equipment choices ("0,1,0").
const GEAR_KEY: &str = "_gear";

/// The starting-equipment option chosen for each line of the draft.
pub fn gear_choices(draft: &Character) -> Vec<usize> {
    draft.custom.get(GEAR_KEY).map(|s| s.split(',').filter_map(|p| p.trim().parse().ok()).collect()).unwrap_or_default()
}

/// Where the draft notes the game the player assigned it to: the DM's address
/// and campaign, "url|campaign". Only an assigned character goes to a DM, and
/// only to that one; without it the character stays on this device.
const GAME_KEY: &str = "_game";

/// The game (server address, campaign) the player assigned this character to.
pub fn assigned_game(draft: &Character) -> Option<(String, String)> {
    let v = draft.custom.get(GAME_KEY)?;
    let (url, campaign) = v.split_once('|').unwrap_or((v.as_str(), ""));
    (!url.is_empty()).then(|| (url.to_string(), campaign.to_string()))
}

/// Assign the character to a game, or (None) keep it on this device only.
pub fn set_assigned_game(draft: &mut Character, game: Option<(&str, &str)>) {
    match game {
        Some((url, campaign)) if !url.is_empty() => {
            draft.custom.insert(GAME_KEY.into(), format!("{url}|{campaign}"));
        }
        _ => {
            draft.custom.remove(GAME_KEY);
        }
    }
}

/// Where the draft notes which of its skill picks are the second class's
/// (multiclassing), so each class's list shows its own: "stealth".
const SKILLS2_KEY: &str = "_skills2";

/// The second class's skill picks, as the draft noted them.
fn skills2(draft: &Character) -> Vec<String> {
    draft.custom.get(SKILLS2_KEY).map(|s| s.split(',').map(|p| p.trim().to_string()).filter(|p| !p.is_empty()).collect()).unwrap_or_default()
}

/// What multiclassing into a class gives, in words: "light armor; one skill; thieves' tools".
fn multiclass_grant_text(c: &dnd_core::Class, rules: &dnd_core::Rules) -> String {
    let g = &c.multiclass;
    let mut parts: Vec<String> = Vec::new();
    let armor: Vec<String> = g.armor.iter().map(|a| if a == "shields" { "shields".to_string() } else { format!("{a} armor") }).collect();
    if !armor.is_empty() {
        parts.push(armor.join(", "));
    }
    let weapons: Vec<String> = g.weapons.iter().map(|w| if w == "simple" || w == "martial" { format!("{w} weapons") } else { w.replace('_', " ") }).collect();
    if !weapons.is_empty() {
        parts.push(weapons.join(", "));
    }
    if g.skills > 0 {
        let from = if c.skill_choices.from.is_empty() { "any".to_string() } else { format!("{}'s list", c.name) };
        parts.push(format!("{} skill(s) from {from}", g.skills));
    }
    for t in &g.tools {
        parts.push(match builder::read_tool_line(rules, t) {
            builder::ToolLine::Fixed(name) => name,
            builder::ToolLine::Choice { label, .. } => format!("{label} of your choice"),
        });
    }
    if parts.is_empty() {
        "no armor, weapons, tools or skills".into()
    } else {
        parts.join("; ")
    }
}

/// Where the draft keeps the weapon picked for each "a martial weapon" in its
/// starting equipment ("longsword,,handaxe": blank = not picked yet).
const WEAPONS_KEY: &str = "_gear_weapons";

/// The weapon picked for each weapon slot of the draft's starting gear, in order.
pub fn gear_weapons(draft: &Character) -> Vec<String> {
    draft.custom.get(WEAPONS_KEY).map(|s| s.split(',').map(|p| p.trim().to_string()).collect()).unwrap_or_default()
}

fn set_gear_weapons(draft: &mut Character, v: &[String]) {
    if v.iter().all(|w| w.is_empty()) {
        draft.custom.remove(WEAPONS_KEY);
    } else {
        draft.custom.insert(WEAPONS_KEY.into(), v.join(","));
    }
}

/// Where the draft notes which of the player's characters it rebuilds: an
/// upload then replaces that one instead of adding a new character.
const REBUILDS_KEY: &str = "_rebuilds";

pub fn rebuilds(draft: &Character) -> Option<String> {
    draft.custom.get(REBUILDS_KEY).filter(|s| !s.is_empty()).cloned()
}

pub fn set_rebuilds(draft: &mut Character, id: Option<&str>) {
    match id {
        Some(id) if !id.is_empty() => {
            draft.custom.insert(REBUILDS_KEY.into(), id.to_string());
        }
        _ => {
            draft.custom.remove(REBUILDS_KEY);
        }
    }
}

/// Where the draft notes the picks still open (skills, spells, feature
/// choices) as the builder last showed them: a draft goes to the DM by
/// itself only once nothing is left to pick.
const OPEN_KEY: &str = "_open";

/// The picks still open in the draft, e.g. "2 skill(s)", "Fighting Style (1 more)".
pub fn open_picks(draft: &Character) -> Vec<String> {
    draft.custom.get(OPEN_KEY).map(|s| s.split(" · ").filter(|p| !p.is_empty()).map(String::from).collect()).unwrap_or_default()
}

pub(crate) fn set_open_picks(draft: &mut Character, open: &[String]) {
    if open.is_empty() {
        draft.custom.remove(OPEN_KEY);
    } else {
        let v = open.join(" · ");
        if draft.custom.get(OPEN_KEY) != Some(&v) {
            draft.custom.insert(OPEN_KEY.into(), v);
        }
    }
}

/// Where the draft stands with the DM, in one short line and its colour:
/// shown at the top of the builder and on the list of characters.
pub fn draft_state(app: &mut PlayerApp, lib: Option<&Library>) -> (String, egui::Color32) {
    let form = app.upload_form();
    if app.draft_sending.is_some() {
        return ("⬆  Sending to the DM…".into(), theme::ORANGE);
    }
    if app.draft_sent.as_ref() == Some(&form) && app.draft_made.is_some() {
        return ("✓  The DM has this character".into(), theme::GOOD);
    }
    if app.draft_refused.as_ref() == Some(&form) {
        return ("✗  The DM's server didn't take it (see the bottom)".into(), theme::BAD);
    }
    let problem = match lib {
        Some(lib) => app.draft_problem_with(lib),
        None => Some("the campaign's content isn't here yet".to_string()),
    };
    if let Some(p) = problem {
        let mut c = p.chars();
        let p = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
        return (format!("Not ready: {p}"), theme::MUTED);
    }
    let open = open_picks(&app.draft);
    if !open.is_empty() {
        return (format!("Not ready: still to choose {}", open.join(", ")), theme::MUTED);
    }
    if app.sends_by_itself() {
        return ("⬆  Ready: going to the DM in a moment".into(), theme::ORANGE);
    }
    // not assigned to a game: it stays on this device
    if assigned_game(&app.draft).is_none() && rebuilds(&app.draft).is_none() {
        return ("Ready: kept on this phone. To play it with a DM, pick their game on the Finish tab".into(), theme::MUTED);
    }
    let given_by_dm = app.seat.as_ref().map(|s| s.character.is_some() && !s.made_character).unwrap_or(false);
    let text = if !app.online {
        "Ready: goes to its game's DM when you join it".to_string()
    } else if app.game_live() {
        "Ready: kept until the game is over".to_string()
    } else if given_by_dm {
        "Ready: the DM gave you your character; ask the DM to make your own".to_string()
    } else if rebuilds(&app.draft).is_none() && !app.server_keeps_all() {
        "Ready, but the DM's app is older and would replace your character: update the DM app to keep both".to_string()
    } else if let Some(id) = rebuilds(&app.draft) {
        let name = app.my_characters().into_iter().find(|c| c.id == id).map(|c| c.name).unwrap_or(id);
        format!("Ready: tap Replace at the bottom to update {name}")
    } else {
        "Ready".to_string()
    };
    (text, theme::MUTED)
}

/// The languages a character speaks from one origin (`only`, the race's or
/// background's name): the ones it gives (locked in), then a dropdown for
/// each one it lets them choose. The picks of every origin sit on the draft
/// in order, blank until chosen. Returns how many of this origin's are open.
fn languages_section(ui: &mut egui::Ui, draft: &mut Character, all: &[String], species: Option<&dnd_core::Species>, background: Option<&dnd_core::Background>, only: &str) -> usize {
    let fixed = builder::fixed_languages(species, background);
    let slots = builder::language_slots(species, background);
    // one pick per slot; a pick the race or background now gives outright goes
    draft.languages.resize(slots.len(), String::new());
    for l in draft.languages.iter_mut() {
        if fixed.iter().any(|(x, _)| x.eq_ignore_ascii_case(l)) {
            l.clear();
        }
    }
    let mine = |from: &str| from == only;
    if !fixed.iter().any(|(_, f)| mine(f)) && !slots.iter().any(|f| mine(f)) {
        return 0;
    }
    theme::section_help(ui, "Languages", "languages");
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        for (l, from) in fixed.iter().filter(|(_, f)| mine(f)) {
            ui.horizontal(|ui| {
                ui.label(theme::accent("✓"));
                ui.label(egui::RichText::new(l).strong());
                ui.label(theme::muted(format!("from {from}")).small());
            });
        }
        for (i, from) in slots.iter().enumerate().filter(|(_, f)| mine(f)) {
            let cur = draft.languages[i].clone();
            ui.add_space(4.0);
            ui.label(theme::muted(format!("Your choice, from {from}")).small());
            {
                let shown = if cur.is_empty() { "Choose a language…".to_string() } else { cur.clone() };
                egui::ComboBox::from_id_salt(("language", i)).selected_text(shown).width(ui.available_width().min(260.0)).height(420.0).show_ui(ui, |ui| {
                    if ui.selectable_label(cur.is_empty(), "— none yet —").clicked() {
                        draft.languages[i].clear();
                    }
                    for l in all {
                        // not one they speak already, nor picked in another slot
                        let taken = fixed.iter().any(|(x, _)| x.eq_ignore_ascii_case(l)) || draft.languages.iter().enumerate().any(|(j, x)| j != i && x == l);
                        if !taken && ui.selectable_label(cur == *l, l).clicked() {
                            draft.languages[i] = l.clone();
                        }
                    }
                });
            }
        }
    });
    let open = draft.languages.iter().zip(&slots).filter(|(l, f)| l.is_empty() && mine(f)).count();
    if open > 0 {
        ui.label(theme::muted(format!("{open} language(s) still to choose.")).small());
    }
    open
}

/// The spells a race gives, for its card: "Thaumaturgy, Hellish Rebuke
/// (level 3), choose one wizard cantrip". Empty when it gives none.
fn race_spells_line(lib: &Library, s: &dnd_core::Species) -> String {
    let mut parts: Vec<String> = Vec::new();
    for t in &s.traits {
        let at = if t.level > 1 { format!(" (level {})", t.level) } else { String::new() };
        for id in &t.spells {
            let name = lib.spells.get(id).map(|x| x.name.clone()).unwrap_or_else(|| id.replace('_', " "));
            parts.push(format!("{name}{at}"));
        }
        if let Some(sc) = &t.spell_choice {
            parts.push(format!("choose {}{at}", sc.describe()));
        }
    }
    parts.join(", ")
}

/// What a race, class or background gives in tools, languages and starting
/// equipment, one short line each, for its card in the builder. A grant
/// with nothing in it is left out.
fn grant_lines(
    ui: &mut egui::Ui,
    tools: (Vec<(String, String)>, Vec<builder::ToolSlot>),
    languages: (Vec<(String, String)>, usize),
    gear: &[String],
    items: &std::collections::BTreeMap<String, String>,
) {
    // tools: the ones given outright, then each choice (slots come one per pick)
    let (fixed, slots) = tools;
    let mut parts: Vec<String> = fixed.into_iter().map(|(t, _)| t).collect();
    let mut i = 0;
    while i < slots.len() {
        let n = slots[i..].iter().take_while(|s| s.label == slots[i].label).count();
        parts.push(if n > 1 { format!("choose {n}: {}", slots[i].label) } else { format!("choose {}", slots[i].label) });
        i += n;
    }
    if !parts.is_empty() {
        ui.label(theme::accent(format!("tools: {}", parts.join(", "))).small());
    }
    // languages
    let (fixed, extra) = languages;
    let mut parts: Vec<String> = fixed.into_iter().map(|(l, _)| l).collect();
    if extra > 0 {
        parts.push(format!("{extra} of your choice"));
    }
    if !parts.is_empty() {
        ui.label(theme::accent(format!("languages: {}", parts.join(", "))).small());
    }
    // equipment: one entry per line, "or" where there is a choice
    let lines: Vec<String> = gear
        .iter()
        .map(|line| builder::gear_options(line, items).iter().map(|o| builder::gear_option_text(o, items)).collect::<Vec<_>>().join(" or "))
        .filter(|s| !s.is_empty())
        .collect();
    if !lines.is_empty() {
        ui.label(theme::accent(format!("equipment: {}", lines.join("; "))).small());
    }
}

/// The tools a character is proficient with from one origin (`only`, the
/// race's, class's or background's name): the ones it gives (locked in),
/// then a dropdown for each one to choose, listing only the tools that
/// choice allows. The picks of every origin sit on the draft in order,
/// blank until chosen. Returns how many of this origin's are open.
fn tools_section(ui: &mut egui::Ui, draft: &mut Character, rules: &dnd_core::Rules, species: Option<&dnd_core::Species>, class: Option<&dnd_core::Class>, second: Option<&dnd_core::Class>, background: Option<&dnd_core::Background>, only: &str) -> usize {
    let (fixed, slots) = builder::tool_grants_with(rules, species, class, second, background);
    draft.tool_proficiencies.resize(slots.len(), String::new());
    // a pick that no longer fits its slot (another race, class or background) goes
    for (p, slot) in draft.tool_proficiencies.iter_mut().zip(&slots) {
        if !p.is_empty() && (!slot.options.contains(p) || fixed.iter().any(|(x, _)| x.eq_ignore_ascii_case(p))) {
            p.clear();
        }
    }
    let mine = |from: &str| from == only;
    if !fixed.iter().any(|(_, f)| mine(f)) && !slots.iter().any(|s| mine(&s.from)) {
        return 0;
    }
    theme::section_help(ui, "Tools", "tools");
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        for (t, from) in fixed.iter().filter(|(_, f)| mine(f)) {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::accent("✓"));
                ui.label(egui::RichText::new(t).strong());
                ui.label(theme::muted(format!("from {from}")).small());
            });
        }
        for (i, slot) in slots.iter().enumerate().filter(|(_, s)| mine(&s.from)) {
            let cur = draft.tool_proficiencies[i].clone();
            ui.add_space(4.0);
            ui.add(egui::Label::new(theme::muted(format!("Your choice of {}, from {}", slot.label, slot.from)).small()).wrap());
            let shown = if cur.is_empty() { "Choose a tool…".to_string() } else { cur.clone() };
            egui::ComboBox::from_id_salt(("tool", i)).selected_text(shown).width(ui.available_width().min(260.0)).height(420.0).show_ui(ui, |ui| {
                if ui.selectable_label(cur.is_empty(), "— none yet —").clicked() {
                    draft.tool_proficiencies[i].clear();
                }
                for t in &slot.options {
                    let taken = fixed.iter().any(|(x, _)| x.eq_ignore_ascii_case(t)) || draft.tool_proficiencies.iter().enumerate().any(|(j, x)| j != i && x == t);
                    if !taken && ui.selectable_label(cur == *t, t).clicked() {
                        draft.tool_proficiencies[i] = t.clone();
                    }
                }
            });
        }
    });
    let open = draft.tool_proficiencies.iter().zip(&slots).filter(|(t, s)| t.is_empty() && mine(&s.from)).count();
    if open > 0 {
        ui.label(theme::muted(format!("{open} tool(s) still to choose.")).small());
    }
    open
}

/// Hit points per level of one of the draft's classes (`ci`): the average
/// unless the player picks a higher number they rolled or rolls here (never
/// under the average). The first class's 1st level takes the whole die; a
/// class taken later (multiclassing) has no such level. Kept on the class as
/// one hit die result per level, 0 for the average. `name` labels a second
/// class's rows; `total` shows the hit points at the end.
fn hit_points_section(ui: &mut egui::Ui, draft: &mut Character, ci: usize, name: Option<&str>, die: u32, level: u32, total: Option<(u32, i32)>, con: i32) {
    let Some(cl) = draft.classes.get_mut(ci) else { return };
    let avg = builder::hit_die_average(die);
    let first = ci == 0;
    // one entry per level; 0 = not set (the average)
    cl.hp_rolls.resize(level as usize, 0);
    if first {
        cl.hp_rolls[0] = die;
    }
    let from = if first { 1 } else { 0 };
    // a pick at or under the average (from an older draft) is just the average
    for r in cl.hp_rolls.iter_mut().skip(from) {
        if *r <= avg {
            *r = 0;
        }
    }
    if first {
        theme::section_help(ui, "Hit points", "hit_points");
        ui.label(theme::muted(format!("Level 1 gives the whole d{die}. For each level after, take the average ({avg}), pick a higher number you rolled at the table, or roll here. You never get less than the average. Your Constitution ({}) is added to each.", super::bonus(con))).small());
    } else if let Some(n) = name {
        ui.add_space(6.0);
        ui.label(egui::RichText::new(format!("{n} levels (d{die}, average {avg})")).strong());
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("🎲 Roll all").clicked() {
            let mut rng = dnd_core::Rng::from_time();
            for r in cl.hp_rolls.iter_mut().skip(from) {
                *r = builder::roll_level_hit_points(die, &mut rng);
            }
        }
        if ui.button("Use average").clicked() {
            for r in cl.hp_rolls.iter_mut().skip(from) {
                *r = 0;
            }
        }
    });
    for lvl in from..level as usize {
        let cur = cl.hp_rolls[lvl];
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let label = match name {
                    Some(n) => format!("{n} {}", lvl + 1),
                    None => format!("Level {}", lvl + 1),
                };
                ui.label(egui::RichText::new(label).strong().size(16.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let gain = (if cur == 0 { avg } else { cur } as i32 + con).max(1);
                    ui.label(theme::accent(format!("+{gain} HP")).strong());
                    if ui.button("🎲").on_hover_text(format!("Roll a d{die} (at least {avg})")).clicked() {
                        cl.hp_rolls[lvl] = builder::roll_level_hit_points(die, &mut dnd_core::Rng::from_time());
                    }
                    let shown = if cur == 0 { format!("{avg} (average)") } else { cur.to_string() };
                    egui::ComboBox::from_id_salt(("hp_level", ci, lvl)).selected_text(shown).width(110.0).height(420.0).show_ui(ui, |ui| {
                        if ui.selectable_label(cur == 0, format!("{avg} (average)")).clicked() {
                            cl.hp_rolls[lvl] = 0;
                        }
                        // never under the average: the lowest real number is the one after it
                        for v in (avg + 1)..=die {
                            if ui.selectable_label(cur == v, v.to_string()).clicked() {
                                cl.hp_rolls[lvl] = v;
                            }
                        }
                    });
                });
            });
        });
    }
    // a later class with nothing rolled stays empty: all averages
    if !first && cl.hp_rolls.iter().all(|r| *r == 0) {
        cl.hp_rolls.clear();
    }
    if let Some((at, hp)) = total {
        ui.label(theme::accent(format!("Hit points at level {at}: {hp}")).strong());
    }
}

/// Where the player's own text for a suggestion list is kept on the draft
/// (only on this device: the upload carries the text in its field).
fn own_key(t: &dnd_core::SuggestionTable) -> String {
    format!("_suggest:{}:{}", t.fills, t.name)
}

/// One suggestion list: a single pick from its ideas, a roll, or the
/// player's own text, written into the field the list fills.
fn suggestion_card(ui: &mut egui::Ui, draft: &mut Character, t: &dnd_core::SuggestionTable) {
    let key = own_key(t);
    // a list meant for the backstory keeps its pick apart from the backstory text
    let apart = builder::kept_apart(&t.fills);
    if apart && !draft.background_picks.contains_key(&t.name) {
        // an older draft with the idea inside the backstory: move it out
        if let Some(line) = builder::picked_suggestion(draft, &t.fills, &t.options).cloned() {
            builder::pick_suggestion(draft, &t.fills, &t.options, &[], &line);
            draft.background_picks.insert(t.name.clone(), line);
        }
    }
    let own: Option<String> = if apart {
        draft.custom.get(&key).map(|_| draft.background_picks.get(&t.name).cloned().unwrap_or_default())
    } else {
        draft.custom.get(&key).cloned()
    };
    let own_text = own.clone().unwrap_or_default();
    let picked = if apart {
        draft.background_picks.get(&t.name).filter(|_| own.is_none()).and_then(|p| t.options.iter().find(|o| *o == p)).cloned()
    } else {
        builder::picked_suggestion(draft, &t.fills, &t.options).cloned()
    };
    // choosing an idea (or nothing): the player's own text goes
    let choose = |draft: &mut Character, line: &str| {
        if apart {
            if line.is_empty() {
                draft.background_picks.remove(&t.name);
            } else {
                draft.background_picks.insert(t.name.clone(), line.to_string());
            }
        } else {
            builder::pick_suggestion(draft, &t.fills, &t.options, &[own_text.as_str()], line);
        }
        draft.custom.remove(&key);
    };
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.horizontal(|ui| {
            let room = theme::Room::new(ui, ("suggest", &t.name));
            ui.vertical(|ui| {
                room.limit(ui);
                ui.label(theme::accent(&t.name).strong());
                let target = builder::suggestion_field_label(&t.fills);
                if apart {
                    ui.label(theme::muted("pick one · kept with your background, apart from your backstory").small());
                } else if !target.is_empty() {
                    ui.label(theme::muted(format!("goes in {target} · pick one")).small());
                }
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("🎲 Roll").clicked() && !t.options.is_empty() {
                    let others: Vec<&String> = t.options.iter().filter(|o| Some(*o) != picked.as_ref()).collect();
                    if !others.is_empty() {
                        let n = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.subsec_nanos() as usize).unwrap_or(0);
                        let line = others[n % others.len()].clone();
                        choose(draft, &line);
                    }
                }
            });
        });
        for (n, o) in t.options.iter().enumerate() {
            let on = own.is_none() && picked.as_ref() == Some(o);
            let text = egui::RichText::new(format!("{}. {o}", n + 1)).size(14.0);
            if theme::chip(ui, on, text).clicked() {
                // replaces the other idea, or their own text; tapped again, clears it
                choose(draft, if on { "" } else { o });
            }
        }
        // their own text, in place of the ideas
        if theme::chip(ui, own.is_some(), egui::RichText::new("✏  Write your own").size(14.0)).clicked() {
            if own.is_some() {
                choose(draft, "");
            } else {
                choose(draft, "");
                draft.custom.insert(key.clone(), String::new());
            }
        }
        if own.is_some() {
            let mut text = own_text.clone();
            let hint = format!("Your own {}", t.name.to_lowercase());
            if ui.add(crate::theme::line_edit(&mut text).hint_text(hint).char_limit(200).desired_width(f32::INFINITY)).changed() {
                if apart {
                    // their own words are the pick; the key only marks "writing my own"
                    draft.background_picks.insert(t.name.clone(), text.clone());
                } else {
                    set_own_line(draft, &t.fills, &own_text, &text);
                }
                draft.custom.insert(key.clone(), text);
            }
        }
    });
}

/// Swap the player's old text for their new text in the field, leaving the
/// rest of it alone.
fn set_own_line(draft: &mut Character, fills: &str, old: &str, new: &str) {
    let Some(field) = builder::suggestion_field(draft, fills) else { return };
    let (old, new) = (old.trim(), new.trim());
    let mut lines: Vec<&str> = field.lines().collect();
    match lines.iter().position(|l| !old.is_empty() && l.trim() == old) {
        Some(i) if new.is_empty() => {
            lines.remove(i);
        }
        Some(i) => lines[i] = new,
        None if !new.is_empty() => lines.push(new),
        None => {}
    }
    let joined = lines.join("\n");
    *field = joined;
}

fn set_gear_choices(draft: &mut Character, v: &[usize]) {
    if v.iter().all(|c| *c == 0) {
        draft.custom.remove(GEAR_KEY);
    } else {
        draft.custom.insert(GEAR_KEY.into(), v.iter().map(|c| c.to_string()).collect::<Vec<_>>().join(","));
    }
}

/// The level the player picked for the draft, or the campaign's default.
pub fn draft_level(app: &PlayerApp) -> u32 {
    // multiclassed: the classes' levels added up
    if app.draft.classes.len() > 1 {
        return app.draft.classes.iter().map(|c| c.level).sum::<u32>().clamp(1, 20);
    }
    app.draft.classes.first().map(|c| c.level).filter(|l| *l > 0).unwrap_or_else(|| app.start_level()).clamp(1, 20)
}

/// The pop-up after Save and exit when something is still missing: what it
/// is, and whether to save and go back to the main page anyway.
fn save_exit_popup(app: &mut PlayerApp, ctx: &egui::Context) {
    let Some(missing) = app.ui_state.save_exit_ask.clone() else { return };
    let mut leave = false;
    let mut stay = false;
    let r = egui::Modal::new(egui::Id::new("save_exit_popup")).show(ctx, |ui| {
        ui.set_width((ctx.screen_rect().width() - 48.0).clamp(240.0, 380.0));
        ui.label(egui::RichText::new("Your character isn't finished").strong().size(18.0));
        ui.label(theme::muted("Still missing:"));
        egui::ScrollArea::vertical().max_height(ctx.screen_rect().height() * 0.4).show(ui, |ui| {
            for m in &missing {
                let mut c = m.chars();
                let m = c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default();
                ui.label(egui::RichText::new(format!("• {m}")).color(theme::ORANGE));
            }
        });
        ui.add_space(6.0);
        ui.label("Are you sure you want to save and exit? It is kept on this device, and you can finish it later from Your characters.");
        ui.add_space(8.0);
        let wide = ui.available_width();
        if ui.add(theme::primary("Save and exit").min_size(egui::vec2(wide, 46.0))).clicked() {
            leave = true;
        }
        ui.add_space(4.0);
        if ui.add(egui::Button::new("Keep building").min_size(egui::vec2(wide, 40.0))).clicked() {
            stay = true;
        }
    });
    if leave {
        app.save_and_exit();
    } else if stay || r.should_close() {
        app.ui_state.save_exit_ask = None;
    }
}

pub fn show(app: &mut PlayerApp, ctx: &egui::Context) {
    save_exit_popup(app, ctx);
    let (inset_top, inset_bottom) = crate::system_insets(ctx);
    let level = draft_level(app);
    egui::TopBottomPanel::top("create_top").frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin { left: 12, right: 12, top: 12 + inset_top as i8, bottom: 12 })).show(ctx, |ui| {
        ui.horizontal(|ui| {
            if ui.button("‹").clicked() {
                app.leave_builder();
            }
            ui.heading(theme::accent("Make your character"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let dot = if app.online { ("⏺", theme::GOOD) } else { ("○", theme::MUTED) };
                ui.label(egui::RichText::new(dot.0).color(dot.1));
            });
        });
        // the name stays in view on every tab
        ui.add(crate::theme::line_edit(&mut app.draft.name).hint_text("Your character's name").char_limit(60).desired_width(f32::INFINITY));
        let saved = if app.draft == app.draft_saved { "✓ saved on this phone" } else { "saving…" };
        ui.label(theme::muted(format!("Level {level} · {saved}")));
        let lib = app.builder_lib.take();
        let (state, colour) = draft_state(app, lib.as_ref());
        app.builder_lib = lib;
        // tapped: the Finish tab lists what is left, each with a way to it
        let r = ui.add(egui::Label::new(egui::RichText::new(state).color(colour)).wrap().sense(egui::Sense::click()));
        if r.clicked() {
            set_tab(app, CreateTab::Finish);
        }
        if app.builder.is_some() {
            ui.add_space(4.0);
            tab_strip(app, ui);
        }
    });
    egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin { left: 14, right: 0, top: 10, bottom: 14 + inset_bottom as i8 })).show(ctx, |ui| {
        // borrow the options out of the app while the form edits the draft
        match (app.builder.take(), app.builder_lib.take()) {
            (Some(opts), Some(lib)) => {
                // DND_PLAYER_SCROLL=<points> starts scrolled down (screenshots)
                let mut area = egui::ScrollArea::vertical();
                if std::mem::take(&mut app.ui_state.create_scroll_top) {
                    area = area.vertical_scroll_offset(0.0);
                }
                if let Some(y) = std::env::var("DND_PLAYER_SCROLL").ok().and_then(|v| v.parse::<f32>().ok()) {
                    area = area.vertical_scroll_offset(y);
                }
                theme::page_scroll(ui, area, 14, |ui| form(app, ui, &opts, &lib, level));
                app.builder = Some(opts);
                app.builder_lib = Some(lib);
            }
            (o, l) => {
                app.builder = o;
                app.builder_lib = l;
                ui.add_space(30.0);
                ui.label(theme::muted("Connect to the DM once so this device can download the races, classes and backgrounds of the campaign. After that you can build characters anywhere."));
            }
        }
    });
}

/// "A martial weapon" from "a martial weapon".
fn capitalise(s: &str) -> String {
    let mut c = s.chars();
    c.next().map(|f| f.to_uppercase().collect::<String>() + c.as_str()).unwrap_or_default()
}

/// Show another builder tab, from its top.
fn set_tab(app: &mut PlayerApp, t: CreateTab) {
    if app.ui_state.create_tab != t {
        app.ui_state.create_tab = t;
        app.ui_state.create_scroll_top = true;
    }
}

/// The builder's tabs, wrapping onto a second row on a narrow screen so all
/// of them stay in view: a tick on a finished tab, an orange count on one
/// with picks still open.
fn tab_strip(app: &mut PlayerApp, ui: &mut egui::Ui) {
    let status = app.ui_state.create_status.clone();
    let mut go: Option<CreateTab> = None;
    {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().button_padding = egui::vec2(10.0, 7.0);
            ui.spacing_mut().item_spacing.x = 6.0;
            for t in status.tabs() {
                let i = t.index();
                let on = app.ui_state.create_tab == t;
                let open = status.open[i];
                let mut text = egui::text::LayoutJob::default();
                let base = egui::TextFormat { font_id: egui::FontId::proportional(15.0), color: if on { egui::Color32::BLACK } else { theme::TEXT }, ..Default::default() };
                text.append(t.label(), 0.0, base.clone());
                if open > 0 {
                    text.append(&format!(" •{open}"), 0.0, egui::TextFormat { color: if on { egui::Color32::BLACK } else { theme::ORANGE }, ..base });
                } else if status.done[i] {
                    text.append(" ✓", 0.0, egui::TextFormat { color: if on { egui::Color32::BLACK } else { theme::GOOD }, ..base });
                }
                if ui.add(egui::Button::new(text).fill(if on { theme::ORANGE } else { theme::CARD })).clicked() {
                    go = Some(t);
                }
            }
        });
    }
    if let Some(t) = go {
        set_tab(app, t);
    }
}

/// [`chips`] with the setting-specific options after the general ones, a
/// row per setting under its name.
fn chips_by_setting(ui: &mut egui::Ui, current: &mut String, options: &[(String, String)], setting: &dyn Fn(&str) -> String) -> bool {
    let mut changed = false;
    for (gi, (world, list)) in crate::ui::by_setting(options.iter().cloned(), |(id, _)| setting(id)).into_iter().enumerate() {
        if !world.is_empty() {
            crate::ui::setting_heading(ui, &world, gi == 1);
        }
        changed |= chips(ui, current, &list);
    }
    changed
}

/// Under a pick from one world only: which world ("Spelljammer setting").
fn setting_tag(ui: &mut egui::Ui, setting: &str) {
    if !setting.is_empty() {
        ui.label(theme::accent(format!("{setting} setting")).small());
    }
}

/// A row of tappable choices; returns true when the selection changed.
fn chips(ui: &mut egui::Ui, current: &mut String, options: &[(String, String)]) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().button_padding = egui::vec2(12.0, 8.0);
        for (id, name) in options {
            if theme::chip(ui, current == id, egui::RichText::new(name).size(16.0)).clicked() && current != id {
                *current = id.clone();
                changed = true;
            }
        }
    });
    changed
}

/// Choices with more options than this get drop-downs instead of buttons.
const LONG_LIST: usize = 12;

/// A drop-down list for long lists (races, backgrounds, feats): (id, name,
/// what it still needs, when the character doesn't qualify yet; shown in
/// red). Returns the id tapped in the list, if any; `prompt` is shown while
/// nothing is picked. `setting` gives an id's setting ("Spelljammer"; "" for
/// general options): those come last, under a heading per setting.
fn dropdown(ui: &mut egui::Ui, salt: impl std::hash::Hash, current: &str, prompt: &str, options: &[(String, String, Option<String>)], setting: &dyn Fn(&str) -> String) -> Option<String> {
    dropdown_locked(ui, salt, current, prompt, options, setting, &[])
}

/// [`dropdown`] with some options shown in red and not tappable (`locked`:
/// ids, e.g. a skill the character already has).
fn dropdown_locked(ui: &mut egui::Ui, salt: impl std::hash::Hash, current: &str, prompt: &str, options: &[(String, String, Option<String>)], setting: &dyn Fn(&str) -> String, locked: &[String]) -> Option<String> {
    let shown = options.iter().find(|(id, _, _)| id == current).map(|(_, n, _)| n.clone()).unwrap_or_else(|| prompt.to_string());
    let mut tapped = None;
    ui.spacing_mut().interact_size.y = ui.spacing().interact_size.y.max(36.0);
    let groups = crate::ui::by_setting(options.iter(), |(id, _, _)| setting(id));
    egui::ComboBox::from_id_salt(salt)
        .selected_text(egui::RichText::new(shown).size(16.0))
        .width(ui.available_width().min(420.0))
        .height(460.0)
        .show_ui(ui, |ui| {
            ui.spacing_mut().button_padding = egui::vec2(10.0, 8.0);
            for (gi, (world, list)) in groups.iter().enumerate() {
                if !world.is_empty() {
                    crate::ui::setting_heading(ui, world, gi == 1);
                }
                for (id, name, why) in list {
                    if locked.contains(id) && id != current {
                        ui.add_enabled(false, egui::SelectableLabel::new(false, egui::RichText::new(format!("{name}  (already have)")).size(16.0).color(theme::BAD)));
                        continue;
                    }
                    let text = match why {
                        Some(_) => egui::RichText::new(format!("{name}  ✗")).size(16.0).color(theme::BAD),
                        None if !world.is_empty() => egui::RichText::new(name).size(16.0).color(crate::ui::SETTING_TEXT),
                        None => egui::RichText::new(name).size(16.0),
                    };
                    if ui.selectable_label(id == current, text).clicked() {
                        tapped = Some(id.clone());
                    }
                }
            }
        });
    tapped
}

/// [`dropdown`] for a list where nothing is locked; true when the pick changed.
fn dropdown_pick(ui: &mut egui::Ui, salt: impl std::hash::Hash, current: &mut String, prompt: &str, options: &[(String, String)], setting: &dyn Fn(&str) -> String) -> bool {
    let options: Vec<(String, String, Option<String>)> = options.iter().map(|(i, n)| (i.clone(), n.clone(), None)).collect();
    match dropdown(ui, salt, current, prompt, &options, setting) {
        Some(id) if id != *current => {
            *current = id;
            true
        }
        _ => false,
    }
}

fn text_area(ui: &mut egui::Ui, label: &str, hint: &str, value: &mut String) {
    ui.label(theme::muted(label));
    ui.add(egui::TextEdit::multiline(value).hint_text(hint).desired_rows(3).desired_width(f32::INFINITY));
    ui.add_space(4.0);
}

fn same_numbers(a: &[i32], b: &[i32]) -> bool {
    let (mut a, mut b) = (a.to_vec(), b.to_vec());
    a.sort();
    b.sort();
    a == b
}

fn deal(draft: &mut Character, pool: &[i32]) {
    for (k, v) in ABILITY_KEYS.iter().zip(pool.iter()) {
        draft.base_abilities.set(k, *v);
    }
}

/// Where a section draws: the page when its tab is on show, otherwise an
/// invisible area. Every section runs on every frame either way, so picks
/// that no longer fit are cleared and every tab's open picks are counted.
fn sect<'a>(page: &'a mut egui::Ui, hidden: &'a mut egui::Ui, on_show: bool) -> &'a mut egui::Ui {
    if on_show {
        page
    } else {
        hidden
    }
}

fn form(app: &mut PlayerApp, page: &mut egui::Ui, opts: &BuilderOptions, lib: &Library, level: u32) {
    if !app.status.is_empty() && app.status_at.elapsed().as_secs() < 12 {
        page.colored_label(if app.status_error { theme::BAD } else { theme::GOOD }, &app.status);
    }
    // the tab on show; Spells only for a character with spells (as last counted)
    let mut tab = app.ui_state.create_tab;
    if tab == CreateTab::Spells && app.ui_state.create_status.counted && !app.ui_state.create_status.has_spells {
        tab = CreateTab::Gear;
        app.ui_state.create_tab = tab;
    }
    let mut hidden = page.new_child(egui::UiBuilder::new().id_salt("create_hidden").invisible().max_rect(page.max_rect()));
    // what each tab still needs, and each open pick with the tab it is on
    let mut st = TabStatus { counted: true, ..Default::default() };
    let mut todo: Vec<(Option<CreateTab>, String)> = Vec::new();
    let ix = |t: CreateTab| t.index();

    // ------------------------------------------------------------ level (Class tab)
    let ui = sect(page, &mut hidden, tab == CreateTab::Class);
    theme::section(ui, "Level");
    let mut level = level;
    egui::ComboBox::from_id_salt("draft_level").selected_text(format!("Level {level}")).width(120.0).height(400.0).show_ui(ui, |ui| {
        for l in 1..=20u32 {
            ui.selectable_value(&mut level, l, format!("Level {l}"));
        }
    });
    if app.draft.classes.len() > 1 {
        if level < 2 {
            // one level can't be shared: back to a single class
            app.draft.classes.truncate(1);
            app.draft.classes[0].level = level;
        } else {
            // the second class keeps its levels (at least one left for the first); the first takes the rest
            let second = app.draft.classes[1].level.clamp(1, level - 1);
            app.draft.classes[1].level = second;
            app.draft.classes[0].level = level - second;
        }
    } else {
        match app.draft.classes.first_mut() {
            Some(c) => c.level = level,
            // no class yet: keep the pick until one is chosen
            None => app.draft.classes = vec![ClassLevel { level, ..Default::default() }],
        }
    }
    if level > 1 {
        ui.label(theme::muted("Your total level. Share it between two classes under Multiclass below.").small());
    }
    let sheet: Sheet = dnd_core::derive(&app.draft, lib);
    // what this character qualifies for; the DM may allow more
    let renv = dnd_core::requirements::env(&app.draft, &sheet);
    let free = app.seat.as_ref().map(|s| s.allow_rule_breaks).unwrap_or(false);
    let rolled: Vec<i32> = app.seat.as_ref().map(|s| s.rolled.clone()).unwrap_or_default();
    let replacing = app.seat.as_ref().filter(|s| s.made_character).map(|s| s.character_name.clone());

    // ------------------------------------------------------------ species (Race tab)
    let ui = sect(page, &mut hidden, tab == CreateTab::Race);
    theme::section(ui, "Race");
    let list: Vec<(String, String)> = opts.species.iter().map(|s| (s.id.clone(), s.name.clone())).collect();
    dropdown_pick(ui, "race_pick", &mut app.draft.species, "Choose a race…", &list, &|id| opts.setting(dnd_core::Kind::Species, id).to_string());
    setting_tag(ui, opts.setting(dnd_core::Kind::Species, &app.draft.species));
    if let Some(s) = opts.species.iter().find(|s| s.id == app.draft.species) {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut facts = vec![format!("speed {} ft.", s.speed)];
            if !s.size.is_empty() {
                facts.push(s.size.clone());
            }
            if s.darkvision > 0 {
                facts.push(format!("darkvision {} ft.", s.darkvision));
            }
            ui.label(theme::accent(facts.join(" · ")).small());
            grant_lines(
                ui,
                builder::tool_grants(&opts.rules, Some(s), None, None),
                (builder::fixed_languages(Some(s), None), builder::language_slots(Some(s), None).len()),
                &[],
                &opts.items,
            );
            let spells = race_spells_line(lib, s);
            if !spells.is_empty() {
                ui.label(theme::accent(format!("spells: {spells}")).small());
            }
            if !s.description.is_empty() {
                ui.label(&s.description);
            }
            for t in &s.traits {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::muted(format!("• {}", t.name)).small());
                    dnd_mapview::help::text(ui, &t.description);
                });
            }
        });
    }

    // ------------------------------------------------------------ class (Class tab)
    let ui = sect(page, &mut hidden, tab == CreateTab::Class);
    theme::section(ui, "Class");
    let list: Vec<(String, String)> = opts.classes.iter().map(|c| (c.id.clone(), c.name.clone())).collect();
    let mut class_id = app.draft.classes.first().map(|c| c.class.clone()).unwrap_or_default();
    if chips_by_setting(ui, &mut class_id, &list, &|id| opts.setting(dnd_core::Kind::Class, id).to_string()) {
        // a new first class: its own levels, subclass, improvements and gear start over
        let lvl = app.draft.classes.first().map(|c| c.level).filter(|l| *l > 0).unwrap_or(level);
        if app.draft.classes.is_empty() {
            app.draft.classes.push(ClassLevel::default());
        }
        app.draft.classes[0] = ClassLevel { class: class_id.clone(), level: lvl, ..Default::default() };
        if app.draft.classes.get(1).map(|c| c.class == class_id).unwrap_or(false) {
            // the same class twice is just more levels of it
            app.draft.classes.truncate(1);
            app.draft.classes[0].level = level;
        }
        app.draft.advancements.retain(|a| !a.class.is_empty());
        set_gear_choices(&mut app.draft, &[]);
    }
    let class = opts.classes.iter().find(|c| c.id == class_id);
    // the first class's own level (the total, unless multiclassed)
    let lvl1 = app.draft.classes.first().map(|c| c.level).filter(|l| *l > 0).unwrap_or(level);
    if let Some(c) = class {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            let mut facts = vec![format!("hit die d{}", c.hit_die)];
            if !c.primary_abilities.is_empty() {
                facts.push(format!("best with {}", c.primary_abilities.iter().map(|a| ability_name(a)).collect::<Vec<_>>().join(" / ")));
            }
            if !c.saving_throws.is_empty() {
                facts.push(format!("saves {}", c.saving_throws.iter().map(|a| a.to_uppercase()).collect::<Vec<_>>().join(", ")));
            }
            ui.label(theme::accent(facts.join(" · ")).small());
            grant_lines(ui, builder::tool_grants(&opts.rules, None, Some(c), None), (Vec::new(), 0), &c.starting_equipment, &opts.items);
            if !c.description.is_empty() {
                ui.label(&c.description);
            }
            for f in c.features.iter().filter(|f| f.level <= lvl1) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::muted(format!("• {} (level {})", f.name, f.level)).small());
                    dnd_mapview::help::text(ui, &f.description);
                });
            }
            let later = c.features.iter().filter(|f| f.level > lvl1).count();
            if later > 0 {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::muted(format!("+ {later} more features at higher levels")).small());
                    dnd_mapview::help::entry(ui, lib, dnd_core::Kind::Class, &c.id);
                });
            }
        });
    }

    // ------------------------------------------------------------ subclass
    let subs = class.map(|c| builder::subclass_options(c, lvl1, opts.subclasses.iter())).unwrap_or_default();
    let mut needs_subclass = false;
    if let Some(c) = class {
        let mut sub = app.draft.classes.first().and_then(|cl| cl.subclass.clone()).unwrap_or_default();
        if !subs.iter().any(|s| s.id == sub) {
            sub.clear();
        }
        if !subs.is_empty() {
            theme::section_help(ui, if c.subclass_label.is_empty() { "Subclass" } else { &c.subclass_label }, "subclass");
            let list: Vec<(String, String)> = subs.iter().map(|s| (s.id.clone(), s.name.clone())).collect();
            chips_by_setting(ui, &mut sub, &list, &|id| opts.setting(dnd_core::Kind::Subclass, id).to_string());
            // what each choice is, before you pick one
            if sub.is_empty() {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::muted("What are these?").small());
                    for s in &subs {
                        ui.label(theme::muted(&s.name).small());
                        dnd_mapview::help::entry(ui, lib, dnd_core::Kind::Subclass, &s.id);
                    }
                });
            }
            if let Some(s) = subs.iter().find(|s| s.id == sub) {
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    if !s.description.is_empty() {
                        ui.label(&s.description);
                    }
                    for f in s.features.iter().filter(|f| f.level <= lvl1) {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(theme::muted(format!("• {} (level {})", f.name, f.level)).small());
                            dnd_mapview::help::text(ui, &f.description);
                        });
                    }
                    if s.features.iter().any(|f| f.level > lvl1) {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(theme::muted("More features at higher levels").small());
                            dnd_mapview::help::entry(ui, lib, dnd_core::Kind::Subclass, &s.id);
                        });
                    }
                });
            }
            needs_subclass = sub.is_empty();
        }
        if let Some(cl) = app.draft.classes.first_mut() {
            cl.subclass = if sub.is_empty() { None } else { Some(sub) };
        }
    }

    // ------------------------------------------------------------ multiclass (Class tab)
    // a second class, by the SRD's rules: the scores must meet the prerequisite
    // of both classes, it gives only what multiclassing into it gives, and the
    // levels are shared out between the two
    let mut second: Option<&dnd_core::Class> = None;
    let mut multiclass_problems: Vec<String> = Vec::new();
    if let Some(c1) = class {
        theme::section_help(ui, "Multiclass", "multiclass");
        if app.draft.classes.len() < 2 {
            ui.label(theme::muted("Take some of your levels in a second class. Your scores must meet the requirements of both classes.").small());
            if level < 2 {
                ui.label(theme::muted("Needs a total level of 2 or more: raise your level above.").small());
            } else if ui.add(egui::Button::new(egui::RichText::new("➕  Add a second class").size(16.0)).min_size(egui::vec2(0.0, 44.0))).clicked() {
                app.draft.classes[0].level = level - 1;
                app.draft.classes.push(ClassLevel { level: 1, ..Default::default() });
            }
        } else {
            let mut id2 = app.draft.classes[1].class.clone();
            let note_id = egui::Id::new("multiclass_note");
            ui.label(theme::muted(format!("Your second class. {} needs {}.", c1.name, if c1.multiclass_prerequisite.is_empty() { "nothing" } else { &c1.multiclass_prerequisite })).small());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().button_padding = egui::vec2(12.0, 8.0);
                for c in opts.classes.iter().filter(|c| c.id != c1.id) {
                    let why = builder::multiclass_failure(c, &sheet.abilities).or_else(|| builder::multiclass_failure(c1, &sheet.abilities));
                    let on = id2 == c.id;
                    let r = theme::chip(ui, on, egui::RichText::new(&c.name).size(16.0));
                    if why.is_some() {
                        theme::red_outline(ui, r.rect);
                    }
                    if r.clicked() && !on {
                        if why.is_none() || free {
                            id2 = c.id.clone();
                            ui.ctx().data_mut(|d| d.remove::<String>(note_id));
                        } else if let Some(w) = &why {
                            // can't: say why instead of picking it
                            ui.ctx().data_mut(|d| d.insert_temp(note_id, w.clone()));
                        }
                    }
                }
            });
            if let Some(note) = ui.ctx().data(|d| d.get_temp::<String>(note_id)) {
                ui.label(egui::RichText::new(format!("{note}. Ask your DM if you want it anyway.")).color(theme::BAD).small());
            }
            ui.label(theme::muted(if free { "Red outline = your scores don't meet the requirements, but your DM allows it." } else { "Red outline = your scores don't meet the requirements (yours and your first class's)." }).small());
            if id2 != app.draft.classes[1].class {
                // another second class: its own subclass, improvements and picks start over
                let old = std::mem::take(&mut app.draft.classes[1].class);
                app.draft.advancements.retain(|a| a.class != old);
                let l2 = app.draft.classes[1].level;
                app.draft.classes[1] = ClassLevel { class: id2.clone(), level: l2, ..Default::default() };
                app.draft.custom.remove(SKILLS2_KEY);
            }
            second = opts.classes.iter().find(|c| c.id == app.draft.classes[1].class);
            if let Some(c2) = second {
                if !free {
                    multiclass_problems.extend([builder::multiclass_failure(c1, &sheet.abilities), builder::multiclass_failure(c2, &sheet.abilities)].into_iter().flatten());
                }
                // how the levels are shared out
                let mut l2 = app.draft.classes[1].level.clamp(1, level.saturating_sub(1).max(1));
                ui.horizontal_wrapped(|ui| {
                    ui.label(format!("{} {}  ·  {}", c1.name, level - l2, c2.name));
                    egui::ComboBox::from_id_salt("second_class_level").selected_text(l2.to_string()).width(64.0).height(400.0).show_ui(ui, |ui| {
                        for l in 1..level {
                            ui.selectable_value(&mut l2, l, l.to_string());
                        }
                    });
                });
                app.draft.classes[1].level = l2;
                app.draft.classes[0].level = level - l2;
                // what it gives
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(theme::accent(format!("hit die d{} · saving throws stay those of your first class", c2.hit_die)).small());
                    ui.label(theme::accent(format!("multiclassing gives: {}", multiclass_grant_text(c2, &opts.rules))).small());
                    for f in c2.features.iter().filter(|f| f.level <= l2) {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(theme::muted(format!("• {} (level {})", f.name, f.level)).small());
                            dnd_mapview::help::text(ui, &f.description);
                        });
                    }
                    let later = c2.features.iter().filter(|f| f.level > l2).count();
                    if later > 0 {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(theme::muted(format!("+ {later} more features at higher {} levels", c2.name)).small());
                            dnd_mapview::help::entry(ui, lib, dnd_core::Kind::Class, &c2.id);
                        });
                    }
                });
                // its subclass, once it reaches that level
                let subs2 = builder::subclass_options(c2, l2, opts.subclasses.iter());
                let mut sub2 = app.draft.classes[1].subclass.clone().unwrap_or_default();
                if !subs2.iter().any(|s| s.id == sub2) {
                    sub2.clear();
                }
                if !subs2.is_empty() {
                    theme::section(ui, &format!("{} {}", c2.name, if c2.subclass_label.is_empty() { "subclass" } else { &c2.subclass_label }));
                    let list: Vec<(String, String)> = subs2.iter().map(|s| (s.id.clone(), s.name.clone())).collect();
                    chips_by_setting(ui, &mut sub2, &list, &|id| opts.setting(dnd_core::Kind::Subclass, id).to_string());
                    if let Some(s) = subs2.iter().find(|s| s.id == sub2) {
                        theme::card().show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            if !s.description.is_empty() {
                                ui.label(&s.description);
                            }
                            for f in s.features.iter().filter(|f| f.level <= l2) {
                                ui.horizontal_wrapped(|ui| {
                                    ui.label(theme::muted(format!("• {} (level {})", f.name, f.level)).small());
                                    dnd_mapview::help::text(ui, &f.description);
                                });
                            }
                        });
                    }
                    if sub2.is_empty() {
                        multiclass_problems.push(format!("Pick {} for your {}", builder::a_or_an(&if c2.subclass_label.is_empty() { "subclass".to_string() } else { c2.subclass_label.to_lowercase() }), c2.name));
                    }
                }
                app.draft.classes[1].subclass = if sub2.is_empty() { None } else { Some(sub2) };
            } else {
                ui.label(theme::muted("Pick your second class above.").small());
                multiclass_problems.push("Pick your second class (or remove it)".into());
            }
            if ui.button("✖  Remove second class").clicked() {
                let old = app.draft.classes[1].class.clone();
                app.draft.advancements.retain(|a| a.class != old || old.is_empty());
                app.draft.classes.truncate(1);
                app.draft.classes[0].level = level;
                app.draft.custom.remove(SKILLS2_KEY);
                second = None;
                multiclass_problems.clear();
            }
        }
    }

    // ------------------------------------------------------------ background (Background tab)
    let ui = sect(page, &mut hidden, tab == CreateTab::Background);
    theme::section(ui, "Background");
    let mut list: Vec<(String, String)> = vec![(String::new(), "None".to_string())];
    list.extend(opts.backgrounds.iter().map(|b| (b.id.clone(), b.name.clone())));
    if !app.draft.background.is_empty() && !opts.backgrounds.iter().any(|b| b.id == app.draft.background) {
        app.draft.background.clear();
    }
    if dropdown_pick(ui, "background_pick", &mut app.draft.background, "None", &list, &|id| opts.setting(dnd_core::Kind::Background, id).to_string()) {
        set_gear_choices(&mut app.draft, &[]);
    }
    setting_tag(ui, opts.setting(dnd_core::Kind::Background, &app.draft.background));
    let background = opts.backgrounds.iter().find(|b| b.id == app.draft.background);
    if let Some(b) = background {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !b.skill_proficiencies.is_empty() {
                let names: Vec<String> = b.skill_proficiencies.iter().map(|k| opts.rules.skill(k).map(|s| s.name.clone()).unwrap_or_else(|| k.clone())).collect();
                ui.label(theme::accent(format!("skills: {}", names.join(", "))).small());
            }
            grant_lines(
                ui,
                builder::tool_grants(&opts.rules, None, None, Some(b)),
                (builder::fixed_languages(None, Some(b)), builder::language_slots(None, Some(b)).len()),
                &b.starting_equipment,
                &opts.items,
            );
            if !b.description.is_empty() {
                ui.label(&b.description);
            }
            if let Some(f) = &b.feature {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::muted(format!("• Feature: {}", f.name)).small());
                    dnd_mapview::help::text(ui, &f.description);
                });
            }
            for v in &b.variants {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::muted(format!("• Variant: {}", v.name)).small());
                    dnd_mapview::help::text(ui, &v.description);
                });
            }
        });
    }

    // ------------------------------------------------------------ languages and tools, each with where it comes from
    let species = opts.species.iter().find(|s| s.id == app.draft.species);
    let (bg_name, sp_name, cl_name) = (background.map(|b| b.name.clone()).unwrap_or_default(), species.map(|s| s.name.clone()).unwrap_or_default(), class.map(|c| c.name.clone()).unwrap_or_default());
    let ui = sect(page, &mut hidden, tab == CreateTab::Background);
    let bg_open = languages_section(ui, &mut app.draft, &opts.rules.languages, species, background, &bg_name) + tools_section(ui, &mut app.draft, &opts.rules, species, class, second, background, &bg_name);
    let ui = sect(page, &mut hidden, tab == CreateTab::Race);
    let race_open = languages_section(ui, &mut app.draft, &opts.rules.languages, species, background, &sp_name) + tools_section(ui, &mut app.draft, &opts.rules, species, class, second, background, &sp_name);
    let ui = sect(page, &mut hidden, tab == CreateTab::Class);
    let class_tools_open = tools_section(ui, &mut app.draft, &opts.rules, species, class, second, background, &cl_name)
        + second.map(|c2| tools_section(ui, &mut app.draft, &opts.rules, species, class, second, background, &c2.name)).unwrap_or(0);
    for (t, n, from) in [(CreateTab::Background, bg_open, &bg_name), (CreateTab::Race, race_open, &sp_name), (CreateTab::Class, class_tools_open, &cl_name)] {
        st.open[ix(t)] += n;
        if n > 0 {
            todo.push((Some(t), format!("{n} language or tool pick(s) from {from}")));
        }
    }

    // ------------------------------------------------------------ suggested characteristics (Background tab)
    let ui = sect(page, &mut hidden, tab == CreateTab::Background);
    if let Some(b) = background.filter(|b| !b.suggestions.is_empty()) {
        // tap an idea to put it on your character
        theme::section_help(ui, "Suggested characteristics", "suggested_characteristics");
        ui.label(theme::muted("Pick one idea from each list (tap it again to clear it), roll the dice for a random one, or write your own. You can edit the text afterwards under About.").small());
        for t in &b.suggestions {
            suggestion_card(ui, &mut app.draft, t);
        }
    }

    // ------------------------------------------------------------ choices
    // features that offer a pick: Fighting Style, Metamagic, Draconic Ancestry,
    // a feat from a background or race... Each sits on the tab of what gives it.
    let mut choices_open: Vec<String> = Vec::new();
    let mut choice_tabs: Vec<CreateTab> = Vec::new();
    let open: Vec<_> = sheet.features.iter().filter(|f| !f.options.is_empty() && f.picks > 0).collect();
    // spell picks (the high elf's cantrip) live in choices too; their section is further down
    let keep: Vec<String> = open.iter().map(|f| f.name.clone()).chain(sheet.features.iter().filter(|f| f.spell_choice.is_some()).map(|f| f.name.clone())).collect();
    app.draft.choices.retain(|k, _| keep.contains(k));
    let tab_of = |f: &dnd_core::sheet::FeatureLine| {
        if !bg_name.is_empty() && f.source == bg_name {
            CreateTab::Background
        } else if !sp_name.is_empty() && f.source == sp_name {
            CreateTab::Race
        } else {
            CreateTab::Class
        }
    };
    for group_tab in [CreateTab::Background, CreateTab::Race, CreateTab::Class] {
        let group: Vec<_> = open.iter().filter(|f| tab_of(f) == group_tab).copied().collect();
        if group.is_empty() {
            continue;
        }
        let ui = sect(page, &mut hidden, tab == group_tab);
        theme::section(ui, "Choices");
        for f in group {
            let options = builder::feature_options(lib, &f.options);
            let mut picked: Vec<String> = app.draft.choices.get(&f.name).cloned().unwrap_or_default();
            picked.retain(|id| options.iter().any(|o| &o.id == id));
            // a species' +2 and +1 limit each other: +2 and +1 to different abilities, or three +1s
            let (limit, _) = builder::pick_limit(&sheet.features, &app.draft.choices, f);
            let blocked = builder::blocked_options(lib, &sheet.features, &app.draft.choices, f);
            picked.retain(|id| !blocked.contains(id));
            picked.truncate(limit as usize);
            // skills, tools and languages the character already has: a wasted pick
            let had = builder::already_have(lib, &app.draft, &f.name, &options);
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                let heading = if limit == 0 { format!("{} · not with more than one +1", f.name) } else { format!("{} · pick {limit}", f.name) };
                ui.label(egui::RichText::new(heading).strong().size(16.0));
                if !f.description.is_empty() {
                    ui.label(theme::muted(&f.description).small());
                }
                let note_id = egui::Id::new(("rule_note", &f.name));
                if options.len() > LONG_LIST {
                    // a long list (feats): one drop-down per pick
                    for slot in 0..limit as usize {
                        let cur = picked.get(slot).cloned().unwrap_or_default();
                        let mut list: Vec<(String, String, Option<String>)> = vec![(String::new(), "— none yet —".to_string(), None)];
                        list.extend(options.iter().filter(|o| o.id == cur || (!picked.contains(&o.id) && !blocked.contains(&o.id))).map(|o| (o.id.clone(), o.name.clone(), dnd_core::requirements::feat_failure(&renv, o))));
                        let tapped = dropdown_locked(ui, ("choice_pick", &f.name, slot), &cur, "Choose…", &list, &|id| opts.setting(dnd_core::Kind::Feat, id).to_string(), &had);
                        if let Some((new, _, why)) = tapped.and_then(|t| list.iter().find(|(i, _, _)| *i == t)) {
                            match why {
                                Some(w) if !free => ui.ctx().data_mut(|d| d.insert_temp(note_id, w.clone())),
                                _ if new.is_empty() => {
                                    if slot < picked.len() {
                                        picked.remove(slot);
                                    }
                                }
                                _ => {
                                    if slot < picked.len() {
                                        picked[slot] = new.clone();
                                    } else {
                                        picked.push(new.clone());
                                    }
                                    ui.ctx().data_mut(|d| d.remove_temp::<String>(note_id));
                                }
                            }
                        }
                        if slot >= picked.len() {
                            // later slots fill only after this one
                            break;
                        }
                    }
                } else {
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().button_padding = egui::vec2(12.0, 8.0);
                        for o in &options {
                            let on = picked.contains(&o.id);
                            let full = picked.len() as u32 >= limit;
                            let why = dnd_core::requirements::feat_failure(&renv, o);
                            let have = had.contains(&o.id) && !on;
                            let label = if have { egui::RichText::new(format!("{}  (already have)", o.name)).size(15.0).color(theme::BAD) } else { egui::RichText::new(&o.name).size(15.0) };
                            let r = ui.add_enabled(on || (!full && !have && !blocked.contains(&o.id)), egui::Button::new(label).selected(on));
                            if why.is_some() {
                                theme::red_outline(ui, r.rect);
                            }
                            if r.clicked() {
                                if on {
                                    picked.retain(|p| p != &o.id);
                                } else if why.is_none() || free {
                                    picked.push(o.id.clone());
                                } else if let Some(w) = &why {
                                    // locked: say why instead of picking it
                                    ui.ctx().data_mut(|d| d.insert_temp(note_id, w.clone()));
                                }
                            }
                        }
                    });
                }
                if let Some(note) = ui.ctx().data(|d| d.get_temp::<String>(note_id)) {
                    ui.label(egui::RichText::new(format!("{note}. Ask your DM if you want it anyway.")).color(theme::BAD).small());
                }
                if options.len() > LONG_LIST && options.iter().any(|o| dnd_core::requirements::feat_failure(&renv, o).is_some()) {
                    ui.label(theme::muted(if free { "✗ = your character doesn't qualify yet, but your DM allows it." } else { "✗ = your character doesn't qualify yet. Pick one to see what it needs." }).small());
                } else if options.iter().any(|o| dnd_core::requirements::feat_failure(&renv, o).is_some()) {
                    ui.label(theme::muted(if free { "Red outline = your character doesn't qualify yet, but your DM allows it." } else { "Red outline = your character doesn't qualify yet. Tap one to see what it needs." }).small());
                }
                for id in &picked {
                    if let Some(o) = options.iter().find(|o| &o.id == id) {
                        if !o.prerequisite.is_empty() {
                            ui.label(theme::accent(format!("{} needs: {}", o.name, o.prerequisite)).small());
                        }
                        ui.label(theme::muted(format!("{}: {}", o.name, o.description)).small());
                    }
                }
            });
            if picked.is_empty() {
                app.draft.choices.remove(&f.name);
            } else {
                app.draft.choices.insert(f.name.clone(), picked);
            }
            // how many more it needs, with this pick counted (the +1 needs one with a +2, three without)
            let (_, needed) = builder::pick_limit(&sheet.features, &app.draft.choices, f);
            if needed > 0 {
                choices_open.push(format!("{} ({needed} more)", f.name));
                choice_tabs.push(group_tab);
            }
        }
    }

    // ------------------------------------------------------------ abilities (Stats tab)
    let ui = sect(page, &mut hidden, tab == CreateTab::Stats);
    theme::section(ui, "Ability scores");
    let methods = [("standard_array".to_string(), "Standard array".to_string()), ("point_buy".to_string(), "Point buy".to_string()), ("rolled".to_string(), "Rolled".to_string())];
    let mut method = app.draft.ability_method.clone();
    dnd_mapview::help::label_term(ui, theme::muted("How do you want your scores?").small(), "ability_method");
    if chips(ui, &mut method, &methods) {
        match method.as_str() {
            "standard_array" => deal(&mut app.draft, &opts.rules.standard_array),
            "point_buy" => {
                for k in ABILITY_KEYS {
                    app.draft.base_abilities.set(k, opts.rules.point_buy.min);
                }
            }
            _ => {}
        }
        app.draft.ability_method = method.clone();
    }
    // the numbers to hand out, when the method is a fixed set
    let mut pool: Option<Vec<i32>> = None;
    match method.as_str() {
        "standard_array" => {
            ui.label(theme::muted(format!("Starts from {}. Set each score anywhere from {} to {}.", opts.rules.standard_array.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", "), builder::SCORE_MIN, builder::SCORE_MAX)).small());
        }
        "point_buy" => {
            let scores: Vec<i32> = app.draft.base_abilities.iter().map(|(_, v)| v).collect();
            let budget = opts.rules.point_buy.budget;
            match opts.rules.point_buy_cost(&scores) {
                Some(cost) => {
                    ui.colored_label(if cost > budget { theme::BAD } else { theme::GOOD }, format!("{cost} of {budget} points spent"));
                }
                None => {
                    ui.colored_label(theme::BAD, "scores are off the point-buy table");
                }
            }
        }
        _ => {
            if rolled.len() == 6 {
                ui.label(theme::muted(format!("The DM's server rolled {} for you. Give each number to one ability.", rolled.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", "))).small());
                let scores: Vec<i32> = app.draft.base_abilities.iter().map(|(_, v)| v).collect();
                if !same_numbers(&scores, &rolled) {
                    deal(&mut app.draft, &rolled);
                }
                pool = Some(rolled.clone());
            } else {
                ui.label(theme::muted("The DM's server rolls 4d6 and drops the lowest, six times, so everyone at the table can trust the numbers. You get one set; the DM can let you roll again.").small());
                if ui.add_enabled(app.online && !app.game_live(), theme::primary("🎲  Roll my scores")).clicked() {
                    let _ = app.client.tx.send(Cmd::RollAbilities);
                }
                if !app.online {
                    ui.label(theme::muted("Connect to the DM to roll.").small());
                }
            }
        }
    }
    let show_rows = method != "rolled" || pool.is_some();
    for k in ABILITY_KEYS.iter().filter(|_| show_rows) {
        let cur = app.draft.base_abilities.get(k).unwrap_or(10);
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(ability_name(k)).strong().size(16.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let total = sheet.abilities.get(k).unwrap_or(cur);
                    let modifier = sheet.ability_mods.get(*k).copied().unwrap_or(0);
                    ui.label(theme::accent(format!("{total} ({})", super::bonus(modifier))).strong().size(16.0)).on_hover_text("with race bonuses and improvements");
                    ui.label(theme::muted("="));
                    if method == "standard_array" {
                        egui::ComboBox::from_id_salt(("abil", k)).selected_text(cur.to_string()).width(64.0).height(420.0).show_ui(ui, |ui| {
                            for v in builder::SCORE_MIN..=builder::SCORE_MAX {
                                if ui.selectable_label(v == cur, v.to_string()).clicked() {
                                    app.draft.base_abilities.set(k, v);
                                }
                            }
                        });
                    } else if let Some(pool) = &pool {
                        egui::ComboBox::from_id_salt(("abil", k)).selected_text(cur.to_string()).width(64.0).show_ui(ui, |ui| {
                            for (i, v) in pool.iter().enumerate() {
                                if theme::chip(ui, *v == cur, v.to_string()).clicked() && *v != cur {
                                    if let Some(other) = ABILITY_KEYS.iter().find(|o| *o != k && app.draft.base_abilities.get(o) == Some(*v)) {
                                        app.draft.base_abilities.set(other, cur);
                                    }
                                    app.draft.base_abilities.set(k, *v);
                                }
                                let _ = i;
                            }
                        });
                    } else {
                        let (lo, hi) = (opts.rules.point_buy.min, opts.rules.point_buy.max);
                        if ui.add_enabled(cur < hi, theme::big_button("+")).clicked() {
                            app.draft.base_abilities.set(k, cur + 1);
                        }
                        ui.label(egui::RichText::new(cur.to_string()).strong().size(18.0));
                        if ui.add_enabled(cur > lo, theme::big_button("−")).clicked() {
                            app.draft.base_abilities.set(k, cur - 1);
                        }
                    }
                });
            });
        });
    }

    // ------------------------------------------------------------ improvements
    // each class's own improvement levels (a multiclassed character gets them from both)
    let mut levels: Vec<(String, u32, String)> = Vec::new();
    if let Some(c1) = class {
        let l1 = app.draft.classes.first().map(|c| c.level).unwrap_or(level);
        levels.extend(builder::improvement_levels(c1, l1).into_iter().map(|l| (String::new(), l, if second.is_some() { format!("{} level {l}", c1.name) } else { format!("Level {l}") })));
    }
    if let Some(c2) = second {
        let l2 = app.draft.classes.get(1).map(|c| c.level).unwrap_or(0);
        levels.extend(builder::improvement_levels(c2, l2).into_iter().map(|l| (c2.id.clone(), l, format!("{} level {l}", c2.name))));
    }
    app.draft.advancements.retain(|a| levels.iter().any(|(k, l, _)| *k == a.class && *l == a.level));
    let mut improvements_open = 0usize;
    // class options (tag `option`) are picked under Choices, not here
    let general_feats: Vec<&dnd_core::Feat> = opts.feats.iter().filter(|f| !builder::is_option_feat(f)).collect();
    if !levels.is_empty() {
        theme::section(ui, "Improvements");
        ui.label(theme::muted("At each of these levels raise one ability by 2, two abilities by 1, or take a feat.").small());
        for (key, l, label) in &levels {
            let mut adv = app.draft.advancements.iter().find(|a| a.level == *l && a.class == *key).cloned().unwrap_or(Advancement { level: *l, class: key.clone(), ..Default::default() });
            let before = adv.clone();
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                let spent: i32 = adv.ability_increases.values().sum();
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(label).strong().size(16.0));
                    let mut feat_mode = adv.feat.is_some();
                    if theme::chip(ui, !feat_mode, "Abilities").clicked() {
                        feat_mode = false;
                        adv.feat = None;
                    }
                    if let Some(first) = general_feats.first().filter(|_| theme::chip(ui, feat_mode, "Feat").clicked() && adv.feat.is_none()) {
                        adv.feat = Some(first.id.clone());
                        adv.ability_increases.clear();
                    }
                });
                if adv.feat.is_some() {
                    let mut id = adv.feat.clone().unwrap_or_default();
                    let note_id = egui::Id::new(("feat_note", key, *l));
                    let list: Vec<(String, String, Option<String>)> = general_feats.iter().map(|f| (f.id.clone(), f.name.clone(), dnd_core::requirements::feat_failure(&renv, f))).collect();
                    if let Some((new, _, why)) = dropdown(ui, ("feat_pick", key, *l), &id, "Choose a feat…", &list, &|id| opts.setting(dnd_core::Kind::Feat, id).to_string()).and_then(|t| list.iter().find(|(i, _, _)| *i == t)) {
                        if *new != id {
                            match why {
                                Some(w) if !free => ui.ctx().data_mut(|d| d.insert_temp(note_id, w.clone())),
                                _ => {
                                    id = new.clone();
                                    ui.ctx().data_mut(|d| d.remove_temp::<String>(note_id));
                                }
                            }
                        }
                    }
                    if list.iter().any(|(_, _, w)| w.is_some()) {
                        ui.label(theme::muted(if free { "✗ = your character doesn't qualify yet, but your DM allows it." } else { "✗ = your character doesn't qualify yet. Pick one to see what it needs." }).small());
                    }
                    if let Some(note) = ui.ctx().data(|d| d.get_temp::<String>(note_id)) {
                        ui.label(egui::RichText::new(format!("{note}. Ask your DM if you want it anyway.")).color(theme::BAD).small());
                    }
                    if let Some(f) = general_feats.iter().find(|f| f.id == id) {
                        if !f.prerequisite.is_empty() {
                            ui.label(theme::accent(format!("needs: {}", f.prerequisite)).small());
                        }
                        ui.label(theme::muted(&f.description).small());
                    }
                    adv.feat = Some(id);
                } else {
                    ui.horizontal_wrapped(|ui| {
                        for k in ABILITY_KEYS {
                            let n = adv.ability_increases.get(k).copied().unwrap_or(0);
                            // a score at its maximum (20, or 24 for a Primal Champion) takes no more points
                            let room = sheet.ability_max.get(k).copied().unwrap_or(dnd_core::sheet::ABILITY_MAX) - sheet.ability_uncapped.get(k).copied().unwrap_or(0);
                            let text = if n > 0 { format!("{} +{n}", k.to_uppercase()) } else if room <= 0 { format!("{} max", k.to_uppercase()) } else { k.to_uppercase() };
                            if ui.add_enabled((spent < 2 && room > 0) || n > 0, egui::Button::new(egui::RichText::new(text).size(15.0)).selected(n > 0).min_size(egui::vec2(52.0, 36.0))).clicked() {
                                // tap to add a point; tap again when the two points are spent (or the score is full) to take it back
                                if spent < 2 && room > 0 {
                                    adv.ability_increases.insert(k.to_string(), n + 1);
                                } else {
                                    adv.ability_increases.remove(k);
                                }
                            }
                        }
                    });
                    ui.label(theme::muted(format!("{} of 2 points used", spent.min(2))).small());
                    let over: Vec<String> = ABILITY_KEYS
                        .iter()
                        .filter(|k| adv.ability_increases.contains_key(**k))
                        .filter_map(|k| {
                            let max = sheet.ability_max.get(*k).copied()?;
                            (sheet.ability_uncapped.get(*k).copied()? > max).then(|| format!("{} can't go past {max}", ability_name(k)))
                        })
                        .collect();
                    if !over.is_empty() {
                        ui.label(egui::RichText::new(format!("{}: points past it are lost.", over.join(", "))).color(theme::BAD).small());
                    }
                }
            });
            let done = adv.feat.is_some() || adv.ability_increases.values().sum::<i32>() == 2;
            if !done {
                improvements_open += 1;
            }
            if adv != before || !app.draft.advancements.iter().any(|a| a.level == *l && a.class == *key) {
                app.draft.advancements.retain(|a| !(a.level == *l && a.class == *key));
                if adv.feat.is_some() || !adv.ability_increases.is_empty() {
                    app.draft.advancements.push(adv);
                }
            }
        }
    }

    // ------------------------------------------------------------ skills
    let mut skills_short = 0usize;
    // skills the background, race and picked options give: shown, so the player sees everything they get
    let granted = builder::granted_skills(lib, &app.draft, &sheet);
    let given = |key: &str| granted.iter().find(|(k, _)| k == key).map(|(_, from)| from.clone());
    let skill_name = |key: &str| opts.rules.skill(key).map(|s| s.name.clone()).unwrap_or_else(|| key.replace('_', " "));
    // each class's picks: the first class's skill choices, the second class's multiclass ones
    let groups: Vec<(&dnd_core::Class, usize, Vec<String>)> = [class.map(|c| (c, true)), second.map(|c| (c, false))]
        .into_iter()
        .flatten()
        .map(|(c, first)| {
            let (n, from) = builder::class_skill_picks(c, first, &opts.rules);
            (c, n, from)
        })
        .collect();
    // the draft's picks, shared out: the second class's are the ones it noted
    let noted2 = skills2(&app.draft);
    let mut picks: Vec<Vec<String>> = vec![Vec::new(); groups.len()];
    for s in &app.draft.skill_proficiencies {
        let g = if groups.len() > 1 && noted2.contains(s) { 1 } else { 0 };
        if let Some(p) = picks.get_mut(g) {
            p.push(s.clone());
        }
    }
    for (g, (_, max, from)) in groups.iter().enumerate() {
        let earlier: Vec<String> = picks[..g].concat();
        // only from that class's list, not one the character already has, no more than it allows
        picks[g].retain(|s| from.contains(s) && given(s).is_none() && !earlier.contains(s));
        picks[g].truncate(*max);
        skills_short += max.saturating_sub(picks[g].len());
    }
    let class_max: usize = groups.iter().map(|(_, n, _)| *n).sum();
    if class_max > 0 || !granted.is_empty() {
        theme::section(ui, "Skills");
    }
    if !granted.is_empty() {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new("Already yours").strong());
            for (key, from) in &granted {
                ui.horizontal(|ui| {
                    let mut yes = true;
                    ui.add_enabled(false, egui::Checkbox::new(&mut yes, egui::RichText::new(skill_name(key)).size(16.0)));
                    ui.label(theme::muted(format!("from {from}")).small());
                    dnd_mapview::help::term(ui, key);
                });
            }
        });
    }
    for (g, (c, max, options)) in groups.iter().enumerate() {
        let max = *max;
        if max == 0 {
            continue;
        }
        let picked = picks[g].len();
        let title = if g == 0 { format!("{}: choose {max} · {picked} chosen", c.name) } else { format!("{} (multiclass): choose {max} · {picked} chosen", c.name) };
        ui.add_space(4.0);
        ui.label(theme::muted(title));
        for key in options {
            let name = skill_name(key);
            // the background, race or a feat's pick gives it already: a wasted pick, in red like the feats' picks
            if let Some(from) = given(key) {
                let mut no = false;
                ui.add_enabled(false, egui::Checkbox::new(&mut no, egui::RichText::new(format!("{name}  (already have, from {from})")).size(16.0).color(theme::BAD)));
                continue;
            }
            // taken in the other class's list
            if let Some(o) = (0..groups.len()).find(|&o| o != g && picks[o].contains(key)) {
                let mut yes = true;
                ui.add_enabled(false, egui::Checkbox::new(&mut yes, format!("{name}  (your {} pick)", groups[o].0.name)));
                continue;
            }
            let mut on = picks[g].contains(key);
            let changed = ui
                .horizontal(|ui| {
                    let c = ui.add_enabled(on || picked < max, egui::Checkbox::new(&mut on, egui::RichText::new(name).size(16.0))).changed();
                    dnd_mapview::help::term(ui, key);
                    c
                })
                .inner;
            if changed {
                if on {
                    picks[g].push(key.clone());
                } else {
                    picks[g].retain(|s| s != key);
                }
            }
        }
    }
    // back on the draft: all the picks, and which are the second class's
    let all: Vec<String> = picks.concat();
    if class.is_some() && all != app.draft.skill_proficiencies {
        app.draft.skill_proficiencies = all;
    }
    let second_picks = picks.get(1).cloned().unwrap_or_default();
    if second_picks != noted2 {
        if second_picks.is_empty() {
            app.draft.custom.remove(SKILLS2_KEY);
        } else {
            app.draft.custom.insert(SKILLS2_KEY.into(), second_picks.join(","));
        }
    }

    // ------------------------------------------------------------ expertise
    // rogue at 1st, bard at 3rd: pick from the skills the character is proficient in
    let expertise_max = sheet.expertise_picks as usize;
    let trained: Vec<&dnd_core::sheet::SkillLine> = sheet.skills.iter().filter(|s| s.trained).collect();
    app.draft.expertise.retain(|k| trained.iter().any(|s| &s.key == k));
    app.draft.expertise.truncate(expertise_max);
    let expertise_short = expertise_max.saturating_sub(app.draft.expertise.len());
    if expertise_max > 0 {
        theme::section_help(ui, "Expertise", "expertise");
        ui.label(theme::muted(format!("Choose {expertise_max} · {} chosen", app.draft.expertise.len())));
        ui.label(theme::muted("Your proficiency bonus is doubled for these. Pick from the skills you are proficient in, from your class, background or race.").small());
        for s in &trained {
            let mut on = app.draft.expertise.contains(&s.key);
            let full = app.draft.expertise.len() >= expertise_max;
            let changed = ui
                .horizontal(|ui| {
                    let c = ui.add_enabled(on || !full, egui::Checkbox::new(&mut on, egui::RichText::new(&s.name).size(16.0))).changed();
                    dnd_mapview::help::term(ui, &s.key);
                    c
                })
                .inner;
            if changed {
                if on {
                    app.draft.expertise.push(s.key.clone());
                } else {
                    app.draft.expertise.retain(|k| k != &s.key);
                }
            }
        }
        if trained.is_empty() {
            ui.label(theme::muted("Choose your skills above first.").small());
        }
    }

    // ------------------------------------------------------------ gear (Gear tab)
    let ui = sect(page, &mut hidden, tab == CreateTab::Gear);
    let mut weapons_open = 0usize;
    if class.is_none() {
        ui.add_space(8.0);
        ui.label(theme::muted("Pick a class first: your starting gear comes from your class and background."));
    }
    if let Some(c) = class {
        let lines = builder::gear_lines(c, background);
        if !lines.is_empty() {
            theme::section(ui, "Starting gear");
            ui.label(theme::muted("Where there is a choice, pick one. Everything lands in your Items tab.").small());
            let mut choices = gear_choices(&app.draft);
            choices.resize(lines.len(), 0);
            let before = choices.clone();
            for (i, line) in lines.iter().enumerate() {
                let options = builder::gear_options(line, &opts.items);
                if choices[i] >= options.len() {
                    choices[i] = 0;
                }
                let describe = |o: &builder::GearOption| -> String { builder::gear_option_text(o, &opts.items) };
                // an (i) for every real item in the option
                let infos = |ui: &mut egui::Ui, o: &builder::GearOption| {
                    for g in &o.items {
                        if let Some(id) = &g.item {
                            dnd_mapview::help::entry(ui, lib, dnd_core::Kind::Item, id);
                        }
                    }
                };
                if options.len() <= 1 {
                    if let Some(o) = options.first() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("• {}", describe(o)));
                            infos(ui, o);
                        });
                    }
                } else {
                    theme::card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        for (n, o) in options.iter().enumerate() {
                            ui.horizontal_wrapped(|ui| {
                                ui.radio_value(&mut choices[i], n, egui::RichText::new(describe(o)).size(15.0));
                                infos(ui, o);
                            });
                        }
                    });
                }
            }
            if choices != before || gear_choices(&app.draft).len() != lines.len() {
                set_gear_choices(&mut app.draft, &choices);
            }

            // "a martial weapon" and the like: the player picks which one
            let slots = builder::weapon_slots(&lines, &choices, &opts.items);
            let mut picks = gear_weapons(&app.draft);
            picks.resize(slots.len(), String::new());
            // a pick that no longer fits its slot (another option or class) goes
            for (p, slot) in picks.iter_mut().zip(&slots) {
                if !p.is_empty() && !lib.items.get(p.as_str()).map(|i| slot.fits(i)).unwrap_or(false) {
                    p.clear();
                }
            }
            if !slots.is_empty() {
                theme::section(ui, "Your weapons");
                ui.label(theme::muted("Your gear lets you choose these weapons. They are ready in your hands at the start of the game.").small());
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    for (i, slot) in slots.iter().enumerate() {
                        let options = builder::weapon_options(lib, slot);
                        let cur = picks[i].clone();
                        let shown = options.iter().find(|o| o.id == cur).map(|o| o.name.clone()).unwrap_or_else(|| "Choose a weapon…".into());
                        let same = slots.iter().filter(|s| *s == slot).count();
                        let nth = slots[..=i].iter().filter(|s| *s == slot).count();
                        let label = if same > 1 { format!("{} ({nth} of {same})", capitalise(&slot.describe())) } else { capitalise(&slot.describe()) };
                        ui.add_space(4.0);
                        ui.label(theme::muted(label).small());
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt(("gear_weapon", i)).selected_text(shown).width(ui.available_width().min(260.0)).height(420.0).show_ui(ui, |ui| {
                                if ui.selectable_label(cur.is_empty(), "— none yet —").clicked() {
                                    picks[i].clear();
                                }
                                for o in &options {
                                    let w = o.weapon.as_ref();
                                    let text = format!("{}  ·  {}", o.name, w.map(|w| format!("{} {}", w.damage, w.damage_type)).unwrap_or_default());
                                    if ui.selectable_label(cur == o.id, text).clicked() {
                                        picks[i] = o.id.clone();
                                    }
                                }
                            });
                            if !cur.is_empty() {
                                dnd_mapview::help::entry(ui, lib, dnd_core::Kind::Item, &cur);
                            }
                        });
                    }
                });
                weapons_open = picks.iter().filter(|p| p.is_empty()).count();
                if weapons_open > 0 {
                    ui.label(theme::muted(format!("{weapons_open} weapon(s) still to choose.")).small());
                }
            }
            if picks != gear_weapons(&app.draft) {
                set_gear_weapons(&mut app.draft, &picks);
            }
        }
    }
    st.open[ix(CreateTab::Gear)] += weapons_open;
    if weapons_open > 0 {
        todo.push((Some(CreateTab::Gear), format!("{weapons_open} weapon(s) to choose")));
    }

    // ------------------------------------------------------------ spells (Spells tab)
    // from the race and features first: the ones given, then any to pick
    let ui = sect(page, &mut hidden, tab == CreateTab::Spells);
    let feature_spells_open = crate::ui::spells::feature_section(ui, lib, &mut app.draft, &sheet, &mut app.ui_state.spell_open);
    let spells_open = crate::ui::spells::builder_section(ui, lib, &mut app.draft, &sheet, &mut app.ui_state.spell_open, free);
    st.has_spells = !sheet.spellcasting.is_empty()
        || sheet.features.iter().any(|f| !f.spells.is_empty() || f.spell_choice.is_some())
        || species.map(|s| s.traits.iter().any(|t| !t.spells.is_empty() || t.spell_choice.is_some())).unwrap_or(false);
    if st.has_spells && sheet.spellcasting.is_empty() && feature_spells_open.is_empty() && !sheet.features.iter().any(|f| !f.spells.is_empty() || f.spell_choice.is_some()) {
        // racial magic that comes at a higher level: said here so the tab isn't empty
        ui.add_space(8.0);
        ui.label(theme::muted("Your race's spells come at higher levels; see the list on the Race tab."));
    }
    st.open[ix(CreateTab::Spells)] = spells_open.len() + feature_spells_open.len();
    todo.extend(spells_open.iter().map(|s| (Some(CreateTab::Spells), format!("Spells: {s}"))));
    todo.extend(feature_spells_open.iter().map(|s| (Some(CreateTab::Spells), s.clone())));
    choices_open.extend(feature_spells_open.iter().cloned());

    // what the other tabs still need
    for (c, t) in choices_open.iter().zip(&choice_tabs) {
        st.open[ix(*t)] += 1;
        todo.push((Some(*t), c.clone()));
    }
    st.open[ix(CreateTab::Stats)] += skills_short + expertise_short + improvements_open;
    if skills_short > 0 {
        todo.push((Some(CreateTab::Stats), format!("{skills_short} more skill(s)")));
    }
    if expertise_short > 0 {
        todo.push((Some(CreateTab::Stats), format!("{expertise_short} more expertise skill(s)")));
    }
    if improvements_open > 0 {
        todo.push((Some(CreateTab::Stats), format!("{improvements_open} improvement(s) (the DM can add them later)")));
    }
    let mut open: Vec<String> = Vec::new();
    if weapons_open > 0 {
        open.push(format!("{weapons_open} weapon(s)"));
    }
    if skills_short > 0 {
        open.push(format!("{skills_short} skill(s)"));
    }
    if expertise_short > 0 {
        open.push(format!("{expertise_short} expertise skill(s)"));
    }
    open.extend(spells_open.iter().map(|s| format!("spells: {s}")));
    open.extend(choices_open.iter().cloned());
    let languages_short = app.draft.languages.iter().filter(|l| l.trim().is_empty()).count();
    if languages_short > 0 {
        open.push(format!("{languages_short} language(s)"));
    }
    let tools_short = app.draft.tool_proficiencies.iter().filter(|t| t.trim().is_empty()).count();
    if tools_short > 0 {
        open.push(format!("{tools_short} tool(s)"));
    }
    set_open_picks(&mut app.draft, &open);

    // ------------------------------------------------------------ hit points (Class tab)
    let ui = sect(page, &mut hidden, tab == CreateTab::Class);
    if let (Some(c), true) = (class, level > 1) {
        let con = sheet.ability_mods.get("con").copied().unwrap_or(0);
        let l1 = app.draft.classes.first().map(|c| c.level).unwrap_or(level);
        // the first class's rows; a second class's rows after them, then the total
        hit_points_section(ui, &mut app.draft, 0, second.map(|_| c.name.as_str()), c.hit_die, l1, if second.is_none() { Some((level, sheet.hp_max)) } else { None }, con);
        if let Some(c2) = second {
            let l2 = app.draft.classes.get(1).map(|c| c.level).unwrap_or(0);
            hit_points_section(ui, &mut app.draft, 1, Some(&c2.name), c2.hit_die, l2, Some((level, sheet.hp_max)), con);
        }
    }

    // ------------------------------------------------------------ story (Background tab)
    let ui = sect(page, &mut hidden, tab == CreateTab::Background);
    theme::section(ui, "Picture (optional)");
    ui.label(theme::muted("Kept on this phone with the character, and shown on its Persona page.").small());
    let who = crate::portrait::Owner::Draft(app.draft_key.clone());
    super::portrait_card(app, ui, &who, true);
    theme::section(ui, "About (optional)");
    ui.horizontal(|ui| {
        ui.label(theme::muted("Alignment"));
        dnd_mapview::help::term(ui, "alignment");
    });
    dnd_mapview::help::alignment_combo(ui, "draft_alignment", &mut app.draft.alignment, ui.available_width().min(260.0));
    ui.add_space(4.0);
    text_area(ui, "Appearance", "What do people see?", &mut app.draft.appearance);
    text_area(ui, "Personality", "How do you act? (ideas under Suggested characteristics)", &mut app.draft.personality);
    text_area(ui, "Ideals", "What do you believe in?", &mut app.draft.ideals);
    text_area(ui, "Bonds", "Who or what do you care about most?", &mut app.draft.bonds);
    text_area(ui, "Flaws", "What gets you into trouble?", &mut app.draft.flaws);
    text_area(ui, "Backstory", "Where do you come from?", &mut app.draft.backstory);

    // ------------------------------------------------------------ what must be done before it can go (counted for every tab)
    let mut problems: Vec<(Option<CreateTab>, String)> = Vec::new();
    if app.draft.name.trim().is_empty() {
        problems.push((None, "Give your character a name (at the top)".into()));
    }
    if !opts.species.iter().any(|s| s.id == app.draft.species) {
        problems.push((Some(CreateTab::Race), "Pick a race".into()));
    }
    if class.is_none() {
        problems.push((Some(CreateTab::Class), "Pick a class".into()));
    }
    if needs_subclass {
        problems.push((Some(CreateTab::Class), format!("Pick {}", builder::a_or_an(&class.map(|c| c.subclass_label.to_lowercase()).filter(|l| !l.is_empty()).unwrap_or_else(|| "subclass".into())))));
    }
    // the second class (multiclassing): picked, its subclass, the scores both classes need
    for p in &multiclass_problems {
        problems.push((Some(CreateTab::Class), p.clone()));
    }
    if let Err(e) = builder::check_abilities(&app.draft.base_abilities, &app.draft.ability_method, &opts.rules, &rolled) {
        problems.push((Some(CreateTab::Stats), format!("Ability scores: {e}")));
    }
    for a in &app.draft.advancements {
        if a.feat.is_none() && a.ability_increases.values().sum::<i32>() != 2 {
            problems.push((Some(CreateTab::Stats), format!("Level {} improvement: use both points or take a feat", a.level)));
        }
    }
    // the server's own check, for anything the list above doesn't cover
    if problems.is_empty() {
        if let Some(p) = app.draft_problem_with(lib) {
            problems.push((None, p));
        }
    }
    for (t, _) in &problems {
        st.open[ix(t.unwrap_or(CreateTab::Finish))] += 1;
    }
    // a tick on a tab whose main choice is made and has nothing open
    st.done[ix(CreateTab::Background)] = background.is_some() && st.open[ix(CreateTab::Background)] == 0;
    st.done[ix(CreateTab::Race)] = species.is_some() && st.open[ix(CreateTab::Race)] == 0;
    st.done[ix(CreateTab::Class)] = class.is_some() && st.open[ix(CreateTab::Class)] == 0;
    st.done[ix(CreateTab::Stats)] = st.open[ix(CreateTab::Stats)] == 0;
    st.done[ix(CreateTab::Spells)] = st.open[ix(CreateTab::Spells)] == 0;
    st.done[ix(CreateTab::Gear)] = class.is_some() && st.open[ix(CreateTab::Gear)] == 0;
    if st != app.ui_state.create_status {
        app.ui_state.create_status = st.clone();
        page.ctx().request_repaint();
    }
    let mut go: Option<CreateTab> = None;

    // ------------------------------------------------------------ summary (Finish tab)
    let ui = sect(page, &mut hidden, tab == CreateTab::Finish);
    theme::section(ui, &format!("At level {level}"));
    // with the starting gear they picked, equipped as it will be at the start of the game
    let geared: Sheet = match class {
        Some(c) => {
            let mut ch = app.draft.clone();
            let lines = builder::gear_lines(c, background);
            let (inv, _) = builder::starting_gear(&lines, &gear_choices(&app.draft), &opts.items);
            ch.inventory = inv;
            let _ = builder::swap_in_weapons(lib, &mut ch.inventory, &builder::weapon_slots(&lines, &gear_choices(&app.draft), &opts.items), &gear_weapons(&app.draft));
            builder::equip_starting_gear(lib, &mut ch.inventory, 0);
            dnd_core::derive(&ch, lib)
        }
        None => sheet.clone(),
    };
    ui.horizontal_wrapped(|ui| {
        let w = ((ui.available_width() - 16.0) / 3.0).clamp(84.0, 150.0);
        theme::tile(ui, w, "Hit points", &geared.hp_max.to_string(), "");
        theme::tile(ui, w, "Armor class", &geared.ac.to_string(), if class.is_some() { "with your gear" } else { "before armor" });
        theme::tile(ui, w, "Speed", &geared.speed.to_string(), "ft.");
    });
    if !geared.attacks.is_empty() {
        let weapons: Vec<String> = geared.attacks.iter().map(|a| format!("{} {} ({} {})", a.name, super::bonus(a.bonus), a.damage, a.damage_type)).collect();
        ui.add(egui::Label::new(theme::muted(format!("Weapons ready: {}", weapons.join(" · "))).small()).wrap());
    }
    // who the character is, in a few lines
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        let name_of = |id: &str, list: Vec<(String, String)>| list.into_iter().find(|(i, _)| i == id).map(|(_, n)| n);
        let sub = app.draft.classes.first().and_then(|c| c.subclass.clone()).and_then(|s| name_of(&s, opts.subclasses.iter().map(|x| (x.id.clone(), x.name.clone())).collect()));
        let lines = [
            ("Background", background.map(|b| b.name.clone())),
            ("Race", species.map(|s| s.name.clone())),
            ("Class", class.map(|c| {
                let l1 = app.draft.classes.first().map(|c| c.level).unwrap_or(level);
                let first = format!("{} {l1}{}", c.name, sub.clone().map(|s| format!(" · {s}")).unwrap_or_default());
                match (second, app.draft.classes.get(1)) {
                    (Some(c2), Some(cl2)) => format!("{first} / {} {}", c2.name, cl2.level),
                    _ => first,
                }
            })),
        ];
        for (what, v) in lines {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::muted(what));
                ui.label(egui::RichText::new(v.unwrap_or_else(|| "not chosen".into())).strong());
            });
        }
        // picks from the background's own lists (a criminal's specialty)
        for t in background.map(|b| b.suggestions.as_slice()).unwrap_or(&[]).iter().filter(|t| builder::kept_apart(&t.fills)) {
            if let Some(v) = app.draft.background_picks.get(&t.name).filter(|v| !v.trim().is_empty()) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::muted(&t.name));
                    ui.label(egui::RichText::new(v).strong());
                });
            }
        }
        let scores: Vec<String> = ABILITY_KEYS.iter().map(|k| format!("{} {}", k.to_uppercase(), sheet.abilities.get(k).unwrap_or(10))).collect();
        ui.label(theme::muted(scores.join(" · ")).small());
        let skills: Vec<String> = sheet.skills.iter().filter(|s| s.proficient).map(|s| if s.expertise { format!("{} (expertise)", s.name) } else { s.name.clone() }).collect();
        if !skills.is_empty() {
            ui.add(egui::Label::new(theme::muted(format!("Skills: {}", skills.join(", "))).small()).wrap());
        }
        let p = &sheet.proficiencies;
        if !p.languages.is_empty() {
            ui.add(egui::Label::new(theme::muted(format!("Languages: {}", p.languages.join(", "))).small()).wrap());
        }
        if !p.tools.is_empty() {
            ui.add(egui::Label::new(theme::muted(format!("Tools: {}", p.tools.join(", "))).small()).wrap());
        }
    });

    // ------------------------------------------------------------ where it plays (Finish tab)
    // only a character assigned to a game goes to that DM, and it stays on this device too
    theme::section(ui, "Play it in");
    let with_dm = rebuilds(&app.draft).is_some();
    let mut games: Vec<(String, String)> = app.config.games.iter().map(|g| (g.server_url.clone(), g.campaign.clone())).collect();
    if let Some(g) = app.current_game() {
        if !games.iter().any(|(u, c)| *u == g.0 && (*c == g.1 || g.1.is_empty())) {
            games.push(g);
        }
    }
    let assigned = assigned_game(&app.draft);
    let key = |g: &Option<(String, String)>| g.as_ref().map(|(u, c)| format!("{u}|{c}")).unwrap_or_default();
    let mut current = key(&assigned);
    let mut options: Vec<(String, String)> = vec![(String::new(), "Only on this phone".to_string())];
    options.extend(games.iter().map(|(u, c)| (format!("{u}|{c}"), if c.is_empty() { u.clone() } else { c.clone() })));
    if with_dm {
        ui.label(egui::RichText::new(format!("With the DM in {}", options.iter().find(|(k, _)| *k == current).map(|(_, n)| n.clone()).unwrap_or_else(|| "their game".into()))).color(theme::GOOD));
    } else {
        ui.label(theme::muted("Pick a DM's game to play this character there: it goes to that DM once it is finished and you are joined to their game. It stays on this phone too.").small());
        if chips(ui, &mut current, &options) {
            let game = games.iter().find(|(u, c)| format!("{u}|{c}") == current).map(|(u, c)| (u.as_str(), c.as_str()));
            set_assigned_game(&mut app.draft, game);
        }
    }

    // ------------------------------------------------------------ the DM's copy (Finish tab)
    theme::section(ui, "The DM's copy");
    // what is left, each with a way to the tab it is on
    let left: Vec<&(Option<CreateTab>, String)> = if problems.is_empty() { todo.iter().collect() } else { problems.iter().collect() };
    let colour = if problems.is_empty() { theme::TEXT } else { theme::BAD };
    if !left.is_empty() {
        ui.label(theme::muted(if problems.is_empty() { "Still to choose:" } else { "Needed before it can go to the DM:" }));
    }
    for (t, text) in left {
        ui.horizontal_wrapped(|ui| {
            ui.label(egui::RichText::new(format!("• {text}")).color(colour));
            if let Some(t) = t {
                if ui.small_button(format!("Go to {} ›", t.label())).clicked() {
                    go = Some(*t);
                }
            }
        });
    }
    let problems: Vec<String> = problems.into_iter().map(|(_, p)| p).collect();
    let given_by_dm = app.seat.as_ref().map(|s| s.character.is_some() && !s.made_character).unwrap_or(false);
    let form = app.upload_form();
    let with_dm = app.draft_sent.as_ref() == Some(&form) && app.draft_made.is_some();
    let refused = app.draft_refused.as_ref() == Some(&form);
    let by_itself = app.sends_by_itself();
    let complete = problems.is_empty() && open.is_empty();
    // one plain line on where the character stands with the DM
    let to_game = assigned_game(&app.draft).is_some();
    if !to_game && rebuilds(&app.draft).is_none() {
        ui.label(theme::muted("Kept on this phone only. Pick a game under Play it in to send it to that DM."));
    } else if !problems.is_empty() {
        ui.label(theme::muted("It goes to the DM of its game once the points above are done."));
    } else if !open.is_empty() && !with_dm && app.draft_sending.is_none() {
        ui.label(theme::muted("It goes to the DM of its game once everything above is chosen."));
    } else if !app.online {
        ui.label(theme::muted("Finished. Not connected: it is saved on this device and goes to the DM of its game when you join it, before the game starts."));
    } else if app.game_live() {
        ui.label(theme::muted("The game has started, so the DM hands out characters now. Your draft is kept for next time."));
    } else if given_by_dm {
        ui.label(theme::muted("The DM gave you the character you have. Ask the DM if you would rather play this one."));
    } else if app.draft_sending.is_some() || app.busy {
        ui.horizontal(|ui| {
            ui.spinner();
            ui.label(theme::muted("Sending to the DM…"));
        });
    } else if with_dm {
        ui.colored_label(theme::GOOD, "✓ The DM has this character. Changes you make here go to the DM too.");
    } else if refused {
        ui.colored_label(theme::BAD, "The DM's server didn't take it (see above). Change something and it is sent again.");
    } else if by_itself {
        ui.label(theme::muted("Finished: it goes to the DM in a moment."));
    }
    // rebuilding a character made earlier resets it, so that stays a choice
    let replacing = replacing.filter(|_| !by_itself && app.can_create() && problems.is_empty() && !refused);
    // a player who doesn't want to pick everything can still send it now
    let send_as_is = by_itself && problems.is_empty() && !complete && !with_dm && !refused;
    if let Some(old) = &replacing {
        ui.label(theme::muted(format!("This replaces {old}, the character you made before: it starts fresh with its starting gear and full health.")));
    }
    ui.add_space(4.0);
    // Save and exit: keeps the character on this device (with its sheet once
    // it is finished) and goes back to the main page; with something still
    // missing, a pop-up says what and asks first
    if ui.add_enabled(app.draft_sending.is_none(), theme::primary("Save and exit").min_size(egui::vec2(ui.available_width(), 52.0))).clicked() {
        // what must be done before it can be played, then the picks still open
        let missing: Vec<String> = problems.iter().cloned().chain(todo.iter().map(|(_, t)| t.clone())).collect();
        if missing.is_empty() {
            app.save_and_exit();
        } else {
            app.ui_state.save_exit_ask = Some(missing);
        }
    }
    if !app.status.is_empty() && app.status_at.elapsed().as_secs() < 12 {
        ui.colored_label(if app.status_error { theme::BAD } else { theme::GOOD }, &app.status);
    } else if !app.online {
        ui.label(theme::muted("Saves the character on this device and goes back to the main page. Once it is finished you can open its sheet from Your characters.").small());
    }
    let mut start_over = false;
    ui.horizontal(|ui| {
        if replacing.is_some() && ui.add_enabled(!app.busy && app.draft_sending.is_none(), theme::primary("⬆  Replace my character")).clicked() {
            app.upload_draft();
        }
        if send_as_is && ui.add_enabled(!app.busy && app.draft_sending.is_none(), egui::Button::new("Send it as it is")).clicked() {
            app.upload_draft();
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            start_over = ui.button("Start over").clicked();
        });
    });
    if start_over {
        app.discard_draft();
        app.draft.ability_method = "standard_array".into();
        deal(&mut app.draft, &opts.rules.standard_array);
    }

    // ------------------------------------------------------------ back and next, on every tab
    let tabs = st.tabs();
    let at = tabs.iter().position(|t| *t == tab).unwrap_or(0);
    page.add_space(16.0);
    page.horizontal(|ui| {
        if at > 0 && ui.add(egui::Button::new(egui::RichText::new(format!("‹ {}", tabs[at - 1].label())).size(16.0)).min_size(egui::vec2(120.0, 44.0))).clicked() {
            go = Some(tabs[at - 1]);
        }
        if let Some(next) = tabs.get(at + 1) {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.add(theme::primary(&format!("{} ›", next.label())).min_size(egui::vec2(140.0, 44.0))).clicked() {
                    go = Some(*next);
                }
            });
        }
    });
    page.add_space(20.0);
    if let Some(t) = go {
        set_tab(app, t);
    }
}

#[cfg(all(test, not(target_os = "android")))]
mod suggestion_tests {
    use super::*;

    fn table(fills: &str) -> dnd_core::SuggestionTable {
        dnd_core::SuggestionTable { name: "Origin".into(), fills: fills.into(), pick: 2, options: vec!["Forester".into(), "Trapper".into()] }
    }

    /// Draw the card; the labels and places of what it shows.
    fn draw(ctx: &egui::Context, draft: &mut Character, t: &dnd_core::SuggestionTable, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)> {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 900.0))), events, ..Default::default() };
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| suggestion_card(ui, draft, t));
        });
        let mut found = Vec::new();
        if let Some(update) = out.platform_output.accesskit_update {
            for (_, node) in update.nodes {
                if let (Some(label), Some(b)) = (node.label(), node.bounds()) {
                    let ppp = ctx.pixels_per_point();
                    found.push((label.to_string(), egui::pos2(((b.x0 + b.x1) / 2.0) as f32 / ppp, ((b.y0 + b.y1) / 2.0) as f32 / ppp)));
                }
            }
        }
        found
    }

    fn tap(ctx: &egui::Context, draft: &mut Character, t: &dnd_core::SuggestionTable, label: &str) {
        let shown = draw(ctx, draft, t, vec![]);
        let p = shown.iter().find(|(l, _)| l.contains(label)).unwrap_or_else(|| panic!("no '{label}' in {shown:?}")).1;
        let button = |pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        draw(ctx, draft, t, vec![egui::Event::PointerMoved(p), button(true)]);
        draw(ctx, draft, t, vec![button(false)]);
        draw(ctx, draft, t, vec![egui::Event::PointerGone]);
    }

    /// Tap into the text box under "Write your own" and type.
    fn type_own(ctx: &egui::Context, draft: &mut Character, t: &dnd_core::SuggestionTable, text: &str) {
        let shown = draw(ctx, draft, t, vec![]);
        // the box sits just under the "Write your own" button
        let p = shown.iter().find(|(l, _)| l.contains("Write your own")).map(|x| egui::pos2(200.0, x.1.y + 46.0));
        let p = p.unwrap_or_else(|| panic!("no text box in {shown:?}"));
        let button = |pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        draw(ctx, draft, t, vec![egui::Event::PointerMoved(p), button(true)]);
        draw(ctx, draft, t, vec![button(false)]);
        draw(ctx, draft, t, vec![egui::Event::Text(text.into())]);
    }

    #[test]
    fn a_list_for_a_text_field_writes_one_idea_or_the_players_own_into_it() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let t = table("flaws");
        let mut draft = Character::default();
        draft.flaws = "Born in a storm".into();
        tap(&ctx, &mut draft, &t, "Forester");
        tap(&ctx, &mut draft, &t, "Trapper");
        assert_eq!(draft.flaws, "Born in a storm\nTrapper", "even with pick = 2 in the file, one idea at a time");
        tap(&ctx, &mut draft, &t, "Write your own");
        assert_eq!(draft.flaws, "Born in a storm", "writing your own clears the idea");
        type_own(&ctx, &mut draft, &t, "Raised by wolves");
        assert_eq!(draft.flaws, "Born in a storm\nRaised by wolves");
        tap(&ctx, &mut draft, &t, "Forester");
        assert_eq!(draft.flaws, "Born in a storm\nForester", "an idea replaces their own text");
    }

    #[test]
    fn a_list_for_the_backstory_keeps_its_pick_apart_from_the_backstory() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let t = table("backstory");
        let mut draft = Character::default();
        draft.backstory = "Born in a storm".into();
        tap(&ctx, &mut draft, &t, "Forester");
        tap(&ctx, &mut draft, &t, "Trapper");
        assert_eq!(draft.backstory, "Born in a storm", "the backstory is the player's alone");
        assert_eq!(draft.background_picks.get("Origin").map(|s| s.as_str()), Some("Trapper"));
        // the player writes their backstory: the pick stays
        draft.backstory = "Grew up on the moors, left after the flood.".into();
        draw(&ctx, &mut draft, &t, vec![]);
        assert_eq!(draft.background_picks.get("Origin").map(|s| s.as_str()), Some("Trapper"));
        tap(&ctx, &mut draft, &t, "Write your own");
        type_own(&ctx, &mut draft, &t, "Raised by wolves");
        assert_eq!(draft.background_picks.get("Origin").map(|s| s.as_str()), Some("Raised by wolves"));
        assert_eq!(draft.backstory, "Grew up on the moors, left after the flood.");
        tap(&ctx, &mut draft, &t, "Forester");
        assert_eq!(draft.background_picks.get("Origin").map(|s| s.as_str()), Some("Forester"), "an idea replaces their own text");
        tap(&ctx, &mut draft, &t, "Forester");
        assert!(!draft.background_picks.contains_key("Origin"), "tapped again: cleared");
        // an older draft with the idea inside the backstory: moved out
        let mut old = Character::default();
        old.backstory = "Born in a storm\nTrapper".into();
        draw(&ctx, &mut old, &t, vec![]);
        assert_eq!(old.backstory, "Born in a storm");
        assert_eq!(old.background_picks.get("Origin").map(|s| s.as_str()), Some("Trapper"));
    }
}
