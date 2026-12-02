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

- [ ] `npm test` has a test per page that the step decides what it shows, with invented data.
- [ ] Screenshots of the dev window (`?mock`) at 1280 × 832, 2560 × 1440, 3840 × 2160 and 5120 × 1440 for each page match the drafts; at no size does a page run out of the window sideways, and no column ends above the lower edge where the draft fills it.
- [ ] `README.md` and `decision-views.md` say the new Einstellungen.
- [ ] The check passes; the owner looks at it in the installed app on the Windows PC and the Mac.

## Out of scope

- Settings that are not there yet, belong to the issue that brings them.
- The kind of an account and the depot, belong to #159 and #160.
