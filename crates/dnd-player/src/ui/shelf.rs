//! The characters being built on this device, as a list: each can be opened
//! as a sheet (worked out here, no DM needed), edited further or deleted.
//! Shown on the main page and on the list of the player's characters.

use crate::app::PlayerApp;
use crate::theme;

/// Draws the list; false when there is nothing to list.
pub fn show(app: &mut PlayerApp, ui: &mut egui::Ui, heading: &str) -> bool {
    let rows = app.local_rows();
    if rows.is_empty() {
        return false;
    }
    theme::section(ui, heading);
    for row in &rows {
        let open_now = app.viewing_local.as_deref() == Some(row.key.as_str());
        let frame = if open_now { theme::card_hi() } else { theme::card() };
        frame.show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(egui::RichText::new(&row.name).strong().size(18.0));
            let sending = row.active && app.draft_sending.is_some();
            let with_dm = row.dm_id.is_some();
            let (line, colour) = if sending {
                ("Going to the DM…".to_string(), theme::ORANGE)
            } else if app.was_refused(&row.key) {
                ("The DM's server didn't take it. Edit it and it is sent again.".to_string(), theme::BAD)
            } else if let (true, Some(g)) = (with_dm, &row.game) {
                (format!("With the DM in {g}"), theme::GOOD)
            } else if let Some(p) = &row.problem {
                (format!("Not finished: {p}"), theme::MUTED)
            } else if !row.open.is_empty() {
                (format!("Has a sheet. Still to choose: {}", row.open.join(", ")), theme::MUTED)
            } else if let Some(g) = &row.game {
                (if row.here && app.online { format!("Finished: going to {g}") } else { format!("Finished: goes to {g} when you join it") }, theme::GOOD)
            } else {
                ("Finished · only on this phone".to_string(), theme::GOOD)
            };
            ui.add(egui::Label::new(egui::RichText::new(line).color(colour)).wrap());
            if row.game.is_none() && !with_dm {
                ui.add(egui::Label::new(theme::muted("Play it with a DM: join their game and tap \"Play it in…\" (or pick the game on the builder's Finish tab).").small()).wrap());
            }
            // the game this device is joined to, if it takes new characters
            let joined = app.current_game().filter(|_| app.online && app.can_create());
            let campaign = app.config.campaign.clone();
            ui.horizontal_wrapped(|ui| {
                // a character the DM has: its live sheet from the DM when joined to that game
                let live = with_dm && row.here && app.online;
                if ui.add_enabled(live || row.problem.is_none(), egui::Button::new("Character Sheet")).clicked() {
                    app.delete_armed = None;
                    match (&row.dm_id, live) {
                        (Some(id), true) => {
                            app.stay_home = false;
                            app.open_character(id);
                        }
                        _ => app.view_local(&row.key),
                    }
                }
                if ui.add_enabled(!sending, egui::Button::new("Edit")).clicked() {
                    app.delete_armed = None;
                    app.edit_draft(&row.key);
                }
                if !with_dm {
                    match (&row.game, &joined) {
                        (None, Some(g)) => {
                            let label = if campaign.is_empty() { "Play it in this game".to_string() } else { format!("Play it in {campaign}") };
                            if ui.add_enabled(!sending, theme::primary(&label)).clicked() {
                                app.assign_game(&row.key, Some(g.clone()));
                            }
                        }
                        (Some(_), _) => {
                            if ui.add_enabled(!sending, egui::Button::new("Keep on phone only")).clicked() {
                                app.assign_game(&row.key, None);
                            }
                        }
                        _ => {}
                    }
                }
                if app.delete_armed.as_deref() == Some(row.key.as_str()) {
                    let ask = if with_dm { "Remove from this phone? The DM keeps theirs. Tap again" } else { "Really delete? Tap again" };
                    if ui.button(egui::RichText::new(ask).color(theme::BAD)).clicked() {
                        app.delete_armed = None;
                        app.delete_draft(&row.key);
                    }
                } else if ui.add_enabled(!sending, egui::Button::new("Delete")).clicked() {
                    app.delete_armed = Some(row.key.clone());
                }
            });
        });
    }
    true
}

/// The "Your characters" page, reached from the main page: every character
/// on this device, with its sheet, and the button to start another.
pub fn page(app: &mut PlayerApp, ctx: &egui::Context) {
    use crate::app::Screen;
    let (inset_top, inset_bottom) = crate::system_insets(ctx);
    egui::TopBottomPanel::top("characters_top").frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin { left: 12, right: 12, top: 12 + inset_top as i8, bottom: 12 })).show(ctx, |ui| {
        ui.horizontal(|ui| {
            if ui.button("‹").clicked() {
                app.delete_armed = None;
                app.screen = Screen::Connect;
            }
            ui.heading(theme::accent("Your characters"));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let dot = if app.online { ("⏺", theme::GOOD) } else { ("○", theme::MUTED) };
                ui.label(egui::RichText::new(dot.0).color(dot.1));
            });
        });
    });
    egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin { left: 14, right: 0, top: 14, bottom: 14 + inset_bottom as i8 })).show(ctx, |ui| {
        theme::page_scroll(ui, egui::ScrollArea::vertical(), 14, |ui| {
            if !app.status.is_empty() && app.status_at.elapsed().as_secs() < 12 {
                ui.colored_label(if app.status_error { theme::BAD } else { theme::GOOD }, &app.status);
            }
            let wide = ui.available_width();
            if ui.add_enabled(app.builder.is_some(), theme::primary("✏  Create character").min_size(egui::vec2(wide, 52.0))).clicked() {
                app.new_character();
            }

            // every character the DM has for this player that isn't on this device
            // (made before characters stayed on the device, or given by the DM)
            let linked: Vec<String> = app.local_rows().into_iter().filter_map(|r| r.dm_id).collect();
            let playing = app.seat.as_ref().and_then(|s| s.character.clone());
            let with_dm: Vec<dnd_core::api::CharListed> = app.my_characters().into_iter().filter(|c| !linked.contains(&c.id)).collect();
            if app.online && !with_dm.is_empty() {
                let game = if app.config.campaign.is_empty() { "the DM's game".to_string() } else { app.config.campaign.clone() };
                theme::section(ui, &format!("With the DM in {game}"));
                for c in &with_dm {
                    theme::card().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(egui::RichText::new(&c.name).strong().size(18.0));
                        let mut line = if c.class_line.is_empty() { format!("Level {}", c.level) } else { format!("{} · level {}", c.class_line, c.level) };
                        if playing.as_deref() == Some(c.id.as_str()) {
                            line.push_str(" · playing now");
                        }
                        ui.add(egui::Label::new(theme::muted(line)).wrap());
                        if ui.button("Character Sheet").clicked() {
                            app.stay_home = false;
                            if playing.as_deref() != Some(c.id.as_str()) && app.can_choose() {
                                // play this one: the DM's server is told, then its sheet opens
                                let _ = app.client.tx.send(crate::client::Cmd::Claim(c.id.clone()));
                            }
                            app.open_character(&c.id);
                        }
                    });
                }
            } else if let Some(name) = app.dm_character() {
                // offline: the character played at the DM's table, kept as a copy
                theme::section(ui, "At the DM's table");
                theme::card().show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.label(egui::RichText::new(&name).strong().size(18.0));
                    let game = if app.config.campaign.is_empty() { "The character the DM has for you".to_string() } else { format!("In {}", app.config.campaign) };
                    ui.add(egui::Label::new(theme::muted(game)).wrap());
                    if ui.button("Character Sheet").clicked() {
                        app.open_dm_character();
                    }
                });
            }

            if show(app, ui, "On this device") {
                ui.label(theme::muted("Make as many as you like. Their sheets open here without a DM. A character goes to a DM only when you pick their game for it, and it stays here too.").small());
            } else {
                ui.add_space(14.0);
                ui.label(theme::muted("No characters being built on this device. Create one: it is kept here, and you can open its sheet without a DM."));
            }
            ui.add_space(20.0);
        });
    });
}

/// Homebrew content on this device: import, what is there, what could not be read.
pub fn homebrew(app: &mut PlayerApp, ui: &mut egui::Ui) {
    theme::section(ui, "Homebrew");
    ui.label(theme::muted("Your own races, classes, backgrounds, feats, spells and items: .toml files in the DM app's format. They are added to the character builder on this device, no DM needed."));
    let wide = ui.available_width();
    if ui.add(egui::Button::new("Import homebrew files").min_size(egui::vec2(wide, 52.0))).clicked() {
        app.ask_for_homebrew();
    }
    if cfg!(target_os = "android") {
        ui.label(theme::muted("Pick one or more .toml files, or a .zip of a whole pack folder.").small());
    } else {
        ui.label(theme::muted("Put .toml files or a pack folder in the folder that opens, or drop them on this window.").small());
    }
    let files = app.homebrew_files.clone();
    for name in files {
        ui.horizontal(|ui| {
            let room = theme::Room::new(ui, ("homebrew", &name));
            ui.vertical(|ui| {
                room.limit(ui);
                ui.add(egui::Label::new(&name).wrap());
            });
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Remove").clicked() {
                    app.remove_homebrew(&name);
                }
                room.note(ui);
            });
        });
    }
    for w in app.homebrew_warnings.iter().take(6) {
        ui.add(egui::Label::new(egui::RichText::new(format!("Not read: {w}")).color(theme::BAD).small()).wrap());
    }
    if app.homebrew_warnings.len() > 6 {
        ui.label(theme::muted(format!("…and {} more", app.homebrew_warnings.len() - 6)).small());
    }
    if !app.homebrew_files.is_empty() {
        ui.label(theme::muted("A DM's server only takes a character that uses homebrew if the DM has the same homebrew.").small());
    }
}
