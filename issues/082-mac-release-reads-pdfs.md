# #82 The release of the Mac reads PDFs

**Goal:** The app installed from the dmg binds PDFium and takes PDFs, and a release that cannot is never built without a word.
**Requirements**: FA-82 · **Depends on**: #06, #08

Reproduced on the Mac on 2026-11-28 (M2, macOS 27.2). `npx tauri build` builds `Finanzarchiv 2_0.7.0_aarch64.dmg` with 11.6 MB in 136 s, the app in it is valid for `codesign --verify --deep --strict` and carries `Contents/Resources/pdfium/libpdfium.dylib`. Started from the dmg and from a copy, with an archive of its own, it prints "PDFium fehlt, PDFs werden nicht angenommen" and refuses each of the 30 invoices of the generated corpus with "PDFs können gerade nicht geprüft werden. Bitte starte Finanzarchiv neu." The debug build on the same Mac reads all 48 documents of the corpus. The cause was narrowed down on a copy: the bundle is signed `adhoc,runtime`, the library is signed apart from it (`adhoc,linker-signed`). The same copy signed again without the hardened runtime (`codesign --force --deep -s -`) binds PDFium and reads all 30 (25 with text, 5 scans). `pdf::init` collects the reasons of a failed binding and drops them (`lib.rs`, `.ok()`), so nothing says why.

This is the open Mac part of #06 ("The installer of #08 carries the library, checked by starting the installed app") with its cause.

## Done when

- [ ] To verify first and record in `knowledge/decision-pdf.md`: why the hardened runtime of an app signed ad hoc refuses a library signed apart from it, at the documentation of Apple on the day of the work, and which of these ways the bundle of Tauri 2 offers at v2.tauri.app: the library as a framework of the bundle that is signed with it, the hardened runtime switched off for the ad hoc build, or an entitlement. The way taken is the narrowest that works, and it is held against the signature #79 decides.
- [ ] The app from the dmg, copied to the programs folder, reads the generated corpus: 48 documents, none refused for PDFium.
- [ ] `scripts/release.mjs` proves it before it names the installer: it starts the built app with an archive of its own in a temporary folder, hands it one PDF of the corpus, and fails when the document has no page. On Windows the same step runs against the installed files.
- [x] A binding that fails is logged with its reason (#70), and the window says it once where the owner sees it, in the line of the intake and in Einstellungen › Archiv, not only at each refused file.
- [x] A file of a watched folder that was refused because PDFium was missing is taken at the next start with PDFium. A test refuses a file this way, starts again and expects it filed once.
- [ ] The size of the dmg stands in `knowledge/decision-stack.md` (#08).
- [ ] Seen by the owner: the app installed from the dmg shows the first page of a real PDF.

## Evidence

In part, 2026-11-30, what needs no Mac:

- A binding that fails is logged with its kind, never the text of the system (which could name a path): "die Bibliothek liegt da, das System lädt sie nicht" (the case of the hardened runtime) or "die Bibliothek fehlt in jedem Ordner" (`pdf::missing_kind`, `log::problem_of`). The window says it once: the line of the intake ("PDFium fehlt: PDFs werden nicht angenommen", the foot of the sidebar "PDFs werden nicht gelesen") and Einstellungen › Archiv, row "PDFs". `src/intake/describe.test.ts` holds both lines.
- At a start with PDFium, the files of watched folders that the intake refused because PDFium was missing are forgotten with their failed jobs (`folders::forget_refused_without_pdf`), so the round takes them again. `folders::tests::a_file_refused_without_pdfium_is_taken_at_the_next_start`: refused, still seen at a start without it, taken once at the next start with it, the refused job gone.

Open, needs the Mac: the way of signing (decision-pdf.md, held against #79), the dmg reading the corpus, the step of `scripts/release.mjs` that starts the built app with a PDF (on Windows too, since it needs the built app started with an archive of its own, which the app cannot yet be told from outside), the size of the dmg, "Seen by the owner". UNVERIFIED on the Mac.

## Out of scope

- Which signature the release carries: #79.
- A build for Macs with an Intel chip.
