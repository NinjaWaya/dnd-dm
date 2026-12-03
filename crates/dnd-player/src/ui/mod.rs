pub mod browse;
pub mod connect;
pub mod map;
pub mod create;
pub mod pick;
pub mod shelf;
pub mod sheet;
pub mod spells;

#[derive(Default)]
pub struct UiState {
    pub spell_filter: String,
    pub damage_amount: i32,
    pub show_feature: Option<String>,
    pub notes_field: usize,
    pub hp_input: String,
    /// Spell whose description is open.
    pub spell_open: String,
    /// The latest roll or action, shown large under the header for a few seconds: total, hit or miss, the words.
    pub result: Option<(i64, Option<bool>, String, std::time::Instant)>,
    /// Tab the hit point panel was opened on; it closes when the player moves to another.
    pub hp_open_on: Option<crate::app::Tab>,
    /// The hit point panel under the header is open.
    pub hp_open: bool,
    /// Which page the "More" button opened last (dice, features and notes, settings).
    pub more_tab: Option<crate::app::Tab>,
    /// The builder tab on show.
    pub create_tab: create::CreateTab,
    /// What each builder tab still needs, as the form last counted it (for the tab strip).
    pub create_status: create::TabStatus,
    /// The builder tab changed: the page starts at the top again.
    pub create_scroll_top: bool,
    /// The character whose Export pop-up is open, and its name.
    pub export_pick: Option<(crate::app::ExportWhat, String)>,
    /// Save and exit was tapped with these still missing: the pop-up asking
    /// whether to save and leave anyway is open.
    pub save_exit_ask: Option<Vec<String>>,
}

pub fn bonus(v: i32) -> String {
    dnd_core::expr::fmt_bonus(v as i64)
}

/// A character's picture, with a way to choose or take it away. Without a
/// picture an empty frame says where one would go. `can_change` false shows
/// the picture only.
pub fn portrait_card(app: &mut crate::PlayerApp, ui: &mut egui::Ui, who: &crate::portrait::Owner, can_change: bool) {
    use crate::theme;
    let tex = app.portrait(ui.ctx(), who);
    let max = ui.available_width().min(280.0);
    ui.vertical_centered(|ui| {
        match &tex {
            Some(t) => {
                let size = t.size_vec2();
                let scale = (max / size.x).min(max * 1.25 / size.y);
                ui.add(egui::Image::new(t).fit_to_exact_size(size * scale).corner_radius(theme::R_CTRL));
            }
            None => {
                let (rect, _) = ui.allocate_exact_size(egui::vec2(max * 0.55, max * 0.65), egui::Sense::hover());
                ui.painter().rect_stroke(rect, theme::R_CTRL, egui::Stroke::new(1.0_f32, theme::LINE), egui::StrokeKind::Inside);
                ui.painter().text(rect.center() - egui::vec2(0.0, 10.0), egui::Align2::CENTER_CENTER, "👤", egui::FontId::proportional(40.0), theme::MUTED);
                ui.painter().text(rect.center() + egui::vec2(0.0, 28.0), egui::Align2::CENTER_CENTER, "No picture yet", egui::FontId::proportional(14.0), theme::MUTED);
            }
        }
        if can_change {
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                // the two buttons centred under the picture
                let w = if tex.is_some() { 230.0 } else { 140.0 };
                ui.add_space(((ui.available_width() - w) / 2.0).max(0.0));
                if ui.button(if tex.is_some() { "Change picture" } else { "Choose picture" }).clicked() {
                    app.ask_for_portrait(who);
                }
                if tex.is_some() && ui.button("Remove").clicked() {
                    app.remove_portrait(who);
                }
            });
            #[cfg(not(target_os = "android"))]
            ui.label(theme::muted("or drop a JPEG, PNG or WebP file on this window").small());
        }
    });
}

/// A card with `id` was just opened: on the next frame [`reveal_if_asked`]
/// scrolls it into view (a card near the bottom would open out of sight).
/// Options from one world only (Spelljammer, Ravnica...) are a little dimmer
/// than the general ones.
pub const SETTING_TEXT: egui::Color32 = egui::Color32::from_rgb(200, 200, 206);

/// Split a list into the general options (first, in their order) and one
/// group per setting (A to Z), for lists that show setting-specific options
/// after the rest. The general group's setting is "".
pub fn by_setting<T>(items: impl IntoIterator<Item = T>, setting: impl Fn(&T) -> String) -> Vec<(String, Vec<T>)> {
    let mut general = Vec::new();
    let mut groups: std::collections::BTreeMap<String, Vec<T>> = Default::default();
    for it in items {
        let s = setting(&it);
        if s.is_empty() {
            general.push(it);
        } else {
            groups.entry(s).or_default().push(it);
        }
    }
    let mut out = vec![(String::new(), general)];
    out.extend(groups);
    out
}

/// The heading over a setting's group; the first one also gets the
/// "Setting-specific" divider that separates them from the general options.
pub fn setting_heading(ui: &mut egui::Ui, setting: &str, first: bool) {
    use crate::theme;
    if first {
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            let w = ((ui.available_width() - 130.0) / 2.0).max(12.0);
            let line = |ui: &mut egui::Ui| {
                let (r, _) = ui.allocate_exact_size(egui::vec2(w, 12.0), egui::Sense::hover());
                ui.painter().hline(r.x_range(), r.center().y, egui::Stroke::new(1.0_f32, theme::LINE));
            };
            line(ui);
            ui.label(theme::muted("Setting-specific").small());
            line(ui);
        });
    }
    ui.add_space(2.0);
    ui.label(egui::RichText::new(setting).color(theme::ORANGE).strong().size(14.0));
}

pub fn reveal_next(ui: &egui::Ui, id: egui::Id) {
    ui.data_mut(|d| d.insert_temp(id.with("reveal"), true));
}

/// Scroll `rect` (the card with `id`) into view if it was just opened: all
/// of it when it fits on the screen, else from its top.
pub fn reveal_if_asked(ui: &egui::Ui, id: egui::Id, rect: egui::Rect) {
    let key = id.with("reveal");
    if ui.data_mut(|d| d.remove_temp::<bool>(key)).unwrap_or(false) {
        let fits = rect.height() < ui.clip_rect().height() - 8.0;
        ui.scroll_to_rect(rect, if fits { None } else { Some(egui::Align::TOP) });
    }
}


/// Call at the end of a scrolling page. The page keeps its size while the
/// on-screen keyboard is up (a text box that left the screen, even for a
/// frame, would make Android close the keyboard again); instead the page
/// gets room at its end as tall as the part under the keyboard, and for a
/// moment after the keyboard comes up (or changes height) the text box
/// being typed in is scrolled to sit just above it.
pub fn keep_typing_in_view(ui: &mut egui::Ui) {
    let ctx = ui.ctx().clone();
    let kb = crate::keyboard_height(&ctx);
    // how much of this page the keyboard covers
    let hidden = if kb > 0.0 { (ui.clip_rect().bottom() - (ctx.screen_rect().bottom() - kb)).max(0.0) } else { 0.0 };
    if hidden > 0.0 {
        ui.add_space(hidden);
    }
    let key = egui::Id::new("keyboard_seen");
    let now = ctx.input(|i| i.time);
    let (last, mut at): (f32, f64) = ctx.data(|d| d.get_temp(key)).unwrap_or((0.0, f64::NEG_INFINITY));
    if (kb - last).abs() > 1.0 {
        at = now;
        ctx.data_mut(|d| d.insert_temp(key, (kb, now)));
    }
    if kb > 0.0 && now - at < 0.8 {
        if let Some(rect) = ctx.memory(|m| m.focused()).and_then(|f| ctx.read_response(f)).map(|r| r.rect) {
            // the box and the keyboard under it; a box too tall for what is left shows from its top
            let room = ui.clip_rect().height() - hidden - 8.0;
            if rect.height() < room {
                ui.scroll_to_rect(rect.with_max_y(rect.max.y + hidden + 8.0), None);
            } else {
                ui.scroll_to_rect(rect, Some(egui::Align::TOP));
            }
        }
        ctx.request_repaint();
    }
}
