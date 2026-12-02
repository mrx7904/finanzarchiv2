# #164 Einstellungen drafted in four steps, chosen by the owner

**Goal:** The owner has chosen a new design of Einstellungen from drafts at the four reference sizes, and the choice stands in `decision-views.md`.
**Requirements**: FA-96, FA-50, FA-84 · **Depends on**: #49, #84, #114

The owner on 2026-12-02: "Analysiere das Frontend der Einstellungen und lege ein neues Design dafür an", to be looked at on the MacBook Air 13, a 1440p, a 4K and a 5K wide screen. As for the other views, the drafts come first and the owner chooses (`decision-views.md`, "The four steps of a view").

## What stands today (seen on 2026-12-02 in the dev window with `?mock`)

Every page is one column of at most 672 px (`Page`, `max-w-2xl`), Partner one of 1,024 px, beside a list of ten pages of 200 px. Measured in the browser at the reference sizes, the room at the right of the page that stays empty:

| Reference | Room of the page | Empty at the right |
|---|---|---|
| MacBook Air 13, 1280 × 832 | 776 px | 104 px |
| 1440p, 2560 × 1440 | 2,056 px | 1,384 px |
| 4K, 3840 × 2160 | 3,336 px | 2,664 px |
| 5K wide, 5120 × 1440 | 4,616 px | 3,944 px |

What else was seen:

1. **Einstellungen knows no step.** Every other view shows more from M on (#84 to #92), Einstellungen shows the same column at every size and leaves two thirds to six sevenths of a large screen empty.
2. **Kategorien is a list of 26 text fields**, each with its bin, 1,528 px high, so it scrolls even on 4K. It is no `List` (rule 6) and shows neither how many bookings a category holds nor its share.
3. **Partner squeezes a list with its detail into the column of a page**, the detail an empty panel until a partner is chosen.
4. **Postfächer without a mailbox** is an empty panel without `EmptyState` (rule 14), and the form to add Gmail carries two sentences of help (rule 5, "nicht so textlastig").
5. **Ordner** shows three text buttons in each row of a folder ("Ausgelassene", "Öffnen", "Verlegen …") and a sentence of three lines under "Downloads beobachten".
6. **The list of pages** holds ten entries without groups, and some icons say nothing of their page (Hintergrund a house, Archiv an inbox, Partner a card, Modell a scale, Über "…").
7. **Über** is 1,716 px high with every key and every licence in one column.
8. **The state of things is spread:** whether the model is ready, a mailbox reads, a folder is watched and the last snapshot was written stands each on its own page, nowhere together.

## Required

1. Drafts `docs/entwurf-layout/Einst13.dc.html`, `Einst1440.dc.html`, `Einst4K.dc.html` and `Einst5K.dc.html` in the manner of the drafts of #84, with invented values, each at its reference size, for the pages Ordner, Postfächer, Kategorien, Partner and Modell, and one proposal for the grouping of the list of pages.
2. Each draft answers 1 to 8 above: what the page shows more from M on (for example Kategorien with its bookings and share, Partner as list with detail over the whole width, an overview of the state of folders, mailboxes, model and snapshots), what stays at S.
3. The drafts keep the rules of `decision-views.md` (three forms, rules 1 to 27) and the pieces of the design system (`src/ui`); a new piece names its source by the skill `ui-libraries`.
4. The owner chooses, and the choice with the measures of each step is written in `decision-views.md`, section "Einstellungen in four steps (#164)".

## Done when

- [ ] The four drafts are in `docs/entwurf-layout/` and open in a browser at their size.
- [ ] The owner chose; the decision stands in `decision-views.md` with the date and the owner's words.
- [ ] FA-96 says what the chosen design owes.
- [ ] The check passes (links, no personal data).

## Out of scope

- Building it, belongs to #165.
- New settings of their own (the kind of an account, a depot), belong to #159 and #160, which put them in Konten.
