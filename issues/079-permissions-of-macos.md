# #79 The permissions of macOS, and a signature that stays

**Goal:** On the Mac the owner allows the app its folders and the keychain once, and an update does not ask again.
**Requirements**: FA-79 · **Depends on**: #08

Not yet seen, derived on 2026-11-28 from how the app is built. The dmg is signed ad hoc (`tauri.macos.conf.json`, `signingIdentity` "-"). The inbox lies in the documents folder, the downloads can be watched, and the app password of a mailbox lies in the keychain. macOS guards all three and ties what the owner allowed to the signature of the app. 1.0 asked for the keychain after every update for that reason, and `knowledge/decision-stack.md` leaves the answer open ("for the owner to decide"). A folder macOS refuses shows today as "Der Ordner ist nicht erreichbar.", the same words as a folder that is gone.

**Needs the owner's word before the build changes:** which signature, after the measurement below.

## Done when

- [ ] Measured first on the Mac, with the numbers in `knowledge/decision-local-builds.md`: version A is installed from its dmg, a mailbox is added, the inbox and the downloads are read, then version B is installed over it. Counted are the questions of macOS after the update, once with both signed ad hoc and once with both signed by a certificate for code signing that the owner made in the keychain of the Mac. To verify: what macOS ties a permission to for an app signed ad hoc and for one signed with a certificate of its own, at the documentation of Apple on the day of the work.
- [ ] The owner picks from three ways with their cost: ad hoc as today, a certificate of his own, an Apple Developer ID. The pick stands in `knowledge/decision-local-builds.md` and `scripts/release.mjs` builds that way. A certificate never enters the repository.
- [x] The question of macOS for the documents folder and the downloads carries a German sentence of the app that says why. To verify: which keys of `Info.plist` an app outside the sandbox needs for it and how the bundle of Tauri 2 sets them.
- [x] A folder macOS refuses says "macOS erlaubt den Zugriff auf diesen Ordner nicht" with the way to the system settings in at most three steps and "Erneut prüfen". A folder that is gone keeps its own sentence. A test tells the two apart by the kind of the error.
- [x] A keychain that refuses says so at the mailbox, and the round of the mail goes on with the other mailboxes.
- [x] `README.md`, "Installieren", says for the Mac what is asked at the first start and after an update.
- [ ] Seen by the owner on the Mac: one update without a question.

## Evidence

In part, 2026-12-01, on the owner's behalf (Fable 5.2 and Claude): what needs no choice of a signature.

- **The questions for the folders:** `src-tauri/Info.plist` with `NSDocumentsFolderUsageDescription` and `NSDownloadsFolderUsageDescription` (Apple's documentation read on the day; Tauri merges an `Info.plist` beside its configuration, schema of `@tauri-apps/cli` 2.12.6). The built bundle carries both, checked in its Info.plist.
- **A refused folder:** "macOS erlaubt den Zugriff auf diesen Ordner nicht: Systemeinstellungen › Datenschutz & Sicherheit › Dateien und Ordner, dort Finanzarchiv erlauben, dann „Erneut prüfen“." A gone folder keeps "Der Ordner ist nicht erreichbar." `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone` tells them apart by the kind of the error, a folder without rights standing for a refused one. "Erneut prüfen" at the folder (`recheck_folders`).
- **A refusing keychain:** `mail::reader::tests::a_keychain_that_refuses_is_told_at_its_mailbox_and_the_round_goes_on`: the first mailbox carries the refusal, the second its own problem, so the round went on.
- **README, "Installieren":** what macOS asks at the first start, at the first round of a mailbox and possibly after an update.

Waits for the owner: the measurement of the questions after an update with two versions installed over each other and a real mailbox, the choice of the signature with its cost, a certificate in the owner's keychain, and "Seen by the owner". `scripts/release.mjs` and `signingIdentity` stay as they are.

## Out of scope

- Notarization and the Mac App Store.
- Updates from inside the app: stage 6.
