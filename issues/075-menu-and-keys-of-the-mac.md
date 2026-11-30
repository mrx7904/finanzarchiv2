# #75 The menu bar and the keys of the Mac

**Goal:** On the Mac the app has a German menu bar, the keys a Mac user expects, and no key of the app breaks a key of the system.
**Requirements**: FA-75 · **Depends on**: #44, #56

Found on the Mac on 2026-11-28 by reading the code and the sources of Tauri 2.12.7 in the cargo registry, not yet seen in the window. `lib.rs` sets no menu, so Tauri gives the Mac its default menu (`enable_macos_default_menu` is true in `tauri/src/app.rs`), with the titles "File", "Edit", "View", "Window" and "Help" and the entries of `muda` in English ("Quit", "Hide", "Copy"). The strings of the app are German only (`knowledge/conventions.md`). The menu has no entry for Einstellungen. `App.tsx` leads back on Alt with the left arrow for every focus, which on the Mac is the key that moves the cursor one word to the left in a text field. `PageView.tsx` zooms on the wheel with Strg only.

## Done when

- [ ] The Mac shows a menu bar in German with no English word: the app menu ("Über Finanzarchiv", "Einstellungen …" with ⌘ and the comma, "Finanzarchiv ausblenden", "Beenden"), "Ablage" ("Importieren …" with ⌘O), "Bearbeiten" (undo, redo, cut, copy, paste, select all), "Darstellung" (Klein, Mittel and Groß with ⌘ and +, − and 0, the sidebar with ⌘B, full screen) and "Fenster". To verify: the menu of Tauri 2 and which predefined entries take a text of the app, at v2.tauri.app on the day of the work, with its row in `knowledge/decision-app-shell.md`.
- [x] Windows shows no menu bar, as today.
- [ ] An entry of the menu runs the same code as its key in the window. A test proves that every entry with a key has its handler.
- [x] Back is ⌘ with the opening square bracket on the Mac and Alt with the left arrow on Windows. While the cursor stands in a text field, no key of the app that also edits text takes effect. A test types Alt with the left arrow in the search of Dokumente and expects the place unchanged.
- [ ] Two fingers pinching on the trackpad zoom the page in Dokumente, in "Prüfen" and in "Groß lesen", around the pointer as #56 asks for the wheel. To verify: which events the webview of macOS sends for a pinch, at the documentation of WebKit on the day of the work.
- [x] Every hint of a key in the window names ⌘ on the Mac and Strg on Windows, also in "Groß lesen".
- [ ] Files dropped on the icon in the Dock go into the intake. To verify: the event of Tauri 2 for files opened with the app and what the bundle must declare for it.
- [x] The red button closes the window and ends the app, as today, until #71 decides otherwise. Recorded in `knowledge/decision-app-shell.md`.
- [ ] Seen by the owner on the Mac in the installed app.

## Evidence

In part, 2026-11-30, the side of Windows and what needs no Mac to build:

- Back is a row of the one table of keys (`src/keys.ts`, #72) with its keys for the Mac: ⌘[ there, Alt+← on Windows. A key that also moves or edits text (`editsText`) is not the app's while the cursor stands in a text field. `src/keys.test.ts`: Alt+← goes back on Windows and not on the Mac, ⌘[ on the Mac, Alt+← typed in the search of Dokumente (an input as the target) does nothing, Strg+F still goes into the search.
- Every hint of a key comes from the table, ⌘ on the Mac and Strg on Windows: the sidebar, the quick search, "Groß lesen" (Leertaste), the list under Einstellungen › Über.
- Windows shows no menu bar: unchanged, `lib.rs` sets none and Tauri adds its default menu on the Mac only.
- The red button closes the window and ends the app, as today, recorded in `decision-app-shell.md` until #71 decides.

Open, needs the Mac to build and to see: the German menu bar (Tauri's menu of 2.12.7 under `cfg(target_os = "macos")`, which no build here compiles) with the test that every entry with a key has its handler, the pinch of the trackpad in WKWebView, files dropped on the icon in the Dock, and "Seen by the owner". UNVERIFIED on the Mac: ⌘[ in the window.

## Out of scope

- The table of every key in Einstellungen › Über and the keys of the lists: #72.
- Staying in the menu bar while the window is closed: #71.
