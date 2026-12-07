//! The commands of Einstellungen › Hintergrund: the two switches, both off at the start.

use std::sync::{Arc, Mutex};

use serde::Serialize;
use specta::Type;
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;

use super::{CommandError, with_ready};
use crate::archive::Opened;
use crate::background;

#[derive(Debug, Clone, Serialize, Type, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct BackgroundRow {
    /// "Mit dem Computer starten": what the system says, not what the archive remembers.
    pub start_with_computer: bool,
    pub keep_running: bool,
}

#[tauri::command(async)]
#[specta::specta]
pub fn background_settings(
    app: AppHandle,
    archive: State<'_, Arc<Mutex<Opened>>>,
) -> Result<BackgroundRow, CommandError> {
    let keep_running = with_ready(&archive, |conn| {
        background::keep_running(conn).map_err(|_| CommandError::internal())
    })?;
    Ok(BackgroundRow {
        // A system that cannot say whether the app starts with it shows the switch as off.
        start_with_computer: app.autolaunch().is_enabled().unwrap_or(false),
        keep_running,
    })
}

/// "Mit dem Computer starten": the system starts the app without a window, only with its icon in the tray.
#[tauri::command(async)]
#[specta::specta]
pub fn set_start_with_computer(app: AppHandle, on: bool) -> Result<(), CommandError> {
    let autolaunch = app.autolaunch();
    let done = if on {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    done.map_err(|_| {
        CommandError::refused(
            "Das System hat den Start mit dem Computer nicht angenommen.".to_owned(),
        )
    })
}

/// "Beim Schließen weiterlaufen": closing the window leaves the app with its icon in the tray.
#[tauri::command(async)]
#[specta::specta]
pub fn set_keep_running(
    app: AppHandle,
    archive: State<'_, Arc<Mutex<Opened>>>,
    on: bool,
) -> Result<(), CommandError> {
    with_ready(&archive, |conn| {
        background::set_keep_running(conn, on).map_err(|_| CommandError::internal())
    })?;
    crate::tray::show(&app, on);
    Ok(())
}
