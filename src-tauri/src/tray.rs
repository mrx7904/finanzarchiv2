//! The icon in the tray, the menu bar on the Mac: shown while "Beim Schließen weiterlaufen" is on, or when the
//! system started the app with the computer. A click opens the window; its menu has "Öffnen", "Eingang pausieren" and
//! "Finanzarchiv beenden"; it says how many documents wait in "Prüfen".
//!
//! What a window, the icon or an item of the menu answers to a change is dropped: a tray that cannot be changed
//! keeps what it showed, and the app goes on.

use std::sync::{Arc, Mutex};

use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Manager, Runtime};

use crate::background::{TRAY, tray_title, tray_words};
use crate::intake::Intake;

const OPEN: &str = "tray.open";
const PAUSE: &str = "tray.pause";
const QUIT: &str = "tray.quit";

/// The item of the menu that pauses the intake or lets it go on, of the icon shown now. An icon taken away and put
/// back has an item of its own, and Tauri keeps the first state of a type it manages, so the item is held here.
struct PauseItem<T>(Mutex<Option<T>>);

impl<T> Default for PauseItem<T> {
    fn default() -> Self {
        Self(Mutex::new(None))
    }
}

impl<T: Clone> PauseItem<T> {
    fn hold(&self, item: T) {
        if let Ok(mut held) = self.0.lock() {
            *held = Some(item);
        }
    }

    fn item(&self) -> Option<T> {
        self.0.lock().ok().and_then(|held| held.clone())
    }
}

pub fn open_window<R: Runtime>(app: &AppHandle<R>) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
    }
}

pub fn show<R: Runtime>(app: &AppHandle<R>, on: bool) {
    if !on {
        let _ = app.remove_tray_by_id(TRAY);
        return;
    }
    if app.tray_by_id(TRAY).is_some() {
        return;
    }
    if build(app).is_err() {
        crate::log::problem("Das Symbol im Tray ließ sich nicht anlegen");
    }
}

/// Builds the icon with its menu and keeps the item of the pause for `update`.
fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<()> {
    let paused = app
        .try_state::<Arc<Intake>>()
        .is_some_and(|intake| intake.is_paused());
    let open = MenuItem::with_id(app, OPEN, "Öffnen", true, None::<&str>)?;
    let pause = MenuItem::with_id(app, PAUSE, pause_words(paused), true, None::<&str>)?;
    let quit = MenuItem::with_id(app, QUIT, "Finanzarchiv beenden", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&open, &pause, &PredefinedMenuItem::separator(app)?, &quit],
    )?;
    let toggled = pause.clone();
    // Kept, so a pause switched in the window renames it too. Managed once, the item of each new icon replaces it.
    app.manage(PauseItem::<MenuItem<R>>::default());
    if let Some(kept) = app.try_state::<PauseItem<MenuItem<R>>>() {
        kept.hold(pause.clone());
    }
    let mut builder = TrayIconBuilder::with_id(TRAY)
        .menu(&menu)
        .show_menu_on_left_click(false)
        .tooltip(tray_words(0, paused))
        .on_menu_event(move |app, event| match event.id().as_ref() {
            OPEN => open_window(app),
            PAUSE => {
                if let Some(intake) = app.try_state::<Arc<Intake>>() {
                    let paused = !intake.is_paused();
                    intake.set_paused(paused);
                    let _ = toggled.set_text(pause_words(paused));
                }
            }
            QUIT => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                open_window(tray.app_handle());
            }
        });
    if let Some(icon) = tray_icon(app) {
        builder = builder
            .icon(icon)
            .icon_as_template(cfg!(target_os = "macos"));
    }
    builder.build(app)?;
    Ok(())
}

/// The shape alone on the Mac, which colors it for a light or dark menu bar.
#[cfg(target_os = "macos")]
fn tray_icon<R: Runtime>(_app: &AppHandle<R>) -> Option<Image<'static>> {
    Some(tauri::include_image!("icons/tray-mac.png"))
}

#[cfg(not(target_os = "macos"))]
fn tray_icon<R: Runtime>(app: &AppHandle<R>) -> Option<Image<'_>> {
    app.default_window_icon().cloned()
}

/// Says on the icon what waits in "Prüfen" and whether the intake is paused, and names the item of
/// the pause by its state, also when the pause was switched in the window.
pub fn update<R: Runtime>(app: &AppHandle<R>, waiting: u32, paused: bool) {
    if let Some(tray) = app.tray_by_id(TRAY) {
        let _ = tray.set_tooltip(Some(tray_words(waiting, paused)));
        let _ = tray.set_title(tray_title(waiting));
    }
    if let Some(item) = app
        .try_state::<PauseItem<MenuItem<R>>>()
        .and_then(|kept| kept.item())
    {
        let _ = item.set_text(pause_words(paused));
    }
}

fn pause_words(paused: bool) -> &'static str {
    if paused {
        "Eingang fortsetzen"
    } else {
        "Eingang pausieren"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_pause_item_kept_is_the_one_of_the_icon_built_last() {
        let kept = PauseItem::default();
        kept.hold("des ersten Symbols");
        kept.hold("des Symbols, das wieder angelegt wurde");
        assert_eq!(kept.item(), Some("des Symbols, das wieder angelegt wurde"));
    }
}
