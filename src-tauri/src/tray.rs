//! Compatibility callbacks for shared provider services. SoloAPI has no tool tray.
use crate::{error::AppError, store::AppState};
use tauri::menu::Menu;

pub const TRAY_ID: &str = "main-tray";

pub fn refresh_tray_menu(_app: &tauri::AppHandle) {}
pub fn schedule_tray_refresh(_app: &tauri::AppHandle) {}

pub fn create_tray_menu(
    app: &tauri::AppHandle,
    _state: &AppState,
) -> Result<Menu<tauri::Wry>, AppError> {
    Menu::new(app).map_err(|error| AppError::Message(error.to_string()))
}

#[cfg(target_os = "macos")]
pub fn apply_tray_policy(app: &tauri::AppHandle, _dock_visible: bool) {
    let _ = app.set_dock_visibility(true);
    let _ = app.set_activation_policy(tauri::ActivationPolicy::Regular);
}
