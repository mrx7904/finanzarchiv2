# #199 The model thinks, calls its lookups itself and is heard while it works

**Goal:** A question of the chat goes to the model as a talk with tools: the model may think, calls the lookups as its own tool calls, has the room its prompt needs, and the core hears its thinking, each call and the answer as they come and can stop them.
**Requirements**: FA-102, FA-45 · **Depends on**: #198

## What stands today

Points 1 to 4 and 9 of "What stands today" in [#198](198-chat-measured.md): one forced JSON object per round, thinking off, nothing streamed, no context length set, a reply that does not parse ends the question, and the core cannot stop a question.

## What Ollama offers (read on 2026-12-08)

- **Thinking.** `think` of `POST /api/chat` is `true`, `false`, `null` for the model's default, or a level by name that the model defines. The thinking arrives in `message.thinking`, apart from `message.content`, and while streaming before the content (`https://docs.ollama.com/capabilities/thinking`, `https://docs.ollama.com/api/chat`).
- **Tool calls.** The request names `tools` as functions with a JSON schema of their parameters. The model answers with `message.tool_calls`, each a name and its arguments as an object, several in one message where it wants. A result goes back as a message of the role `tool` with `tool_name` and `content` (`https://docs.ollama.com/capabilities/tool-calling`).
- **Streaming.** Chunks carry `message.thinking`, `message.content` or `message.tool_calls`, the last one `done` with the durations and the counts of tokens (`https://docs.ollama.com/capabilities/streaming`).
- **The context length** is the option `num_ctx` of a request, by default 4k below 24 GiB of VRAM (`https://docs.ollama.com/context-length`).

## Required

1. **A second way to ask, beside `LocalModel::ask`.** The readers keep `ask` as it is: a question, a schema, no thinking, an answer whole. The chat gets a talk: messages by role, the tools, whether and how much to think, the context length, and what comes back as it comes (thinking, a tool call, text, the end with its counts). It stays behind the trait, so another runtime can replace Ollama (`knowledge/decision-stack.md`), and it goes through the one client with its limits: no TLS, no redirect, no proxy, the host of "Outside connections" only.
2. **The lookups are the tools.** Each lookup of `chat::lookups` is named to the model as a function with its own parameters, a year only where it takes one, and its description in German. The model's call runs the lookup, and its result goes back as the tool's message. Several calls of one message run in their order.
3. **What holds unchanged** (`knowledge/decision-chat.md`): the lookups are fixed, the connection cannot write, code writes every amount of a result and checks every amount of the answer, the sources are what the lookups returned, a chat held to a year refuses another, taxes carry their notice, nothing found is the fixed sentence. `chat::tests` prove each of them on the new way as on the old.
4. **The context length is set by the core**, one value for the chat in one place, chosen from the baseline of #198 and what the measured models bear in the memory of the machine. A talk that would not fit is shortened by rule, oldest turns first, never cut by Ollama, and a test proves the rule.
5. **A call that cannot be read is asked again.** A tool the app does not have, arguments that do not parse or a month that is none get one answer that says so, as an unknown category already returns the known ones. Only a second failure ends the question.
6. **How many calls.** `MAX_LOOKUPS` of four was set for the forced schema. The number is set anew from the measurement, with a bound that still ends every question.
7. **The core tells what happens.** Beside `ChatStepDone` the window can hear: thinking as it is written, a call as it starts with what it asks, the text of the answer as it is written, and the end. Each is an event of `tauri-specta` with a type of its own. The window need not use them yet: it shows what it shows today until #204.
8. **A question can be stopped.** A command ends the question that runs: the model's work is cut, nothing of it is kept as an answer, and the model is given its short time again (`ollama::settle`).
9. **The time of a step is its whole time.** A step keeps how long the model took before it and how long the lookup took, apart. The line above an answer no longer shows the time of SQLite as the time of the answer.
10. **The thinking is kept with its answer** in `chat_messages`, by a new migration, so the way to an answer can be read later. It never goes to the log (`knowledge/conventions.md`, "Logs name what failed").
11. **Thinking is a setting of the chat, measured.** Off, on, or a level the model names: the set of #198 is run for each on `gemma4:12b-it-qat`, and the default is the one with the most right answers whose seconds the table names.

## To be verified

- Whether `format`, `think` and `tools` can stand in one request is not said by the documentation (read on 2026-12-08, the pages named above are silent). The session tries each pair on the installed models and writes down what Ollama does. Where they cannot be combined, the answer is taken as text and the forced schema goes.
- Which levels of thinking each installed model names (`thinking.values` of `POST /api/show`) was not read. The capabilities were: every installed model names `tools` and `thinking`.
- Whether a streamed request can be cut from the client so that Ollama stops generating, or goes on to its end, is not confirmed.

## How it is worked

- **On a machine with Ollama** for "To be verified" and requirements 6 and 11. A session without Ollama builds the rest against a played model and leaves those three open with their reason.
- The GPU budget and the one run of the tests hold as in #198.

## Done when

- [x] `chat::tests` pass on the new way: every rule of requirement 3 with its test, a call asked again once (5), a talk shortened by rule (4), a question stopped with nothing kept (8), each event told in its order (7).
- [x] `ollama::tests` prove against a fake server that the request carries the tools, the thinking and `num_ctx`, that a chunk of each kind is read, and that a redirect is still never followed.
- [x] Each point of "To be verified" is settled in `knowledge/decision-chat.md` with its date and the version of Ollama.
- [x] The set of #198 is run again: its table stands beside the baseline, per kind of question, with the seconds until the first sign and until the answer. No kind of question is answered worse than in the baseline, or the issue says which and why it is accepted.
- [x] The readers are unchanged: `npm run measure -- --reader model` on the corpus gives the counts it gave before.
- [x] `knowledge/decision-chat.md` says how the chat asks the model now, `knowledge/conventions.md` keeps the one row of Ollama in "Outside connections" true.
- [x] The check passes: `node scripts/check.mjs`.

## Done (2026-12-09)

Worked on the owner's PC with Ollama 0.40.16. The set of #198 gives 34 of 44 on the corpus and 36 of 44 on the owner's archive, against 14 and 14 in the baseline, and no kind of question is answered worse. The three points of "To be verified", the context of 16 384 tokens, `MAX_LOOKUPS` of 13 and thinking off by default stand with their numbers in `knowledge/decision-chat.md`, "The chat talks with the model and its tools". Decided on the owner's behalf: the second failed call ends the question with an error of its own, a talk that does not fit even when shortened is refused as too long, the flag that stops a question is one for the app since the window asks one question at a time, and thinking is a value of the core, not yet a setting in the window. Left open: the readers' run showed `payslip.netto` 0 of 12 against 12 at #14, the same on `main`, so it predates this issue and needs one of its own.

## Out of scope

- New lookups and what they return: #200.
- What the model is told and how an answer is written: #201.
- Another model for the chat: #202.
- Showing the thinking, the calls and the growing answer in the window: #203 drafts it, #204 builds it.
