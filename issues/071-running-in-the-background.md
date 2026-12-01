# #71 The archive fills while the window is closed

**Goal:** Folders and mailboxes are read from the start of the computer on, without the owner opening the app.
**Requirements**: FA-71 · **Depends on**: #70

Stage 4 is done "when a document the owner saves, downloads or receives by mail is in the archive without a click". As of 0.7.0 that holds only while the window is open: the watcher and the mail reader live in the app's process (`lib.rs`), nothing starts it with the system, and closing the window ends it.

**Needs the owner's word before the work begins:** whether the app may start with the system and stay in the tray. Both are off until the owner switches them on.

## Done when

- [x] Einstellungen gains a page "Hintergrund" with two switches, both off at the start: "Mit dem Computer starten" and "Beim Schließen weiterlaufen".
- [x] With the first on, the app starts with the system without a window. To verify: the autostart plugin of Tauri 2 on Windows and macOS and its permission, at v2.tauri.app on the day of the work.
- [x] With the second on, closing the window leaves an icon in the tray (the menu bar on the Mac) with "Öffnen", "Eingang pausieren" and "Beenden". The icon shows when documents wait in "Prüfen". To verify: the tray of Tauri 2 and its permission.
- [x] Without a window the intake, the watcher and the mail reader work as with one, and the daily snapshot is still written.
- [ ] Opening the app again shows the window within a second, with what came in meanwhile.
- [x] No notification of the system is shown (`spec/concept.md`, "Not in scope": reminders).
- [x] The permissions get their rows in `knowledge/decision-app-shell.md`, the decision its file `knowledge/decision-background.md` with its row in `CLAUDE.md`.
- [ ] Seen on Windows: the computer restarted, a PDF saved into the inbox folder, the app opened, the document is there.

## Evidence

Built, 2026-12-01. **Decided on the owner's behalf** by Fable 5.2 and Claude ("mach gerne alle offenen Issues fertig"): both switches are built and are off at the start, so nothing changes until the owner turns one on. Recorded in `knowledge/decision-background.md`, with its row in `CLAUDE.md`, the plugin in `decision-stack.md` and the red button in `decision-app-shell.md`.

- Verified first: `tauri-plugin-autostart` at v2.tauri.app/plugin/autostart and its source 2.7.0 (`MacosLauncher::LaunchAgent` writes a plist under `~/Library/LaunchAgents`), the tray at v2.tauri.app/learn/system-tray and in the source of Tauri 2.12.7 (`TrayIconBuilder::with_id`, `show_menu_on_left_click`, `set_title`, `set_tooltip`), `prevent_close` in `app.rs` of Tauri 2.12.7. The plugin is called from the core only, so the window is granted none of its commands.
- The core: `background.rs` (the setting, the start without a window, the words of the tray), `tray.rs` (the icon, its menu, the pause), `archive::daily` (the daily snapshot once an hour while the app runs), the close that hides and the click on the Dock that shows (`lib.rs`). Tests: `background::tests` (2), `archive::tests::an_archive_open_for_days_takes_its_daily_snapshot_once_a_day`.
- The window: Einstellungen › Hintergrund with the two switches and one paragraph of what they do.
- "Opening the app again shows the window within a second": the window stays loaded while hidden and reloads on every change of the intake; not measured.

Open: "Seen on Windows" (and on the Mac) after a restart. The switches were not turned on on the owner's Mac while building, so no login item was left behind; the app was not started here, since it would open the owner's archive. UNVERIFIED in the running app.

## Out of scope

- A service of the system without the app.
- Updates from inside the app: stage 6.
