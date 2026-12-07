# #194 Partner and the chat say a load that failed instead of showing what stood before

**Goal:** A list of categories that failed in Partner and a talk that could not be loaded in the chat are said where they would stand, and nothing of another chat or a list without categories stands in their place.
**Requirements**: FA-66, FA-90 · **Depends on**: #183

Found by #183 on 2026-12-07 while the window was read, not fixed there, since that issue changes nothing the app does.

## Required

1. **Partner says that the categories could not be read.** `PartiesPage` in `src/settings/Parties.tsx` loads the parties and the categories together. When the parties come and the categories fail, every party stands as "Ohne Kategorie" and the failure is shown only while the parties are not there, so it is never shown. The failure stands in the list with "Erneut versuchen", and no party is called "Ohne Kategorie" for want of the list.
2. **A chat whose talk could not be loaded shows no other talk.** `Chat` in `src/chat/Chat.tsx` keeps the messages of the chat chosen before when `chat_messages` of the new one fails, so its talk stands under the new chat beside the failure. The talk is emptied when another chat is chosen, and the failure stands alone.

## Done when

- [ ] A test of the window holds each of the two: the failure said, nothing of before shown.
- [ ] The check passes: `node scripts/check.mjs`, with its counts in the commit message.

## Out of scope

- The other faults of the block: #186 to #193.
