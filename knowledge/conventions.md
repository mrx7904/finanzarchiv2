# Conventions

> Read before implementing or modifying code or documents.

## Language

| Artefact | Language |
|---|---|
| `CLAUDE.md`, `knowledge/`, code, comments, identifiers, test names, commits, branches, PR titles | English |
| `spec/concept.md`, `spec/requirements.md`, `issues/` | English |
| `README.md`, `docs/` and every other documentation for people | German |
| User-facing strings | German only |

German domain terms stay German as identifiers where English would blur them (`Gehaltsabrechnung`, `Brutto`, `Netto`, `Lohnsteuer`, `Kontoauszug`). Vault-wide rule: `~/Entwicklung/AgentOS/knowledge/project-language-split.md`. Texts follow the owner's style from `essentials.md`, section 3: no semicolons, no dashes as punctuation, a colon only before a list or a quotation.

## User-facing language

**Decided:** 2026-11-25, carried over from version 1.0

The app has one user, the owner, and the documents are German. Strings are written in German directly in the components. There is no i18n layer. Do not introduce one without a decision recorded here.

## Public repository

**Decided:** 2026-11-25 by the owner. The repository `mrx7904/finanzarchiv2` is public. What may enter it stands in [`decision-public-repository.md`](decision-public-repository.md). In short: no real document, amount, name, IBAN, mail address or local path, test data are generated, and the check refuses what looks like personal data.

## Code

- **Clean Code** (Robert C. Martin): descriptive names, small functions, no dead code, no commented-out code, no scaffolding left behind. Which rules of the book hold for Rust and for TypeScript, which do not, and the thresholds for the length, the arguments and the depth of a function and the length of a file stand in [`decision-clean-code.md`](decision-clean-code.md). `node scripts/count-code.mjs <path>` counts them, and the check refuses a function or a file over a threshold unless the list "What stays over a threshold" of that decision keeps it with its reason.
- A comment stays only where the code cannot say it: a why, a warning, a rule from outside, a contract, or a note a tool reads. A comment that says what the code says goes, and so does history: no number of an issue, no date and no "since" in a comment. The kinds stand in [`decision-clean-code.md`](decision-clean-code.md), "The kinds of comments".
- **Mandatory checklist.** "Checklist for every change" of [`decision-clean-code.md`](decision-clean-code.md) is a mandatory checklist of this project: the self-review of the `implementation-workflow` skill takes it up for every change to code.
- One source of truth per value. A default lives in one place in the core and nowhere else.
- No secrets in the repository. Mail credentials live in the system's credential store (`keyring`). Local paths and overrides live in `.env` (ignored), `.env.example` names every key without a value.
- The archive stays on the machine, data may be fetched. No content of the archive, no document, text, amount or name, goes to a third-party service. Every network call goes to a host in the table "Outside connections" below, a call to another host is a fault. This rule is taken over from 1.0 (`decision-outside-connections.md` there, 2026-11-14).
- Amounts are integer cents: the newtype `Cents(i64)` in Rust, `number` of whole cents in TypeScript, `INTEGER` in SQLite. Never a float.
- Architecture decisions go to `knowledge/decision-*.md` before or with the change.

### Outside connections

A new connection gets its row here, with host and purpose, in the change that adds it.

| Host | Purpose | What it receives | Since |
|---|---|---|---|
| `OLLAMA_HOST`, default `127.0.0.1:11434` | the local model reads the fields code left empty (`src-tauri/src/ollama.rs`, #14) and answers the chat, calling its lookups as tools (`src-tauri/src/ollama/talk.rs`, #199) | the text and, from #15, the page images of documents, from #199 the talk of the chat (the question, the turns before it and what the lookups returned), so it runs on a machine of the owner, never a hosted service. The client has no TLS, follows no redirect and uses no proxy, `ollama::tests` prove a redirect to another host is never followed | 2026-11-25 (#14) |
| `imap.gmail.com:993` | reading the owner's Gmail, never changing it (`src-tauri/src/mail/`, #29) | the address and the app password at the login, then only reading commands: `mail::guard` holds back every writing one before the socket, `mail::tests` prove it against a fake server. Nothing of the archive goes there | 2026-11-26 (#29) |

### Rust (core, `src-tauri/`)

- Edition 2024, stable toolchain pinned in `rust-toolchain.toml`.
- `cargo fmt` formats, `cargo clippy --all-targets -- -D warnings` lints. `unwrap` and `expect` are denied outside tests (`clippy::unwrap_used`, `clippy::expect_used`).
- Errors are typed with `thiserror` per module. A command returns `Result<T, AppError>`, and the UI receives a German message and a kind, never a message of a library that could quote a document.
- Domain logic lives in plain modules without Tauri types, so it is tested without a window. Tauri commands are thin.
- The database is reached only through the repository modules, queries use parameters, never string concatenation.
- Logs name what failed and the kind of the error, never a value of the archive (rule of 1.0, `decision-resilience.md` there). Since #70 they go to `finanzarchiv.log` beside the archive through `log::problem` and `log::problem_of`, which take only fixed texts of the code (`&'static str`) and add the time and the place; the file is moved aside at 5 MB with one older file kept. `clippy` denies `print_stderr` and `print_stdout` outside tests and examples, a panic is logged with its place, never its message. Since #161 a line can also say how long a step took (`log::timing`, `log::timing_of`): the fixed name of the step and numbers under fixed names, nothing else, so a duration, a count or a size of bytes may stand there and a name, an amount or a subject cannot.

### TypeScript (UI, `src/`)

- Strict, including `noUncheckedIndexedAccess`. No `any`, `import type` for types.
- The UI calls the core only through the bindings generated by `tauri-specta` (`src/bindings.ts`). Nobody edits the generated file. After a change to a command or one of its types, `npm run bindings` regenerates it, and the check fails until it is current.
- The UI holds no business rule. Sums, matching and checks come from the core.

### Tauri

- Every window has a capability file that allows only what it uses. A new permission is named in the change that needs it.
- The window loads only the app's own pages. A CSP is set in `tauri.conf.json`, nothing is loaded at run time from the network.

### Database

- Schema changes are numbered SQL files, embedded into the binary, applied in order and never edited after they were committed.
- Tables are `STRICT` with foreign keys on.

## Breadth before scores

**Decided by the owner on 2026-12-17:** "Bitte vermeide Benchmaxing, das Modell sollte so breit wie möglich sein und das Toolkit nicht die Testdaten auswendig können." It holds for the chat, its lookups and instructions, the readers, and every other part that is measured by a set.

- A change is right on its own, for any archive and any owner. The test of it: could the sentence, the rule or the example be explained to someone who does not know the set? If not, it goes.
- No question, name, amount or wording of a test set or of the corpus stands in an instruction, a description of a tool, an example or a rule of the code. No rule recognises a question by its words to pass it.
- A failed question is a hint where to look, never the thing to fix. Fixed is the cause that also meets other questions.
- A choice between models, and the claim that a change made the chat better, rests on questions nobody saw while building: written by someone who knows neither the set nor the change, asked once when the code stands. After they were seen they count as known, and nothing is tuned to them.
- A lower score is accepted where the toolkit becomes broader for it. The commit says so.

## Formatting and linting

`cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, `npm run typecheck` and `npm run lint` (oxlint). All of them run in the check below. There is no CI, see [`decision-local-builds.md`](decision-local-builds.md).

## Check

The command an AgentOS session must pass before it may end. The backend reads this line.

Check: `node scripts/check.mjs`

It checks the links of the Markdown files, the traceability between requirements and issues and that no personal data stands in a tracked file, then runs `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings` and `cargo test` in `src-tauri/` (with PDFium, which it fetches first, and names as an error of the step `pdfium` when it cannot) and `npm run typecheck`, `npm run lint` and `npm test`, and that every call of a command in the window reads its failure (`scripts/check-errors.mjs`, #59), that "Stand" of `README.md` names the version and every view of the sidebar (`scripts/check-readme.mjs`, #81), and that no function and no file of the code is over a threshold of [`decision-clean-code.md`](decision-clean-code.md) that its list "What stays over a threshold" does not keep (`scripts/check-thresholds.mjs`, #185). `node scripts/check.mjs --self-test` proves that each step passes on the clean tree and fails on a planted fault, and gives the tree back as it was. A new step gets its probe in `CODE_STEPS` in the same change.

Prerequisites of a machine: Node 24 or newer, Rust through rustup (the toolchain of `rust-toolchain.toml` installs itself), on Windows the workload "Desktop development with C++" of Visual Studio, on macOS the Xcode command line tools (`decision-stack.md`, "The shell of #01").

`npm run tauri dev` starts the app with the dev server, `npm run tauri build` builds it.

## Machine settings

The vault plugin needs the path of the vault, which differs per machine and must not enter the public repository. Each machine keeps it in `.claude/settings.local.json` (ignored):

```json
{ "extraKnownMarketplaces": { "agentos-vault": { "source": { "source": "directory", "path": "<path of the vault>" } } } }
```

## Specification

Requirements are `### FA-xx` headings in `spec/requirements.md`, each with a line `Issue: #nn`. The check verifies both directions.

## Documentation

Every change keeps its documentation current in the same change: `README.md` (German) says what the app can do, `spec/concept.md` follows every decision that changes what the app is, `issues/README.md` carries the status. A lesson of 1.0, where the owner found the documentation "komplett veraltet".

## Commits

- English, imperative mood, Conventional Commits (`feat:`, `fix:`, `docs:`, `chore:`, `test:`, `refactor:`), the issue referenced (for example `#03`).
- One commit per coherent change. The message carries the evidence: what changed, the exact counts of the checks, deviations, and `UNVERIFIED` when the change could not be verified.
- Author `mrx7904 <mrx7904@users.noreply.github.com>`, set in the local git config of this repository, because the repository is public.
- The owner gave standing approval on 2026-11-25: once the check and its self-test are green, commit, push the branch, open a pull request and merge it into `main` without asking. One branch and one pull request per issue. Force pushes, rewriting history and anything destructive still need the owner's yes. This answers the gate in the vault's `essentials.md`, section 6, in advance.

## The owner's day

**Decided:** 2026-12-02 (#140). "Today" and the day of a moment are the owner's local day, never the day of UTC, which between midnight and one or two in the night is yesterday and on New Year's night took the new year as over. The core takes today from `days::local_today()`, the window from `localDay` in `src/ui/day.ts`; a civil day ("YYYY-MM-DD") is written as it is (`formatDay`), never parsed as a moment. The owner's day of a stored moment is `days::local_day`, and a day the core writes in German ("02.12.2026") is `days::german`, with `german_or_stored` for a stored text and `german_with_time` for a day with its time: each written once (#196).
