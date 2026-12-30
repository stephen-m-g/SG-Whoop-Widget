mod login;
mod pages;
mod panel;
mod together;
mod whoop;

use tauri::{
    Emitter, Manager, WindowEvent,
    menu::{CheckMenuItem, Menu, MenuItem},
    tray::TrayIconBuilder,
};
use tauri_plugin_autostart::ManagerExt;

/// Nothing shows until the hotkey is pressed, so the tray is how you manage and quit it.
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        // Two copies would spend each other's refresh tokens and sign you out.
        .plugin(tauri_plugin_single_instance::init(|_, _, _| {}))
        .plugin(tauri_plugin_autostart::Builder::new().build())
        .plugin(tauri_plugin_opener::init())
        .manage(whoop::Whoop::new())
        .invoke_handler(tauri::generate_handler![
            pages::open_page,
            panel::show_panel,
            panel::hide_panel,
            panel::close_widgets,
            whoop::setup,
            whoop::save_keys,
            whoop::open_dashboard,
            whoop::connect,
            whoop::week
        ])
        .setup(|app| {
            build_tray(app)?;
            // Another app may own the hotkey; the tray still lets you quit.
            if let Err(error) = panel::register_hotkey(app.handle()) {
                eprintln!("could not register the hotkey: {error}");
            }
            panel::join_widgets(app.handle())?;
            Ok(())
        })
        // Closing the only window, as Alt+F4 does, would quit. Put it away instead.
        .on_window_event(|window, event| match event {
            WindowEvent::CloseRequested { api, .. } => {
                api.prevent_close();
                let _ = window.hide();
            }
            WindowEvent::Focused(false) => together::left(),
            _ => {}
        })
        .run(tauri::generate_context!())
        .expect("error while running the widget");
}
