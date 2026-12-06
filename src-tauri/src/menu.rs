//! The menu bar of the Mac, in German: the app menu, "Ablage", "Bearbeiten", "Darstellung" and "Fenster". The
//! entries of the system (copy, hide, full screen …) are Tauri's predefined ones, each with a text of the app. The
//! entries of the app are sent to the window as `MenuChosen` and run the same code as their key (`src/menu.ts`).
//! Windows shows no menu bar.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Type)]
#[serde(rename_all = "camelCase")]
pub enum MenuEntry {
    Settings,
    Import,
    Back,
    Sidebar,
    Larger,
    Smaller,
    Normal,
}

impl MenuEntry {
    pub const ALL: [MenuEntry; 7] = [
        MenuEntry::Settings,
        MenuEntry::Import,
        MenuEntry::Back,
        MenuEntry::Sidebar,
        MenuEntry::Larger,
        MenuEntry::Smaller,
        MenuEntry::Normal,
    ];

    pub fn id(self) -> &'static str {
        match self {
            MenuEntry::Settings => "settings",
            MenuEntry::Import => "import",
            MenuEntry::Back => "back",
            MenuEntry::Sidebar => "sidebar",
            MenuEntry::Larger => "larger",
            MenuEntry::Smaller => "smaller",
            MenuEntry::Normal => "normal",
        }
    }

    pub fn text(self) -> &'static str {
        match self {
            MenuEntry::Settings => "Einstellungen …",
            MenuEntry::Import => "Importieren …",
            MenuEntry::Back => "Zurück",
            MenuEntry::Sidebar => "Seitenleiste ein- und ausblenden",
            MenuEntry::Larger => "Größer",
            MenuEntry::Smaller => "Kleiner",
            MenuEntry::Normal => "Normale Größe",
        }
    }

    /// The key in the form muda reads an accelerator in: the same keys as `src/keys.ts` on the Mac.
    pub fn accelerator(self) -> &'static str {
        match self {
            MenuEntry::Settings => "CmdOrCtrl+,",
            MenuEntry::Import => "CmdOrCtrl+O",
            MenuEntry::Back => "CmdOrCtrl+[",
            MenuEntry::Sidebar => "CmdOrCtrl+B",
            MenuEntry::Larger => "CmdOrCtrl+=",
            MenuEntry::Smaller => "CmdOrCtrl+-",
            MenuEntry::Normal => "CmdOrCtrl+0",
        }
    }

    pub fn of(id: &str) -> Option<MenuEntry> {
        MenuEntry::ALL.into_iter().find(|entry| entry.id() == id)
    }
}

/// The event that tells the window which entry of the menu bar the owner chose.
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct MenuChosen {
    pub entry: MenuEntry,
}

#[cfg(target_os = "macos")]
pub use mac::build;

#[cfg(target_os = "macos")]
mod mac {
    use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
    use tauri::{AppHandle, Runtime};

    use super::MenuEntry;

    pub fn build<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Menu<R>> {
        Menu::with_items(
            app,
            &[
                &program(app)?,
                &file(app)?,
                &edit(app)?,
                &view(app)?,
                &window(app)?,
            ],
        )
    }

    fn item<R: Runtime>(app: &AppHandle<R>, entry: MenuEntry) -> tauri::Result<MenuItem<R>> {
        MenuItem::with_id(
            app,
            entry.id(),
            entry.text(),
            true,
            Some(entry.accelerator()),
        )
    }

    fn separator<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<PredefinedMenuItem<R>> {
        PredefinedMenuItem::separator(app)
    }

    fn program<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Submenu<R>> {
        let about = AboutMetadata {
            name: Some("Finanzarchiv".to_owned()),
            version: Some(app.package_info().version.to_string()),
            ..AboutMetadata::default()
        };
        Submenu::with_items(
            app,
            "Finanzarchiv",
            true,
            &[
                &PredefinedMenuItem::about(app, Some("Über Finanzarchiv"), Some(about))?,
                &separator(app)?,
                &item(app, MenuEntry::Settings)?,
                &separator(app)?,
                &PredefinedMenuItem::services(app, Some("Dienste"))?,
                &separator(app)?,
                &PredefinedMenuItem::hide(app, Some("Finanzarchiv ausblenden"))?,
                &PredefinedMenuItem::hide_others(app, Some("Andere ausblenden"))?,
                &PredefinedMenuItem::show_all(app, Some("Alle einblenden"))?,
                &separator(app)?,
                &PredefinedMenuItem::quit(app, Some("Finanzarchiv beenden"))?,
            ],
        )
    }

    fn file<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Submenu<R>> {
        Submenu::with_items(
            app,
            "Ablage",
            true,
            &[
                &item(app, MenuEntry::Import)?,
                &separator(app)?,
                &PredefinedMenuItem::close_window(app, Some("Fenster schließen"))?,
            ],
        )
    }

    fn edit<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Submenu<R>> {
        Submenu::with_items(
            app,
            "Bearbeiten",
            true,
            &[
                &PredefinedMenuItem::undo(app, Some("Widerrufen"))?,
                &PredefinedMenuItem::redo(app, Some("Wiederholen"))?,
                &separator(app)?,
                &PredefinedMenuItem::cut(app, Some("Ausschneiden"))?,
                &PredefinedMenuItem::copy(app, Some("Kopieren"))?,
                &PredefinedMenuItem::paste(app, Some("Einsetzen"))?,
                &PredefinedMenuItem::select_all(app, Some("Alles auswählen"))?,
            ],
        )
    }

    fn view<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Submenu<R>> {
        Submenu::with_items(
            app,
            "Darstellung",
            true,
            &[
                &item(app, MenuEntry::Back)?,
                &separator(app)?,
                &item(app, MenuEntry::Larger)?,
                &item(app, MenuEntry::Smaller)?,
                &item(app, MenuEntry::Normal)?,
                &separator(app)?,
                &item(app, MenuEntry::Sidebar)?,
                &PredefinedMenuItem::fullscreen(app, Some("Vollbild"))?,
            ],
        )
    }

    fn window<R: Runtime>(app: &AppHandle<R>) -> tauri::Result<Submenu<R>> {
        Submenu::with_items(
            app,
            "Fenster",
            true,
            &[
                &PredefinedMenuItem::minimize(app, Some("Im Dock ablegen"))?,
                &PredefinedMenuItem::maximize(app, Some("Zoomen"))?,
                &separator(app)?,
                &PredefinedMenuItem::bring_all_to_front(app, Some("Alle nach vorne bringen"))?,
            ],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_entry_has_its_own_id_a_german_text_and_a_key_of_the_mac() {
        let ids: std::collections::BTreeSet<&str> =
            MenuEntry::ALL.iter().map(|entry| entry.id()).collect();
        assert_eq!(ids.len(), MenuEntry::ALL.len());
        for entry in MenuEntry::ALL {
            assert_eq!(MenuEntry::of(entry.id()), Some(entry));
            assert!(entry.accelerator().starts_with("CmdOrCtrl+"));
            // No English word of muda's defaults.
            for english in [
                "Quit", "Hide", "Copy", "Paste", "File", "Edit", "View", "Window", "Settings",
            ] {
                assert!(!entry.text().contains(english), "{}", entry.text());
            }
        }
        assert_eq!(MenuEntry::of("unbekannt"), None);
    }
}
