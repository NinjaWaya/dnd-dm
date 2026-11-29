//! The player's characters in this game: every one they built or the DM made
//! for them, the draft they are working on, and (when the DM allows it) the
//! campaign's other characters to choose from. Also the waiting room while
//! the device has no character yet.

use crate::app::{PlayerApp, Screen};
use crate::client::Cmd;
use crate::theme;

pub fn show(app: &mut PlayerApp, ctx: &egui::Context) {
    let (inset_top, inset_bottom) = crate::system_insets(ctx);
    let can_choose = app.can_choose();
    let can_create = app.can_create();
    let live = app.game_live();
    let my_name = app.seat.as_ref().map(|s| s.name.clone()).unwrap_or_else(|| app.config.player_name.clone());
    let playing = app.seat.as_ref().and_then(|s| s.character.clone());
    let mine = app.my_characters();
    let title = if !mine.is_empty() || app.browsing {
        "Your characters"
    } else if can_choose {
        "Pick your character"
    } else {
        "Waiting for the DM"
    };
    egui::TopBottomPanel::top("pick_top").frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin { left: 12, right: 12, top: 12 + inset_top as i8, bottom: 12 })).show(ctx, |ui| {
        ui.horizontal(|ui| {
            if ui.button("‹").clicked() {
                match playing.clone() {
                    Some(id) if app.browsing => app.open_character(&id),
                    _ => app.screen = Screen::Connect,
                }
            }
            ui.heading(theme::accent(title));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("⟳").clicked() {
                    let _ = app.client.tx.send(Cmd::Refresh);
                }
                let dot = if app.online { ("⏺", theme::GOOD) } else { ("○", theme::MUTED) };
                ui.label(egui::RichText::new(dot.0).color(dot.1));
            });
        });
        let campaign = app.info.as_ref().map(|i| i.campaign.clone()).unwrap_or_default();
        ui.label(theme::muted(format!("{my_name} · {campaign}")));
    });
    egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin { left: 14, right: 0, top: 14, bottom: 14 + inset_bottom as i8 })).show(ctx, |ui| {
        theme::page_scroll(ui, egui::ScrollArea::vertical(), 14, |ui| {
            if !app.status.is_empty() && app.status_at.elapsed().as_secs() < 8 {
                ui.colored_label(if app.status_error { theme::BAD } else { theme::GOOD }, &app.status);
            }

            // ---- every character of this player, and the draft
            if !mine.is_empty() {
                theme::section(ui, "Yours in this game");
                if live {
                    ui.label(theme::muted("The game is running: the DM switches characters until it is over."));
                } else if mine.len() > 1 {
                    ui.label(theme::muted("Tap one to play it."));
                }
            }
            for c in &mine {
                let current = playing.as_deref() == Some(c.id.as_str());
                let r = character_card(ui, &c.id, &c.name, &format!("{} · level {}", c.class_line, c.level), if current { Some("Playing") } else { None });
                if r.clicked() {
                    if current {
                        app.open_character(&c.id);
                    } else if !live && app.online {
                        app.claim_character(&c.id);
                    }
                }
            }
            let has_draft = !app.draft.ability_method.is_empty();
            if has_draft {
                let lib = app.builder_lib.take();
                let (state, colour) = crate::ui::create::draft_state(app, lib.as_ref());
                app.builder_lib = lib;
                let name = if app.draft.name.trim().is_empty() { "No name yet".to_string() } else { app.draft.name.trim().to_string() };
                let r = theme::card()
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.horizontal(|ui| {
                            let room = theme::Room::new(ui, "pick_draft");
                            ui.vertical(|ui| {
                                room.limit(ui);
                                ui.label(theme::muted("Draft").small());
                                ui.label(egui::RichText::new(name).strong().size(20.0));
                                ui.label(egui::RichText::new(state).color(colour));
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                ui.label(theme::accent("✏").size(22.0));
                                room.note(ui);
                            });
                        });
                    })
                    .response
                    .interact(egui::Sense::click());
                if r.clicked() {
                    app.open_builder();
                }
            }
            if can_create || (!app.online && has_draft) {
                ui.add_space(6.0);
                if !has_draft && ui.add(theme::primary("✏  Create a new character")).clicked() {
                    app.open_builder();
                }
                if !mine.is_empty() || has_draft {
                    ui.label(theme::muted("A new character is added to your list; the ones you have stay. When it is finished it goes to the DM by itself."));
                }
            }

            // ---- nothing yet: how to get a character
            if mine.is_empty() && !has_draft {
                if can_create {
                    theme::card_hi().show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        ui.label(egui::RichText::new("Make your own character").strong().size(18.0));
                        ui.label(theme::muted("The game hasn't started, so you can build a character here. When it is finished it goes to the DM by itself and becomes yours straight away."));
                    });
                } else if live {
                    ui.label(theme::muted("The game is running, so new characters come from the DM."));
                }
            }
            if !can_choose {
                if playing.is_some() {
                    return;
                }
                ui.add_space(if can_create || !mine.is_empty() { 12.0 } else { 36.0 });
                ui.vertical_centered(|ui| {
                    if app.online {
                        ui.spinner();
                    }
                    ui.add_space(10.0);
                    ui.label(egui::RichText::new(format!("You're in, {my_name}.")).strong().size(22.0));
                    ui.add_space(4.0);
                    ui.label(theme::muted("The DM can see this device on the Dashboard under “Players at the table”."));
                    ui.label(theme::muted(if can_create { "Make a character above, or wait: your sheet opens here by itself if the DM gives you one." } else { "Your sheet opens here by itself as soon as they give you a character." }));
                    if !app.online {
                        ui.add_space(8.0);
                        ui.colored_label(theme::BAD, "Not connected right now; retrying…");
                    }
                    ui.add_space(18.0);
                    if ui.button("Wrong name? Change it").clicked() {
                        app.screen = Screen::Connect;
                    }
                });
                return;
            }

            // ---- the DM lets players pick from the campaign's characters
            let others: Vec<_> = app.characters.iter().filter(|c| !mine.iter().any(|m| m.id == c.id)).cloned().collect();
            theme::section(ui, "The campaign's characters");
            if others.is_empty() {
                ui.label(theme::muted("No other characters. The DM makes them on the Characters tab; they appear here by themselves."));
            }
            for c in others {
                let sub = format!("{} · level {}{}", c.class_line, c.level, if c.player.is_empty() { String::new() } else { format!(" · {}", c.player) });
                if character_card(ui, &c.id, &c.name, &sub, None).clicked() {
                    app.claim_character(&c.id);
                }
            }
        });
    });
}

/// One tappable character: name, a line under it and, on the right, a tag
/// ("Playing") or an arrow.
fn character_card(ui: &mut egui::Ui, id: &str, name: &str, sub: &str, tag: Option<&str>) -> egui::Response {
    theme::card()
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal(|ui| {
                let room = theme::Room::new(ui, ("pick", id));
                ui.vertical(|ui| {
                    room.limit(ui);
                    ui.label(egui::RichText::new(name).strong().size(20.0));
                    ui.label(theme::muted(sub));
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    match tag {
                        Some(t) => ui.label(egui::RichText::new(t).color(theme::GOOD).strong()),
                        None => ui.label(theme::accent("›").size(28.0)),
                    };
                    room.note(ui);
                });
            });
        })
        .response
        .interact(egui::Sense::click())
}
