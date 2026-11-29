//! The main page: create a character, open the previous one, the games this
//! device has joined; and the sidebar behind the menu button, with who the
//! player is and everything needed to join a DM (name, scan, address).

use crate::app::{PlayerApp, Screen};
use crate::client::Cmd;
use crate::theme;

/// Fill of the sidebar: between the page and its cards, so text boxes show on it.
const SIDE: egui::Color32 = egui::Color32::from_rgb(18, 18, 20);
/// Width of the open sidebar where the window is wide enough to keep the page next to it.
const SIDE_OPEN: f32 = 340.0;
/// Narrower windows (a phone held upright) give the open sidebar the whole screen.
const SIDE_FULL_BELOW: f32 = 600.0;

fn small_caps(t: &str) -> egui::RichText {
    egui::RichText::new(t.to_owned()).color(theme::MUTED).size(12.5).extra_letter_spacing(0.6)
}

fn status_line(app: &PlayerApp, ui: &mut egui::Ui) {
    if !app.status.is_empty() && app.status_at.elapsed().as_secs() < 20 {
        ui.add_space(8.0);
        ui.colored_label(if app.status_error { theme::BAD } else { theme::GOOD }, &app.status);
    }
}

/// The menu button: three short lines ("hamburger").
fn hamburger(ui: &mut egui::Ui) -> egui::Response {
    let r = ui.add(egui::Button::new("").min_size(egui::vec2(theme::H_CTRL, theme::H_CTRL)));
    let c = r.rect.center();
    for dy in [-6.0, 0.0, 6.0] {
        ui.painter().line_segment([egui::pos2(c.x - 9.0, c.y + dy), egui::pos2(c.x + 9.0, c.y + dy)], egui::Stroke::new(2.0_f32, theme::TEXT));
    }
    r.on_hover_text("Player, name and joining a game")
}

/// The bar along the top of the main page while the sidebar is hidden: the
/// menu button that opens it, and who is playing.
fn top_bar(app: &mut PlayerApp, ctx: &egui::Context, inset_top: f32) {
    egui::TopBottomPanel::top("home_top").show_separator_line(false).frame(egui::Frame::new().fill(theme::BG).inner_margin(egui::Margin { left: 12, right: 12, top: 12 + inset_top as i8, bottom: 8 })).show(ctx, |ui| {
        ui.horizontal(|ui| {
            if hamburger(ui).clicked() {
                app.side_open = true;
            }
            // the name as typed in the sidebar: it is what the DM will see
            let name = app.name_input.trim();
            if name.is_empty() {
                ui.label(theme::muted("No name yet"));
            } else {
                ui.add(egui::Label::new(egui::RichText::new(name).strong()).truncate());
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let (dot, colour, word) = if app.online { ("⏺", theme::GOOD, "Connected") } else { ("○", theme::MUTED, "Offline") };
                ui.label(theme::muted(word).small());
                ui.label(egui::RichText::new(dot).color(colour).small());
            });
        });
    });
}

/// The open sidebar: who the player is and how to reach a DM.
fn side_open(app: &mut PlayerApp, ui: &mut egui::Ui) {
    ui.add_space(6.0);
    ui.horizontal(|ui| {
        if ui.button("‹").on_hover_text("Hide").clicked() {
            app.side_open = false;
        }
        ui.heading(theme::accent("Player"));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            let (dot, colour, word) = if app.online { ("⏺", theme::GOOD, "Connected") } else { ("○", theme::MUTED, "Offline") };
            ui.label(theme::muted(word).small());
            ui.label(egui::RichText::new(dot).color(colour).small());
        });
    });

    // where this device stands: the game it was last in and the character it plays there
    if !app.config.campaign.is_empty() {
        ui.add_space(8.0);
        ui.label(small_caps("GAME"));
        ui.add(egui::Label::new(&app.config.campaign).wrap());
    }
    if let Some(name) = app.dm_character() {
        ui.label(small_caps("CHARACTER"));
        ui.add(egui::Label::new(name).wrap());
    }

    theme::section(ui, "Who are you?");
    ui.label(theme::muted("Your name. The DM sees it and hands this device your character."));
    ui.add(crate::theme::line_edit(&mut app.name_input).hint_text("e.g. Sam").char_limit(40).desired_width(f32::INFINITY).font(egui::TextStyle::Heading));

    theme::section(ui, "Find the DM on this Wi-Fi");
    ui.horizontal_wrapped(|ui| {
        if ui.add_enabled(!app.busy, theme::primary("📡  Scan network")).clicked() {
            app.scan_results.clear();
            let _ = app.client.tx.send(Cmd::Scan);
        }
        if app.busy {
            ui.spinner();
        }
        if let Some(ip) = crate::client::local_ipv4() {
            ui.label(theme::muted(format!("you are {ip}")).small());
        }
    });
    let results = app.scan_results.clone();
    for (url, campaign) in results {
        theme::card_hi().show(ui, |ui| {
            ui.horizontal(|ui| {
                let room = theme::Room::new(ui, ("scan", &url));
                ui.vertical(|ui| {
                    room.limit(ui);
                    ui.label(egui::RichText::new(&campaign).strong());
                    ui.label(theme::muted(&url).small());
                });
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if ui.add(theme::primary("Join")).clicked() {
                        app.url_input = url.clone();
                        app.connect();
                    }
                    room.note(ui);
                });
            });
        });
    }

    theme::section(ui, "Or type the address the DM shows");
    ui.label(theme::muted("Dashboard > “Players connect to”, e.g. 192.168.1.23:8420"));
    ui.add(crate::theme::line_edit(&mut app.url_input).hint_text("192.168.1.23:8420").desired_width(f32::INFINITY).font(egui::TextStyle::Heading));
    ui.horizontal(|ui| {
        ui.label(theme::muted("Join code"));
        ui.add(crate::theme::line_edit(&mut app.code_input).hint_text("if the DM set one").desired_width(160.0));
    });
    if !app.config.recent_servers.is_empty() {
        ui.horizontal_wrapped(|ui| {
            ui.label(theme::muted("Recent:"));
            let recent = app.config.recent_servers.clone();
            for r in recent {
                if ui.button(r.trim_start_matches("http://")).clicked() {
                    app.url_input = r;
                }
            }
        });
    }
    ui.add_space(6.0);
    if ui.add_enabled(!app.busy && !app.url_input.trim().is_empty() && !app.name_input.trim().is_empty(), theme::primary("Connect")).clicked() {
        app.connect();
    }
    status_line(app, ui);

    ui.add_space(24.0);
    ui.label(theme::muted("Both devices must be on the same Wi-Fi. If the scan finds nothing, the DM's computer may be blocking it: allow dnd-dm through the firewall (TCP port 8420).").small());
    ui.add_space(12.0);
}

pub fn show(app: &mut PlayerApp, ctx: &egui::Context) {
    let (inset_top, inset_bottom) = crate::system_insets(ctx);
    if app.side_open {
        let frame = egui::Frame::new().fill(SIDE).inner_margin(egui::Margin { left: 14, right: 0, top: 18 + inset_top as i8, bottom: 18 + inset_bottom as i8 });
        if ctx.screen_rect().width() < SIDE_FULL_BELOW {
            // no room for the page next to it: the sidebar is the screen until it is hidden again
            egui::CentralPanel::default().frame(frame).show(ctx, |ui| theme::page_scroll(ui, egui::ScrollArea::vertical(), 14, |ui| side_open(app, ui)));
            return;
        }
        egui::SidePanel::left("home_side").exact_width(SIDE_OPEN).resizable(false).show_separator_line(false).frame(frame).show(ctx, |ui| theme::page_scroll(ui, egui::ScrollArea::vertical(), 14, |ui| side_open(app, ui)));
    } else {
        top_bar(app, ctx, inset_top);
    }
    // under the bar the page starts right away; next to the open sidebar it clears the status bar itself
    let page_top = if app.side_open { 18 + inset_top as i8 } else { 0 };
    egui::CentralPanel::default().frame(egui::Frame::new().fill(theme::PANEL).inner_margin(egui::Margin { left: 18, right: 0, top: page_top, bottom: 18 + inset_bottom as i8 })).show(ctx, |ui| {
        theme::page_scroll(ui, egui::ScrollArea::vertical(), 18, |ui| {
            ui.add_space(8.0);
            ui.vertical_centered(|ui| {
                ui.label(egui::RichText::new("⬣").color(theme::ORANGE).size(48.0));
                ui.heading(theme::accent("dnd-player"));
                ui.label(theme::muted("Your character sheet, live from the DM's table."));
            });
            ui.add_space(20.0);

            // ---- the two things this page is for
            let wide = ui.available_width();
            // always a new one; the characters already started are listed below
            if ui.add_enabled(app.builder.is_some(), theme::primary("✏  Create character").min_size(egui::vec2(wide, 52.0))).clicked() {
                app.new_character();
            }
            // every character on this device has its own page
            let count = app.shelf.len() + usize::from(!app.draft.ability_method.is_empty()) + usize::from(app.dm_character().is_some());
            let label = if count == 0 { "Your characters".to_string() } else { format!("Your characters ({count})") };
            if ui.add(egui::Button::new(label).min_size(egui::vec2(wide, 52.0))).clicked() {
                app.screen = Screen::Characters;
            }
            ui.label(theme::muted("Their sheets open without a DM. The finished ones go to the DM by themselves when you join, before the game starts.").small());
            if app.builder_bundled {
                ui.label(theme::muted("A new character uses the standard races, classes and backgrounds until you join a DM.").small());
            }
            ui.add_space(4.0);
            if ui.add_enabled(app.builder.is_some(), egui::Button::new("📖  Browse").min_size(egui::vec2(wide, 52.0))).clicked() {
                crate::ui::browse::open(app);
            }
            ui.label(theme::muted("Read about every background, race, class, feat and spell before you choose.").small());
            ui.add_space(8.0);

            let games = app.games_sorted();
            if !games.is_empty() {
                theme::section(ui, "Your games");
                for g in &games {
                    let current = g.server_url == app.config.server_url && g.campaign == app.config.campaign;
                    let frame = if current { theme::card_hi() } else { theme::card() };
                    frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let room = theme::Room::new(ui, ("game", g.key()));
                            ui.vertical(|ui| {
                                room.limit(ui);
                                ui.label(egui::RichText::new(&g.campaign).strong());
                                let who = match (g.character_name.is_empty(), g.player_name.is_empty()) {
                                    (false, false) => format!("{} · as {}", g.character_name, g.player_name),
                                    (false, true) => g.character_name.clone(),
                                    (true, false) => format!("no character yet · as {}", g.player_name),
                                    (true, true) => "no character yet".to_string(),
                                };
                                ui.label(theme::muted(who));
                                ui.label(theme::muted(g.server_url.trim_start_matches("http://")).small());
                            });
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.add_enabled(!app.busy, theme::primary("Join")).clicked() {
                                    app.forget_armed = None;
                                    app.join_game(g);
                                }
                                room.note(ui);
                            });
                        });
                        ui.horizontal_wrapped(|ui| {
                            let has_copy = app.store.load_cached_in(&g.key(), &g.character_id).is_some();
                            if has_copy && ui.button("Open without the DM").clicked() {
                                app.forget_armed = None;
                                app.open_game_offline(g);
                            }
                            let armed = app.forget_armed.as_ref().map(|(u, c)| u == &g.server_url && c == &g.campaign).unwrap_or(false);
                            if armed {
                                if ui.button(egui::RichText::new("Really forget? Tap again").color(theme::BAD)).clicked() {
                                    app.forget_armed = None;
                                    app.forget_game(g);
                                }
                            } else if ui.button("Forget").clicked() {
                                app.forget_armed = Some((g.server_url.clone(), g.campaign.clone()));
                            }
                        });
                    });
                }
                ui.label(theme::muted("One entry per DM and campaign. Forgetting one only removes it from this device; the DM still has your character.").small());
            }

            // name, scan and address live in the sidebar
            ui.add_space(8.0);
            let join = if games.is_empty() { "Join a game  ›" } else { "Join another game  ›" };
            if ui.add(egui::Button::new(join).min_size(egui::vec2(wide, 52.0))).clicked() {
                app.side_open = true;
            }
            status_line(app, ui);

            crate::ui::shelf::homebrew(app, ui);

            // the built-in character builder carries SRD material, so its attribution is on this screen too
            ui.add_space(24.0);
            ui.label(theme::muted(dnd_core::SRD_ATTRIBUTION).small());
        });
    });
}
