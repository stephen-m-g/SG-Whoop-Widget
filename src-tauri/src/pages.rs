//! The pages of the web app that the circles open.

use serde::Deserialize;
use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

const WEB_APP: &str = "https://whoop-web-app-overhaul.vercel.app";

/// Mirrors `Page` in src/Orb.tsx.
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Page {
    Dashboard,
    Recovery,
    Sleep,
    Strain,
}

impl Page {
    fn url(&self) -> String {
        let name = match self {
            Self::Dashboard => "dashboard",
            Self::Recovery => "recovery",
            Self::Sleep => "sleep",
            Self::Strain => "strain",
        };
        format!("{WEB_APP}/{name}")
    }
}

#[tauri::command]
pub fn open_page(app: AppHandle, page: Page) -> Result<(), String> {
    app.opener()
        .open_url(page.url(), None::<&str>)
        .map_err(|error| format!("Couldn't open your browser: {error}"))
}
