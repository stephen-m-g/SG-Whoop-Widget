//! The pop-up. Each press of the hotkey opens or closes it.

use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{AppHandle, Emitter, Manager, PhysicalPosition};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::together::{self, Ask};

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
            if let Err(error) = show(app, true).and_then(|()| app.emit_to(LABEL, "hotkey", ())) {
                eprintln!("could not open the pop-up: {error}");
            }
        })?;
    Ok(())
}

/// Opens and closes along with the other widgets.
pub fn join_widgets(app: &AppHandle) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(LABEL) else {
        return Ok(());
    };
    let app = app.clone();
    together::join(window.hwnd()?.0, false, move |ask| {
        let done = match ask {
            Ask::Open { in_front } => {
                show(&app, in_front).and_then(|()| app.emit_to(LABEL, "open", ()))
            }
            Ask::Close => app.emit_to(LABEL, "close", ()),
        };
        if let Err(error) = done {
            eprintln!("could not open or close with the others: {error}");
        }
    });
    Ok(())
}

/// Shows the window in the top left corner of whichever screen the mouse is on.
fn show(app: &AppHandle, in_front: bool) -> tauri::Result<()> {
    let Some(window) = app.get_webview_window(LABEL) else {
        return Ok(());
    };
    if !window.is_visible()? {
        let cursor = app.cursor_position()?;
        if let Some(monitor) = app.monitor_from_point(cursor.x, cursor.y)? {
            let corner = monitor.position();
            window.set_position(PhysicalPosition::new(corner.x, corner.y))?;
        }
        window.show()?;
    }
    if in_front {
        window.set_focus()?;
    }
    Ok(())
}

#[tauri::command]
pub fn show_panel(app: AppHandle) -> Result<(), String> {
    show(&app, true).map_err(|error| error.to_string())
}

#[tauri::command]
pub fn close_widgets() {
    together::close_all();
}

#[tauri::command]
pub fn hide_panel(app: AppHandle) -> Result<(), String> {
    match app.get_webview_window(LABEL) {
        Some(window) => window.hide().map_err(|error| error.to_string()),
        None => Ok(()),
    }
}
