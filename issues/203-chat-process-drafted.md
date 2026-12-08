# #203 The way to an answer drafted, chosen by the owner

**Goal:** The owner has chosen from drafts at the four reference sizes how the chat shows what the model thinks, which lookups it calls and what they find, how an answer grows and how it is stopped, and the choice stands in `knowledge/decision-views.md`.
**Requirements**: FA-106, FA-90 · **Depends on**: #199

The owner on 2026-12-08: "dass der Denk- und Toolaufrufsprozess klarer und besser dargestellt wird". As for the other views, the drafts come first and the owner chooses (`knowledge/decision-views.md`, "The four steps of a view", and #164 as the example).

## What stands today (read on 2026-12-08 in `src/chat/`)

1. **While the model works:** the question, the lookups done so far as lines under "Schritte bisher", a spinner with "Sieht in deinem Archiv nach …" or "Sieht weiter nach …". Before the first lookup ends there is the spinner alone, and nothing says whether the model is being loaded, thinks or writes.
2. **A step is one line:** the lookup, what it was asked, the first line of what it found (`lookupList`). Of ten bookings found it shows "10 Buchungen, zusammen …" and none of them.
3. **Above a finished answer** stands "Im Archiv nachgeschlagen · n Schritte · x s", folded, with the same lines under it. Its seconds are the time of the lookups only, which #199 corrects.
4. **Nothing of the model's thinking is shown**, since none is asked for until #199.
5. **The answer appears whole** after the wait. On the owner's Windows PC a question takes the time of up to five rounds with the model.
6. **No way to stop.** The button "Fragen" is busy until the answer is there.
7. **A failure is one sentence** in place of the answer, without what was done before it failed.
8. **"n Beträge geprüft"** stands at the right under an answer. Which amount was checked against which step is kept (`proofs`) and shown only as marks of sources.

## Required

1. **Drafts** `docs/entwurf-layout/ChatWeg13.dc.html`, `ChatWeg1440.dc.html`, `ChatWeg4K.dc.html` and `ChatWeg5K.dc.html` in the manner of the drafts of #84 and #90, with invented values, each at its reference size. At least two variants that differ in more than a colour, so the owner chooses between ways and not between shades.
2. **Each variant shows one question through its states:** just asked, the model is loaded, thinking, a call running, a call done with what it found, a second call, the answer being written, the answer checked, the question stopped, a failure after two steps, and the same answer later with its way folded.
3. **Each variant answers 1 to 8 above**, and says for each:
   - what of the thinking is shown, while it runs and after: all of it as written, its last line, or only that it thinks and for how long
   - what a step shows folded and unfolded: what was asked, how many it found, the rows themselves with their jump to "Umsätze" or "Dokumente", its time
   - where the way stands: in the talk above the answer, or in a window beside the talk from M on, as the "Aufstellung" does
   - how the whole time reads: the model's and the lookups' apart or as one
4. **An amount is never shown as checked before it is.** The check of the amounts runs on the whole answer (`knowledge/decision-chat.md`). Each variant says how a growing answer shows that its numbers are not checked yet, and what happens in the window when the check replaces a sentence. One variant may keep the answer back until it is checked and show only the way until then.
5. **The four steps.** S shows the least, each larger step shows more of the way and never only more room (`knowledge/decision-views.md`). Each draft names what its step adds.
6. **Few words.** The owner's rule for the window holds: values, short labels and buttons, no sentence that explains the app. The states are said by a word and a mark, the German words of every state stand in the draft.
7. **Pieces and motion.** The drafts use the pieces of the design system (`src/ui`). A new piece or a motion (a line that writes itself, a step that folds) names its source by the `ui-libraries` skill and keeps `knowledge/decision-ui-libraries.md`, the reduced motion of the system included.
8. **The owner chooses**, and the choice with the measures of each step stands in `knowledge/decision-views.md`, section "The way to an answer (#203)", with the date and the owner's words.

## Done when

- [ ] The four drafts lie in `docs/entwurf-layout/`, open in a browser at their size and show every state of requirement 2 for at least two variants.
- [ ] Measured in the browser at each size: nothing runs out sideways and no column ends above the lower edge.
- [ ] The owner chose. The decision stands in `knowledge/decision-views.md` with what each step shows.
- [ ] FA-106 says what the chosen way owes.
- [ ] The check passes (links, no personal data): `node scripts/check.mjs`.

## Out of scope

- Building it: #204.
- What the core tells the window: #199 gives the events, and a draft may ask for one more, which #204 then adds.
- The list of the chats, the "Aufstellung" and "Quellen" as #90 built them, except where the way to an answer stands beside them.
