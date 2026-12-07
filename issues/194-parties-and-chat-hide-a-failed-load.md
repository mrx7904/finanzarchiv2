# #194 Partner and the chat say a load that failed instead of showing what stood before

**Goal:** A list of categories that failed in Partner and a talk that could not be loaded in the chat are said where they would stand, and nothing of another chat or a list without categories stands in their place.
**Requirements**: FA-66, FA-90 · **Depends on**: #183

Found by #183 on 2026-12-07 while the window was read, not fixed there, since that issue changes nothing the app does.

## Required

1. **Partner says that the categories could not be read.** `PartiesPage` in `src/settings/Parties.tsx` loads the parties and the categories together. When the parties come and the categories fail, every party stands as "Ohne Kategorie" and the failure is shown only while the parties are not there, so it is never shown. The failure stands in the list with "Erneut versuchen", and no party is called "Ohne Kategorie" for want of the list.
2. **A chat whose talk could not be loaded shows no other talk.** `Chat` in `src/chat/Chat.tsx` keeps the messages of the chat chosen before when `chat_messages` of the new one fails, so its talk stands under the new chat beside the failure. The talk is emptied when another chat is chosen, and the failure stands alone.

## Done when

- [x] A test of the window holds each of the two: the failure said, nothing of before shown.
  - Partner: `src/settings/pages.test.tsx` renders the page with the categories failed: the sentence and "Erneut versuchen" stand in the list above the three partners, no "Ohne Kategorie", and the editor offers no "Keine". `src/settings/partyRows.test.ts` holds `partyListOf`, which keeps nothing of a list that failed. What was found: both lists were read together, a list that failed kept what it held before (the categories `[]` from the start), and the sentence showed only while the parties were missing. The same hid a reload of the parties that failed after a change: the old rows stood and the sentence was never seen. Both stand at the top of the list now.
  - The chat: `src/chat/talk.test.tsx` holds `messagesOf`, which gives a talk only to the chat it was loaded for, and renders a talk that failed: the sentence and "Erneut versuchen" alone, without the questions of an empty chat, which would have stood beside it too once the talk was emptied. The failure of the chat before also stood under "Neuer Chat"; it goes when another chat is chosen.
  - Beside, handed over: "Rückgängig" of Partner went on being offered after the core refused it as taken back already. It goes on a refusal now (`undoEnds`, its test in `partyRows.test.ts`).
  - Seen in pictures of the dev window at 1280 × 800, light and dark, with `list_categories` failing and with `chat_messages` failing for the second chat, chosen after the first: see the pull request.
- [x] The check passes: `node scripts/check.mjs`, with its counts in the commit message.
  - One run in the container as root: links, traceability, privacy, `cargo fmt`, `cargo clippy`, typecheck, lint, errors, readme, thresholds and `npm test` (51 files, 384 tests) pass. `cargo test` of the library: 683 passed, 1 failed, 5 ignored. The one is `folders::tests::a_folder_the_system_refuses_is_told_apart_from_one_that_is_gone`, which fails as root by nature and passed alone as uid 65534. Cargo stopped at that target, so the tests of the other targets of `src-tauri` did not run in this session.
  - `npm run check:views`: 0 findings in 679 s.

## Out of scope

- The other faults of the block: #186 to #193.
