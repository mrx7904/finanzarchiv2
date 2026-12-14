# #204 The way to an answer in the window

**Goal:** The chat shows, as the owner chose in #203, what the model does from the question to the checked answer, live while it works and the same when the chat is opened again, and a question can be stopped.
**Requirements**: FA-106, FA-90 · **Depends on**: #201, #203

## What stands today

Points 1 to 8 of "What stands today" in [#203](203-chat-process-drafted.md). After #199 the core tells the thinking, each call as it starts and ends, the text as it is written and the end, keeps the thinking and both times of a step with the answer, and can stop a question. The window uses none of it yet.

## Required

1. **Built after the choice.** The states of #203, requirement 2, look and read as the chosen draft shows them, at S, M, L and XL, in light and dark.
2. **Live and later the same.** What stands while the model works is what stands when the chat is opened again, folded as the draft has it: the same steps in the same order with the same words, drawn by the same pieces from what the answer keeps. A chat kept before #199 shows the steps it has and nothing where it kept nothing.
3. **A step leads on.** Unfolded, a step shows what it found as rows with their jump: a booking opens itself in "Umsätze", several open together, a document opens itself, as the marks of an answer already do (`src/chat/panes.ts`). The rows come from the core, the window reckons nothing (`knowledge/conventions.md`, "The UI holds no business rule").
4. **The thinking** is shown as the owner chose, while it runs and after.
5. **The growing answer** follows requirement 4 of #203: no amount looks checked before the check ran, and a sentence the check replaced is replaced in the window without a jump of the page.
6. **Stopping.** While a question runs the button of the field stops it, by click and by Escape in the field. What was done until then stays visible as stopped and is not kept as an answer. The field holds the question again.
7. **A failure keeps its way.** When the model or the archive fails, the steps done stay, the failure is said where the answer would stand, and "Erneut versuchen" asks again.
8. **The state before the first step.** The window tells apart: the model is not there (as `useModelMissing` says today), it is being loaded, it thinks, it writes. The core gives the state, by an event of #199 or one this issue adds.
9. **The talk stays where the owner reads.** While an answer grows the talk follows its end only as long as the owner has not scrolled up.
10. **Switching chats while one answers** keeps what #134 and #194 built: the question, its way and its answer stand only in their own chat, and coming back to it shows the way so far.
11. **Keys and readers of the screen.** The way is reached by the keyboard, a step folds by Enter and Space, a new step and the end of an answer are announced once and the growing text is not read letter by letter. The system's reduced motion stills every motion of the way.
12. **The dev answers** (`src/dev/answers/chat.ts`) play a question through every state, so the check of the views and a person can see them without a model.

## Done when

- [x] Tests of the window with played events: each state of #203 is drawn in its order, a stopped question keeps its steps and no answer, a failure after two steps shows both and the failure, an answer opened again shows the same steps as it did live, a chat switched and switched back shows its way.
- [x] A test proves that an amount carries its mark of "checked" only after the end told so.
- [x] `npm run check:views` passes for the chat at the four reference sizes in each state the dev answers play, and nothing runs out at 960 × 600.
- [x] Pictures of the dev window at the four sizes, light and dark, were held against the chosen drafts, and each difference is named in the issue with its reason.
- [ ] `UNVERIFIED`: in the installed app on the owner's Windows PC one question was asked, watched and stopped, and one was let end. What was seen stands in the commit message, or `UNVERIFIED` with the reason.
- [x] `README.md` says what the chat shows while it works. `knowledge/decision-chat.md` and `knowledge/decision-views.md` say what was built and what of the draft was left out, with its reason.
- [x] The check passes: `node scripts/check.mjs`.

## Built (2026-12-14)

Variant A "Im Gespräch" as the owner chose it in #203. The window: `src/chat/Way.tsx`, `src/chat/Live.tsx`, `src/chat/wayLines.ts`, with `Answer.tsx`, `Chat.tsx` and `useChat.ts`. The core: the events `ChatLoading`, `ChatLoaded` and `ChatAgain`, the chips of `ChatCallBegun`, the rows, count and bookings of `ChatStepDone`, the thinking of each step, and the way kept with an answer (migration 0048); see `knowledge/decision-chat.md`, "The way to an answer told". The dev answers play a question through every state (`src/dev/answers/chatPlay.ts`).

**Pictures** of the dev window (`?mock&view=chat&chat=1&ask=…&play=…`) at 1280 × 832, 2560 × 1440, 3840 × 2160 and 5120 × 1440, light and dark, were held against `ChatWeg13` to `ChatWeg5K`, variant A. What differs, each decided on the owner's behalf with its reason, stands in `knowledge/decision-views.md`, "The way to an answer": a step says the core's line of what it found, a row's amount keeps its sign, chips are only what the core asked (no "je Monat"), a correction round has its own line "Korrigiert", the unreadable call is no line of its own, "Gedacht" has no time, the checked amounts name the lookup and not the row, a step folds at S when the next call begins, the strip of the time stands only above a kept way at XL, and "Stoppen" stands only in the chat where the question runs.

**The installed app: `UNVERIFIED`.** The session that built this issue was told not to build or install a release; the owner asks, watches and stops a question in the installed app on the Windows PC.

## Out of scope

- What the model is asked and how it answers: #199 to #202.
- A new look of the list of chats, of the "Aufstellung" or of "Quellen".
- Reading an answer aloud or speaking a question.
