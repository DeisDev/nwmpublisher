use std::path::PathBuf;

use tauri::{Manager, UserAttentionType};
use tauri_plugin_notification::NotificationExt;

pub fn focus_window(app: &tauri::AppHandle) {
	let Some(window) = app.get_webview_window("nwmpublisher") else { return };
	window.unminimize().ok();
	window.set_focus().ok();
}

pub fn init(app: &tauri::AppHandle) -> tauri_plugin_notification::Result<()> {
	let handle = app.clone();
	app.notification().on_action(move |_| focus_window(&handle))
}

/// An AppImage installs no icon that the desktop could find by name, so it needs the file.
fn appimage_icon() -> Option<PathBuf> {
	if !cfg!(target_os = "linux") {
		return None;
	}
	let icon = PathBuf::from(std::env::var_os("APPDIR")?).join(format!("usr/share/icons/hicolor/128x128/apps/{}.png", crate::APP_NAME));
	icon.is_file().then_some(icon)
}

/// Tells the user that their jobs ended unless they are already looking at the window, and returns whether it did.
#[tauri::command]
pub fn notify_jobs_ended(window: tauri::WebviewWindow, message: String) -> Result<bool, String> {
	let focused = window.is_focused().and_then(|focused| Ok(focused && !window.is_minimized()?)).map_err(|error| error.to_string())?;
	if focused {
		return Ok(false);
	}
	// Windows only shows notifications for installed copies, so the taskbar button flashes too.
	window.request_user_attention(Some(UserAttentionType::Informational)).map_err(|error| error.to_string())?;
	let mut notification = window.notification().builder().title(crate::APP_NAME).body(message);
	if let Some(icon) = appimage_icon() {
		notification = notification.icon(icon.to_string_lossy());
	}
	notification.show().map_err(|error| error.to_string())?;
	Ok(true)
}
