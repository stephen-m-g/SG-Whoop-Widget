//! The pop-up. Each press of the hotkey opens or closes it.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

const LABEL: &str = "main";
/// Development builds use their own, so they can run beside an installed widget.
const HOTKEY: &str = if cfg!(debug_assertions) {
    "Alt+Shift+E"
} else {
    "Alt+Shift+W"
};

pub fn register_hotkey(app: &AppHandle) -> Result<(), Box<dyn std::error::Error>> {
    let held = AtomicBool::new(false);
    app.plugin(tauri_plugin_global_shortcut::Builder::new().build())?;
    app.global_shortcut()
        .on_shortcut(HOTKEY, move |app, _, event| {
            let down = event.state() == ShortcutState::Pressed;
            if held.swap(down, Ordering::Relaxed) == down {
                return; // Keyboard auto-repeat.
            }
            if !down {
                return;
            }
            // The UI knows if this opens or closes it. It does the hiding too, once
            // it has slid away.
            if let Err(error) = show(app).and_then(|()| app.emit_to(LABEL, "hotkey", ())) {
                eprintln!("could not open the pop-up: {error}");
            }
        })?;
    Ok(())
}

/// Shows the window on the left edge of whichever screen the mouse is on.
fn show(app: &AppHandle) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(LABEL) else {
        return Ok(());
    };
    if window.is_visible()? {
        return Ok(());
    }
    let cursor = app.cursor_position()?;
    if let Some(monitor) = app.monitor_from_point(cursor.x, cursor.y)? {
        let height = window
            .outer_size()?
            .to_logical::<f64>(window.scale_factor()?)
            .height
            * monitor.scale_factor();
        let y = monitor.position().y + (monitor.size().height as i32 - height as i32) / 2;
        window.set_position(PhysicalPosition::new(monitor.position().x, y))?;
    }
    window.show()
}

#[tauri::command]
pub fn show_panel(app: AppHandle) -> Result<(), String> {
    show(&app).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn hide_panel(app: AppHandle) -> Result<(), String> {
    match app.get_webview_window(LABEL) {
        Some(window) => window.hide().map_err(|error| error.to_string()),
        None => Ok(()),
    }
}
