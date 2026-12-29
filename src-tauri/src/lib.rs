mod login;
mod whoop;

use tauri::{
    Emitter, Manager, PhysicalPosition, WebviewWindow, WindowEvent,
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::TrayIconBuilder,
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_window_state::{AppHandleExt, StateFlags};

/// The widget has no taskbar button, so the tray is how you manage and quit it.
fn build_tray(app: &tauri::App) -> tauri::Result<()> {
    let refresh = MenuItem::with_id(app, "refresh", "Refresh now", true, None::<&str>)?;
    let starts = app.autolaunch().is_enabled().unwrap_or(false);
    let autostart = CheckMenuItem::with_id(
        app,
        "autostart",
        "Start with Windows",
        true,
        starts,
        None::<&str>,
    )?;
    let disconnect = MenuItem::with_id(app, "disconnect", "Disconnect WHOOP", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
    let menu = Menu::with_items(app, &[&refresh, &autostart, &disconnect, &quit])?;

    TrayIconBuilder::new()
        .icon(app.default_window_icon().expect("bundled icon").clone())
        .tooltip("Whoop Widget")
        .menu(&menu)
        .on_menu_event(move |app, event| match event.id().as_ref() {
            "refresh" => {
                let _ = app.emit("refresh", ());
            }
            "autostart" => {
                let launcher = app.autolaunch();
                let changed = if autostart.is_checked().unwrap_or(false) {
                    launcher.enable()
                } else {
                    launcher.disable()
                };
                if let Err(error) = changed {
                    eprintln!("could not change starting with Windows: {error}");
                }
                let _ = autostart.set_checked(launcher.is_enabled().unwrap_or(false));
            }
            "disconnect" => {
                let app = app.clone();
                tauri::async_runtime::spawn(async move {
                    let whoop = app.state::<whoop::Whoop>();
                    if let Err(error) = whoop::disconnect(&app, &whoop).await {
                        eprintln!("could not disconnect WHOOP: {error}");
                    }
                });
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .build(app)?;
    Ok(())
}

/// Puts the widget in the top right corner, until it has been dragged elsewhere.
fn place_first_time(app: &tauri::App, window: &WebviewWindow) -> tauri::Result<()> {
    let saved = app.path().app_config_dir()?.join(app.handle().filename());
    if saved.exists() {
        return Ok(());
    }
    if let Some(monitor) = window.primary_monitor()? {
        let area = monitor.work_area();
        let margin = (24.0 * monitor.scale_factor()) as i32;
        let right = area.position.x + area.size.width as i32;
        window.set_position(PhysicalPosition::new(
            right - window.outer_size()?.width as i32 - margin,
            area.position.y + margin,
        ))?;
    }
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Two copies would spend each other's refresh tokens and sign you out.
        .plugin(tauri_plugin_single_instance::init(|_, _, _| {}))
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .plugin(
            tauri_plugin_window_state::Builder::default()
                .with_state_flags(StateFlags::POSITION)
                .build(),
        )
        .manage(whoop::Whoop::new())
        .invoke_handler(tauri::generate_handler![
            whoop::setup,
            whoop::save_keys,
            whoop::open_dashboard,
            whoop::connect,
            whoop::week
        ])
        .setup(|app| {
            build_tray(app)?;
            if let Some(window) = app.get_webview_window("main") {
                place_first_time(app, &window)?;
                window.show()?;
                // New windows open in front, and the configured `alwaysOnBottom` only
                // stops later raises, so switch it off and on to send this one back.
                window.set_always_on_bottom(false)?;
                window.set_always_on_bottom(true)?;
            }
            Ok(())
        })
        .on_window_event(|window, event| match event {
            // Alt+F4 would quit. The tray does that.
            WindowEvent::CloseRequested { api, .. } => api.prevent_close(),
            // Shutting Windows down skips the usual save on exit, so save after a drag.
            WindowEvent::Focused(false) => {
                let _ = window.app_handle().save_window_state(StateFlags::POSITION);
            }
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("error while running the widget");
}
