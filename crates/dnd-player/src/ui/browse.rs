//! Browse: read every background, race, class, feat and spell the character
//! builder offers, before deciding what to make. Opened from the main page;
//! uses the same content as the builder (the DM's, or the standard set).

use crate::app::{PlayerApp, Screen};
use crate::theme;
use dnd_core::api::BuilderOptions;
use dnd_core::model::ModOp;
use dnd_core::sheet::ability_name;
use dnd_core::{Feature, Kind, ABILITY_KEYS};

/// The lists the Browse page offers, in the order its buttons show them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    Background,
    Race,
    Class,
    Feats,
    Spells,
}

impl Topic {
    pub const ALL: [Topic; 5] = [Topic::Background, Topic::Race, Topic::Class, Topic::Feats, Topic::Spells];

    pub fn label(self) -> &'static str {
        match self {
            Topic::Background => "Background",
            Topic::Race => "Race",
            Topic::Class => "Class",
            Topic::Feats => "Feats",
            Topic::Spells => "Spells",
        }
    }

    fn blurb(self) -> &'static str {
        match self {
            Topic::Background => "Where your character comes from and what they did before adventuring.",
            Topic::Race => "Your character's people: abilities, senses and traits they are born with.",
            Topic::Class => "What your character does in a fight and how they grow with each level.",
            Topic::Feats => "Special talents you can take instead of raising your abilities.",
            Topic::Spells => "Magic, sorted by level, and which classes can learn each spell.",
        }
    }
}

/// Show the Browse pages from the main page.
pub fn open(app: &mut PlayerApp) {
    app.browse_topic = None;
    app.browse_search.clear();
    app.browse_open.clear();
    app.screen = Screen::Browse;
}

/// Development aid: "class:wizard" opens the Class list with Wizard open;
/// "" the page of buttons; "spells:fireball:wizard:3" also narrows the
/// spell list to a class and a level.
pub fn open_at(app: &mut PlayerApp, spec: &str) {
    open(app);
    let mut parts = spec.split(':').map(str::trim);
    let (topic, id) = (parts.next().unwrap_or(""), parts.next().unwrap_or(""));
    app.browse_class = parts.next().unwrap_or("").to_string();
    app.browse_level = parts.next().and_then(|l| l.parse().ok());
    app.browse_topic = Topic::ALL.into_iter().find(|t| t.label().eq_ignore_ascii_case(topic.trim()));
    let prefix = match app.browse_topic {
        Some(Topic::Background) => "bg",
        Some(Topic::Race) => "race",
        Some(Topic::Class) => "class",
        Some(Topic::Feats) => "feat",
        Some(Topic::Spells) => "spell",
        None => return,
    };
    if !id.is_empty() {
        app.browse_open.insert(format!("{prefix}:{id}"));
    }
}

fn top(app: &mut PlayerApp, ctx: &egui::Context, inset_top: f32) {
    egui::TopBottomPanel::top("browse_top").frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin { left: 12, right: 12, top: 12 + inset_top as i8, bottom: 12 })).show(ctx, |ui| {
        ui.horizontal(|ui| {
            if ui.button("‹").clicked() {
                if app.browse_topic.is_some() {
                    app.browse_topic = None;
                } else {
                    app.screen = Screen::Connect;
                }
            }
            let title = app.browse_topic.map(|t| t.label()).unwrap_or("Browse");
            ui.heading(theme::accent(title));
        });
    });
}

pub fn show(app: &mut PlayerApp, ctx: &egui::Context) {
    let (inset_top, inset_bottom) = crate::system_insets(ctx);
    top(app, ctx, inset_top);
    egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin { left: 14, right: 0, top: 14, bottom: 14 + inset_bottom as i8 })).show(ctx, |ui| {
        let Some(opts) = app.builder.take() else {
            ui.label(theme::muted("Nothing to browse yet: join a DM once so this device can download the campaign's content."));
            return;
        };
        // a new list starts at the top
        let id = egui::Id::new(("browse_scroll", app.browse_topic.map(|t| t.label())));
        let mut area = egui::ScrollArea::vertical().id_salt(id);
        // DND_PLAYER_SCROLL=<points> starts scrolled down (screenshots)
        if let Some(y) = std::env::var("DND_PLAYER_SCROLL").ok().and_then(|v| v.parse::<f32>().ok()) {
            area = area.vertical_scroll_offset(y);
        }
        theme::page_scroll(ui, area, 14, |ui| match app.browse_topic {
            None => menu(app, ui),
            Some(t) => list(app, ui, &opts, t),
        });
        app.builder = Some(opts);
    });
}

fn menu(app: &mut PlayerApp, ui: &mut egui::Ui) {
    ui.label(theme::muted("Not sure what to make? Read about everything a character can be built from.").small());
    ui.add_space(8.0);
    let wide = ui.available_width();
    for t in Topic::ALL {
        if ui.add(egui::Button::new(egui::RichText::new(t.label()).size(18.0)).min_size(egui::vec2(wide, 52.0))).clicked() {
            app.browse_topic = Some(t);
            app.browse_search.clear();
            app.browse_open.clear();
        }
        ui.label(theme::muted(t.blurb()).small());
        ui.add_space(6.0);
    }
}

fn list(app: &mut PlayerApp, ui: &mut egui::Ui, opts: &BuilderOptions, topic: Topic) {
    ui.add(theme::line_edit(&mut app.browse_search).hint_text("Search").desired_width(f32::INFINITY));
    let q = app.browse_search.trim().to_lowercase();
    let hit = |name: &str| q.is_empty() || name.to_lowercase().contains(&q);
    ui.label(theme::muted("Tap a name to read about it.").small());
    // options from one world only come last, and can be hidden
    if !opts.settings.is_empty() {
        let mut show = !app.browse_hide_settings;
        if ui.checkbox(&mut show, "Show setting-specific options").changed() {
            app.browse_hide_settings = !show;
        }
    }
    let hide = app.browse_hide_settings;
    // general entries first, then a group per setting (none while hidden):
    // the setting's name (or "") and the entries' places in their list
    let groups = |kind: Kind, items: Vec<(String, usize)>| -> Vec<(String, Vec<usize>)> {
        crate::ui::by_setting(items, |(id, _)| opts.setting(kind, id).to_string())
            .into_iter()
            .filter(|(w, _)| w.is_empty() || !hide)
            .map(|(w, v)| (w, v.into_iter().map(|(_, i)| i).collect()))
            .collect()
    };
    let mut shown = 0;
    match topic {
        Topic::Background => {
            let items = opts.backgrounds.iter().enumerate().filter(|(_, b)| hit(&b.name)).map(|(i, b)| (b.id.clone(), i)).collect();
            for (gi, (world, idx)) in groups(Kind::Background, items).into_iter().enumerate() {
                if !world.is_empty() {
                    crate::ui::setting_heading(ui, &world, gi == 1);
                }
                for b in idx.into_iter().map(|i| &opts.backgrounds[i]) {
                    shown += 1;
                    let skills = names(&b.skill_proficiencies, |k| opts.rules.skill(k).map(|s| s.name.clone()));
                    let summary = if skills.is_empty() { String::new() } else { format!("skills: {skills}") };
                    entry(app, ui, &format!("bg:{}", b.id), &b.name, &summary, |ui| {
                        para(ui, &b.description);
                        fact(ui, "Tools", &b.tool_proficiencies.join(", "));
                        let mut langs = b.languages.join(", ");
                        if b.language_choices > 0 {
                            let more = format!("{} of your choice", b.language_choices);
                            langs = if langs.is_empty() { more } else { format!("{langs}, {more}") };
                        }
                        fact(ui, "Languages", &langs);
                        fact(ui, "Equipment", &b.starting_equipment.join("; "));
                        if let Some(f) = &b.feature {
                            feature(ui, &format!("Feature: {}", f.name), &f.description);
                        }
                        for v in &b.variants {
                            feature(ui, &format!("Variant: {}", v.name), &v.description);
                        }
                    });
                }
            }
        }
        Topic::Race => {
            let items = opts.species.iter().enumerate().filter(|(_, s)| hit(&s.name)).map(|(i, s)| (s.id.clone(), i)).collect();
            for (gi, (world, idx)) in groups(Kind::Species, items).into_iter().enumerate() {
                if !world.is_empty() {
                    crate::ui::setting_heading(ui, &world, gi == 1);
                }
                for s in idx.into_iter().map(|i| &opts.species[i]) {
                    shown += 1;
                    let bonuses: Vec<String> = s
                        .modifiers
                        .iter()
                        .filter_map(|m| {
                            // "ability.con" (or a bare "con")
                            let k = m.target.strip_prefix("ability.").unwrap_or(&m.target);
                            (m.op == ModOp::Add && ABILITY_KEYS.contains(&k)).then(|| format!("{}{} {}", if m.value.starts_with('-') { "" } else { "+" }, m.value, ability_name(k)))
                        })
                        .collect();
                    let mut summary = bonuses.clone();
                    summary.push(format!("speed {} ft.", s.speed));
                    if s.darkvision > 0 {
                        summary.push(format!("darkvision {} ft.", s.darkvision));
                    }
                    entry(app, ui, &format!("race:{}", s.id), &s.name, &summary.join(" · "), |ui| {
                        para(ui, &s.description);
                        fact(ui, "Ability bonuses", &bonuses.join(", "));
                        fact(ui, "Size", &s.size);
                        let other: Vec<String> = s.speeds.iter().map(|(k, v)| format!("{k} {v} ft.")).collect();
                        fact(ui, "Other speeds", &other.join(", "));
                        fact(ui, "Languages", &s.languages.join(", "));
                        for t in &s.traits {
                            feature(ui, &t.name, &t.description);
                        }
                    });
                }
            }
        }
        Topic::Class => {
            let items = opts.classes.iter().enumerate().filter(|(_, c)| hit(&c.name)).map(|(i, c)| (c.id.clone(), i)).collect();
            for (gi, (world, idx)) in groups(Kind::Class, items).into_iter().enumerate() {
                if !world.is_empty() {
                    crate::ui::setting_heading(ui, &world, gi == 1);
                }
                for c in idx.into_iter().map(|i| &opts.classes[i]) {
                    shown += 1;
                    let best = c.primary_abilities.iter().map(|a| ability_name(a)).collect::<Vec<_>>().join(" / ");
                    let mut summary = vec![format!("hit die d{}", c.hit_die)];
                    if !best.is_empty() {
                        summary.push(format!("best with {best}"));
                    }
                    if c.spellcasting.is_some() {
                        summary.push("casts spells".into());
                    }
                    entry(app, ui, &format!("class:{}", c.id), &c.name, &summary.join(" · "), |ui| {
                        para(ui, &c.description);
                        fact(ui, "Saving throws", &c.saving_throws.iter().map(|a| ability_name(a)).collect::<Vec<_>>().join(", "));
                        fact(ui, "Armor", &c.armor_proficiencies.join(", "));
                        fact(ui, "Weapons", &c.weapon_proficiencies.join(", "));
                        fact(ui, "Tools", &c.tool_proficiencies.join(", "));
                        if c.skill_choices.count > 0 {
                            let from = names(&c.skill_choices.from, |k| opts.rules.skill(k).map(|s| s.name.clone()));
                            fact(ui, "Skills", &format!("choose {} from {}", c.skill_choices.count, if from.is_empty() { "any".into() } else { from }));
                        }
                        if let Some(sc) = &c.spellcasting {
                            fact(ui, "Spellcasting", &format!("with {}", ability_name(&sc.ability)));
                        }
                        fact(ui, "Equipment", &c.starting_equipment.join("; "));
                        let mut feats: Vec<&Feature> = c.features.iter().collect();
                        feats.sort_by_key(|f| f.level);
                        if !feats.is_empty() {
                            sub_heading(ui, "Features by level");
                        }
                        for f in feats {
                            feature(ui, &format!("Level {} · {}", f.level, f.name), &f.description);
                        }
                        let subs: Vec<_> = opts.subclasses.iter().filter(|s| s.class == c.id).collect();
                        if !subs.is_empty() {
                            let label = if c.subclass_label.is_empty() { "Subclasses".to_string() } else { c.subclass_label.clone() };
                            sub_heading(ui, &format!("{label} (chosen at level {})", c.subclass_level.max(1)));
                            let sub_groups = crate::ui::by_setting(subs, |s| opts.setting(Kind::Subclass, &s.id).to_string());
                            for (gi, (world, list)) in sub_groups.into_iter().enumerate().filter(|(_, (w, _))| w.is_empty() || !hide) {
                                if !world.is_empty() {
                                    crate::ui::setting_heading(ui, &world, gi == 1);
                                }
                                for s in list {
                                    // each subclass starts with a rule and its name, large and orange
                                    ui.add_space(6.0);
                                    ui.separator();
                                    ui.label(egui::RichText::new(&s.name).strong().size(18.0).color(theme::ORANGE));
                                    para(ui, &s.description);
                                    for f in &s.features {
                                        feature(ui, &format!("Level {} · {}", f.level, f.name), &f.description);
                                    }
                                }
                            }
                        }
                    });
                }
            }
        }
        Topic::Feats => {
            let items = opts.feats.iter().enumerate().filter(|(_, f)| !dnd_core::builder::is_option_feat(f) && hit(&f.name)).map(|(i, f)| (f.id.clone(), i)).collect();
            for (gi, (world, idx)) in groups(Kind::Feat, items).into_iter().enumerate() {
                if !world.is_empty() {
                    crate::ui::setting_heading(ui, &world, gi == 1);
                }
                for f in idx.into_iter().map(|i| &opts.feats[i]) {
                    shown += 1;
                    let summary = if f.prerequisite.is_empty() { String::new() } else { format!("needs {}", f.prerequisite) };
                    entry(app, ui, &format!("feat:{}", f.id), &f.name, &summary, |ui| {
                        fact(ui, "Prerequisite", &f.prerequisite);
                        para(ui, &f.description);
                    });
                }
            }
        }
        Topic::Spells => {
            // two filters: which class can cast it, and its level
            let casters: Vec<(String, String)> = opts.classes.iter().filter(|c| c.spellcasting.is_some()).map(|c| (c.id.clone(), c.name.clone())).collect();
            let mut levels: Vec<u32> = opts.spells.iter().map(|s| s.level).collect();
            levels.sort();
            levels.dedup();
            let level_name = |l: Option<u32>| match l {
                None => "All levels".to_string(),
                Some(0) => "Cantrips".to_string(),
                Some(l) => format!("Level {l}"),
            };
            let class_name = casters.iter().find(|(id, _)| *id == app.browse_class).map(|(_, n)| n.clone()).unwrap_or_else(|| "All classes".into());
            let half = ((ui.available_width() - ui.spacing().item_spacing.x) / 2.0).max(120.0);
            ui.horizontal(|ui| {
                egui::ComboBox::from_id_salt("browse_spell_class").selected_text(class_name).width(half).height(500.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut app.browse_class, String::new(), "All classes");
                    for (id, name) in &casters {
                        ui.selectable_value(&mut app.browse_class, id.clone(), name);
                    }
                });
                egui::ComboBox::from_id_salt("browse_spell_level").selected_text(level_name(app.browse_level)).width(half).height(500.0).show_ui(ui, |ui| {
                    ui.selectable_value(&mut app.browse_level, None, level_name(None));
                    for l in &levels {
                        ui.selectable_value(&mut app.browse_level, Some(*l), level_name(Some(*l)));
                    }
                });
            });
            let class = app.browse_class.clone();
            let level = app.browse_level;
            let mut spells: Vec<_> = opts
                .spells
                .iter()
                .filter(|s| hit(&s.name) && (class.is_empty() || s.classes.contains(&class)) && level.map(|l| s.level == l).unwrap_or(true) && !(hide && !opts.setting(Kind::Spell, &s.id).is_empty()))
                .collect();
            spells.sort_by(|a, b| a.level.cmp(&b.level).then(a.name.cmp(&b.name)));
            let mut last = u32::MAX;
            for s in spells {
                if s.level != last {
                    last = s.level;
                    theme::section(ui, &if s.level == 0 { "Cantrips".to_string() } else { format!("Level {}", s.level) });
                }
                shown += 1;
                let mut summary = vec![];
                if !s.school.is_empty() {
                    summary.push(s.school.clone());
                }
                summary.push(s.casting_time.clone());
                if s.concentration {
                    summary.push("concentration".into());
                }
                if s.ritual {
                    summary.push("ritual".into());
                }
                let world = opts.setting(Kind::Spell, &s.id);
                if !world.is_empty() {
                    summary.push(world.to_string());
                }
                let who = names(&s.classes, |k| opts.classes.iter().find(|c| c.id == *k).map(|c| c.name.clone()));
                entry(app, ui, &format!("spell:{}", s.id), &s.name, &summary.join(" · "), |ui| {
                    fact(ui, "Casting time", &s.casting_time);
                    fact(ui, "Range", &s.range);
                    fact(ui, "Components", &s.components);
                    fact(ui, "Duration", &format!("{}{}", if s.concentration { "concentration, " } else { "" }, s.duration));
                    fact(ui, "Classes", &who);
                    para(ui, &s.description);
                    fact(ui, "At higher levels", &s.higher_levels);
                });
            }
        }
    }
    if shown == 0 {
        ui.add_space(12.0);
        ui.label(theme::muted(if q.is_empty() { "Nothing here in this campaign." } else { "Nothing matches that search." }));
    }
}

/// Names for ids, joined with commas; unknown ids are shown as they are.
fn names(ids: &[String], name: impl Fn(&String) -> Option<String>) -> String {
    ids.iter().map(|k| name(k).unwrap_or_else(|| k.clone())).collect::<Vec<_>>().join(", ")
}

/// One entry: a card with its name and a short line; tapping anywhere on
/// the card shows the rest, and tapping it again hides it.
fn entry(app: &mut PlayerApp, ui: &mut egui::Ui, key: &str, name: &str, summary: &str, body: impl FnOnce(&mut egui::Ui)) {
    let open = app.browse_open.contains(key);
    let frame = if open { theme::card_hi() } else { theme::card() };
    let r = frame.show(ui, |ui| {
        ui.set_width(ui.available_width());
        // text that can be selected would take the tap for itself
        ui.style_mut().interaction.selectable_labels = false;
        ui.horizontal(|ui| {
            ui.label(egui::RichText::new(if open { "–" } else { "+" }).color(theme::ORANGE));
            ui.vertical(|ui| {
                ui.label(egui::RichText::new(name).strong().size(17.0));
                if !summary.is_empty() {
                    ui.add(egui::Label::new(theme::muted(summary).small()).wrap());
                }
            });
        });
        if open {
            ui.add_space(4.0);
            body(ui);
        }
    });
    // a card just opened low on the page scrolls up into view
    crate::ui::reveal_if_asked(ui, card_id(key), r.response.rect);
    // the whole card, frame and padding included, on top of what it holds
    let card = ui.interact(r.response.rect, card_id(key), egui::Sense::click());
    if card.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if card.clicked() {
        if open {
            app.browse_open.remove(key);
        } else {
            app.browse_open.insert(key.to_string());
            crate::ui::reveal_next(ui, card_id(key));
        }
    }
}

fn para(ui: &mut egui::Ui, text: &str) {
    if !text.trim().is_empty() {
        ui.add(egui::Label::new(text).wrap());
        ui.add_space(4.0);
    }
}

fn fact(ui: &mut egui::Ui, label: &str, value: &str) {
    if value.trim().is_empty() {
        return;
    }
    // one wrapped line: the label in the accent colour, then the value
    let font = egui::TextStyle::Small.resolve(ui.style());
    let mut job = egui::text::LayoutJob::default();
    job.append(&format!("{label}: "), 0.0, egui::TextFormat { font_id: font.clone(), color: theme::ORANGE, ..Default::default() });
    job.append(value, 0.0, egui::TextFormat { font_id: font, color: ui.visuals().text_color(), ..Default::default() });
    ui.add(egui::Label::new(job).wrap());
}

fn sub_heading(ui: &mut egui::Ui, text: &str) {
    ui.add_space(8.0);
    ui.label(theme::accent(text).strong());
}

fn feature(ui: &mut egui::Ui, name: &str, description: &str) {
    ui.add_space(2.0);
    ui.label(egui::RichText::new(name).strong());
    para(ui, description);
}

/// The tap area of an entry's card (keys are unique across the lists).
fn card_id(key: &str) -> egui::Id {
    egui::Id::new(("browse_card", key))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn draw(app: &mut PlayerApp, ctx: &egui::Context, events: Vec<egui::Event>) {
        let input = egui::RawInput { screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(400.0, 900.0))), events, ..Default::default() };
        let _ = ctx.run(input, |ctx| show(app, ctx));
    }

    /// A tap (press and release) at `p`, then a frame to draw the result.
    fn tap(app: &mut PlayerApp, ctx: &egui::Context, p: egui::Pos2) {
        let button = |pressed| egui::Event::PointerButton { pos: p, button: egui::PointerButton::Primary, pressed, modifiers: Default::default() };
        draw(app, ctx, vec![egui::Event::PointerMoved(p), button(true)]);
        draw(app, ctx, vec![button(false)]);
        draw(app, ctx, vec![egui::Event::PointerGone]);
        // positions are read from the frame before the last
        draw(app, ctx, vec![]);
    }

    #[test]
    fn a_tap_anywhere_on_a_card_opens_and_closes_it() {
        let dir = std::env::temp_dir().join(format!("dnd-player-test-browse-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let ctx = egui::Context::default();
        let mut app = PlayerApp::with_context(&ctx, dir.clone());
        assert!(app.builder.is_some(), "the standard content is built in");
        open_at(&mut app, "race:dwarf");
        for _ in 0..3 {
            draw(&mut app, &ctx, vec![]);
        }
        let key = "race:dwarf";
        let open = ctx.read_response(card_id(key)).expect("the dwarf card is drawn").rect;
        // low on the open card: its description and traits, far from the name
        tap(&mut app, &ctx, egui::pos2(open.center().x, (open.top() + 150.0).min(open.bottom() - 8.0)));
        assert!(!app.browse_open.contains(key), "a tap on the open card's text closes it");
        // the right-hand padding of the closed card, beside the summary line
        let closed = ctx.read_response(card_id(key)).unwrap().rect;
        tap(&mut app, &ctx, egui::pos2(closed.right() - 6.0, closed.center().y));
        assert!(app.browse_open.contains(key), "a tap at the card's edge opens it");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
