//! dnd-player: a character sheet in the player's pocket. Talks to the DM's
//! `dnd-dm` server over Wi-Fi, caches the last sheet for offline reading, and
//! lets the player track HP, slots, conditions, items and notes.

pub mod app;
pub mod client;
pub mod homebrew;
pub mod portrait;
pub mod shot;
pub mod store;
pub mod theme;
pub mod ui;

pub use app::PlayerApp;

/// The Android activity handle, kept so the UI can ask for the content rect
/// (the area not covered by the status bar / navigation bar).
#[cfg(target_os = "android")]
pub static ANDROID_APP: std::sync::OnceLock<winit::platform::android::activity::AndroidApp> = std::sync::OnceLock::new();

/// (top, bottom) in logical points: the status bar, and what covers the
/// bottom of the screen (the navigation bar, or the on-screen keyboard while
/// it is up; the activity is resized for the keyboard). None off Android, or
/// before Android has said.
fn covered(ctx: &egui::Context) -> Option<(f32, f32)> {
    #[cfg(target_os = "android")]
    {
        let r = ANDROID_APP.get()?.content_rect();
        let ppp = ctx.pixels_per_point().max(0.5);
        let screen_h = ctx.screen_rect().height();
        let top = (r.top as f32 / ppp).max(0.0);
        let bottom = (screen_h - r.bottom as f32 / ppp).max(0.0);
        // a content rect not known yet (or nonsense) is left alone
        (r.bottom > r.top && top < 200.0 && bottom < screen_h * 0.75).then_some((top, bottom))
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = ctx;
        None
    }
}

/// Anything taller than this at the bottom of the screen is the keyboard;
/// a navigation bar is far shorter.
const KEYBOARD_MIN: f32 = 120.0;

/// (top, bottom) insets in logical points that the system bars cover. The
/// keyboard is not counted (see [`keyboard_height`]): while it is up the
/// bottom inset stays the navigation bar's.
pub fn system_insets(ctx: &egui::Context) -> (f32, f32) {
    if cfg!(not(target_os = "android")) {
        return (0.0, 0.0);
    }
    let key = egui::Id::new("navigation_bar_height");
    match covered(ctx) {
        Some((top, bottom)) if bottom <= KEYBOARD_MIN => {
            ctx.data_mut(|d| d.insert_temp(key, bottom));
            (top, bottom)
        }
        Some((top, _)) => (top, ctx.data(|d| d.get_temp(key)).unwrap_or(16.0)),
        None => (24.0, 16.0),
    }
}

/// How much of the bottom of the screen the on-screen keyboard covers (the
/// navigation bar under it included), in logical points; 0 when it is down.
pub fn keyboard_height(ctx: &egui::Context) -> f32 {
    covered(ctx).map(|(_, b)| b).filter(|b| *b > KEYBOARD_MIN).unwrap_or(0.0)
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(android_app: winit::platform::android::activity::AndroidApp) {
    android_logger::init_once(android_logger::Config::default().with_max_level(log::LevelFilter::Info).with_tag("dnd-player"));
    let _ = ANDROID_APP.set(android_app.clone());
    let data_dir = android_app.internal_data_path().unwrap_or_else(|| std::path::PathBuf::from("/data/local/tmp"));
    let options = eframe::NativeOptions { android_app: Some(android_app), ..Default::default() };
    if let Err(e) = eframe::run_native("dnd-player", options, Box::new(move |cc| Ok(Box::new(PlayerApp::new(cc, data_dir))))) {
        log::error!("eframe exited: {e}");
    }
}
