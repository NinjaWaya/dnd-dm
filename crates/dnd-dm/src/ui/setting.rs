//! The campaign's setting: which world it is played in, today's date in that
//! world's calendar, and an editor for the setting itself.
//!
//! The setting is shared by every campaign that names it, so it is saved to
//! its own folder under `campaigns/`, and only when it was changed here: a
//! setting file edited by hand while the app runs is read back in instead of
//! being written over.

use crate::app::DmApp;
use crate::ui::{heading, theme};
use dnd_core::save;
use dnd_core::setting::{Calendar, Era, Month, Setting, Visibility};
use eframe::egui;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

#[derive(Default)]
pub struct SettingUi {
    /// The setting as it is on disk, to tell whether it needs saving.
    saved: Option<Setting>,
    /// When its files last changed on disk.
    stamp: Option<SystemTime>,
    last_check: Option<Instant>,
    /// A setting that failed to load; not retried every frame.
    failed: String,
    new_name: String,
    copy_name: String,
    new_weekday: String,
    new_month: String,
    advance: i64,
}

fn dir_of(app: &DmApp, id: &str) -> PathBuf {
    app.paths.settings_dir.join(id)
}

/// The newest change time among a setting's files.
fn disk_stamp(dir: &Path) -> Option<SystemTime> {
    let mut files: Vec<PathBuf> = ["setting.toml", "entities.toml", "timeline.toml"].iter().map(|f| dir.join(f)).collect();
    if let Ok(rd) = std::fs::read_dir(dir.join("maps")) {
        files.extend(rd.flatten().map(|e| e.path()).filter(|p| p.extension().map(|x| x == "toml").unwrap_or(false)));
    }
    files.iter().filter_map(|f| std::fs::metadata(f).and_then(|m| m.modified()).ok()).max()
}

fn load(app: &mut DmApp, id: &str) {
    let dir = dir_of(app, id);
    match save::load_setting(&dir) {
        Ok(s) => {
            let mut w = app.world.write().unwrap();
            if w.campaign.date.is_none() {
                w.campaign.date = Some(s.calendar.first_day(1));
                w.touch();
            }
            w.setting = Some(s.clone());
            drop(w);
            app.campaign.setting.saved = Some(s);
            app.campaign.setting.stamp = disk_stamp(&dir);
            app.campaign.setting.failed.clear();
        }
        Err(e) => {
            app.world.write().unwrap().setting = None;
            app.campaign.setting.saved = None;
            app.campaign.setting.failed = id.to_string();
            app.set_status(format!("Couldn't load setting '{id}': {e:#}"), true);
        }
    }
}

/// Keep the loaded setting in step with the campaign (called every frame):
/// load it when the campaign names another one, and read it again when its
/// files were edited by hand and the app has no changes of its own to save.
pub fn sync(app: &mut DmApp) {
    let (want, have, dirty) = {
        let w = app.world.read().unwrap();
        let have = w.setting.as_ref().map(|s| s.id.clone()).unwrap_or_default();
        (w.campaign.setting.clone(), have, w.setting != app.campaign.setting.saved)
    };
    if want != have {
        if want.is_empty() {
            app.world.write().unwrap().setting = None;
            app.campaign.setting.saved = None;
        } else if want != app.campaign.setting.failed {
            load(app, &want);
        }
        return;
    }
    if want.is_empty() || dirty {
        return;
    }
    let ui = &mut app.campaign.setting;
    if ui.last_check.map(|t| t.elapsed() < Duration::from_secs(2)).unwrap_or(false) {
        return;
    }
    ui.last_check = Some(Instant::now());
    if disk_stamp(&dir_of(app, &want)) != app.campaign.setting.stamp {
        load(app, &want);
        app.set_status("Setting files changed on disk: read them again", false);
    }
}

/// Save the setting if it was changed in the app. Part of saving the campaign.
pub fn save_if_changed(app: &mut DmApp) -> anyhow::Result<()> {
    let s = {
        let w = app.world.read().unwrap();
        match &w.setting {
            Some(s) if Some(s) != app.campaign.setting.saved.as_ref() => s.clone(),
            _ => return Ok(()),
        }
    };
    let dir = dir_of(app, &s.id);
    save::save_setting(&s, &dir)?;
    app.campaign.setting.stamp = disk_stamp(&dir);
    app.campaign.setting.saved = Some(s);
    Ok(())
}

/// Today in the campaign's setting, for the top bar.
pub fn today(app: &DmApp) -> Option<String> {
    let w = app.world.read().unwrap();
    let s = w.setting.as_ref()?;
    Some(s.calendar.format(w.campaign.date.as_ref()?))
}

pub fn show(app: &mut DmApp, ui: &mut egui::Ui) {
    heading(ui, "Setting");
    ui.label(theme::muted("The world this campaign is played in, with its own calendar and history. Several campaigns can share one setting and its timeline."));
    picker(app, ui);
    if app.world.read().unwrap().setting.is_none() {
        return;
    }
    ui.add_space(6.0);
    date(app, ui);
    ui.add_space(6.0);
    egui::CollapsingHeader::new("Edit the setting").id_salt("edit_setting").show(ui, |ui| editor(app, ui));
}

fn picker(app: &mut DmApp, ui: &mut egui::Ui) {
    let settings = save::list_settings(&app.paths.settings_dir);
    let (current, current_name) = {
        let w = app.world.read().unwrap();
        (w.campaign.setting.clone(), w.setting.as_ref().map(|s| s.name.clone()))
    };
    let mut pick = current.clone();
    ui.horizontal(|ui| {
        ui.label("Played in");
        let shown = current_name.clone().unwrap_or_else(|| if current.is_empty() { "(no setting)".into() } else { format!("{current} (missing)") });
        egui::ComboBox::from_id_salt("setting_pick").selected_text(shown).width(240.0).show_ui(ui, |ui| {
            ui.selectable_value(&mut pick, String::new(), "(no setting)");
            for (id, name) in &settings {
                ui.selectable_value(&mut pick, id.clone(), name);
            }
        });
        if ui.button("Open settings folder").clicked() {
            let _ = std::fs::create_dir_all(&app.paths.settings_dir);
            let dir = if current.is_empty() { app.paths.settings_dir.clone() } else { dir_of(app, &current) };
            let _ = open::that(dir);
        }
        if !current.is_empty() && ui.button("Reload from files").on_hover_text("Read the setting's files again, dropping changes made here since the last save").clicked() {
            app.campaign.setting.failed.clear();
            load(app, &current);
        }
    });
    if pick != current {
        // save the old setting's changes before letting go of it
        if let Err(e) = save_if_changed(app) {
            app.set_status(format!("Couldn't save the setting: {e:#}"), true);
        }
        let mut w = app.world.write().unwrap();
        w.campaign.setting = pick;
        w.touch();
        drop(w);
        app.campaign.setting.failed.clear();
        sync(app);
    }
    ui.horizontal(|ui| {
        ui.add(theme::line_edit(&mut app.campaign.setting.new_name).desired_width(200.0).hint_text("new setting's name"));
        if ui.button("New setting").on_hover_text("Start a world with a plain twelve-month calendar for you to rename, and play this campaign in it").clicked() {
            let name = app.campaign.setting.new_name.trim().to_string();
            let s = Setting::new(&name);
            let dir = dir_of(app, &s.id);
            if name.is_empty() || s.id.is_empty() {
                app.set_status("Give the setting a name first", true);
            } else if dir.exists() {
                app.set_status(format!("A setting called '{}' already exists", s.id), true);
            } else {
                match save::save_setting(&s, &dir) {
                    Ok(()) => {
                        let mut w = app.world.write().unwrap();
                        w.campaign.setting = s.id.clone();
                        w.campaign.date = None;
                        w.touch();
                        drop(w);
                        app.campaign.setting.new_name.clear();
                        sync(app);
                        app.set_status(format!("New setting '{name}'"), false);
                    }
                    Err(e) => app.set_status(format!("Couldn't create the setting: {e:#}"), true),
                }
            }
        }
        if !current.is_empty() {
            ui.add(theme::line_edit(&mut app.campaign.setting.copy_name).desired_width(200.0).hint_text("name for the copy"));
            if ui.button("Duplicate").on_hover_text("Copy this setting, timeline and maps included, for an alternate history. This campaign stays where it is.").clicked() {
                duplicate(app, &current);
            }
        }
    });
}

fn duplicate(app: &mut DmApp, from: &str) {
    if let Err(e) = save_if_changed(app) {
        app.set_status(format!("Couldn't save the setting: {e:#}"), true);
        return;
    }
    let name = app.campaign.setting.copy_name.trim().to_string();
    let id = dnd_core::Character::slug(&name);
    if id.is_empty() {
        app.set_status("Give the copy a name first", true);
        return;
    }
    let to = dir_of(app, &id);
    let res = save::copy_setting(&dir_of(app, from), &to).and_then(|()| {
        let mut s = save::load_setting(&to)?;
        s.name = name.clone();
        save::save_setting(&s, &to)
    });
    match res {
        Ok(()) => {
            app.campaign.setting.copy_name.clear();
            app.set_status(format!("Copied to '{name}': pick it under Played in to use it"), false);
        }
        Err(e) => app.set_status(format!("Couldn't copy the setting: {e:#}"), true),
    }
}

fn date(app: &mut DmApp, ui: &mut egui::Ui) {
    let mut w = app.world.write().unwrap();
    let Some(cal) = w.setting.as_ref().map(|s| s.calendar.clone()) else { return };
    let terms = w.setting.as_ref().map(|s| s.terms.clone()).unwrap_or_default();
    let mut d = cal.normalize(&w.campaign.date.clone().unwrap_or_else(|| cal.first_day(1)));
    let before = d.clone();
    let mut stepped = false;
    ui.horizontal(|ui| {
        ui.label("Today");
        ui.label(egui::RichText::new(cal.format(&d)).color(theme::ORANGE).strong().size(16.0));
    });
    ui.horizontal(|ui| {
        ui.label("Year");
        ui.add(egui::DragValue::new(&mut d.year).speed(0.2));
        let (era, shown) = cal.era_year(d.year);
        if let Some(e) = era {
            ui.label(theme::muted(format!("= {shown} {}", if e.abbr.is_empty() { &e.name } else { &e.abbr })));
        }
        ui.label("Month");
        let month_name = cal.month(&d.month).map(|m| m.name.clone()).unwrap_or_default();
        egui::ComboBox::from_id_salt("date_month").selected_text(month_name).show_ui(ui, |ui| {
            for m in &cal.months {
                ui.selectable_value(&mut d.month, m.id.clone(), &m.name);
            }
        });
        let days = cal.month(&d.month).map(|m| m.days.max(1)).unwrap_or(1);
        ui.label("Day");
        ui.add(egui::DragValue::new(&mut d.day).range(1..=days));
    });
    ui.horizontal(|ui| {
        let week = cal.weekdays.len().max(1) as i64;
        for (label, step) in [("− 1 day", -1), ("+ 1 day", 1), ("+ 1 week", week)] {
            if ui.button(label).clicked() {
                d = cal.add_days(&d, step);
                stepped = true;
            }
        }
        if ui.button("+ 1 month").clicked() {
            d = cal.add_months(&d, 1);
            stepped = true;
        }
        ui.separator();
        let n = &mut app.campaign.setting.advance;
        if *n == 0 {
            *n = 10;
        }
        ui.add(egui::DragValue::new(n).range(1..=100_000).suffix(" days"));
        if ui.button("Pass").on_hover_text("Travel, downtime, a long wait").clicked() {
            d = cal.add_days(&d, *n);
            stepped = true;
        }
    });
    if d != before {
        if stepped {
            let line = format!("Date: {} → {}", cal.format(&before), cal.format(&d));
            w.campaign.log(line);
        }
        w.campaign.date = Some(d.clone());
        w.touch();
    }
    // what's coming on the timeline, and planned events this campaign has passed
    let today = cal.ordinal(&d);
    let Some(s) = w.setting.as_ref() else { return };
    let mut events: Vec<_> = s.timeline.iter().map(|e| (cal.ordinal(&e.date), e)).collect();
    events.sort_by_key(|(n, _)| *n);
    let overdue: Vec<_> = events.iter().filter(|(n, e)| *n <= today && e.kind == "planned").collect();
    let next: Vec<_> = events.iter().filter(|(n, _)| *n > today).take(3).collect();
    for (_, e) in overdue {
        ui.colored_label(theme::ORANGE, format!("⚠ Planned for {}: {}. Has it happened?", cal.format(&e.date), e.title));
    }
    for (n, e) in next {
        let secret = if e.visibility == Visibility::Dm { " (DM only)" } else { "" };
        ui.label(theme::muted(format!("In {} day{}: {}{secret}", n - today, if n - today == 1 { "" } else { "s" }, e.title)));
    }
    let campaign_id = dnd_core::Character::slug(&w.campaign.name);
    let sessions = s.timeline.iter().filter(|e| e.campaign == campaign_id && e.kind == "session").count();
    if sessions > 0 {
        ui.label(theme::muted(format!("{sessions} {} of this campaign on the timeline", plural(&terms.session, sessions))));
    }
}

fn plural(word: &str, n: usize) -> String {
    if n == 1 || word.is_empty() {
        word.to_lowercase()
    } else if word.ends_with('s') {
        format!("{}es", word.to_lowercase())
    } else {
        format!("{}s", word.to_lowercase())
    }
}

/// An id for a new month that no other month has.
fn month_id(cal: &Calendar, name: &str) -> String {
    let base = dnd_core::Character::slug(name);
    let base = if base.is_empty() { "month".to_string() } else { base };
    let mut id = base.clone();
    let mut n = 2;
    while cal.months.iter().any(|m| m.id == id) {
        id = format!("{base}_{n}");
        n += 1;
    }
    id
}

fn editor(app: &mut DmApp, ui: &mut egui::Ui) {
    let mut w = app.world.write().unwrap();
    let preview = w.campaign.date.clone();
    let Some(s) = w.setting.as_mut() else { return };
    let before = s.clone();
    let form = &mut app.campaign.setting;

    egui::Grid::new("setting_about").num_columns(2).spacing([8.0, 4.0]).show(ui, |ui| {
        ui.label("Name");
        ui.add_sized([300.0, 22.0], theme::line_edit(&mut s.name));
        ui.end_row();
        ui.label("About");
        ui.add_sized([500.0, 44.0], egui::TextEdit::multiline(&mut s.description));
        ui.end_row();
    });

    ui.add_space(4.0);
    ui.label(egui::RichText::new("Words this world uses").strong());
    egui::Grid::new("setting_terms").num_columns(4).spacing([8.0, 4.0]).show(ui, |ui| {
        let t = &mut s.terms;
        for (i, (label, v)) in [("Session", &mut t.session), ("Story arc", &mut t.arc), ("Region", &mut t.region), ("Currency", &mut t.currency), ("Faction", &mut t.faction)].into_iter().enumerate() {
            ui.label(label);
            ui.add_sized([140.0, 22.0], theme::line_edit(v));
            if i % 2 == 1 {
                ui.end_row();
            }
        }
    });

    ui.add_space(4.0);
    let cal = &mut s.calendar;
    ui.label(egui::RichText::new("Calendar").strong());
    ui.label(theme::muted(format!("A year has {} days; a week has {}.", cal.year_length(), cal.weekdays.len())));

    // weekdays
    ui.horizontal_wrapped(|ui| {
        ui.label("Weekdays");
        let mut remove = None;
        for i in 0..cal.weekdays.len() {
            let was_epoch = cal.weekdays[i] == cal.epoch_weekday;
            if ui.add(theme::line_edit(&mut cal.weekdays[i]).desired_width(80.0)).changed() && was_epoch {
                cal.epoch_weekday = cal.weekdays[i].clone();
            }
            if ui.small_button("✖").clicked() {
                remove = Some(i);
            }
        }
        if let Some(i) = remove {
            cal.weekdays.remove(i);
        }
        ui.add(theme::line_edit(&mut form.new_weekday).desired_width(80.0).hint_text("add"));
        if ui.small_button("➕").clicked() && !form.new_weekday.trim().is_empty() {
            cal.weekdays.push(form.new_weekday.trim().to_string());
            form.new_weekday.clear();
        }
    });
    ui.horizontal(|ui| {
        ui.label("Year 1 starts on");
        let shown = if cal.epoch_weekday.is_empty() { cal.weekdays.first().cloned().unwrap_or_default() } else { cal.epoch_weekday.clone() };
        egui::ComboBox::from_id_salt("epoch_weekday").selected_text(shown).show_ui(ui, |ui| {
            for wd in cal.weekdays.clone() {
                ui.selectable_value(&mut cal.epoch_weekday, wd.clone(), wd);
            }
        });
        ui.checkbox(&mut cal.festivals_in_week, "Festival days have a weekday");
    });

    // months
    let used: Vec<String> = s.timeline.iter().map(|e| e.date.month.clone()).collect();
    ui.label("Months");
    let mut action: Option<(usize, i32)> = None; // (index, -1 up / 1 down / 0 remove)
    egui::Grid::new("setting_months").striped(true).num_columns(5).spacing([8.0, 2.0]).show(ui, |ui| {
        ui.label(theme::muted("Name"));
        ui.label(theme::muted("Days"));
        ui.label(theme::muted("Festival"));
        ui.label("");
        ui.label("");
        ui.end_row();
        let count = cal.months.len();
        for (i, m) in cal.months.iter_mut().enumerate() {
            ui.add_sized([180.0, 22.0], theme::line_edit(&mut m.name)).on_hover_text(format!("Dates refer to it as '{}'", m.id));
            ui.add(egui::DragValue::new(&mut m.days).range(1..=400));
            ui.checkbox(&mut m.festival, "").on_hover_text("A festival day or days, usually outside the week");
            ui.horizontal(|ui| {
                if ui.add_enabled(i > 0, egui::Button::new("⬆").small()).clicked() {
                    action = Some((i, -1));
                }
                if ui.add_enabled(i + 1 < count, egui::Button::new("⬇").small()).clicked() {
                    action = Some((i, 1));
                }
            });
            let n = used.iter().filter(|u| **u == m.id).count();
            let r = ui.add_enabled(n == 0, egui::Button::new("✖").small());
            if n > 0 {
                r.on_disabled_hover_text(format!("{n} timeline event{} dated in this month", if n == 1 { " is" } else { "s are" }));
            } else if r.clicked() {
                action = Some((i, 0));
            }
            ui.end_row();
        }
    });
    match action {
        Some((i, 0)) => {
            cal.months.remove(i);
        }
        Some((i, -1)) => cal.months.swap(i, i - 1),
        Some((i, _)) => cal.months.swap(i, i + 1),
        None => {}
    }
    ui.horizontal(|ui| {
        ui.add(theme::line_edit(&mut form.new_month).desired_width(180.0).hint_text("new month"));
        if ui.button("Add month").clicked() && !form.new_month.trim().is_empty() {
            let name = form.new_month.trim().to_string();
            let id = month_id(cal, &name);
            cal.months.push(Month { id, name, days: 30, festival: false });
            form.new_month.clear();
        }
    });

    // eras
    ui.label("Eras").on_hover_text("How years are written. Years count from year 1; an era that counts backward (like BC) ends at its last year and numbers years down from it.");
    let mut remove_era = None;
    egui::Grid::new("setting_eras").striped(true).num_columns(6).spacing([8.0, 2.0]).show(ui, |ui| {
        for l in ["Name", "Short", "From year", "To year", "Counts backward", ""] {
            ui.label(theme::muted(l));
        }
        ui.end_row();
        for (i, e) in cal.eras.iter_mut().enumerate() {
            ui.add_sized([140.0, 22.0], theme::line_edit(&mut e.name));
            ui.add_sized([50.0, 22.0], theme::line_edit(&mut e.abbr));
            optional_year(ui, &mut e.starts_year);
            optional_year(ui, &mut e.ends_year);
            ui.checkbox(&mut e.counts_backward, "");
            if ui.small_button("✖").clicked() {
                remove_era = Some(i);
            }
            ui.end_row();
        }
    });
    if let Some(i) = remove_era {
        cal.eras.remove(i);
    }
    if ui.button("Add era").clicked() {
        let n = cal.eras.len() + 1;
        let start = cal.eras.iter().filter_map(|e| e.ends_year.or(e.starts_year)).max().map(|y| y + 1).unwrap_or(1);
        cal.eras.push(Era { id: format!("era_{n}"), name: format!("Era {n}"), starts_year: Some(start), ..Default::default() });
    }

    ui.horizontal(|ui| {
        ui.label("Dates read");
        ui.add(theme::line_edit(&mut cal.date_format).desired_width(320.0));
        dnd_mapview::help::text(ui, "{weekday}, {day}, {month}, {year}, {era} (short name) and {era_name} are filled in.");
    });
    let sample = preview.unwrap_or_else(|| cal.first_day(1));
    ui.label(theme::muted(format!("e.g. {}", cal.format(&sample))));
    for p in cal.problems() {
        ui.colored_label(theme::BAD, p);
    }

    ui.add_space(4.0);
    let lore = s.entities.iter().filter(|e| e.visibility == Visibility::Lore).count();
    ui.label(theme::muted(format!(
        "Kept with this setting: {} entities ({lore} common knowledge), {} timeline events, {} map{}. Edit them in the setting's files for now (Open settings folder); the app reads them again when they change.",
        s.entities.len(),
        s.timeline.len(),
        s.maps.len(),
        if s.maps.len() == 1 { "" } else { "s" }
    )));

    if *s != before {
        // dates that pointed at a removed or shortened month move onto a real day
        if let Some(d) = w.campaign.date.clone() {
            let cal = w.setting.as_ref().map(|s| s.calendar.clone()).unwrap_or_default();
            w.campaign.date = Some(cal.normalize(&d));
        }
        w.touch();
    }
}

fn optional_year(ui: &mut egui::Ui, year: &mut Option<i64>) {
    ui.horizontal(|ui| {
        let mut on = year.is_some();
        if ui.checkbox(&mut on, "").changed() {
            *year = if on { Some(1) } else { None };
        }
        if let Some(y) = year {
            ui.add(egui::DragValue::new(y).speed(0.2));
        }
    });
}

