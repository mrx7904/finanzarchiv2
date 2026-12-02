# #165 Einstellungen in four steps

**Goal:** Einstellungen is built as the owner chose in #164 and, at each of the four reference sizes, uses the room of its step without a page running out of the window.
**Requirements**: FA-96, FA-50, FA-49, FA-84 · **Depends on**: #164

## Required

1. The pages follow the drafts the owner chose in #164, through `useStep` of `src/ui/step.ts` as the other views do.
2. Kategorien and Partner are `List` with `ListRow` (rule 6), with the keys of rule 10.
3. Each page that can be empty shows `EmptyState` (rule 14), each that can fail `LoadFailure` (rule 16), each that loads gray rows after 200 ms (rule 15).
4. The commands stay those of today; a figure the drafts add (bookings per category, the state of all sources) comes from the core, never summed in the window (`conventions.md`).
5. The quick search finds every page of Einstellungen as before (rule 22, `settingsPages`).

## Done when

- [x] `npm test` has a test per page that the step decides what it shows, with invented data.
- [ ] Screenshots of the dev window (`?mock`) at 1280 × 832, 2560 × 1440, 3840 × 2160 and 5120 × 1440 for each page match the drafts; at no size does a page run out of the window sideways, and no column ends above the lower edge where the draft fills it.
- [x] `README.md` and `decision-views.md` say the new Einstellungen.
- [ ] The check passes; the owner looks at it in the installed app on the Windows PC and the Mac. Check on 2026-12-02: 771 files, 0 errors; cargo test 530 passed, 5 ignored, plus 3; vitest 355 passed. Seen in `?mock`: Ordner, Kategorien, Partner and Archiv at S, Archiv at L and XL, as drafted; the other pages and M not yet.

## Built (2026-12-02), unverified

Built on the branch `feat/165-settings-in-four-steps`. **The tests and the check were not run by the session that built it**, the coordinating session runs them, the bindings and the screenshots. Nothing above is ticked.

- **The frame:** `src/settings/steps.ts` holds the measures of each step, the groups of the list, which section of a page stands in which column and the word of state of a row, pure and tested. `Page.tsx` lays a page out by it (`Page` for sections, `ListPage` for a list with its editor), `PageList.tsx` is the list of pages. The step comes from `useViewStep`.
- **No command and no type of the core was added or changed.** Required 4 names figures the first drafts added; the chosen drafts show none, so nothing new is asked of the core.
- **What is gone because it is a figure:** the counts of Archiv (Dokumente, Buchungen, Konten) and its list of snapshots, what a folder and the downloads took and left out, what a mailbox looked at and took, "Warten auf das Modell", the count of partners and of their bookings and documents, the count in the heads of Kategorien.
- **Where the build departs from the drafts**, each with its reason, stands in `decision-views.md`, "Einstellungen in four steps (#164)", under "As built".
- **Not done:** `scripts/check-views.mjs` got no rule of its own for Einstellungen. The view is not marked `data-steps`, because that mark fails a view that leaves more than a third of its width empty, and the decision leaves the right empty on purpose.

## Out of scope

- Settings that are not there yet, belong to the issue that brings them.
- The kind of an account and the depot, belong to #159 and #160.
