# Decision: the archive fills while the window is closed

**Decided:** 2026-12-01 by Fable 5.2 and Claude on the owner's behalf, who handed the open issues over ("mach gerne alle offenen Issues fertig"); the owner can change it (#71) · applies to `src-tauri/src/background.rs`, `src-tauri/src/tray.rs`, `commands/background.rs`, Einstellungen › Hintergrund

## Decision

- **Two switches, both off at the start**, on the page "Hintergrund" of Einstellungen: "Mit dem Computer starten" and "Beim Schließen weiterlaufen". With both off nothing changes against 0.7.0: the app starts when the owner starts it, and the red button or the close button ends it. Building the switches decides nothing for the owner; switching them on stays the owner's.
- **"Mit dem Computer starten"** asks the system to start the app at login (`tauri-plugin-autostart` 2.7.0, crates.io on 2026-12-01; on the Mac `MacosLauncher::LaunchAgent`, a plist under `~/Library/LaunchAgents`, no AppleScript and so no question of "System Events"). The system starts it with `--im-hintergrund`: no window, only the icon in the tray. The switch shows what the system says (`is_enabled`), not what the archive remembers.
- **"Beim Schließen weiterlaufen"** is a setting of the archive (`background.keep_running`). Closing the window then hides it (`WindowEvent::CloseRequested`, `prevent_close`) and the app goes on with its intake, watcher and mail reader; a click on the icon in the Dock or in the tray shows it again, within a second, with what came in meanwhile, since the window reloads on every change of the intake.
- **The icon in the tray** (the menu bar on the Mac; the feature `tray-icon` of Tauri 2.12.7) stands while the setting is on or the system started the app. A left click opens the window; its menu has "Öffnen", "Eingang pausieren" or "Eingang fortsetzen", and "Finanzarchiv beenden". Every 30 seconds it says how many documents wait in "Prüfen": as the count beside the icon on the Mac and in the words when the pointer rests on it.
- **No notification of the system** is ever shown (`spec/concept.md`, "Not in scope": reminders).
- **The daily snapshot** is taken once an hour when it is due, also while the app runs for days (`archive::daily`); before it was taken only when the archive opened.
- **One process:** `tauri-plugin-single-instance` stays first, so a start by the owner while the app runs in the tray brings its window forward and no second process opens the archive.

## A setting or a count that cannot be read (#187, 2026-12-07, on the owner's behalf)

- `background::keep_running` answers a `Result`. The page "Hintergrund" answers with its failure. When the window is closed, a setting that cannot be read is logged and counts as off: a window hidden without its icon in the tray would leave an app no one can end, and the documents that wait are taken at the next start.
- A count of "Prüfen" that cannot be read is logged and the tray keeps what it showed, instead of saying that nothing waits.
- The item of the pause is held for the icon built last: Tauri keeps the first state of a type it manages, so an icon taken away and put back had its item renamed by no one.

## Permissions

The plugin and the tray are called from the core only. The window calls the app's own commands (`background_settings`, `set_start_with_computer`, `set_keep_running`), so no permission of the plugin's commands is granted to the window.

## Not done here

- Seen on Windows and on the Mac: the computer restarted, a PDF saved into the inbox folder, the app opened, the document there. The switches were not turned on on the owner's Mac while building, so no login item was left behind.
