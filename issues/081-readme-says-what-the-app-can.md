# #81 The README says what the app can do

**Goal:** `README.md` describes the app as it is, and the check fails when it falls behind.
**Requirements**: FA-81 · **Depends on**: none

Found on 2026-11-28. The section "Stand" of `README.md` still reads "Erste Stufe „Fundament“ in Arbeit", "der Mac steht noch aus" and "Lesen und Prüfen folgen in Stufe 2", while the version is 0.7.0 and the stages 2 to 5 are built (`issues/README.md`). `knowledge/conventions.md` asks that every change keeps the README current, named there as a lesson of 1.0, where the owner found the documentation "komplett veraltet". Nothing checks it.

## Done when

- [ ] "Stand" says in German what the installed version can do, by the views of the sidebar: Start, Prüfen, Dokumente, Konten, Auswertungen, Steuern, Chat, Einstellungen, and what is open on which system.
- [ ] The README names the version of `src-tauri/tauri.conf.json`, and `scripts/check.mjs` fails when the two differ, with its probe in `CODE_STEPS`.
- [ ] The check fails when a view of the sidebar (`groups` in `src/App.tsx`) is not named in "Stand".
- [ ] `spec/concept.md` and `issues/README.md` are read against the code once in the same change, and what no longer holds is put right.
- [ ] `node scripts/check.mjs --self-test` passes with the new probes.

## Out of scope

- A handbook for the owner inside the app.
