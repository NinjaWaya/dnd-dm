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
            ui.label(theme::muted("or drop a PNG or JPEG file on this window").small());
        }
    });
}
