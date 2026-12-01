//! The menu bar of the Mac (#75), in German: the app menu, "Ablage", "Bearbeiten", "Darstellung" and "Fenster". The
//! entries of the system (copy, hide, full screen …) are Tauri's predefined ones with a text of the app (Tauri 2.12.7,
//! `menu/predefined.rs`, each takes a text). The entries of the app are sent to the window as `MenuChosen` and run the
//! same code as their key (`src/menu.ts`). Windows shows no menu bar.

use serde::{Deserialize, Serialize};
use specta::Type;
use tauri_specta::Event;

/// An entry of the menu that the window carries out.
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

    /// The key, as muda 0.20 reads an accelerator (`accelerator/mod.rs`): the same keys as `src/keys.ts` on the Mac.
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

/// The owner chose an entry of the menu bar (#75).
#[derive(Debug, Clone, Serialize, Deserialize, Type, Event)]
pub struct MenuChosen {
    pub entry: MenuEntry,
}

/// The menu bar of the Mac.
#[cfg(target_os = "macos")]
pub fn build<R: tauri::Runtime>(app: &tauri::AppHandle<R>) -> tauri::Result<tauri::menu::Menu<R>> {
    use tauri::menu::{AboutMetadata, Menu, MenuItem, PredefinedMenuItem, Submenu};
    let item = |entry: MenuEntry| {
        MenuItem::with_id(
            app,
            entry.id(),
            entry.text(),
            true,
            Some(entry.accelerator()),
        )
    };
    let separator = || PredefinedMenuItem::separator(app);
    let about = AboutMetadata {
        name: Some("Finanzarchiv".to_owned()),
        version: Some(app.package_info().version.to_string()),
        ..AboutMetadata::default()
    };
    let program = Submenu::with_items(
        app,
        "Finanzarchiv",
        true,
        &[
            &PredefinedMenuItem::about(app, Some("Über Finanzarchiv"), Some(about))?,
            &separator()?,
            &item(MenuEntry::Settings)?,
            &separator()?,
            &PredefinedMenuItem::services(app, Some("Dienste"))?,
            &separator()?,
            &PredefinedMenuItem::hide(app, Some("Finanzarchiv ausblenden"))?,
            &PredefinedMenuItem::hide_others(app, Some("Andere ausblenden"))?,
            &PredefinedMenuItem::show_all(app, Some("Alle einblenden"))?,
            &separator()?,
            &PredefinedMenuItem::quit(app, Some("Finanzarchiv beenden"))?,
        ],
    )?;
    let file = Submenu::with_items(
        app,
        "Ablage",
        true,
        &[
            &item(MenuEntry::Import)?,
            &separator()?,
            &PredefinedMenuItem::close_window(app, Some("Fenster schließen"))?,
        ],
    )?;
    let edit = Submenu::with_items(
        app,
        "Bearbeiten",
        true,
        &[
            &PredefinedMenuItem::undo(app, Some("Widerrufen"))?,
            &PredefinedMenuItem::redo(app, Some("Wiederholen"))?,
            &separator()?,
            &PredefinedMenuItem::cut(app, Some("Ausschneiden"))?,
            &PredefinedMenuItem::copy(app, Some("Kopieren"))?,
            &PredefinedMenuItem::paste(app, Some("Einsetzen"))?,
            &PredefinedMenuItem::select_all(app, Some("Alles auswählen"))?,
        ],
    )?;
    let view = Submenu::with_items(
        app,
        "Darstellung",
        true,
        &[
            &item(MenuEntry::Back)?,
            &separator()?,
            &item(MenuEntry::Larger)?,
            &item(MenuEntry::Smaller)?,
            &item(MenuEntry::Normal)?,
            &separator()?,
            &item(MenuEntry::Sidebar)?,
            &PredefinedMenuItem::fullscreen(app, Some("Vollbild"))?,
        ],
    )?;
    let window = Submenu::with_items(
        app,
        "Fenster",
        true,
        &[
            &PredefinedMenuItem::minimize(app, Some("Im Dock ablegen"))?,
            &PredefinedMenuItem::maximize(app, Some("Zoomen"))?,
            &separator()?,
            &PredefinedMenuItem::bring_all_to_front(app, Some("Alle nach vorne bringen"))?,
        ],
    )?;
    Menu::with_items(app, &[&program, &file, &edit, &view, &window])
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
