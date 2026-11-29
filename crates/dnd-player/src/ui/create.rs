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

/// Where the draft keeps its starting-equipment choices ("0,1,0").
const GEAR_KEY: &str = "_gear";

/// The starting-equipment option chosen for each line of the draft.
pub fn gear_choices(draft: &Character) -> Vec<usize> {
    draft.custom.get(GEAR_KEY).map(|s| s.split(',').filter_map(|p| p.trim().parse().ok()).collect()).unwrap_or_default()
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
    let given_by_dm = app.seat.as_ref().map(|s| s.character.is_some() && !s.made_character).unwrap_or(false);
    let text = if !app.online {
        "Ready: goes to the DM by itself when you're connected".to_string()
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

/// The languages a character speaks: the ones the race and background give
/// (locked in), then a dropdown for each one they may choose. The picks
/// sit on the draft in order, blank until chosen.
fn languages_section(ui: &mut egui::Ui, draft: &mut Character, all: &[String], species: Option<&dnd_core::Species>, background: Option<&dnd_core::Background>) {
    let fixed = builder::fixed_languages(species, background);
    let slots = builder::language_slots(species, background);
    // one pick per slot; a pick the race or background now gives outright goes
    draft.languages.resize(slots.len(), String::new());
    for l in draft.languages.iter_mut() {
        if fixed.iter().any(|(x, _)| x.eq_ignore_ascii_case(l)) {
            l.clear();
        }
    }
    if fixed.is_empty() && slots.is_empty() {
        return;
    }
    theme::section_help(ui, "Languages", "languages");
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        for (l, from) in &fixed {
            ui.horizontal(|ui| {
                ui.label(theme::accent("✓"));
                ui.label(egui::RichText::new(l).strong());
                ui.label(theme::muted(format!("from {from}")).small());
            });
        }
        for (i, from) in slots.iter().enumerate() {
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
    let open = draft.languages.iter().filter(|l| l.is_empty()).count();
    if open > 0 {
        ui.label(theme::muted(format!("{open} language(s) still to choose.")).small());
    }
}

/// The tools a character is proficient with: the ones the race, class and
/// background give (locked in), then a dropdown for each one to choose,
/// listing only the tools that choice allows. Picks sit on the draft in
/// order, blank until chosen.
fn tools_section(ui: &mut egui::Ui, draft: &mut Character, rules: &dnd_core::Rules, species: Option<&dnd_core::Species>, class: Option<&dnd_core::Class>, background: Option<&dnd_core::Background>) {
    let (fixed, slots) = builder::tool_grants(rules, species, class, background);
    draft.tool_proficiencies.resize(slots.len(), String::new());
    // a pick that no longer fits its slot (another race, class or background) goes
    for (p, slot) in draft.tool_proficiencies.iter_mut().zip(&slots) {
        if !p.is_empty() && (!slot.options.contains(p) || fixed.iter().any(|(x, _)| x.eq_ignore_ascii_case(p))) {
            p.clear();
        }
    }
    if fixed.is_empty() && slots.is_empty() {
        return;
    }
    theme::section_help(ui, "Tools", "tools");
    theme::card().show(ui, |ui| {
        ui.set_width(ui.available_width());
        for (t, from) in &fixed {
            ui.horizontal_wrapped(|ui| {
                ui.label(theme::accent("✓"));
                ui.label(egui::RichText::new(t).strong());
                ui.label(theme::muted(format!("from {from}")).small());
            });
        }
        for (i, slot) in slots.iter().enumerate() {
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
    let open = draft.tool_proficiencies.iter().filter(|t| t.is_empty()).count();
    if open > 0 {
        ui.label(theme::muted(format!("{open} tool(s) still to choose.")).small());
    }
}

/// Hit points for every level after the first: the average unless the
/// player enters a number (1 to the die) or rolls (never under the average).
/// Kept on the draft's class as one hit die result per level.
fn hit_points_section(ui: &mut egui::Ui, draft: &mut Character, die: u32, level: u32, total: i32, con: i32) {
    let Some(cl) = draft.classes.first_mut() else { return };
    let avg = builder::hit_die_average(die);
    // one entry per level; 0 = not set (the average)
    cl.hp_rolls.resize(level as usize, 0);
    cl.hp_rolls[0] = die;
    theme::section_help(ui, "Hit points", "hit_points");
    ui.label(theme::muted(format!("Level 1 gives the whole d{die}. For each level after, take the average ({avg}), pick the number you rolled at the table, or roll here (a roll is never less than {avg}). Your Constitution ({}) is added to each.", super::bonus(con))).small());
    ui.horizontal_wrapped(|ui| {
        if ui.button("🎲 Roll all").clicked() {
            let mut rng = dnd_core::Rng::from_time();
            for r in cl.hp_rolls.iter_mut().skip(1) {
                *r = builder::roll_level_hit_points(die, &mut rng);
            }
        }
        if ui.button("Use average").clicked() {
            for r in cl.hp_rolls.iter_mut().skip(1) {
                *r = 0;
            }
        }
    });
    for lvl in 1..level as usize {
        let cur = cl.hp_rolls[lvl];
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(egui::RichText::new(format!("Level {}", lvl + 1)).strong().size(16.0));
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let gain = (if cur == 0 { avg } else { cur } as i32 + con).max(1);
                    ui.label(theme::accent(format!("+{gain} HP")).strong());
                    if ui.button("🎲").on_hover_text(format!("Roll a d{die} (at least {avg})")).clicked() {
                        cl.hp_rolls[lvl] = builder::roll_level_hit_points(die, &mut dnd_core::Rng::from_time());
                    }
                    let shown = if cur == 0 { format!("{avg} (average)") } else { cur.to_string() };
                    egui::ComboBox::from_id_salt(("hp_level", lvl)).selected_text(shown).width(110.0).height(420.0).show_ui(ui, |ui| {
                        if ui.selectable_label(cur == 0, format!("{avg} (average)")).clicked() {
                            cl.hp_rolls[lvl] = 0;
                        }
                        for v in 1..=die {
                            if ui.selectable_label(cur == v, v.to_string()).clicked() {
                                cl.hp_rolls[lvl] = v;
                            }
                        }
                    });
                });
            });
        });
    }
    ui.label(theme::accent(format!("Hit points at level {level}: {total}")).strong());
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
    let own: Option<String> = draft.custom.get(&key).cloned();
    let own_text = own.clone().unwrap_or_default();
    let picked = builder::picked_suggestion(draft, &t.fills, &t.options).cloned();
    // choosing an idea (or nothing): the player's own text goes
    let choose = |draft: &mut Character, line: &str| {
        builder::pick_suggestion(draft, &t.fills, &t.options, &[own_text.as_str()], line);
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
                if !target.is_empty() {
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
                set_own_line(draft, &t.fills, &own_text, &text);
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
    app.draft.classes.first().map(|c| c.level).filter(|l| *l > 0).unwrap_or_else(|| app.start_level()).clamp(1, 20)
}

pub fn show(app: &mut PlayerApp, ctx: &egui::Context) {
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
        let saved = if app.draft == app.draft_saved { "✓ saved on this phone" } else { "saving…" };
        ui.label(theme::muted(format!("Level {level} · {saved}")));
        let lib = app.builder_lib.take();
        let (state, colour) = draft_state(app, lib.as_ref());
        app.builder_lib = lib;
        let r = ui.add(egui::Label::new(egui::RichText::new(state).color(colour)).wrap().sense(egui::Sense::click()));
        if r.clicked() {
            app.ui_state.scroll_to_dm = true;
        }
    });
    egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin { left: 14, right: 0, top: 10, bottom: 14 + inset_bottom as i8 })).show(ctx, |ui| {
        // borrow the options out of the app while the form edits the draft
        match (app.builder.take(), app.builder_lib.take()) {
            (Some(opts), Some(lib)) => {
                // DND_PLAYER_SCROLL=<points> starts scrolled down (screenshots)
                let mut area = egui::ScrollArea::vertical();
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

fn form(app: &mut PlayerApp, ui: &mut egui::Ui, opts: &BuilderOptions, lib: &Library, level: u32) {
    if !app.status.is_empty() && app.status_at.elapsed().as_secs() < 12 {
        ui.colored_label(if app.status_error { theme::BAD } else { theme::GOOD }, &app.status);
    }
    // ------------------------------------------------------------ name
    theme::section(ui, "Name");
    ui.add(crate::theme::line_edit(&mut app.draft.name).hint_text("Your character's name").char_limit(60).desired_width(f32::INFINITY).font(egui::TextStyle::Heading));

    // ------------------------------------------------------------ level
    theme::section(ui, "Level");
    let mut level = level;
    egui::ComboBox::from_id_salt("draft_level").selected_text(format!("Level {level}")).width(120.0).height(400.0).show_ui(ui, |ui| {
        for l in 1..=20u32 {
            ui.selectable_value(&mut level, l, format!("Level {l}"));
        }
    });
    match app.draft.classes.first_mut() {
        Some(c) => c.level = level,
        // no class yet: keep the pick until one is chosen
        None => app.draft.classes = vec![ClassLevel { level, ..Default::default() }],
    }
    let sheet: Sheet = dnd_core::derive(&app.draft, lib);
    // what this character qualifies for; the DM may allow more
    let renv = dnd_core::requirements::env(&app.draft, &sheet);
    let free = app.seat.as_ref().map(|s| s.allow_rule_breaks).unwrap_or(false);
    let rolled: Vec<i32> = app.seat.as_ref().map(|s| s.rolled.clone()).unwrap_or_default();
    let replacing = app.seat.as_ref().filter(|s| s.made_character).map(|s| s.character_name.clone());

    // ------------------------------------------------------------ species
    theme::section(ui, "Race");
    let list: Vec<(String, String)> = opts.species.iter().map(|s| (s.id.clone(), s.name.clone())).collect();
    chips(ui, &mut app.draft.species, &list);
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

    // ------------------------------------------------------------ class
    theme::section(ui, "Class");
    let list: Vec<(String, String)> = opts.classes.iter().map(|c| (c.id.clone(), c.name.clone())).collect();
    let mut class_id = app.draft.classes.first().map(|c| c.class.clone()).unwrap_or_default();
    if chips(ui, &mut class_id, &list) {
        app.draft.classes = vec![ClassLevel { class: class_id.clone(), level, ..Default::default() }];
        app.draft.advancements.clear();
        set_gear_choices(&mut app.draft, &[]);
    }
    let class = opts.classes.iter().find(|c| c.id == class_id);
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
            if !c.description.is_empty() {
                ui.label(&c.description);
            }
            for f in c.features.iter().filter(|f| f.level <= level) {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::muted(format!("• {} (level {})", f.name, f.level)).small());
                    dnd_mapview::help::text(ui, &f.description);
                });
            }
            let later = c.features.iter().filter(|f| f.level > level).count();
            if later > 0 {
                ui.horizontal_wrapped(|ui| {
                    ui.label(theme::muted(format!("+ {later} more features at higher levels")).small());
                    dnd_mapview::help::entry(ui, lib, dnd_core::Kind::Class, &c.id);
                });
            }
        });
    }

    // ------------------------------------------------------------ subclass
    let subs = class.map(|c| builder::subclass_options(c, level, opts.subclasses.iter())).unwrap_or_default();
    let mut needs_subclass = false;
    if let Some(c) = class {
        let mut sub = app.draft.classes.first().and_then(|cl| cl.subclass.clone()).unwrap_or_default();
        if !subs.iter().any(|s| s.id == sub) {
            sub.clear();
        }
        if !subs.is_empty() {
            theme::section_help(ui, if c.subclass_label.is_empty() { "Subclass" } else { &c.subclass_label }, "subclass");
            let list: Vec<(String, String)> = subs.iter().map(|s| (s.id.clone(), s.name.clone())).collect();
            chips(ui, &mut sub, &list);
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
                    for f in s.features.iter().filter(|f| f.level <= level) {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(theme::muted(format!("• {} (level {})", f.name, f.level)).small());
                            dnd_mapview::help::text(ui, &f.description);
                        });
                    }
                    if s.features.iter().any(|f| f.level > level) {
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

    // ------------------------------------------------------------ background
    theme::section(ui, "Background");
    let mut list: Vec<(String, String)> = vec![(String::new(), "None".to_string())];
    list.extend(opts.backgrounds.iter().map(|b| (b.id.clone(), b.name.clone())));
    if !app.draft.background.is_empty() && !opts.backgrounds.iter().any(|b| b.id == app.draft.background) {
        app.draft.background.clear();
    }
    if chips(ui, &mut app.draft.background, &list) {
        set_gear_choices(&mut app.draft, &[]);
    }
    let background = opts.backgrounds.iter().find(|b| b.id == app.draft.background);
    if let Some(b) = background {
        theme::card().show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !b.skill_proficiencies.is_empty() {
                let names: Vec<String> = b.skill_proficiencies.iter().map(|k| opts.rules.skill(k).map(|s| s.name.clone()).unwrap_or_else(|| k.clone())).collect();
                ui.label(theme::accent(format!("skills: {}", names.join(", "))).small());
            }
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
        // suggested characteristics: tap an idea to put it on your character
        if !b.suggestions.is_empty() {
            theme::section_help(ui, "Suggested characteristics", "suggested_characteristics");
            ui.label(theme::muted("Pick one idea from each list (tap it again to clear it), roll the dice for a random one, or write your own. You can edit the text afterwards under About.").small());
            for t in &b.suggestions {
                suggestion_card(ui, &mut app.draft, t);
            }
        }
    }

    // ------------------------------------------------------------ languages
    let species = opts.species.iter().find(|s| s.id == app.draft.species);
    languages_section(ui, &mut app.draft, &opts.rules.languages, species, background);

    // ------------------------------------------------------------ tools
    tools_section(ui, &mut app.draft, &opts.rules, species, class, background);

    // ------------------------------------------------------------ choices
    // features that offer a pick: Fighting Style, Metamagic, Draconic Ancestry...
    let mut choices_open: Vec<String> = Vec::new();
    let open: Vec<_> = sheet.features.iter().filter(|f| !f.options.is_empty() && f.picks > 0).collect();
    let keep: Vec<String> = open.iter().map(|f| f.name.clone()).collect();
    app.draft.choices.retain(|k, _| keep.contains(k));
    if !open.is_empty() {
        theme::section(ui, "Choices");
        for f in open {
            let options = builder::feature_options(lib, &f.options);
            let mut picked: Vec<String> = app.draft.choices.get(&f.name).cloned().unwrap_or_default();
            picked.retain(|id| options.iter().any(|o| &o.id == id));
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(egui::RichText::new(format!("{} · pick {}", f.name, f.picks)).strong().size(16.0));
                if !f.description.is_empty() {
                    ui.label(theme::muted(&f.description).small());
                }
                let note_id = egui::Id::new(("rule_note", &f.name));
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().button_padding = egui::vec2(12.0, 8.0);
                    for o in &options {
                        let on = picked.contains(&o.id);
                        let full = picked.len() as u32 >= f.picks;
                        let why = dnd_core::requirements::feat_failure(&renv, o);
                        let r = ui.add_enabled(on || !full, egui::Button::new(egui::RichText::new(&o.name).size(15.0)).selected(on));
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
                if let Some(note) = ui.ctx().data(|d| d.get_temp::<String>(note_id)) {
                    ui.label(egui::RichText::new(format!("{note}. Ask your DM if you want it anyway.")).color(theme::BAD).small());
                }
                if options.iter().any(|o| dnd_core::requirements::feat_failure(&renv, o).is_some()) {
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
            if (picked.len() as u32) < f.picks {
                choices_open.push(format!("{} ({} more)", f.name, f.picks - picked.len() as u32));
            }
            if picked.is_empty() {
                app.draft.choices.remove(&f.name);
            } else {
                app.draft.choices.insert(f.name.clone(), picked);
            }
        }
    }

    // ------------------------------------------------------------ abilities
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
    let levels = class.map(|c| builder::improvement_levels(c, level)).unwrap_or_default();
    app.draft.advancements.retain(|a| levels.contains(&a.level));
    let mut improvements_open = 0usize;
    // class options (tag `option`) are picked under Choices, not here
    let general_feats: Vec<&dnd_core::Feat> = opts.feats.iter().filter(|f| !builder::is_option_feat(f)).collect();
    if !levels.is_empty() {
        theme::section(ui, "Improvements");
        ui.label(theme::muted("At each of these levels raise one ability by 2, two abilities by 1, or take a feat.").small());
        for l in &levels {
            let mut adv = app.draft.advancements.iter().find(|a| a.level == *l).cloned().unwrap_or(Advancement { level: *l, ..Default::default() });
            let before = adv.clone();
            theme::card().show(ui, |ui| {
                ui.set_width(ui.available_width());
                let spent: i32 = adv.ability_increases.values().sum();
                ui.horizontal(|ui| {
                    ui.label(egui::RichText::new(format!("Level {l}")).strong().size(16.0));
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
                    let note_id = egui::Id::new(("feat_note", *l));
                    ui.horizontal_wrapped(|ui| {
                        ui.spacing_mut().button_padding = egui::vec2(12.0, 8.0);
                        for f in &general_feats {
                            let why = dnd_core::requirements::feat_failure(&renv, f);
                            let r = theme::chip(ui, id == f.id, egui::RichText::new(&f.name).size(16.0));
                            if why.is_some() {
                                theme::red_outline(ui, r.rect);
                            }
                            if r.clicked() && id != f.id {
                                if why.is_none() || free {
                                    id = f.id.clone();
                                } else if let Some(w) = &why {
                                    ui.ctx().data_mut(|d| d.insert_temp(note_id, w.clone()));
                                }
                            }
                        }
                    });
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
                            let text = if n > 0 { format!("{} +{n}", k.to_uppercase()) } else { k.to_uppercase() };
                            if ui.add_enabled(spent < 2 || n > 0, egui::Button::new(egui::RichText::new(text).size(15.0)).selected(n > 0).min_size(egui::vec2(52.0, 36.0))).clicked() {
                                // tap to add a point; tap again when the two points are spent to take it back
                                if spent < 2 {
                                    adv.ability_increases.insert(k.to_string(), n + 1);
                                } else {
                                    adv.ability_increases.remove(k);
                                }
                            }
                        }
                    });
                    ui.label(theme::muted(format!("{} of 2 points used", spent.min(2))).small());
                }
            });
            let done = adv.feat.is_some() || adv.ability_increases.values().sum::<i32>() == 2;
            if !done {
                improvements_open += 1;
            }
            if adv != before || !app.draft.advancements.iter().any(|a| a.level == *l) {
                app.draft.advancements.retain(|a| a.level != *l);
                if adv.feat.is_some() || !adv.ability_increases.is_empty() {
                    app.draft.advancements.push(adv);
                }
            }
        }
    }

    // ------------------------------------------------------------ skills
    let mut skills_short = 0usize;
    if let Some(c) = class {
        let max = c.skill_choices.count as usize;
        let options = builder::skill_options(c, &opts.rules);
        app.draft.skill_proficiencies.retain(|s| options.contains(s));
        let from_bg: Vec<String> = background.map(|b| b.skill_proficiencies.clone()).unwrap_or_default();
        // a skill the background already gives is not worth a class pick
        app.draft.skill_proficiencies.retain(|s| !from_bg.contains(s));
        app.draft.skill_proficiencies.truncate(max);
        let picked = app.draft.skill_proficiencies.len();
        skills_short = max.saturating_sub(picked);
        if max > 0 {
            theme::section(ui, "Skills");
            ui.label(theme::muted(format!("Choose {max} · {picked} chosen")));
            for key in &options {
                let name = opts.rules.skill(key).map(|s| s.name.clone()).unwrap_or_else(|| key.clone());
                if from_bg.contains(key) {
                    let mut yes = true;
                    ui.add_enabled(false, egui::Checkbox::new(&mut yes, format!("{name}  (from your background)")));
                    continue;
                }
                let mut on = app.draft.skill_proficiencies.contains(key);
                let changed = ui
                    .horizontal(|ui| {
                        let c = ui.add_enabled(on || picked < max, egui::Checkbox::new(&mut on, egui::RichText::new(name).size(16.0))).changed();
                        dnd_mapview::help::term(ui, key);
                        c
                    })
                    .inner;
                if changed {
                    if on {
                        app.draft.skill_proficiencies.push(key.clone());
                    } else {
                        app.draft.skill_proficiencies.retain(|s| s != key);
                    }
                }
            }
        }
    }

    // ------------------------------------------------------------ gear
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
                let describe = |o: &builder::GearOption| -> String {
                    o.items
                        .iter()
                        .map(|g| {
                            let name = g.item.as_ref().and_then(|id| opts.items.get(id)).cloned().unwrap_or_else(|| g.text.clone());
                            if g.qty > 1 || g.coins.is_some() {
                                format!("{} {name}", g.qty)
                            } else {
                                name
                            }
                        })
                        .collect::<Vec<_>>()
                        .join(" + ")
                };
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
        }
    }

    // ------------------------------------------------------------ spells
    let spells_open = crate::ui::spells::builder_section(ui, lib, &mut app.draft, &sheet, &mut app.ui_state.spell_open, free);
    let mut open: Vec<String> = Vec::new();
    if skills_short > 0 {
        open.push(format!("{skills_short} skill(s)"));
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

    // ------------------------------------------------------------ hit points
    if let (Some(c), true) = (class, level > 1) {
        hit_points_section(ui, &mut app.draft, c.hit_die, level, sheet.hp_max, sheet.ability_mods.get("con").copied().unwrap_or(0));
    }

    // ------------------------------------------------------------ story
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

    // ------------------------------------------------------------ preview
    theme::section(ui, &format!("At level {level}"));
    ui.horizontal_wrapped(|ui| {
        let w = ((ui.available_width() - 16.0) / 3.0).clamp(84.0, 150.0);
        theme::tile(ui, w, "Hit points", &sheet.hp_max.to_string(), "");
        theme::tile(ui, w, "Armor class", &sheet.ac.to_string(), "before armor");
        theme::tile(ui, w, "Speed", &sheet.speed.to_string(), "ft.");
    });

    // ------------------------------------------------------------ the DM's copy
    theme::section(ui, "The DM's copy");
    if std::mem::take(&mut app.ui_state.scroll_to_dm) {
        ui.scroll_to_cursor(Some(egui::Align::TOP));
    }
    let mut problems: Vec<String> = Vec::new();
    if app.draft.name.trim().is_empty() {
        problems.push("Give your character a name".into());
    }
    if !opts.species.iter().any(|s| s.id == app.draft.species) {
        problems.push("Pick a race".into());
    }
    if class.is_none() {
        problems.push("Pick a class".into());
    }
    if needs_subclass {
        problems.push(format!("Pick a {}", class.map(|c| c.subclass_label.to_lowercase()).filter(|l| !l.is_empty()).unwrap_or_else(|| "subclass".into())));
    }
    if let Err(e) = builder::check_abilities(&app.draft.base_abilities, &app.draft.ability_method, &opts.rules, &rolled) {
        problems.push(format!("Ability scores: {e}"));
    }
    for a in &app.draft.advancements {
        if a.feat.is_none() && a.ability_increases.values().sum::<i32>() != 2 {
            problems.push(format!("Level {} improvement: use both points or take a feat", a.level));
        }
    }
    // the server's own check, for anything the list above doesn't cover
    if problems.is_empty() {
        if let Some(p) = app.draft_problem_with(lib) {
            problems.push(p);
        }
    }
    for p in &problems {
        ui.colored_label(theme::BAD, format!("• {p}"));
    }
    if problems.is_empty() {
        if skills_short > 0 {
            ui.label(theme::muted(format!("You can still choose {skills_short} more skill(s).")));
        }
        if !spells_open.is_empty() {
            ui.label(theme::muted(format!("Spells: you can still choose {}.", spells_open.join(", "))));
        }
        if !choices_open.is_empty() {
            ui.label(theme::muted(format!("Choices still open: {}.", choices_open.join(", "))));
        }
        if improvements_open > 0 {
            ui.label(theme::muted(format!("{improvements_open} improvement(s) not chosen yet; the DM can add them later.")));
        }
    }
    let given_by_dm = app.seat.as_ref().map(|s| s.character.is_some() && !s.made_character).unwrap_or(false);
    let form = app.upload_form();
    let with_dm = app.draft_sent.as_ref() == Some(&form) && app.draft_made.is_some();
    let refused = app.draft_refused.as_ref() == Some(&form);
    let by_itself = app.sends_by_itself();
    let complete = problems.is_empty() && open.is_empty();
    // one plain line on where the character stands with the DM
    if !problems.is_empty() {
        ui.label(theme::muted("It goes to the DM by itself once the points above are done."));
    } else if !open.is_empty() && !with_dm && app.draft_sending.is_none() {
        ui.label(theme::muted("It goes to the DM by itself once everything above is chosen."));
    } else if !app.online {
        ui.label(theme::muted("Finished. Not connected: it is saved on this device and goes to the DM by itself when you join, before the game starts."));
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
    // Save: keeps the character on this device with its sheet (main page > Previous character)
    if ui.add_enabled(app.draft_sending.is_none(), theme::primary("Save").min_size(egui::vec2(ui.available_width(), 52.0))).clicked() {
        app.save_character();
    }
    if !app.status.is_empty() && app.status_at.elapsed().as_secs() < 12 {
        ui.colored_label(if app.status_error { theme::BAD } else { theme::GOOD }, &app.status);
    } else if !app.online {
        ui.label(theme::muted("Saves the character on this device. Once it is finished you can open its sheet from Previous character on the main page.").small());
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
    ui.add_space(20.0);
}

#[cfg(all(test, not(target_os = "android")))]
mod suggestion_tests {
    use super::*;

    fn table() -> dnd_core::SuggestionTable {
        dnd_core::SuggestionTable { name: "Origin".into(), fills: "backstory".into(), pick: 2, options: vec!["Forester".into(), "Trapper".into()] }
    }

    /// Draw the card; the labels and places of what it shows.
    fn draw(ctx: &egui::Context, draft: &mut Character, events: Vec<egui::Event>) -> Vec<(String, egui::Pos2)> {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(420.0, 900.0))), events, ..Default::default() };
        let t = table();
        let out = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| suggestion_card(ui, draft, &t));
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

    fn tap(ctx: &egui::Context, draft: &mut Character, label: &str) {
        let shown = draw(ctx, draft, vec![]);
        let p = shown.iter().find(|(l, _)| l.contains(label)).unwrap_or_else(|| panic!("no '{label}' in {shown:?}")).1;
        let button = |pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        draw(ctx, draft, vec![egui::Event::PointerMoved(p), button(true)]);
        draw(ctx, draft, vec![button(false)]);
        draw(ctx, draft, vec![egui::Event::PointerGone]);
    }

    #[test]
    fn origin_takes_one_idea_or_the_players_own() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        let mut draft = Character::default();
        draft.backstory = "Born in a storm".into();
        tap(&ctx, &mut draft, "Forester");
        tap(&ctx, &mut draft, "Trapper");
        assert_eq!(draft.backstory, "Born in a storm\nTrapper", "even with pick = 2 in the file, one idea at a time");
        tap(&ctx, &mut draft, "Write your own");
        assert_eq!(draft.backstory, "Born in a storm", "writing your own clears the idea");
        // type into the box that opened
        let shown = draw(&ctx, &mut draft, vec![]);
        // the box sits just under the "Write your own" button
        let p = shown.iter().find(|(l, _)| l.contains("Write your own")).map(|x| egui::pos2(200.0, x.1.y + 46.0));
        let p = p.unwrap_or_else(|| panic!("no text box in {shown:?}"));
        let button = |pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        draw(&ctx, &mut draft, vec![egui::Event::PointerMoved(p), button(true)]);
        draw(&ctx, &mut draft, vec![button(false)]);
        draw(&ctx, &mut draft, vec![egui::Event::Text("Raised by wolves".into())]);
        assert_eq!(draft.backstory, "Born in a storm\nRaised by wolves");
        tap(&ctx, &mut draft, "Forester");
        assert_eq!(draft.backstory, "Born in a storm\nForester", "an idea replaces their own text");
    }
}
